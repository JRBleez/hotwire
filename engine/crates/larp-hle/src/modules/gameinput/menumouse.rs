//! The mouse on the title's menus and map, ported from Darner's
//! `gameinput.rs` (v2026.12.04.01): the system cursor shows and points.
//!
//! On a menu the item under the cursor is selected (`mouselook`'s screen
//! hook), left click is A on it (once the menu has selected it), right
//! click B, the wheel the d-pad's up and
//! down, the side buttons the shoulders. On the map the cursor is the map's
//! own: dragging with the left (or middle) button pans it 1:1, the wheel
//! zooms about the cursor, a left click (no drag) is A (a waypoint), right
//! click B, a middle click R3 (2D view; Hotwire, was X).
//!
//! The window's thread feeds it (`window_message`), the poll takes the pad
//! it makes (`pad`), the title's map and menu threads take the cursor, drag
//! and zoom (`mouselook`).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::{A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP};

/// What the mouse is for now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiMode {
    /// The world (or F10, or no hooks): not the menus'.
    #[default]
    None,
    Menu,
    Map,
}

/// Drag past this (squared pixels) before the map pans.
const DRAG_THRESHOLD_SQ: i32 = 16;
// WM_MOUSEMOVE carries the button state at the time of the move.
const MK_LBUTTON: usize = 0x0001;
const MK_MBUTTON: usize = 0x0010;
const MK_RBUTTON: usize = 0x0002;
/// Client-pixel motion squared required on the open map before mouse takes over the map cursor
/// (ignores stationary/synthetic `WM_MOUSEMOVE` messages when a gamepad user opens the map).
const MAP_CURSOR_ACTIVATE_SQ: i32 = 4;
/// How long a click's button is pressed.
const PULSE: Duration = Duration::from_millis(80);
/// A click on a menu waits for the menu to select the item under the cursor
/// (its screen hook takes the cursor) and then this long, a frame at 30 fps,
/// before A: an A in the same frame as the selection can go to the item
/// selected before, or to none.
const CLICK_SETTLE: Duration = Duration::from_millis(35);
/// Where no screen hook takes the cursor (a menu it does not know), A goes
/// after this.
const CLICK_WAIT: Duration = Duration::from_millis(150);
/// A wheel notch on a menu: pressed this long, then let go this long.
const WHEEL_PULSE: Duration = Duration::from_millis(70);
const WHEEL_GAP: Duration = Duration::from_millis(40);
/// Hotwire: with notches waiting (a quick scroll), shorter: still a few frames down and
/// up at 30 fps, so a fast scroll moves as far as it was scrolled without the wait.
const WHEEL_PULSE_FAST: Duration = Duration::from_millis(36);
const WHEEL_GAP_FAST: Duration = Duration::from_millis(30);

/// One drag step since the map last took one: where the cursor was and is
/// (normalized to the client area), and by how many pixels it moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragStep {
    pub prev_norm: [f32; 2],
    pub cur_norm: [f32; 2],
    pub dx_px: i32,
    pub dy_px: i32,
}

static CURSOR_X: AtomicU32 = AtomicU32::new(0x3f00_0000);
static CURSOR_Y: AtomicU32 = AtomicU32::new(0x3f00_0000);
static HOVER_SEQ: AtomicU64 = AtomicU64::new(0);
static HOVER_TAKEN: AtomicU64 = AtomicU64::new(0);
static MAP_CURSOR_ACTIVE: AtomicBool = AtomicBool::new(false);
static ZOOM_WHEEL: AtomicI32 = AtomicI32::new(0);
static DRAG: Mutex<Option<DragStep>> = Mutex::new(None);

/// Hotwire: screens where the mouse does nothing for now. Their items don't follow
/// the pointer, so a click pressed whatever was selected, or Back if the pointer sat
/// over the screen's back area. Keys and the controller work as usual there.
const MOUSE_OFF_SCREENS: &[&str] = &["shop_menu"];

/// Hotwire: the mouse is off on this screen (`mouselook::menu_or_paused`'s name).
pub(crate) fn mouse_off_on(screen: Option<&str>) -> bool {
    screen.is_some_and(|s| MOUSE_OFF_SCREENS.contains(&s))
}

/// Hotwire: a shop or the wardrobe is up (the title's `shop_menu`), for its own keys.
pub(crate) fn in_shop() -> bool {
    crate::mouselook::menu_or_paused() == Some("shop_menu")
}

/// Hotwire: the mouse is off on the screen up now.
pub(crate) fn mouse_off_here() -> bool {
    mouse_off_on(crate::mouselook::menu_or_paused())
}

/// Hotwire: when the menu tick last found the shop's rows on screen (ms on `shop_ms`), 0 never.
/// While it keeps finding them the shop has a pointer: the cursor shows and the row under
/// it is selected (`hotwire_menu_tick::shop_hover`). Otherwise the older keys-only mouse.
static SHOP_ROWS_AT: AtomicU64 = AtomicU64::new(0);
/// Hotwire: bumped each time the pointer moves in a shop.
static SHOP_PTR_SEQ: AtomicU32 = AtomicU32::new(0);

fn shop_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Hotwire: the menu tick found the shop's rows this tick.
pub(crate) fn shop_rows_seen() {
    SHOP_ROWS_AT.store(shop_ms(), Ordering::Relaxed);
}

/// Hotwire: a shop is up and its rows were found in the last 1.5 s: it has a pointer.
/// `HOTWIRE_SHOP_POINTER=0` keeps the keys-only shop mouse.
pub(crate) fn shop_pointer_live() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OFF.get_or_init(|| std::env::var("HOTWIRE_SHOP_POINTER").is_ok_and(|v| v.trim() == "0")) {
        return false;
    }
    let at = SHOP_ROWS_AT.load(Ordering::Relaxed);
    at != 0 && shop_ms().saturating_sub(at) < 1500 && mouse_off_here()
}

/// Hotwire: the shop pointer (normalized to the client area) and its move count.
pub(crate) fn shop_pointer() -> ([f32; 2], u32) {
    (cursor_norm(), SHOP_PTR_SEQ.load(Ordering::Relaxed))
}

/// Hotwire: `steps` selection steps toward the hovered row (positive: up), at the quick
/// pace, if no step is waiting or pressed now; whether they were taken.
pub(crate) fn shop_steps(steps: i32) -> bool {
    let mut ui = lock(&UI);
    let now = Instant::now();
    if steps == 0 || ui.wheel_steps != 0 || ui.wheel_now.is_some() || ui.wheel_free_at.is_some_and(|t| now < t) {
        return false;
    }
    ui.wheel_steps = steps.clamp(-16, 16);
    ui.pointer_steps = true;
    true
}

