// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mnk`.
//
// A mouse that feels like a native PC game (JRadBleez, Dec 13):
// - In gameplay there is no cursor: the mouse only turns the camera. It goes the
//   moment a menu or the map closes, without waiting for the mouse to move.
// - On the map the game's own map cursor is the only one (VODKA showed the Windows
//   arrow on top of it). A pointer shows only over the map's side list.
// - In the game's menus, Hotwire's own pointer instead of the Windows arrow, in the
//   in-game menu colour.
// - With the controller in use the pointer hides; moving the mouse brings it back.
// - Coming out of gameplay the hidden cursor is put where the game's own cursor
//   starts (the middle), so nothing jumps; between the map and a menu it stays put.
//
// F10, F6 (cursor unlocked) and a build without the look hook keep VODKA's
// behaviour. `HOTWIRE_SYSTEM_CURSOR=1` turns all of this off.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::super::{LastInput, last_input, menumouse as mm};
use super::{UiMode, enabled, menu_open, user_unlocked};

#[path = "hotwire_cursor_art.rs"]
mod art;

/// What the cursor should be over the game's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Show {
    Hidden,
    Pointer,
}

impl Show {
    fn code(self) -> u8 {
        match self {
            Show::Hidden => 1,
            Show::Pointer => 2,
        }
    }
}

const UNKNOWN: u8 = 0;

/// The cursor for this moment: `ui` the title's (menus counted from the pause too),
/// `over_list` the mouse over the map's side list, `pad_hides` the controller in use.
pub(super) fn wanted(ui: UiMode, over_list: bool, pad_hides: bool, mouse_off: bool) -> Show {
    match ui {
        UiMode::None => Show::Hidden,
        UiMode::Map if over_list && !pad_hides => Show::Pointer,
        UiMode::Map => Show::Hidden,
        // A screen where the mouse does nothing (a shop without its rows found) shows no pointer.
        UiMode::Menu if pad_hides || mouse_off => Show::Hidden,
        UiMode::Menu => Show::Pointer,
    }
}

fn ui_code(ui: UiMode) -> u8 {
    match ui {
        UiMode::None => 1,
        UiMode::Menu => 2,
        UiMode::Map => 3,
    }
}

/// The controller hid the pointer (until the mouse moves or a key is pressed).
static PAD_HIDES: AtomicBool = AtomicBool::new(false);
/// Where the cursor was when the controller hid it (x, y packed).
static HIDDEN_AT: AtomicU64 = AtomicU64::new(0);
/// Before anything is pressed: hidden while a controller is connected, until the mouse really moves.
static START_HIDES: AtomicBool = AtomicBool::new(true);
static LAST_UI: AtomicU8 = AtomicU8::new(UNKNOWN);
/// The cursor last set (or asked for).
static APPLIED: AtomicU8 = AtomicU8::new(UNKNOWN);
/// The title's screen last logged.
static SCREEN: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Logs the title's screen when it changes ("gameplay", "pause_menu", "shop_menu", "map"...),
/// so a click that did something unexpected can be traced to the screen it was on.
fn note_screen() {
    let now = crate::mouselook::menu_or_paused().unwrap_or("gameplay");
    let mut last = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
    if *last != Some(now) {
        *last = Some(now);
        // With how many times the menus' focus hook has run so far (hover-to-select diagnostics).
        let focus_hook = crate::mouselook::hotwire_hover_diag::all_calls();
        tracing::info!(screen = now, focus_hook, "hotwire: screen changed");
    }
}

/// Diagnostics: the pointer moved on a menu for a while but the title's menu focus hook
/// (hover-to-select) never ran, logged once per screen.
fn watch_hover(ui: UiMode) {
    use crate::mouselook::hotwire_hover_diag as hd;
    // (pointer moves seen, hook runs seen, first move the hook hasn't answered)
    static SEEN: std::sync::Mutex<(u64, u64, Option<std::time::Instant>)> = std::sync::Mutex::new((0, 0, None));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let (moves, calls) = (mm::hover_seq(), hd::menu_calls());
    if ui != UiMode::Menu || mm::mouse_off_here() || calls != seen.1 {
        *seen = (moves, calls, None);
        return;
    }
    if moves != seen.0 {
        seen.0 = moves;
        if seen.2.is_none() {
            seen.2 = Some(std::time::Instant::now());
        }
    }
    if seen.2.is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500)) {
        seen.2 = None;
        hd::note_hook_silent(crate::mouselook::menu_or_paused().unwrap_or("?"));
    }
}

fn opted_out() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| {
        let off = std::env::var("HOTWIRE_SYSTEM_CURSOR").is_ok_and(|v| matches!(v.trim(), "1" | "true" | "on" | "yes"));
        if off {
            tracing::info!("hotwire cursor: off (HOTWIRE_SYSTEM_CURSOR), VODKA's cursor");
        }
        off
    })
}

/// Hotwire handles the cursor now (else VODKA does).
fn active() -> bool {
    !opted_out() && enabled() && crate::mouselook::installed() && !menu_open() && !user_unlocked()
}