/// Hotwire: `steps` left / right steps (positive: right) toward the hovered swatch of a
/// side-by-side list (the respray colours), quick pace, if none is waiting or pressed.
pub(crate) fn shop_side_steps(steps: i32) -> bool {
    let mut ui = lock(&UI);
    let now = Instant::now();
    if steps == 0 || ui.side_steps != 0 || ui.side_now.is_some() || ui.side_free_at.is_some_and(|t| now < t) {
        return false;
    }
    ui.side_steps = steps.clamp(-16, 16);
    ui.pointer_side = true;
    true
}

/// Hotwire diagnostics: what the mouse did during one shop visit, logged as it closes.
#[derive(Default)]
struct ShopVisit {
    on: bool,
    /// Left / right clicks, wheel notches and tilts that came as window messages.
    msg_left: u32,
    msg_right: u32,
    msg_wheel: u32,
    msg_tilt: u32,
    /// Other mouse messages (moves and button-ups).
    msg_other: u32,
    /// Left / right presses seen by the poll alone.
    poll_left: u32,
    poll_right: u32,
    /// Polls with the hidden pointer outside the window.
    outside: u32,
}

static SHOP_VISIT: Mutex<ShopVisit> = Mutex::new(ShopVisit {
    on: false,
    msg_left: 0,
    msg_right: 0,
    msg_wheel: 0,
    msg_tilt: 0,
    msg_other: 0,
    poll_left: 0,
    poll_right: 0,
    outside: 0,
});

/// Hotwire: keeps the hidden pointer inside the window while a shop is up (`on`), so its
/// clicks and wheel reach the game's window rather than whatever sits under a pointer
/// that wandered off it; lets it go again after. Called every poll.
pub(crate) fn hold_in_shop(hwnd: *mut std::ffi::c_void, on: bool) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    static HELD: AtomicBool = AtomicBool::new(false);
    // SAFETY: plain queries on a window of this process and a clip of the cursor.
    unsafe {
        let on = on && !hwnd.is_null() && wm::GetForegroundWindow() == hwnd;
        if !on {
            if HELD.swap(false, Ordering::Relaxed) {
                wm::ClipCursor(std::ptr::null());
            }
            return;
        }
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if wm::GetClientRect(hwnd, &mut rect) == 0 {
            return;
        }
        let mut tl = POINT { x: rect.left, y: rect.top };
        let mut br = POINT { x: rect.right, y: rect.bottom };
        if ClientToScreen(hwnd, &mut tl) == 0 || ClientToScreen(hwnd, &mut br) == 0 || br.x - tl.x <= 4 || br.y - tl.y <= 4 {
            return;
        }
        let mut at = POINT { x: 0, y: 0 };
        let have = wm::GetCursorPos(&mut at) != 0;
        if have && (at.x < tl.x || at.x >= br.x || at.y < tl.y || at.y >= br.y) {
            lock(&SHOP_VISIT).outside += 1;
        }
        let clip = RECT { left: tl.x + 1, top: tl.y + 1, right: br.x - 1, bottom: br.y - 1 };
        wm::ClipCursor(&clip);
        // Hotwire: with the shop's rows found, the pointer stays where it is and shows; the
        // menu tick selects the row under it.
        if shop_pointer_live() {
            HELD.store(true, Ordering::Relaxed);
            shop_motion_reset();
            if have {
                let norm = [
                    ((at.x - tl.x) as f32 / (br.x - tl.x) as f32).clamp(0.0, 1.0),
                    ((at.y - tl.y) as f32 / (br.y - tl.y) as f32).clamp(0.0, 1.0),
                ];
                if cursor_norm() != norm {
                    CURSOR_X.store(norm[0].to_bits(), Ordering::Relaxed);
                    CURSOR_Y.store(norm[1].to_bits(), Ordering::Relaxed);
                    SHOP_PTR_SEQ.fetch_add(1, Ordering::Relaxed);
                }
            }
            return;
        }
        // Hotwire: moving the mouse steps the shop's selection (no pointer to hover with
        // yet): up / down through rows, left / right across colour grids. The hidden pointer
        // goes back to the middle each poll, so it never sticks at an edge.
        let centre = POINT { x: (tl.x + br.x) / 2, y: (tl.y + br.y) / 2 };
        let first = !HELD.swap(true, Ordering::Relaxed);
        if have && !first {
            shop_motion(at.x - centre.x, at.y - centre.y, br.y - tl.y);
        } else {
            shop_motion_reset();
        }
        if have && (at.x != centre.x || at.y != centre.y) {
            wm::SetCursorPos(centre.x, centre.y);
        }
    }
}

/// Hotwire: mouse motion in a shop not yet a whole step (pixels; the axis it is on).
static SHOP_REST: Mutex<(i32, i32)> = Mutex::new((0, 0));

fn shop_motion_reset() {
    *lock(&SHOP_REST) = (0, 0);
}

/// Hotwire: pixels of mouse motion per selection step in a shop: a twelfth of the window's
/// height (120 at 1440p), or `HOTWIRE_SHOP_STEP_PX`.
fn shop_step_px(height: i32) -> i32 {
    static PX: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    PX.get_or_init(|| std::env::var("HOTWIRE_SHOP_STEP_PX").ok().and_then(|v| v.trim().parse().ok()).filter(|&p| p >= 8))
        .unwrap_or((height / 12).max(24))
}

/// Hotwire: this poll's mouse motion in a shop (screen pixels: right and down positive),
/// as selection steps. Only the stronger axis counts, so a sideways move doesn't also
/// scroll and the other axis's remainder is dropped.
fn shop_motion(dx: i32, dy: i32, height: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let step = shop_step_px(height);
    let (x, y) = {
        let mut rest = lock(&SHOP_REST);
        if dx.abs() > dy.abs() {
            rest.0 += dx;
            rest.1 = 0;
        } else {
            rest.1 += dy;
            rest.0 = 0;
        }
        let steps = (rest.0 / step, rest.1 / step);
        rest.0 %= step;
        rest.1 %= step;
        steps
    };
    if (x, y) == (0, 0) {
        return;
    }
    let mut ui = lock(&UI);
    // Up on the screen is up the list (the wheel's up).
    ui.wheel_steps = (ui.wheel_steps - y).clamp(-16, 16);
    ui.side_steps = (ui.side_steps + x).clamp(-16, 16);
}