/// The title's mode, with its pause counted as a menu (as VODKA lets the cursor free there).
fn effective(ui: UiMode) -> UiMode {
    if ui == UiMode::None && crate::mouselook::menu_or_paused().is_some() { UiMode::Menu } else { ui }
}

fn current() -> Show {
    let ui = effective(crate::mouselook::ui_mode());
    wanted(ui, crate::mouselook::map_pointer_over_list(), PAD_HIDES.load(Relaxed), ui == UiMode::Menu && mm::mouse_off_here() && !mm::shop_pointer_live())
}

fn pack(p: POINT) -> u64 {
    (u64::from(p.x as u32) << 32) | u64::from(p.y as u32)
}

fn cursor_pos() -> Option<POINT> {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: a plain query.
    (unsafe { wm::GetCursorPos(&mut p) } != 0).then_some(p)
}

/// The mouse moved a few pixels since the controller hid the pointer.
fn moved_since_hidden() -> bool {
    let Some(p) = cursor_pos() else { return true };
    let was = HIDDEN_AT.load(Relaxed);
    let (wx, wy) = ((was >> 32) as u32 as i32, was as u32 as i32);
    let (dx, dy) = (p.x - wx, p.y - wy);
    dx * dx + dy * dy >= 9
}

/// Hotwire's pointer, made once (the system arrow if Windows refuses it).
fn pointer() -> wm::HCURSOR {
    static MADE: OnceLock<usize> = OnceLock::new();
    let made = *MADE.get_or_init(|| {
        // SAFETY: GDI and user32 calls on handles made here.
        let cursor = unsafe { build() };
        match cursor {
            Some(c) => c as usize,
            None => {
                tracing::warn!("hotwire cursor: could not make the pointer, using the Windows arrow");
                0
            }
        }
    });
    if made != 0 {
        made as wm::HCURSOR
    } else {
        // SAFETY: a system cursor.
        unsafe { wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW) }
    }
}

/// # Safety
/// Plain GDI / user32 calls; every handle made is checked and the bitmaps freed.
unsafe fn build() -> Option<wm::HCURSOR> {
    // SAFETY: as above.
    unsafe {
        let size = wm::GetSystemMetrics(wm::SM_CXCURSOR).clamp(32, 128) as u32;
        let accent = art::accent_from_theme(std::env::var("LARP_OVERLAY_THEME").ok().as_deref());
        let pixels = art::pixels(size, accent);
        let (hx, hy) = art::hotspot(size);
        let mut info: gdi::BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = gdi::BITMAPINFOHEADER {
            biSize: size_of::<gdi::BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top row first
            biPlanes: 1,
            biBitCount: 32,
            biCompression: gdi::BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = gdi::CreateDIBSection(std::ptr::null_mut(), &info, gdi::DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return None;
        }
        // 0xAARRGGBB little-endian is the DIB's B, G, R, A.
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u32>(), pixels.len());
        // An all-zero mask: the colour bitmap's alpha decides.
        let row = size.div_ceil(16) as usize * 2;
        let zeros = vec![0u8; row * size as usize];
        let mask = gdi::CreateBitmap(size as i32, size as i32, 1, 1, zeros.as_ptr().cast());
        if mask.is_null() {
            gdi::DeleteObject(color);
            return None;
        }
        let icon = wm::ICONINFO { fIcon: 0, xHotspot: hx, yHotspot: hy, hbmMask: mask, hbmColor: color };
        let cursor = wm::CreateIconIndirect(&icon);
        gdi::DeleteObject(mask);
        gdi::DeleteObject(color);
        tracing::info!(size, accent = %format!("#{accent:06x}"), ok = !cursor.is_null(), "hotwire cursor: pointer made");
        (!cursor.is_null()).then_some(cursor)
    }
}

/// The window's `WM_SETCURSOR` over its client area: Hotwire's answer, or `None` for VODKA's.
pub(super) fn window_message(hwnd: *mut core::ffi::c_void, message: u32, _wparam: usize, lparam: isize) -> Option<isize> {
    if message != wm::WM_SETCURSOR || (lparam & 0xffff) as u32 != wm::HTCLIENT || !active() {
        return None;
    }
    // SAFETY: a plain query.
    if unsafe { wm::GetForegroundWindow() } != hwnd {
        return None;
    }
    // Before any input is known, a real mouse movement brings the pointer back. After that the
    // device in use decides (a real mouse moving or a key switches it), never a cursor move:
    // Hotwire itself centres the hidden cursor when a menu opens, and that showed the pointer
    // with a controller in hand.
    if last_input().is_none()
        && ((lparam >> 16) & 0xffff) as u32 == wm::WM_MOUSEMOVE
        && PAD_HIDES.load(Relaxed)
        && moved_since_hidden()
    {
        START_HIDES.store(false, Relaxed);
        PAD_HIDES.store(false, Relaxed);
    }
    let show = current();
    APPLIED.store(show.code(), Relaxed);
    let cursor = match show {
        Show::Hidden => std::ptr::null_mut(),
        Show::Pointer => pointer(),
    };
    // SAFETY: on the window's thread, over its client area.
    unsafe { wm::SetCursor(cursor) };
    Some(1)
}