/// Hotwire diagnostics: a shop visit starts or ends (`shop`, each poll); its end logs what came in.
fn note_shop_visit(shop: bool) {
    let mut v = lock(&SHOP_VISIT);
    if shop == v.on {
        return;
    }
    if !shop {
        tracing::info!(
            clicks_left = v.msg_left,
            clicks_right = v.msg_right,
            wheel_notches = v.msg_wheel,
            tilts = v.msg_tilt,
            other_mouse_messages = v.msg_other,
            poll_left = v.poll_left,
            poll_right = v.poll_right,
            pointer_outside_polls = v.outside,
            "menu mouse: shop closed (clicks, wheel and tilt from window messages; poll_ the presses only the poll saw)"
        );
    }
    *v = ShopVisit { on: shop, ..Default::default() };
}

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The cursor, normalized to the client area (0..1 each way).
pub fn cursor_norm() -> [f32; 2] {
    [f32::from_bits(CURSOR_X.load(Ordering::Relaxed)), f32::from_bits(CURSOR_Y.load(Ordering::Relaxed))]
}

/// Hotwire: the cursor put at `norm` by the engine (`hotwire_cursor`), without it
/// counting as a move: the menu item under it isn't selected for it.
pub(crate) fn place_quietly(norm: [f32; 2]) {
    CURSOR_X.store(norm[0].to_bits(), Ordering::Relaxed);
    CURSOR_Y.store(norm[1].to_bits(), Ordering::Relaxed);
}

/// Hotwire: how many times the pointer has moved on a menu (diagnostics).
pub(crate) fn hover_seq() -> u64 {
    HOVER_SEQ.load(Ordering::Relaxed)
}
/// Whether a click on a menu waits for the screen hook: it then says in the
/// log what it found under the cursor.
pub fn click_pending() -> bool {
    CLICK_PENDING.load(Ordering::Relaxed)
}

static CLICK_PENDING: AtomicBool = AtomicBool::new(false);

/// The cursor, if it moved since a menu last took it.
pub fn take_hover_if_moved() -> Option<[f32; 2]> {
    let seq = HOVER_SEQ.load(Ordering::Acquire);
    (HOVER_TAKEN.swap(seq, Ordering::AcqRel) != seq).then(cursor_norm)
}

/// Hotwire: a press for the map's side panel from its hover (`hotwire_map_hover`): open a
/// list (`RIGHT`), select (`A`) or go back a column (`B`). Only while the map is up.
pub fn hotwire_panel_press(button: u32) {
    let mut ui = lock(&UI);
    if ui.mode == UiMode::Map {
        ui.pulse(button);
    }
}

/// Hotwire: the pad bits the map's side panel uses (open, select, back).
pub const HOTWIRE_PANEL_OPEN: u32 = RIGHT;
pub const HOTWIRE_PANEL_SELECT: u32 = A;
pub const HOTWIRE_PANEL_BACK: u32 = B;

/// The map's cursor follows the mouse (it moved, clicked or scrolled on the map).
pub fn map_cursor_active() -> bool {
    MAP_CURSOR_ACTIVE.load(Ordering::Relaxed)
}

pub fn set_map_cursor_active(on: bool) {
    MAP_CURSOR_ACTIVE.store(on, Ordering::Relaxed);
}

/// The wheel's delta on the map since it was last taken (positive: in).
pub fn take_zoom_wheel() -> i32 {
    ZOOM_WHEEL.swap(0, Ordering::AcqRel)
}

/// The drag since it was last taken.
pub fn take_drag() -> Option<DragStep> {
    lock(&DRAG).take()
}

/// What fingers on a PlayStation pad's touchpad ask of the map since it last
/// took it: the pan, as a drag about the middle of the screen, and the zoom,
/// in the wheel's units (positive: in).
static TOUCH: Mutex<([f32; 2], i32)> = Mutex::new(([0.0; 2], 0));

/// The touchpad on the open map: `pan` of its width and height, `zoom` in the
/// wheel's units. The map's cursor is the pad's then, in the middle.
pub(super) fn touch_map(pan: [f32; 2], zoom: i32) {
    if (pan == [0.0; 2] && zoom == 0) || !pan.iter().all(|v| v.is_finite()) {
        return;
    }
    on_pad_activity();
    // A drag pulls the map along; the view goes with the finger the other way.
    let pulls = super::options::chosen(larp_game::settings::ControllerOption::TouchInvert) == Some(1.0);
    let way = if pulls { 1.0 } else { -1.0 };
    let mut touch = lock(&TOUCH);
    touch.0[0] += pan[0] * way;
    touch.0[1] += pan[1] * way;
    touch.1 = touch.1.saturating_add(zoom);
}

/// The touchpad's drag and zoom since they were last taken.
pub fn take_touch() -> (Option<DragStep>, i32) {
    let (pan, zoom) = std::mem::replace(&mut *lock(&TOUCH), ([0.0; 2], 0));
    let step = (pan != [0.0; 2]).then(|| DragStep {
        prev_norm: [0.5; 2],
        cur_norm: [0.5 + pan[0], 0.5 + pan[1]],
        dx_px: (pan[0] * 1920.0).round() as i32,
        dy_px: (pan[1] * 1080.0).round() as i32,
    });
    (step, zoom)
}

fn clear_map_inputs() {
    *lock(&TOUCH) = ([0.0; 2], 0);
    ZOOM_WHEEL.store(0, Ordering::Relaxed);
    *lock(&DRAG) = None;
}

/// Discard any gesture interrupted by focus loss or the F10 overlay.
pub(super) fn cancel() {
    lock(&UI).sync(UiMode::None);
    // A hover waiting for the title's next frame belongs to the old menu.
    HOVER_TAKEN.store(HOVER_SEQ.load(Ordering::Acquire), Ordering::Release);
}

/// Real host gamepad input arrived: yield the map cursor back to the controller
/// immediately so a resting Windows cursor never blocks gamepad map navigation.
pub(crate) fn on_pad_activity() {
    let was_cursor = MAP_CURSOR_ACTIVE.swap(false, Ordering::Relaxed);
    let had_wheel = ZOOM_WHEEL.swap(0, Ordering::Relaxed) != 0;
    if !was_cursor && !had_wheel {
        return;
    }
    let mut ui = lock(&UI);
    let mode = ui.mode;
    *ui = Ui { mode, ..Default::default() };
    *lock(&DRAG) = None;
}

/// A newly pressed key takes navigation back from the mouse. Check the UI
/// only on a keyboard edge, never for a held key or a bound mouse button.
pub(super) fn on_keys(keys: &[KeyState], previous: &[KeyState], mode: impl FnOnce() -> UiMode) {
    let pressed = keys.iter().any(|key| {
        !matches!(key.virtual_key, 1..=6) && !previous.iter().any(|old| old.virtual_key == key.virtual_key)
    });
    if pressed && mode() != UiMode::None {
        on_pad_activity();
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    down: bool,
    origin: (i32, i32),
    last: (i32, i32),
    origin_norm: [f32; 2],
    last_norm: [f32; 2],
    dragged: bool,
}

impl Held {
    fn release(&mut self) -> bool {
        let was = std::mem::take(self);
        was.down && !was.dragged
    }

    fn press(&mut self, at: (i32, i32), norm: [f32; 2]) {
        *self = Held { down: true, origin: at, last: at, origin_norm: norm, last_norm: norm, dragged: false };
    }

    /// The pixels moved and the step's start, `None` short of a drag.
    fn moved(&mut self, at: (i32, i32), norm: [f32; 2]) -> Option<((i32, i32), [f32; 2])> {
        if !self.down {
            return None;
        }
        let from = if self.dragged {
            (self.last, self.last_norm)
        } else {
            let (dx, dy) = (at.0 - self.origin.0, at.1 - self.origin.1);
            if dx * dx + dy * dy < DRAG_THRESHOLD_SQ {
                return None;
            }
            self.dragged = true;
            (self.origin, self.origin_norm)
        };
        self.last = at;
        self.last_norm = norm;
        Some(((at.0 - from.0.0, at.1 - from.0.1), from.1))
    }
}

#[derive(Debug, Default)]
struct Ui {
    mode: UiMode,
    last_xy: Option<(i32, i32)>,
    lmb: Held,
    mmb: Held,
    rmb: bool,
    /// Hotwire: the right button on the map: a drag turns the map (the right stick),
    /// a click without one is B.
    rdrag: Held,
    /// Hotwire: the right drag's pixels since the poll last took them.
    turn: (i32, i32),
    /// Hotwire: the stick the drag gave last, and when (held between mouse messages).
    turn_stick: ([f32; 2], Option<Instant>),
    xb1: bool,
    xb2: bool,
    pulses: Vec<(u32, Instant)>,
    wheel_steps: i32,
    wheel_rest: i32,
    /// The wheel's press: up or down, and since when; then a gap until.
    wheel_now: Option<(bool, Instant)>,
    wheel_free_at: Option<Instant>,
    /// Hotwire: the steps waiting are the shop pointer's (always the quick pace).
    pointer_steps: bool,
    /// Hotwire: the same for left / right steps (a side-by-side list).
    pointer_side: bool,
    /// Hotwire: the press now is a quick scroll's (the shorter timing).
    wheel_fast: bool,
    /// Hotwire: the wheel's tilt left (-) / right (+) not yet a whole notch.
    tilt_rest: i32,
    /// Hotwire: in a shop, steps left (-) / right (+) from moving the mouse sideways
    /// (D-pad left / right, paced like the wheel), and the press now.
    side_steps: i32,
    side_now: Option<(bool, Instant)>,
    side_free_at: Option<Instant>,
    /// A left click on a menu waiting to be A: the cursor's number the
    /// screen hook has to take first, when it was clicked, and when the hook
    /// took it.
    click: Option<(u64, Instant, Option<Instant>)>,
    /// Hotwire: in a shop, the mouse buttons held at the last poll (None until the first
    /// poll there), so a click the window's messages missed still presses A / B.
    shop_held: Option<u32>,
}

static UI: Mutex<Ui> = Mutex::new(Ui {
    mode: UiMode::None,
    last_xy: None,
    lmb: Held { down: false, origin: (0, 0), last: (0, 0), origin_norm: [0.5; 2], last_norm: [0.5; 2], dragged: false },
    mmb: Held { down: false, origin: (0, 0), last: (0, 0), origin_norm: [0.5; 2], last_norm: [0.5; 2], dragged: false },
    rmb: false,
    rdrag: Held { down: false, origin: (0, 0), last: (0, 0), origin_norm: [0.5; 2], last_norm: [0.5; 2], dragged: false },
    turn: (0, 0),
    turn_stick: ([0.0; 2], None),
    xb1: false,
    xb2: false,
    pulses: Vec::new(),
    wheel_steps: 0,
    wheel_rest: 0,
    wheel_now: None,
    wheel_free_at: None,
    pointer_steps: false,
    pointer_side: false,
    wheel_fast: false,
    tilt_rest: 0,
    side_steps: 0,
    side_now: None,
    side_free_at: None,
    click: None,
    shop_held: None,
});

impl Ui {
    fn poll_buttons(&mut self, buttons_held: u32) {
        let held = |vk: u32| buttons_held & (1 << vk) != 0;
        // A map click is emitted on button-up. The physical poll can see
        // a release before the window receives that message (#218,
        // @hodenbaer in #1201). Use the message order for map gestures.
        if self.mode != UiMode::Map && !held(1) {
            self.lmb = Held::default();
        }
        if !held(2) {
            self.rmb = false;
            // Hotwire: the map's right drag, like its left click, goes by the message order.
            if self.mode != UiMode::Map {
                self.rdrag = Held::default();
            }
        }
        if !held(5) {
            self.xb1 = false;
        }
        if !held(6) {
            self.xb2 = false;
        }
    }

    fn map_move_buttons(&mut self, wparam: usize) {
        // If a release was lost outside the client area, the next move
        // must not drag the map or finish the old click.
        if wparam & MK_LBUTTON == 0 {
            self.lmb = Held::default();
        }
        if wparam & MK_MBUTTON == 0 {
            self.mmb = Held::default();
        }
        // Hotwire: and no right drag on, after a release lost outside the window.
        if wparam & MK_RBUTTON == 0 {
            self.rdrag = Held::default();
        }
    }

    fn note_move_xy(&mut self, x: i32, y: i32) -> bool {
        match self.last_xy {
            None => {
                self.last_xy = Some((x, y));
                false
            }
            Some((lx, ly)) => {
                let (dx, dy) = (x - lx, y - ly);
                if dx * dx + dy * dy >= MAP_CURSOR_ACTIVATE_SQ {
                    self.last_xy = Some((x, y));
                    true
                } else {
                    false
                }
            }
        }
    }

    fn pulse(&mut self, button: u32) {
        self.pulses.retain(|(b, _)| *b != button);
        self.pulses.push((button, Instant::now()));
    }

    /// Follows the mode: a new mode starts clean (a button held across
    /// the change is never a click in it).
    fn sync(&mut self, mode: UiMode) {
        if self.mode != mode {
            if self.click.is_some() {
                tracing::info!(from = ?self.mode, to = ?mode, "menu mouse: a click was dropped, the menu closed or changed first");
            }
            CLICK_PENDING.store(false, Ordering::Relaxed);
            *self = Ui { mode, ..Default::default() };
            clear_map_inputs();
            if mode != UiMode::Map {
                set_map_cursor_active(false);
            }
        }
    }
}

fn client(hwnd: *mut std::ffi::c_void) -> Option<(i32, i32)> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: a plain query on a window of this process.
    (unsafe { wm::GetClientRect(hwnd, &mut rect) } != 0 && rect.right > 0 && rect.bottom > 0)
        .then_some((rect.right, rect.bottom))
}