fn client_rect(hwnd: HWND) -> Option<(RECT, POINT)> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: plain queries on a window of this process.
    unsafe {
        (wm::GetClientRect(hwnd, &mut rect) != 0
            && rect.right > 4
            && rect.bottom > 4
            && gdi::ClientToScreen(hwnd, &mut origin) != 0)
            .then_some((rect, origin))
    }
}

/// The cursor is over the window's client area (a refresh never hides it over another window).
fn cursor_in_client(hwnd: HWND) -> bool {
    let (Some(p), Some((rect, origin))) = (cursor_pos(), client_rect(hwnd)) else { return false };
    // SAFETY: a plain query.
    let over = unsafe { wm::WindowFromPoint(p) } == hwnd;
    over && p.x >= origin.x && p.y >= origin.y && p.x < origin.x + rect.right && p.y < origin.y + rect.bottom
}

/// Puts the (hidden) cursor in the middle, where the game's map cursor starts and
/// where a menu's pointer appears, without it counting as a move on a menu.
fn centre(hwnd: HWND) {
    let Some((rect, origin)) = client_rect(hwnd) else { return };
    let (cx, cy) = (rect.right / 2, rect.bottom / 2);
    // SAFETY: a plain call; the point is inside our client area.
    if unsafe { wm::SetCursorPos(origin.x + cx, origin.y + cy) } != 0 {
        // Our own move is not the player's.
        HIDDEN_AT.store(pack(POINT { x: origin.x + cx, y: origin.y + cy }), Relaxed);
        mm::place_quietly([cx as f32 / rect.right as f32, cy as f32 / rect.bottom as f32]);
    }
}

/// Every input poll, after the look took or freed the mouse: follows the controller,
/// the title's mode changes, and applies a changed cursor at once.
/// A controller is connected (checked at most once a second; only asked before any input).
fn pad_connected() -> bool {
    static AT: std::sync::Mutex<Option<(std::time::Instant, bool)>> = std::sync::Mutex::new(None);
    let mut at = AT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, yes)) = *at {
        if when.elapsed() < std::time::Duration::from_secs(1) {
            return yes;
        }
    }
    let yes = super::super::playstation::connected_now() || super::super::xinput_connected();
    *at = Some((std::time::Instant::now(), yes));
    yes
}

pub(super) fn poll(hwnd: HWND, ui: UiMode) {
    if !active() {
        APPLIED.store(UNKNOWN, Relaxed);
        LAST_UI.store(UNKNOWN, Relaxed);
        return;
    }
    let hides = match last_input() {
        Some(LastInput::KeyboardMouse) => false,
        Some(LastInput::Pad | LastInput::PlayStationPad) => true,
        None => START_HIDES.load(Relaxed) && pad_connected(),
    };
    if hides && !PAD_HIDES.load(Relaxed) {
        if let Some(p) = cursor_pos() {
            HIDDEN_AT.store(pack(p), Relaxed);
        }
    }
    PAD_HIDES.store(hides, Relaxed);
    note_screen();
    let ui = effective(ui);
    watch_hover(ui);
    let before = LAST_UI.swap(ui_code(ui), Relaxed);
    if before == ui_code(UiMode::None) && ui != UiMode::None {
        centre(hwnd);
    }
    let show = wanted(ui, crate::mouselook::map_pointer_over_list(), PAD_HIDES.load(Relaxed), ui == UiMode::Menu && mm::mouse_off_here() && !mm::shop_pointer_live());
    if APPLIED.load(Relaxed) != show.code() && cursor_in_client(hwnd) {
        // The window's own thread sets it (a cursor belongs to its thread).
        // SAFETY: posting to a window of this process; `lparam` HTCLIENT alone marks it ours.
        if unsafe { wm::PostMessageW(hwnd, wm::WM_SETCURSOR, hwnd as usize, wm::HTCLIENT as isize) } != 0 {
            APPLIED.store(show.code(), Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_cursor_in_gameplay_one_on_the_map_and_hotwires_in_menus() {
        for over in [false, true] {
            for pad in [false, true] {
                assert_eq!(wanted(UiMode::None, over, pad, false), Show::Hidden, "never in gameplay");
            }
        }
        assert_eq!(wanted(UiMode::Map, false, false, false), Show::Hidden, "the map's own cursor only");
        assert_eq!(wanted(UiMode::Map, true, false, false), Show::Pointer, "over the side list");
        assert_eq!(wanted(UiMode::Map, true, true, false), Show::Hidden, "controller in use");
        assert_eq!(wanted(UiMode::Menu, false, false, false), Show::Pointer);
        assert_eq!(wanted(UiMode::Menu, false, true, false), Show::Hidden);
        assert_eq!(wanted(UiMode::Menu, false, false, true), Show::Hidden, "a shop: the mouse is off");
    }

    #[test]
    fn positions_pack_both_ways() {
        let p = POINT { x: -1920, y: 1079 };
        let v = pack(p);
        assert_eq!(((v >> 32) as u32 as i32, v as u32 as i32), (-1920, 1079));
    }
}