fn norm_at(x: i32, y: i32, size: (i32, i32)) -> [f32; 2] {
    [(x as f32 / size.0 as f32).clamp(0.0, 1.0), (y as f32 / size.1 as f32).clamp(0.0, 1.0)]
}

/// The messages the menus do not take while the title is held for its
/// pipelines (`larp_gpu::pipeline::holding_input`): a press or a wheel turn
/// then would queue a pulse, or leave a button held, that presses the title's
/// buttons once the hold ends. A button pressed then is not held after it;
/// its release is still taken.
fn ignored_while_held(message: u32) -> bool {
    matches!(
        message,
        wm::WM_LBUTTONDOWN
            | wm::WM_RBUTTONDOWN
            | wm::WM_MBUTTONDOWN
            | wm::WM_XBUTTONDOWN
            | wm::WM_LBUTTONDBLCLK
            | wm::WM_RBUTTONDBLCLK
            | wm::WM_MBUTTONDBLCLK
            | wm::WM_XBUTTONDBLCLK
            | wm::WM_MOUSEWHEEL
            | wm::WM_MOUSEHWHEEL
    )
}

/// A window message while the mouse is the menus' (`mode` not `None`):
/// the cursor's position, clicks, drags and the wheel. Returns whether it
/// was taken (the bindings do not see it).
pub(super) fn window_message(mode: UiMode, hwnd: *mut std::ffi::c_void, message: u32, wparam: usize, lparam: isize) -> bool {
    let mut ui = lock(&UI);
    ui.sync(mode);
    if mode == UiMode::None {
        return false;
    }
    if larp_gpu::pipeline::holding_input() && ignored_while_held(message) {
        return true;
    }
    // Hotwire: a shop (`shop_menu`) has no pointer: its items don't follow the mouse, so
    // moves select nothing. The mouse still works there like keys: the wheel moves up and
    // down, a tilt moves between tabs, a left click is A on what's selected, a right click
    // is B (the Pay 'n' Spray, the wardrobe, the gun store).
    if mode == UiMode::Menu && (wm::WM_MOUSEFIRST..=wm::WM_MOUSELAST).contains(&message) && mouse_off_here() {
        HOVER_TAKEN.store(HOVER_SEQ.load(Ordering::Acquire), Ordering::Release);
        {
            let mut v = lock(&SHOP_VISIT);
            match message {
                wm::WM_LBUTTONDOWN | wm::WM_LBUTTONDBLCLK => v.msg_left += 1,
                wm::WM_RBUTTONDOWN | wm::WM_RBUTTONDBLCLK => v.msg_right += 1,
                wm::WM_MOUSEWHEEL => v.msg_wheel += 1,
                wm::WM_MOUSEHWHEEL => v.msg_tilt += 1,
                _ => v.msg_other += 1,
            }
        }
        match message {
            wm::WM_LBUTTONDOWN | wm::WM_LBUTTONDBLCLK => ui.pulse(A),
            wm::WM_RBUTTONDOWN | wm::WM_RBUTTONDBLCLK => ui.pulse(B),
            wm::WM_MOUSEWHEEL => {
                ui.wheel_rest += i32::from((wparam >> 16) as u16 as i16);
                let notches = ui.wheel_rest / 120;
                ui.wheel_rest %= 120;
                ui.wheel_steps = (ui.wheel_steps + notches).clamp(-16, 16);
            }
            wm::WM_MOUSEHWHEEL => {
                ui.tilt_rest += i32::from((wparam >> 16) as u16 as i16);
                while ui.tilt_rest.abs() >= 120 {
                    let right = ui.tilt_rest > 0;
                    ui.tilt_rest -= if right { 120 } else { -120 };
                    ui.pulse(if right { RIGHT_SHOULDER } else { LEFT_SHOULDER });
                }
            }
            _ => {}
        }
        return true;
    }
    let at = ((lparam & 0xffff) as u16 as i16 as i32, ((lparam >> 16) & 0xffff) as u16 as i16 as i32);
    let size = client(hwnd);
    let norm = size.map_or_else(cursor_norm, |s| norm_at(at.0, at.1, s));
    let place = |norm: [f32; 2]| {
        let moved = cursor_norm() != norm;
        CURSOR_X.store(norm[0].to_bits(), Ordering::Relaxed);
        CURSOR_Y.store(norm[1].to_bits(), Ordering::Relaxed);
        if moved {
            HOVER_SEQ.fetch_add(1, Ordering::AcqRel);
        }
    };
    let map = mode == UiMode::Map;
    // A quick second click comes as a double click where the window class
    // asks for them: it is a click all the same.
    let message = match message {
        wm::WM_LBUTTONDBLCLK => wm::WM_LBUTTONDOWN,
        wm::WM_RBUTTONDBLCLK => wm::WM_RBUTTONDOWN,
        wm::WM_MBUTTONDBLCLK => wm::WM_MBUTTONDOWN,
        wm::WM_XBUTTONDBLCLK => wm::WM_XBUTTONDOWN,
        other => other,
    };
    match message {
        wm::WM_MOUSEMOVE => {
            if map {
                ui.map_move_buttons(wparam);
                let already_active = map_cursor_active();
                let moved_enough = ui.note_move_xy(at.0, at.1);
                if !already_active && !moved_enough && !ui.lmb.down && !ui.mmb.down {
                    return false;
                }
                if size.is_some() {
                    place(norm);
                }
                set_map_cursor_active(true);
                // Hotwire: a right drag turns the map instead of panning it.
                if let Some(((dx, dy), _)) = ui.rdrag.moved(at, norm) {
                    ui.turn = (ui.turn.0.saturating_add(dx), ui.turn.1.saturating_add(dy));
                    return true;
                }
                let step = ui.lmb.moved(at, norm).or_else(|| ui.mmb.moved(at, norm));
                if let Some(((dx, dy), prev)) = step {
                    let mut drag = lock(&DRAG);
                    match drag.as_mut() {
                        Some(s) => {
                            s.cur_norm = norm;
                            s.dx_px = s.dx_px.saturating_add(dx);
                            s.dy_px = s.dy_px.saturating_add(dy);
                        }
                        None => *drag = Some(DragStep { prev_norm: prev, cur_norm: norm, dx_px: dx, dy_px: dy }),
                    }
                }
            } else if size.is_some() {
                place(norm);
            }
        }
        wm::WM_LBUTTONDOWN => {
            place(norm);
            // Hotwire: over the map's icon strip or side list a click is the item's, as on a
            // menu: A now, no pan, and the map's own cursor (which would set a destination
            // under the list) stays where it is.
            // On the icon strip a click opens its list (right, as D); on a row that opens a
            // list (›) it opens it, else it's the row's A (`hotwire_map_hover::click`).
            if map && crate::mouselook::map_pointer_over_list() {
                ui.pulse(crate::mouselook::map_list_click());
                return true;
            }
            ui.lmb.press(at, norm);
            if map {
                ui.last_xy = Some(at);
                set_map_cursor_active(true);
            } else {
                // The screen hook selects what is under the cursor first,
                // also where the cursor has not moved since it last did.
                let seq = HOVER_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
                ui.click = Some((seq, Instant::now(), None));
                CLICK_PENDING.store(true, Ordering::Relaxed);
            }
        }
        wm::WM_LBUTTONUP => {
            if ui.lmb.release() && map {
                ui.pulse(A);
            }
        }
        wm::WM_MBUTTONDOWN if map => {
            place(norm);
            ui.last_xy = Some(at);
            set_map_cursor_active(true);
            ui.mmb.press(at, norm);
        }
        wm::WM_MBUTTONUP if map => {
            if ui.mmb.release() {
                // Hotwire: the wheel click is the map's 2D view (R3), as its prompt shows
                // (the click is your look-behind key's); X adds a marker.
                ui.pulse(RIGHT_STICK);
            }
        }
        wm::WM_MBUTTONDOWN | wm::WM_MBUTTONUP => {}
        wm::WM_RBUTTONDOWN => {
            if map {
                // Hotwire: B when let go without a drag; a drag turns the map.
                set_map_cursor_active(true);
                ui.rdrag.press(at, norm);
            } else {
                ui.rmb = true;
                ui.pulse(B);
            }
        }
        wm::WM_RBUTTONUP => {
            ui.rmb = false;
            let was = std::mem::take(&mut ui.rdrag);
            if map && was.down && !was.dragged {
                ui.pulse(B);
            }
        }
        wm::WM_XBUTTONDOWN | wm::WM_XBUTTONUP => {
            let down = message == wm::WM_XBUTTONDOWN;
            let (held, button) =
                if (wparam >> 16) & 0xffff == 2 { (&mut ui.xb2, RIGHT_SHOULDER) } else { (&mut ui.xb1, LEFT_SHOULDER) };
            *held = down;
            if down {
                ui.pulse(button);
            }
        }
        wm::WM_MOUSEWHEEL => {
            let delta = i32::from((wparam >> 16) as u16 as i16);
            // Hotwire: over the map's side list the wheel scrolls the list, as on a menu.
            if map && crate::mouselook::map_zoom_hooked() && !crate::mouselook::map_pointer_over_list() {
                set_map_cursor_active(true);
                ZOOM_WHEEL.fetch_add(delta, Ordering::Relaxed);
            } else {
                ui.wheel_rest += delta;
                let notches = ui.wheel_rest / 120;
                ui.wheel_rest %= 120;
                ui.wheel_steps = (ui.wheel_steps + notches).clamp(-16, 16);
            }
        }
        // Hotwire: tilting the wheel left or right moves between a menu's tabs (LB / RB),
        // as Settings' Controls / Gameplay / Display row; a held tilt repeats.
        wm::WM_MOUSEHWHEEL if !map => {
            ui.tilt_rest += i32::from((wparam >> 16) as u16 as i16);
            while ui.tilt_rest.abs() >= 120 {
                let right = ui.tilt_rest > 0;
                ui.tilt_rest -= if right { 120 } else { -120 };
                ui.pulse(if right { RIGHT_SHOULDER } else { LEFT_SHOULDER });
            }
        }
        _ => return false,
    }
    true
}

/// The pad the mouse makes on the menus now; `buttons` the mouse buttons
/// held now (bits by virtual key, as `GetAsyncKeyState` has them), so a
/// release the window missed lets go.
pub(super) fn pad(mode: UiMode, buttons_held: u32) -> PadState {
    let mut ui = lock(&UI);
    ui.sync(mode);
    if mode == UiMode::None {
        note_shop_visit(false);
        return PadState::default();
    }
    // Hotwire: a shop takes only the clicks, wheel and tilt (`window_message`): no held
    // buttons, no pointer clicks waiting on a hover.
    let shop = mode == UiMode::Menu && mouse_off_here();
    note_shop_visit(shop);
    if shop {
        ui.click = None;
        ui.lmb = Default::default();
        ui.rmb = false;
        ui.xb1 = false;
        ui.xb2 = false;
        // A press the window's messages didn't bring (the poll sees the buttons
        // themselves): A for the left button, B for the right. A button already held
        // as the shop opened waits to be let go. With the message too it stays one press.
        let pressed = ui.shop_held.map_or(0, |was| buttons_held & !was);
        ui.shop_held = Some(buttons_held);
        let fresh = |b: u32, ui: &Ui| !ui.pulses.iter().any(|(p, _)| *p == b);
        if pressed & (1 << 1) != 0 {
            if fresh(A, &*ui) {
                lock(&SHOP_VISIT).poll_left += 1;
            }
            ui.pulse(A);
        }
        if pressed & (1 << 2) != 0 {
            if fresh(B, &*ui) {
                lock(&SHOP_VISIT).poll_right += 1;
            }
            ui.pulse(B);
        }
    } else {
        ui.shop_held = None;
        ui.poll_buttons(buttons_held);
    }
    let now = Instant::now();
    if let Some((seq, clicked, taken)) = ui.click {
        let taken = taken.or_else(|| (HOVER_TAKEN.load(Ordering::Acquire) >= seq).then_some(now));
        let ready = taken.map_or(now.duration_since(clicked) >= CLICK_WAIT, |at| now.duration_since(at) >= CLICK_SETTLE);
        if ready {
            ui.click = None;
            CLICK_PENDING.store(false, Ordering::Relaxed);
            ui.pulse(A);
            log_click(taken.is_some(), now.duration_since(clicked));
        } else {
            ui.click = Some((seq, clicked, taken));
        }
    }
    ui.pulses.retain(|(_, at)| now.duration_since(*at) < PULSE);
    let mut buttons = ui.pulses.iter().fold(0, |v, (b, _)| v | b);
    if mode == UiMode::Menu && ui.lmb.down && ui.click.is_none() {
        buttons |= A;
    }
    if ui.rmb {
        buttons |= B;
    }
    if ui.xb1 {
        buttons |= LEFT_SHOULDER;
    }
    if ui.xb2 {
        buttons |= RIGHT_SHOULDER;
    }
    // The wheel: one press per notch, a gap between.
    let (pulse, gap) = if ui.wheel_fast { (WHEEL_PULSE_FAST, WHEEL_GAP_FAST) } else { (WHEEL_PULSE, WHEEL_GAP) };
    if let Some((_, since)) = ui.wheel_now
        && now.duration_since(since) >= pulse
    {
        ui.wheel_now = None;
        ui.wheel_free_at = Some(now + gap);
    }
    if ui.wheel_now.is_none() && ui.wheel_steps != 0 && ui.wheel_free_at.is_none_or(|t| now >= t) {
        let up = ui.wheel_steps > 0;
        // Hotwire: more notches waiting than this one: the quick timing.
        ui.wheel_fast = ui.wheel_steps.abs() >= 2 || ui.pointer_steps;
        ui.wheel_steps -= if up { 1 } else { -1 };
        ui.wheel_now = Some((up, now));
        if ui.wheel_steps == 0 {
            ui.pointer_steps = false;
        }
    }
    // Hotwire: steps left / right from moving the mouse in a shop, paced like the wheel.
    let (side_pulse, side_gap) =
        if ui.side_steps.abs() >= 2 || ui.pointer_side { (WHEEL_PULSE_FAST, WHEEL_GAP_FAST) } else { (WHEEL_PULSE, WHEEL_GAP) };
    if let Some((_, since)) = ui.side_now
        && now.duration_since(since) >= side_pulse
    {
        ui.side_now = None;
        ui.side_free_at = Some(now + side_gap);
    }
    if !shop {
        ui.side_steps = 0;
    }
    if ui.side_now.is_none() && ui.side_steps != 0 && ui.side_free_at.is_none_or(|t| now >= t) {
        let right = ui.side_steps > 0;
        ui.side_steps -= if right { 1 } else { -1 };
        ui.side_now = Some((right, now));
        if ui.side_steps == 0 {
            ui.pointer_side = false;
        }
    }
    if let Some((right, _)) = ui.side_now {
        buttons |= if right { RIGHT } else { LEFT };
    }
    let mut pad = PadState { buttons, ..Default::default() };
    // Hotwire: the right drag on the map as the right stick, from this poll's motion
    // (still mouse, centred stick).
    if mode == UiMode::Map && ui.rdrag.down {
        let (dx, dy) = std::mem::take(&mut ui.turn);
        if (dx, dy) != (0, 0) {
            ui.turn_stick = ([turn_stick(dx), turn_stick(-dy)], Some(now));
        } else if ui.turn_stick.1.is_none_or(|at| now.duration_since(at) > TURN_HOLD) {
            ui.turn_stick = ([0.0; 2], None);
        }
        [pad.right_x, pad.right_y] = ui.turn_stick.0;
    } else {
        ui.turn = (0, 0);
        ui.turn_stick = ([0.0; 2], None);
    }
    if let Some((up, _)) = ui.wheel_now {
        match mode {
            UiMode::Menu => pad.buttons |= if up { UP } else { DOWN },
            // Hotwire: the map's side list scrolls like a menu.
            UiMode::Map if crate::mouselook::map_pointer_over_list() => pad.buttons |= if up { UP } else { DOWN },
            // The map without the zoom hook: the triggers zoom.
            _ => {
                if up {
                    pad.right_trigger = 1.0;
                } else {
                    pad.left_trigger = 1.0;
                }
            }
        }
    }
    pad
}

/// Hotwire: how long a right drag's stick holds between the mouse's messages.
const TURN_HOLD: Duration = Duration::from_millis(40);

/// Hotwire: pixels a poll dragged, as a stick deflection (2.5 pixels a poll: full;
/// the game caps how fast the map turns).
fn turn_stick(pixels: i32) -> f32 {
    (pixels as f32 / 2.5).clamp(-1.0, 1.0)
}

/// The first clicks on menus in the log, with whether the screen hook took
/// the cursor first.
fn log_click(selected_first: bool, waited: Duration) {
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) < 40 {
        tracing::info!(selected_first, waited_ms = waited.as_millis() as u64, "menu mouse: a left click is A");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_is_off_in_shops_and_on_everywhere_else() {
        assert!(mouse_off_on(Some("shop_menu")), "the gun store and other shops: keys and pad only");
        for screen in [None, Some("pause_menu"), Some("user_pause"), Some("map"), Some("frontend")] {
            assert!(!mouse_off_on(screen), "{screen:?}");
        }
    }

    #[test]
    fn a_right_drag_on_the_map_turns_it_and_a_right_click_is_still_b() {
        assert_eq!(turn_stick(0), 0.0);
        assert_eq!(turn_stick(1), 0.4);
        assert_eq!(turn_stick(-40), -1.0);
        let mut held = Held::default();
        held.press((100, 100), [0.5; 2]);
        assert!(held.moved((101, 101), [0.5; 2]).is_none(), "a twitch is still a click");
        assert_eq!(held.moved((110, 100), [0.5; 2]).map(|(d, _)| d), Some((10, 0)));
        // The poll can see the release before the window's button-up: the click isn't lost.
        let mut ui = Ui { mode: UiMode::Map, ..Default::default() };
        ui.rdrag.press((100, 100), [0.5; 2]);
        ui.poll_buttons(0);
        assert!(ui.rdrag.down);
        ui.map_move_buttons(0);
        assert!(!ui.rdrag.down, "a release lost outside the window ends the drag");
    }

    #[test]
    fn touches_add_up_to_one_drag_and_zoom_until_the_map_takes_them() {
        use larp_game::settings::ControllerOption::TouchInvert;
        // A touch also takes the map's cursor from the mouse.
        let _guard = lock(&CURSOR_TEST);
        touch_map([0.0; 2], 0);
        assert_eq!(take_touch(), (None, 0));
        touch_map([0.1, -0.05], 60);
        let (step, zoom) = take_touch();
        assert_eq!(step.map(|s| (s.dx_px, s.dy_px, zoom)), Some((-192, 54, 60)));
        super::super::options::set(TouchInvert, Some(1.0));
        touch_map([0.1, -0.05], 0);
        touch_map([0.1, 0.0], 60);
        touch_map([f32::NAN, 0.0], 5);
        let (step, zoom) = take_touch();
        let step = step.unwrap();
        assert_eq!(zoom, 60);
        assert_eq!(step.prev_norm, [0.5; 2]);
        assert!((step.cur_norm[0] - 0.7).abs() < 1e-6 && (step.cur_norm[1] - 0.45).abs() < 1e-6);
        assert_eq!((step.dx_px, step.dy_px), (384, -54));
        super::super::options::set(TouchInvert, None);
        assert_eq!(take_touch(), (None, 0));
    }

    #[test]
    fn a_poll_before_the_map_receives_button_up_must_not_lose_the_click() {
        let mut ui = Ui { mode: UiMode::Map, ..Default::default() };
        ui.lmb.press((100, 100), [0.5; 2]);
        ui.mmb.press((100, 100), [0.5; 2]);
        // The poll sees the physical release before Windows dispatches either up message.
        ui.poll_buttons(0);
        assert!(ui.lmb.release());
        assert!(ui.mmb.release());
        assert!(!ui.lmb.release());
        assert!(!ui.mmb.release());
    }

    #[test]
    fn queued_drag_and_missed_release_do_not_set_waypoints() {
        let mut ui = Ui { mode: UiMode::Map, ..Default::default() };
        ui.lmb.press((100, 100), [0.5; 2]);
        ui.poll_buttons(0);
        ui.map_move_buttons(MK_LBUTTON);
        assert!(ui.lmb.moved((120, 120), [0.6; 2]).is_some());
        assert!(!ui.lmb.release());

        ui.lmb.press((100, 100), [0.5; 2]);
        ui.mmb.press((100, 100), [0.5; 2]);
        ui.map_move_buttons(0);
        assert!(ui.lmb.moved((120, 120), [0.6; 2]).is_none());
        assert!(ui.mmb.moved((120, 120), [0.6; 2]).is_none());
        assert!(!ui.lmb.release());
        assert!(!ui.mmb.release());
    }

    #[test]
    fn a_menu_click_is_a_once_the_menu_has_selected_what_is_under_it() {
        let _guard = lock(&CURSOR_TEST);
        let window = std::ptr::null_mut();
        let left = 1 << 1;
        let a = |held: u32| pad(UiMode::Menu, held).buttons & A != 0;
        let _ = pad(UiMode::None, 0);
        // The screen hook takes the cursor, then a frame later A, held while
        // the button is.
        assert!(window_message(UiMode::Menu, window, wm::WM_LBUTTONDOWN, MK_LBUTTON, 0));
        assert!(click_pending() && !a(left));
        assert!(take_hover_if_moved().is_some());
        assert!(!a(left));
        std::thread::sleep(CLICK_SETTLE);
        assert!(a(left) && !click_pending());
        assert!(window_message(UiMode::Menu, window, wm::WM_LBUTTONUP, 0, 0));
        std::thread::sleep(PULSE);
        assert!(!a(0));
        // A quick second click is a click; without a screen hook A comes all
        // the same.
        assert!(window_message(UiMode::Menu, window, wm::WM_LBUTTONDBLCLK, MK_LBUTTON, 0));
        assert!(!a(left));
        std::thread::sleep(CLICK_WAIT);
        assert!(a(left));
        // A menu that closes first takes the click with it.
        assert!(window_message(UiMode::Menu, window, wm::WM_LBUTTONDOWN, MK_LBUTTON, 0));
        let _ = pad(UiMode::None, 0);
        assert!(!click_pending());
        // The map's click is as before: on button-up.
        assert!(window_message(UiMode::Map, window, wm::WM_LBUTTONDOWN, MK_LBUTTON, 0));
        assert!(!click_pending() && pad(UiMode::Map, left).buttons & A == 0);
        assert!(window_message(UiMode::Map, window, wm::WM_LBUTTONUP, 0, 0));
        assert!(pad(UiMode::Map, 0).buttons & A != 0);
        let _ = pad(UiMode::None, 0);
    }

    #[test]
    fn menu_hold_still_ends_even_when_button_up_is_lost() {
        let mut ui = Ui { mode: UiMode::Menu, ..Default::default() };
        ui.lmb.press((100, 100), [0.5; 2]);
        ui.poll_buttons(0);
        assert!(!ui.lmb.down);
    }

    #[test]
    fn presses_and_the_wheel_wait_out_the_pipeline_hold_but_releases_do_not() {
        for down in [wm::WM_LBUTTONDOWN, wm::WM_RBUTTONDOWN, wm::WM_MBUTTONDOWN, wm::WM_XBUTTONDOWN, wm::WM_LBUTTONDBLCLK, wm::WM_MOUSEWHEEL] {
            assert!(ignored_while_held(down));
        }
        for other in [wm::WM_LBUTTONUP, wm::WM_RBUTTONUP, wm::WM_MBUTTONUP, wm::WM_XBUTTONUP, wm::WM_MOUSEMOVE] {
            assert!(!ignored_while_held(other));
        }
    }

    // These tests exercise the shared window and poll state.
    static CURSOR_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn keyboard_recovers_map_cursor_only_on_a_new_press() {
        let _guard = lock(&CURSOR_TEST);
        let key = |virtual_key| KeyState { virtual_key, ..Default::default() };
        let move_mouse = || {
            for x in [100, 110] {
                window_message(UiMode::Map, std::ptr::null_mut(), wm::WM_MOUSEMOVE, 0, x);
            }
            assert!(map_cursor_active());
        };
        move_mouse();
        ZOOM_WHEEL.store(120, Ordering::Relaxed);
        let down = key(0x28);
        on_keys(&[down], &[], || UiMode::Map);
        assert!(!map_cursor_active());
        assert_eq!(take_zoom_wheel(), 0);

        move_mouse();
        on_keys(&[down], &[down], || UiMode::Map);
        assert!(map_cursor_active());
        on_keys(&[down, key(b'W')], &[down], || UiMode::Map);
        assert!(!map_cursor_active());
        cancel();
    }

    #[test]
    fn mouse_buttons_and_f10_navigation_leave_map_input_alone() {
        let _guard = lock(&CURSOR_TEST);
        let key = |virtual_key| KeyState { virtual_key, ..Default::default() };
        set_map_cursor_active(true);
        on_keys(&[1, 2, 4, 5, 6].map(key), &[], || UiMode::Map);
        assert!(map_cursor_active());
        // The world and the F10 overlay both report UiMode::None.
        on_keys(&[key(0x28)], &[], || UiMode::None);
        assert!(map_cursor_active());
        on_keys(&[key(1), key(0x28)], &[], || UiMode::Menu);
        assert!(!map_cursor_active());
    }

    #[test]
    fn stationary_mouse_does_not_steal_map_cursor_and_pad_yields_it_back() {
        let _guard = lock(&CURSOR_TEST);
        let mut ui = Ui::default();
        assert!(!ui.note_move_xy(500, 300));
        assert!(!ui.note_move_xy(500, 300));
        assert!(!ui.note_move_xy(501, 300));
        assert!(ui.note_move_xy(503, 300));

        set_map_cursor_active(true);
        ZOOM_WHEEL.store(120, Ordering::Relaxed);
        on_pad_activity();
        assert!(!map_cursor_active());
        assert_eq!(ZOOM_WHEEL.load(Ordering::Relaxed), 0);
    }
}
