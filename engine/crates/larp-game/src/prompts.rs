//! Keyboard key caps or PlayStation symbols in place of the title's Xbox
//! button pictures.
//!
//! The title draws a control's prompt as an icon of one UI movie, picked by
//! an icon number, and has icons for gamepad controls only. [`key_caps`]
//! redraws that movie: each icon becomes the key that the keyboard's stand-in
//! gamepad binds to the icon's control. [`playstation`] redraws the letters
//! of the buttons as a PlayStation pad's symbols. [`hook`] hands the redrawn
//! movie to the title. The movie is recognised by its structure, and nothing
//! of it is kept here. Hotwire: a live icon asks each frame which picture to
//! show ([`ShownKeys`]), so prompts follow the device, the situation and key
//! changes at once; the title's animated prompts keep their own pictures.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use larp_core::pad::{
    PadControl, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
    fallback_key,
};
use larp_formats::abc::{Abc, Body, Code, SPRITE_ASSET_ANCESTRY};
use larp_formats::gfx::{
    self, Change, Contour, Depth, Movie, Placement, Point, ShapeBody, Sprite,
};

#[cfg(windows)]
mod font;
#[cfg(windows)]
pub mod hook;
mod picture;
mod playstation;

/// What the icon movie's button pictures become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Key caps of the keys the keyboard's stand-in gamepad binds.
    KeyCaps,
    /// A PlayStation pad's symbols, in the title's own button frames.
    PlayStation,
}

impl Style {
    /// `movie` redrawn in this style, its lettering from `glyph`.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only the Windows hook redraws the movie")
    )]
    pub(crate) fn redraw(
        self,
        movie: &[u8],
        glyph: &dyn Fn(char) -> Option<Glyph>,
    ) -> Result<Vec<u8>, Refusal> {
        match self {
            Self::KeyCaps => key_caps(movie, glyph),
            Self::PlayStation => playstation::playstation(movie, glyph),
        }
    }
}

/// An offset from an image's base to an 8-byte pointer.
#[derive(Debug, Clone, Copy)]
pub struct PointerOffset(pub u32);

/// An offset from an image's base to a function's first instruction.
#[derive(Debug, Clone, Copy)]
pub struct CodeOffset(pub u32);

/// Where a build keeps what the hook needs.
#[derive(Debug, Clone, Copy)]
pub struct HookOffsets {
    /// The pointer through which the UI runtime calls the function that
    /// builds a movie's address from a request.
    pub movie_address_builder: PointerOffset,
    /// The function that assigns C text to a UI runtime string.
    pub string_assign: CodeOffset,
    /// The UI runtime's `ApplicationDomain.getDefinition(name)`, through
    /// which the title's movies look up each icon's class as they show it.
    pub class_lookup: CodeOffset,
    /// Its first instructions, whole, with no relative operand.
    pub class_lookup_entry: &'static [u8],
}

/// The icon numbers and the gamepad controls each one pictures: the
/// numbers in the class names of the icon movie's sprites (Series 1.0.2.1),
/// matched to the pictures the title's own icons show.
const ICONS: &[(u32, &[PadControl])] = {
    use PadControl as C;
    const LEFT: &[PadControl] = &[
        C::LeftStickUp,
        C::LeftStickLeft,
        C::LeftStickDown,
        C::LeftStickRight,
    ];
    const RIGHT: &[PadControl] = &[
        C::RightStickUp,
        C::RightStickLeft,
        C::RightStickDown,
        C::RightStickRight,
    ];
    const PAD: &[PadControl] = &[C::Up, C::Down, C::Left, C::Right];
    &[
        (4, &[C::Up]),
        (5, &[C::Down]),
        (6, &[C::Left]),
        (7, &[C::Right]),
        (8, PAD),
        (9, PAD),
        (10, &[C::Up, C::Down]),
        (11, &[C::Left, C::Right]),
        (12, &[C::LeftStickUp]),
        (13, &[C::LeftStickDown]),
        (14, &[C::LeftStickLeft]),
        (15, &[C::LeftStickRight]),
        (16, &[C::LeftStick]),
        (17, LEFT),
        (18, &[C::LeftStickUp, C::LeftStickDown]),
        (19, &[C::LeftStickLeft, C::LeftStickRight]),
        (20, LEFT),
        (21, &[C::RightStickUp]),
        (22, &[C::RightStickDown]),
        (23, &[C::RightStickLeft]),
        (24, &[C::RightStickRight]),
        (25, &[C::RightStick]),
        (26, RIGHT),
        (27, &[C::RightStickUp, C::RightStickDown]),
        (28, &[C::RightStickLeft, C::RightStickRight]),
        (29, RIGHT),
        (30, &[C::A]),
        (31, &[C::B]),
        (32, &[C::X]),
        (33, &[C::Y]),
        (34, &[C::LeftShoulder]),
        (35, &[C::LeftTrigger]),
        (36, &[C::RightShoulder]),
        (37, &[C::RightTrigger]),
        (38, &[C::Menu]),
        (39, &[C::View]),
        (58, LEFT),
        (59, RIGHT),
    ]
};

/// A movie with fewer icons than this is not the icon movie.
const FEWEST_ICONS: usize = 20;
/// Controls whose icons the icon movie has besides.
const FACE_BUTTONS: [PadControl; 4] = [PadControl::A, PadControl::B, PadControl::X, PadControl::Y];

/// One icon cell: 64 pixels of 20 twips, the size of the title's own icon
/// pictures (Series 1.0.2.1).
const CELL_TWIPS: i32 = 1280;
/// The label's distance from the cell's edge.
const LABEL_MARGIN_TWIPS: i32 = 250;
/// The tallest a row of a label is drawn: half the cell, so that a letter
/// and a sign of one key are drawn the same height.
const TALLEST_ROW_TWIPS: f64 = 640.0;
/// The distance between a label's two rows, in ems.
const ROW_EMS: f64 = 1.05;

const WHITE: [u8; 4] = [0xFF; 4];
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// A position in ems, x right; y up from the baseline in a glyph, down from
/// the first row's baseline once placed in a label.
pub(crate) type EmPoint = [f64; 2];

/// A character's outline, outer contours clockwise, and how far the pen
/// moves after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) contours: Vec<Contour<EmPoint>>,
    pub(crate) advance_ems: f64,
}

/// What a key cap shows for a virtual key; `None` for a key without one.
/// Mouse buttons (virtual keys 1, 2, 4, 5 and 6) and the modifiers are there
/// for the mouse and keyboard bindings ([`use_bound_keys`]); the stand-in
/// pad binds none of them.
fn key_label(virtual_key: u8) -> Option<&'static str> {
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const DIGITS: &str = "0123456789";
    Some(match virtual_key {
        0x01 => "LMB",
        0x02 => "RMB",
        0x04 => "MMB",
        0x05 => "M4",
        0x06 => "M5",
        // Hotwire: the mouse wheel's notches (the key layer's stand-in keys 0x0E / 0x0F).
        0x0E => "MW\u{2191}",
        0x0F => "MW\u{2193}",
        VK_BACK => "\u{232B}",
        VK_TAB => "Tab",
        VK_RETURN => "\u{21B5}",
        0x10 => "Shift",
        0xA0 => "LShift",
        0xA1 => "RShift",
        0x11 | 0xA2 | 0xA3 => "Ctrl",
        0x12 | 0xA4 | 0xA5 => "Alt",
        0x14 => "Caps",
        VK_ESCAPE => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        VK_LEFT => "\u{2190}",
        VK_UP => "\u{2191}",
        VK_RIGHT => "\u{2192}",
        VK_DOWN => "\u{2193}",
        0x2D => "Ins",
        0x2E => "Del",
        0x60..=0x69 => [
            "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9",
        ][usize::from(virtual_key - 0x60)],
        0x70 => "F1",
        0x71 => "F2",
        0x72 => "F3",
        0x73 => "F4",
        0x74 => "F5",
        0x75 => "F6",
        0x76 => "F7",
        0x77 => "F8",
        0x78 => "F9",
        0x79 => "F10",
        0x7A => "F11",
        0x7B => "F12",
        b'0'..=b'9' => {
            let at = usize::from(virtual_key - b'0');
            DIGITS.get(at..=at)?
        }
        b'A'..=b'Z' => {
            let at = usize::from(virtual_key - b'A');
            LETTERS.get(at..=at)?
        }
        _ => return None,
    })
}

/// The keys F1's MOUSE AND KEYBOARD binds to each control (`bindings.ini`),
/// when it is on: the prompts show those in place of the stand-in pad's.
static BOUND_KEYS: OnceLock<Vec<(PadControl, Vec<u8>)>> = OnceLock::new();

/// Has the prompts show `keys` (each control's keys, first choice first)
/// instead of the stand-in pad's. Called before the hook is placed; `false`
/// when keys were given already. A control that none of its keys can name
/// (bound to the mouse wheel, or not at all: the right stick is the mouse)
/// keeps its gamepad picture.
pub fn use_bound_keys(keys: Vec<(PadControl, Vec<u8>)>) -> bool {
    BOUND_KEYS.set(keys).is_ok()
}

/// Hotwire: the key that works each controller control right now, as the input path found
/// out by trying the keys (`gameinput::hotwire_glyphs`); 0 for a control no key works, which
/// keeps its controller picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownKeys([u8; PadControl::ALL.len()]);

impl ShownKeys {
    pub const NONE: Self = Self([0; PadControl::ALL.len()]);

    fn at(control: PadControl) -> usize {
        PadControl::ALL.iter().position(|&c| c == control).unwrap_or(0)
    }

    pub fn set(&mut self, control: PadControl, key: u8) {
        self.0[Self::at(control)] = key;
    }

    pub fn get(&self, control: PadControl) -> u8 {
        self.0[Self::at(control)]
    }

    /// Has the prompts name these keys from the next frame on.
    pub fn show(self) {
        let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown != Some(self) {
            *shown = Some(self);
        }
    }

    /// What a prompt for `controls` says: their keys' names, or the mouse where that is the
    /// right stick. `None` when one of them has no key, or none with a name.
    fn labels(&self, controls: &[PadControl]) -> Option<Vec<&'static str>> {
        let direct: Option<Vec<_>> =
            controls.iter().map(|&control| Some(self.get(control)).filter(|&k| k != 0).and_then(key_label)).collect();
        direct.or_else(|| right_stick_mouse_labels(controls))
    }
}

/// The keys the prompts name now; `None` until the input path has said (or with the keyboard
/// off): the stand-in pad's own then.
static SHOWN: Mutex<Option<ShownKeys>> = Mutex::new(None);

/// Whether a key has a name or picture a prompt can show.
pub fn has_label(key: u8) -> bool {
    key_label(key).is_some()
}

/// The keys of every situation as the game starts: their several-key pictures (W A S D as one
/// icon) are drawn into the icon movie. Every single key has a picture whatever happens.
static SITUATIONS: OnceLock<Vec<ShownKeys>> = OnceLock::new();

/// Called before the hook is placed; `false` when given already.
pub fn use_situations(situations: Vec<ShownKeys>) -> bool {
    SITUATIONS.set(situations).is_ok()
}

/// One picture of the key library: what it says, the icon it stands for when it is several
/// keys in one picture (0: one key, for any button), and its class in the icon movie.
struct Cap {
    icon: u32,
    labels: Vec<&'static str>,
    class: &'static [u8],
    /// Drawn into every icon movie served so far (a character the fonts lack draws none).
    drawn: AtomicBool,
}

/// The library: every key a prompt can name, then the situations' several-key pictures.
fn caps() -> &'static [Cap] {
    static CAPS: OnceLock<Vec<Cap>> = OnceLock::new();
    CAPS.get_or_init(|| {
        let mut wanted: Vec<(u32, Vec<&'static str>)> = Vec::new();
        let mut want = |icon: u32, labels: Vec<&'static str>| {
            if !wanted.iter().any(|(i, l)| *i == icon && *l == labels) {
                wanted.push((icon, labels));
            }
        };
        for key in 1..=254 {
            if let Some(label) = key_label(key) {
                want(0, vec![label]);
            }
        }
        for &(icon, controls) in ICONS {
            if let Some(mouse) = right_stick_mouse_labels(controls) {
                want(if controls.len() == 1 { 0 } else { icon }, mouse);
            }
            if controls.len() > 1 {
                for shown in SITUATIONS.get().into_iter().flatten() {
                    if let Some(labels) = shown.labels(controls) {
                        want(icon, labels);
                    }
                }
            }
        }
        wanted
            .into_iter()
            .enumerate()
            .map(|(n, (icon, labels))| Cap {
                icon,
                labels,
                class: Box::leak(format!("larp_cap.K{n}").into_bytes().into_boxed_slice()),
                drawn: AtomicBool::new(false),
            })
            .collect()
    })
}

/// The class of the library's picture for icon `number` saying `labels`, when it was drawn.
fn cap_class(number: u32, labels: &[&'static str]) -> Option<&'static [u8]> {
    let icon = if labels.len() == 1 && controls(number)?.len() == 1 { 0 } else { number };
    caps()
        .iter()
        .find(|cap| cap.icon == icon && cap.labels == labels)
        .filter(|cap| cap.drawn.load(Ordering::Relaxed))
        .map(|cap| cap.class)
}

/// The class a live icon shows now, for the look picked (`exported`: the icon numbers each
/// look of [`LOOKS`] has, as bits). Always one every icon movie served has. One that isn't
/// `on_screen` never counts as a prompt without a key.
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only the Windows hook asks"))]
pub(crate) fn shown_class(number: u32, picked: Option<Style>, exported: [u64; 3], on_screen: bool) -> Option<&'static [u8]> {
    let look = |style: Option<Style>| {
        let at = LOOKS.iter().position(|&l| l == style)?;
        (exported[at] & 1u64.checked_shl(number)? != 0).then(|| look_class(at, number))?
    };
    if picked == Some(Style::KeyCaps) {
        let shown = *SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(shown) = shown {
            let labels = controls(number).and_then(|controls| shown.labels(controls));
            let class = labels.as_deref().and_then(|labels| cap_class(number, labels));
            if on_screen {
                note_glyph(number, &shown, class.is_some());
            }
            // A control without a key keeps the controller's picture, never a stale key.
            return class.or_else(|| look(None)).or_else(|| look(picked));
        }
    }
    look(picked).or_else(|| LOOKS.into_iter().find_map(look))
}

/// The class of icon `number` in look `at` of [`LOOKS`], made once.
fn look_class(at: usize, number: u32) -> Option<&'static [u8]> {
    static NAMES: OnceLock<Vec<Vec<Box<[u8]>>>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            LOOKS
                .iter()
                .map(|&style| (0..u64::BITS).map(|n| icon_class(alternate_platform(style), n).into_boxed_slice()).collect())
                .collect()
        })
        .get(at)?
        .get(usize::try_from(number).ok()?)
        .map(|name| &**name)
}

/// Hotwire: when each icon was last on screen, in milliseconds from the first ([`clock_ms`]); 0
/// for never. A live icon asks for its picture every frame, and says whether it can be seen.
static SEEN_MS: [AtomicU64; u64::BITS as usize] = [const { AtomicU64::new(0) }; u64::BITS as usize];
/// An icon that hasn't asked for this long is gone. Longer than a slow frame.
const SEEN_FOR_MS: u64 = 200;

fn clock_ms() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    u64::try_from(START.get_or_init(std::time::Instant::now).elapsed().as_millis()).unwrap_or(0) + 1
}

#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only the Windows hook asks"))]
pub(crate) fn note_seen(number: u32) {
    if let Some(seen) = SEEN_MS.get(number as usize) {
        seen.store(clock_ms(), Ordering::Relaxed);
    }
}

/// Whether a prompt with this control is on screen now.
pub fn on_screen(control: PadControl) -> bool {
    let now = clock_ms();
    ICONS.iter().filter(|(_, controls)| controls.contains(&control)).any(|&(number, _)| {
        let seen = SEEN_MS.get(number as usize).map_or(0, |seen| seen.load(Ordering::Relaxed));
        seen != 0 && now.saturating_sub(seen) < SEEN_FOR_MS
    })
}

/// Hotwire: a prompt on screen that couldn't name a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unnamed {
    /// What the prompt is for.
    pub controls: &'static [PadControl],
    /// The key each of them has now, 0 for none.
    pub keys: Vec<u8>,
}

static UNNAMED: Mutex<Vec<Unnamed>> = Mutex::new(Vec::new());
static ANY_UNNAMED: AtomicBool = AtomicBool::new(false);

/// The prompts that couldn't name a key since the last call, for the input path to say where
/// that was (it knows the situation; the prompts don't). Costs nothing while there are none.
pub fn take_unnamed() -> Vec<Unnamed> {
    if !ANY_UNNAMED.swap(false, Ordering::AcqRel) {
        return Vec::new();
    }
    std::mem::take(&mut *UNNAMED.lock().unwrap_or_else(PoisonError::into_inner))
}

fn note_glyph(number: u32, shown: &ShownKeys, drawn: bool) {
    let Some(controls) = (!drawn).then(|| controls(number)).flatten() else { return };
    let missed = Unnamed { controls, keys: controls.iter().map(|&c| shown.get(c)).collect() };
    let mut unnamed = UNNAMED.lock().unwrap_or_else(PoisonError::into_inner);
    if unnamed.len() < 32 && !unnamed.contains(&missed) {
        unnamed.push(missed);
        ANY_UNNAMED.store(true, Ordering::Release);
    }
}

/// One redrawn copy of the icon movie carrying pictures of the library, and which class each
/// of its icons is copied under.
pub(crate) struct CapPage {
    movie: Vec<u8>,
    caps: Vec<(u32, usize)>,
}

/// The library drawn into as many copies of the icon movie as it takes, a picture an icon.
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only the Windows hook draws key caps"))]
pub(crate) fn cap_library(original: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> Vec<CapPage> {
    let Ok(read) = read_icons(original) else { return Vec::new() };
    let here = |number: u32| read.icons.iter().any(|(n, shapes)| *n == number && shapes.len() >= 2);
    // Hosts for one key: the plain buttons' icons, all drawn in the same cell.
    let hosts: Vec<u32> = PAD_ICONS.into_iter().filter(|&n| here(n)).collect();
    if hosts.is_empty() {
        return Vec::new();
    }
    let mut pages: Vec<Vec<(u32, usize)>> = Vec::new();
    for (at, cap) in caps().iter().enumerate() {
        let hosts: &[u32] = if cap.icon == 0 { &hosts } else { &[cap.icon][..] };
        let free = |page: &Vec<(u32, usize)>| hosts.iter().copied().find(|h| here(*h) && !page.iter().any(|(n, _)| n == h));
        match pages.iter_mut().find_map(|page| free(page).map(|host| (page, host))) {
            Some((page, host)) => page.push((host, at)),
            None => {
                if let Some(host) = free(&Vec::new()) {
                    pages.push(vec![(host, at)]);
                }
            }
        }
    }
    pages
        .into_iter()
        .filter_map(|page| {
            let labels = |number: u32| page.iter().find(|(n, _)| *n == number).map(|&(_, at)| caps()[at].labels.clone());
            let (movie, drawn) = draw_caps(original, glyph, &labels).ok()?;
            Some(CapPage { movie, caps: page.into_iter().filter(|(n, _)| drawn.contains(n)).collect() })
        })
        .collect()
}

// Title icon numbers in 0x3000..0x300f source order.
const PAD_ICONS: [u32; 16] = [4, 7, 5, 6, 33, 31, 30, 32, 34, 35, 16, 36, 37, 25, 39, 38];

fn input_labels(controls: &[PadControl]) -> Option<Vec<&'static str>> {
    labels_for(BOUND_KEYS.get().map(Vec::as_slice), controls)
}

/// [`input_labels`] with the bound keys given: with them, a control shows
/// the first of its keys that has a label; without, the stand-in pad's key.
/// When KBM bindings are active and the right stick axes have no keyboard key
/// (the mouse drives the right stick), right-stick prompts show `Mouse` / `M↑`
/// instead of the controller `(R)` stick icon.
fn labels_for(
    bound: Option<&[(PadControl, Vec<u8>)]>,
    controls: &[PadControl],
) -> Option<Vec<&'static str>> {
    if let Some(bound) = bound {
        let direct: Option<Vec<&'static str>> = controls
            .iter()
            .map(|&control| {
                bound
                    .iter()
                    .filter(|(bound_to, _)| *bound_to == control)
                    .flat_map(|(_, keys)| keys)
                    .find_map(|&key| key_label(key))
            })
            .collect();
        if direct.is_some() {
            return direct;
        }
        return right_stick_mouse_labels(controls);
    }
    controls
        .iter()
        .map(|&control| key_label(fallback_key(control)))
        .collect()
}

/// Mouse key-cap labels for unbound right-stick icons in KBM mode.
fn right_stick_mouse_labels(controls: &[PadControl]) -> Option<Vec<&'static str>> {
    if controls.is_empty()
        || !controls.iter().all(|c| {
            matches!(
                c,
                PadControl::RightStickUp
                    | PadControl::RightStickDown
                    | PadControl::RightStickLeft
                    | PadControl::RightStickRight
            )
        })
    {
        return None;
    }
    match controls {
        [PadControl::RightStickUp] => Some(vec!["M\u{2191}"]),
        [PadControl::RightStickDown] => Some(vec!["M\u{2193}"]),
        [PadControl::RightStickLeft] => Some(vec!["M\u{2190}"]),
        [PadControl::RightStickRight] => Some(vec!["M\u{2192}"]),
        _ => Some(vec!["Mouse"]),
    }
}

/// The labels of `keys` placed in the cell, from `glyphs`: in one row, or
/// in two rows of two keys for four. `None` when a character has no glyph.
fn label(keys: &[&str], glyphs: &HashMap<char, Glyph>) -> Option<Vec<Contour>> {
    let rows: Vec<String> = if keys.len() == 4 {
        keys.chunks(2).map(<[&str]>::concat).collect()
    } else {
        vec![keys.concat()]
    };
    // Each row's contours, x from the row's start, y down from the first
    // row's baseline.
    let mut placed: Vec<Vec<Contour<EmPoint>>> = Vec::new();
    let mut down = 0.0;
    for row in rows {
        let mut contours = Vec::new();
        let mut pen = 0.0;
        for character in row.chars() {
            let glyph = glyphs.get(&character)?;
            let place = |[x, y]: EmPoint| [x + pen, down - y];
            contours.extend(glyph.contours.iter().map(|contour| contour.map(place)));
            pen += glyph.advance_ems;
        }
        placed.push(contours);
        down += ROW_EMS;
    }
    let extent = |contours: &[Contour<EmPoint>], axis: usize| {
        contours
            .iter()
            .flat_map(Contour::points)
            .fold((f64::MAX, f64::MIN), |(low, high), point| {
                (low.min(point[axis]), high.max(point[axis]))
            })
    };
    let widths: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 0)).collect();
    let heights: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 1)).collect();
    let widest = widths
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let tallest_row = heights
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let (top, bottom) = heights
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(a, b)| {
            (low.min(a), high.max(b))
        });
    if !(widest > 0.0 && tallest_row > 0.0) {
        return None;
    }
    let room = f64::from(CELL_TWIPS - 2 * LABEL_MARGIN_TWIPS);
    let scale = (room / widest)
        .min(room / (bottom - top))
        .min(TALLEST_ROW_TWIPS / tallest_row);
    let middle = f64::from(CELL_TWIPS) / 2.0;
    let mut contours = Vec::new();
    for (row, (low, high)) in placed.iter().zip(&widths) {
        // Inside the cell by construction, so the conversion keeps the value.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a position inside one icon cell"
        )]
        let twips = |[x, y]: EmPoint| Point {
            x: (middle + (x - (low + high) / 2.0) * scale).round() as i32,
            y: (middle + (y - (top + bottom) / 2.0) * scale).round() as i32,
        };
        contours.extend(row.iter().map(|contour| contour.map(twips)));
    }
    Some(contours)
}

/// The icon number a class name ends in, after its last `_`.
fn icon_number(name: &[u8]) -> Option<u32> {
    let digits = name.get(name.iter().rposition(|&byte| byte == b'_')? + 1..)?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// The shapes a sprite places, back to front, when it is one still frame of
/// placements; `None` when it changes over time or masks.
fn still_shapes(sprite: &Sprite) -> Option<Vec<u16>> {
    let mut placed: Vec<(Depth, u16)> = sprite
        .placements
        .iter()
        .map(|placement| match placement.change {
            Change::Place(character) if placement.frame == 0 => Some((placement.depth, character)),
            Change::Place(_)
            | Change::Mask(_)
            | Change::Replace(_)
            | Change::Modify
            | Change::Remove
            | Change::Unread => None,
        })
        .collect::<Option<_>>()?;
    placed.sort_unstable();
    if placed.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return None;
    }
    Some(placed.into_iter().map(|(_, shape)| shape).collect())
}

/// The controls an icon number pictures.
fn controls(number: u32) -> Option<&'static [PadControl]> {
    ICONS
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, controls)| *controls)
}

/// How many times each character is placed, anywhere in a movie. `None`
/// when a placement does not say what it places.
fn uses(sprites: &[Sprite], timeline: &[Placement]) -> Option<HashMap<u16, u32>> {
    let mut uses = HashMap::new();
    let placements = sprites
        .iter()
        .flat_map(|sprite| &sprite.placements)
        .chain(timeline);
    for placement in placements {
        match placement.change {
            Change::Place(character) | Change::Mask(character) | Change::Replace(character) => {
                *uses.entry(character).or_insert(0) += 1;
            }
            Change::Modify | Change::Remove => {}
            Change::Unread => return None,
        }
    }
    Some(uses)
}

/// Why a movie was not redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// It is not the icon movie.
    NotIconMovie,
    /// It is the icon movie, but it places something this module cannot read.
    Unreadable,
    /// It is the icon movie, but no icon of it could be drawn: a glyph is
    /// missing, or a shape is drawn elsewhere too.
    NothingDrawn,
}

/// The icon movie, read: the movie, and each icon that may be drawn anew,
/// as its number and its shapes back to front. An icon is left out when a
/// shape of it is drawn elsewhere too, or is not one shape this module
/// writes.
struct Icons<'a> {
    movie: Movie<'a>,
    icons: Vec<(u32, Vec<u16>)>,
}

/// Reads `movie` as the icon movie.
fn read_icons(movie: &[u8]) -> Result<Icons<'_>, Refusal> {
    let movie = Movie::parse(movie).ok_or(Refusal::NotIconMovie)?;
    // The class table first: it alone tells most movies apart. The first
    // class of each known number names that icon's sprite.
    let mut numbers = HashSet::new();
    let mut wanted: HashMap<u16, u32> = HashMap::new();
    for (sprite, name) in movie.classes().ok_or(Refusal::NotIconMovie)? {
        let Some(number) = icon_number(name).filter(|&n| controls(n).is_some()) else {
            continue;
        };
        if numbers.insert(number) {
            wanted.entry(sprite).or_insert(number);
        }
    }
    let has_icon = |button: PadControl| {
        ICONS
            .iter()
            .any(|&(number, controls)| controls == [button] && numbers.contains(&number))
    };
    if numbers.len() < FEWEST_ICONS || !FACE_BUTTONS.into_iter().all(has_icon) {
        return Err(Refusal::NotIconMovie);
    }
    if movie.defines_buttons() {
        return Err(Refusal::Unreadable);
    }
    let sprites = movie.sprites().ok_or(Refusal::Unreadable)?;
    let timeline = movie.timeline().ok_or(Refusal::Unreadable)?;
    let uses = uses(&sprites, &timeline).ok_or(Refusal::Unreadable)?;
    let mut icons: Vec<(u32, Vec<u16>)> = sprites
        .iter()
        .filter_map(|sprite| Some((wanted.remove(&sprite.id)?, still_shapes(sprite)?)))
        .collect();
    if icons.iter().filter(|(_, shapes)| shapes.len() >= 2).count() < FEWEST_ICONS {
        return Err(Refusal::NotIconMovie);
    }
    let definitions = movie.shape_counts();
    icons.retain(|(_, shapes)| {
        shapes
            .iter()
            .all(|shape| uses.get(shape) == Some(&1) && definitions.get(shape) == Some(&1))
    });
    Ok(Icons { movie, icons })
}

/// `movie` with each known icon drawn as a key cap, labelled with `glyph`'s
/// outlines.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook draws key caps")
)]
pub(crate) fn key_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
) -> Result<Vec<u8>, Refusal> {
    draw_key_caps(movie, glyph, &input_labels)
}

fn draw_key_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
    labels: &dyn Fn(&[PadControl]) -> Option<Vec<&'static str>>,
) -> Result<Vec<u8>, Refusal> {
    draw_caps(movie, glyph, &|number| labels(controls(number)?)).map(|(movie, _)| movie)
}

/// `movie` with each icon `labels` names keys for drawn as those, and which were.
fn draw_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
    labels: &dyn Fn(u32) -> Option<Vec<&'static str>>,
) -> Result<(Vec<u8>, Vec<u32>), Refusal> {
    let Icons { movie, icons } = read_icons(movie)?;
    // The font is asked for each character once.
    let mut asked = HashSet::new();
    let mut glyphs: HashMap<char, Glyph> = HashMap::new();
    for character in icons
        .iter()
        .filter_map(|&(number, _)| labels(number))
        .flatten()
        .flat_map(str::chars)
    {
        if asked.insert(character)
            && let Some(found) = glyph(character)
        {
            glyphs.insert(character, found);
        }
    }
    let mut bodies: Vec<ShapeBody> = Vec::new();
    let mut drawn = Vec::new();
    for (number, shapes) in &icons {
        // The back shape becomes the outline, the next one the face, and any
        // further ones nothing.
        let [back, front, rest @ ..] = shapes.as_slice() else {
            continue;
        };
        let Some(keys) = labels(*number) else {
            continue;
        };
        // Keys with a picture of their own are drawn, not spelled out.
        let picture = match keys.as_slice() {
            &[key] => picture::picture(key),
            keys => controls(*number)
                .and_then(|controls| picture::cluster(controls, keys, &glyphs)),
        };
        // Any other key: its name on a cap.
        let Some(picture) =
            picture.or_else(|| label(&keys, &glyphs).map(|text| picture::text_cap(&text)))
        else {
            continue;
        };
        // Fill style 0, as the title's own shapes have it: with the cap's
        // colour as style 1, the first screen stayed black in one run.
        let fills: Vec<_> = picture
            .front
            .iter()
            .map(|(colour, parts)| (*colour, parts.as_slice()))
            .collect();
        let (Some(outline), Some(face)) = (
            gfx::shape(*back, BLACK, &picture.back),
            gfx::shape_fills(*front, &fills),
        ) else {
            // A malformed glyph must not blank this icon or suppress its neighbours.
            continue;
        };
        bodies.extend([outline, face]);
        drawn.push(*number);
        for &shape in rest {
            bodies.push(gfx::shape(shape, BLACK, &[]).ok_or(Refusal::Unreadable)?);
        }
    }
    if bodies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    Ok((movie.replace_shapes(&bodies).ok_or(Refusal::Unreadable)?, drawn))
}

/// The start of the class name of each icon of the title's icon movie; the
/// icon number follows it.
pub(crate) const ICON_CLASS: &[u8] = b"platform_xbsx.input_icons.Main_Button_";

/// The package prefix the icon classes of a look are copied under, in
/// place of `platform_xbsx`: `None` for the title's own Xbox pictures.
pub(crate) fn alternate_platform(style: Option<Style>) -> &'static [u8] {
    match style {
        None => b"platform_xbox",
        Some(Style::KeyCaps) => b"platform_keys",
        Some(Style::PlayStation) => b"platform_ps5x",
    }
}

/// The looks: the title's own, the keyboard's and the PlayStation pad's.
pub(crate) const LOOKS: [Option<Style>; 3] = [None, Some(Style::KeyCaps), Some(Style::PlayStation)];

/// The package prefix of the live icon classes, which show every look and
/// keep showing the one picked now.
pub(crate) const LIVE_PLATFORM: &[u8] = b"platform_live";

/// The class a live icon looks up each frame, its icon number following in two digits; the
/// lookup hook answers with the class of the picture to show now ([`shown_class`]).
const CAP_PROBE: &[u8] = b"larp_look.Cap";

/// The same from an icon that can't be seen: off the stage, or in something hidden.
const HIDDEN_PROBE: &[u8] = b"larp_look.Hid";

fn cap_probe(number: u32, on_screen: bool) -> Vec<u8> {
    [if on_screen { CAP_PROBE } else { HIDDEN_PROBE }, format!("{number:02}").as_bytes()].concat()
}

/// The icon a probe asks for, and whether that icon is on screen.
pub(crate) fn cap_number(probe: &[u8]) -> Option<(u32, bool)> {
    let (number, on_screen) =
        probe.strip_prefix(CAP_PROBE).map(|n| (n, true)).or_else(|| Some((probe.strip_prefix(HIDDEN_PROBE)?, false)))?;
    let [tens @ b'0'..=b'9', ones @ b'0'..=b'9'] = *number else { return None };
    Some((u32::from(tens - b'0') * 10 + u32::from(ones - b'0'), on_screen))
}

/// The base of the live icon classes.
const LIVE_BASE: &[u8] = b"larp_live.LiveIcon";

/// The package prefix of the title's own icon classes ([`ICON_CLASS`]).
const TITLE_PLATFORM: &[u8] = b"platform_xbsx";
/// The class the title's own icon sprites are bound to in a served movie,
/// once the title's class names are live icons: the icon number follows.
/// As long as [`ICON_CLASS`], in its package.
const BEFORE_CLASS: &[u8] = b"platform_xbsx.input_icons.Main_Before_";
const _: () = assert!(BEFORE_CLASS.len() == ICON_CLASS.len());
/// What the names the title's own icon sprites were exported under end in
/// once those names belong to live icons.
const BEFORE_EXPORT: &[u8] = b".larp_before";

fn before_class(number: u32) -> Vec<u8> {
    let mut class = BEFORE_CLASS.to_vec();
    class.extend(number.to_string().bytes());
    class
}

/// Whether the title's own icon classes and exported icons become live icons
/// in a served movie as well (`LARP_PROMPTS_LIVE_SYMBOLS=1`). Off, only what
/// the title looks up is live: hint boxes already on screen keep their look
/// until the title draws them again.
fn live_symbols() -> bool {
    std::env::var("LARP_PROMPTS_LIVE_SYMBOLS").is_ok_and(|value| value.trim() == "1")
}

/// How many of the title's own icons the last movie made by
/// [`with_alternates`] shows as live icons.
static LIVE_SYMBOLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) fn live_symbol_count() -> u32 {
    LIVE_SYMBOLS.load(Ordering::Relaxed)
}

/// The class name of icon `number` under `platform`.
pub(crate) fn icon_class(platform: &[u8], number: u32) -> Vec<u8> {
    let mut class = platform.to_vec();
    class.extend(ICON_CLASS.get(b"platform_xbsx".len()..).unwrap_or_default());
    class.extend(number.to_string().bytes());
    class
}

/// The icon numbers of one look that a movie made by [`with_alternates`]
/// exports, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exported {
    pub(crate) style: Option<Style>,
    pub(crate) numbers: u64,
}

/// Defines the live icon classes in `abc`: the base, and for each number of `numbers` a live
/// class (`classes`: the class of that icon in each look of [`LOOKS`]). Those of `title_named`
/// (bits of icon numbers) are defined under the title's own icon class name as well.
///
/// Hotwire: an icon holds one picture at a time. Each frame it asks which class to show
/// ([`cap_probe`]) and, only when the answer changed, makes one of it in place of the last.
/// The question says whether the icon can be seen, for [`on_screen`].
/// So any key can be shown without every icon carrying a picture of each. An unseen instance
/// of every look keeps the icon's size the same whatever it shows.
fn live_classes(abc: &mut Abc, numbers: &[(u32, [Vec<u8>; 3])], title_named: u64) -> Option<()> {
    let sprite = abc.ancestry(&SPRITE_ASSET_ANCESTRY[..6]);
    let base = abc.class_name(LIVE_BASE)?;
    let probe_slot = abc.qname(b"", b"larpProbe");
    let hidden_slot = abc.qname(b"", b"larpHidden");
    let current_slot = abc.qname(b"", b"larpCurrent");
    let child_slot = abc.qname(b"", b"larpChild");
    let frame = abc.qname(b"", b"larpFrame");
    let add_child = abc.qname(b"", b"addChild");
    let remove_child = abc.qname(b"", b"removeChild");
    let add_listener = abc.qname(b"", b"addEventListener");
    let enter_frame = abc.string(b"enterFrame");
    let domain = abc.qname(b"flash.system", b"ApplicationDomain");
    let current_domain = abc.qname(b"", b"currentDomain");
    let get_definition = abc.qname(b"", b"getDefinition");
    let visible = abc.qname(b"", b"visible");
    let [stage, parent, alpha] = [&b"stage"[..], b"parent", b"alpha"].map(|name| abc.qname(b"", name));

    // constructor(look, look, look, probe, probe while unseen): an unseen instance of each look, a seen one of the
    // title's own, then the frame handler now and on every frame (a weak listener, so the icon
    // is not kept alive by it).
    const PROBE: u8 = LOOKS.len() as u8 + 1;
    const HIDDEN: u8 = PROBE + 1;
    const MADE: u8 = HIDDEN + 1;
    let mut code = Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0);
    for look in 1..PROBE {
        code = code
            .getlocal(look)
            .construct(0)
            .setlocal(MADE)
            .getlocal(MADE)
            .pushfalse()
            .setproperty(visible)
            .getlocal(0)
            .getlocal(MADE)
            .callpropvoid(add_child, 1);
    }
    code = code
        .getlocal(1)
        .construct(0)
        .setlocal(MADE)
        .getlocal(0)
        .getlocal(MADE)
        .callpropvoid(add_child, 1)
        .getlocal(0)
        .getlocal(MADE)
        .setproperty(child_slot)
        .getlocal(0)
        .getlocal(1)
        .setproperty(current_slot)
        .getlocal(0)
        .getlocal(PROBE)
        .setproperty(probe_slot)
        .getlocal(0)
        .getlocal(HIDDEN)
        .setproperty(hidden_slot)
        .getlocal(0)
        .pushstring(enter_frame)
        .getlocal(0)
        .getproperty(frame)
        .pushfalse()
        .pushbyte(0)
        .pushtrue()
        .callpropvoid(add_listener, 5)
        .getlocal(0)
        .pushnull()
        .callpropvoid(frame, 1)
        .returnvoid();
    let constructor = Body { parameters: u32::from(HIDDEN), max_stack: 8, locals: u32::from(MADE) + 1, code };
    // larpFrame(event). Local 2 is the probe: the unseen one until every parent up to the stage
    // turns out to be shown. Locals 4 and 5 are the stage and the object looked at.
    const STAGE: u8 = 4;
    const AT: u8 = 5;
    let mut code = Code::new()
        .getlocal(0)
        .pushscope()
        .getlocal(0)
        .getproperty(hidden_slot)
        .coerce_a()
        .setlocal(2)
        .getlocal(0)
        .getproperty(stage)
        .coerce_a()
        .setlocal(STAGE)
        .getlocal(0)
        .coerce_a()
        .setlocal(AT);
    let mut unseen = Vec::new();
    code = code.getlocal(STAGE).pushnull();
    unseen.push(code.branch(Code::IF_EQ));
    let next = code.label();
    code = code.getlocal(AT).pushnull();
    unseen.push(code.branch(Code::IF_EQ));
    code = code.getlocal(AT).getproperty(visible);
    unseen.push(code.branch(Code::IF_FALSE));
    code = code.getlocal(AT).getproperty(alpha).pushbyte(0);
    unseen.push(code.branch(Code::IF_NOT_GREATER));
    code = code.getlocal(AT).getproperty(parent).coerce_a().setlocal(AT).getlocal(AT).getlocal(STAGE);
    let up = code.branch(Code::IF_STRICT_NE);
    code.land(up, next);
    code = code.getlocal(0).getproperty(probe_slot).coerce_a().setlocal(2);
    let here = code.0.len();
    for branch in unseen {
        code.land(branch, here);
    }
    let mut code = code
        .getlex(domain)
        .getproperty(current_domain)
        .getlocal(2)
        .callproperty(get_definition, 1)
        .coerce_a()
        .setlocal(2)
        .getlocal(2)
        .getlocal(0)
        .getproperty(current_slot)
        .strictequals();
    // AVM2 iffalse +1 (relative signed 24-bit offset): skip the one-byte returnvoid only when
    // the answer has changed. A steady icon does one lookup and one comparison a frame.
    code.0.extend([0x12, 1, 0, 0]);
    let code = code
        .returnvoid()
        .getlocal(0)
        .getlocal(2)
        .setproperty(current_slot)
        .getlocal(2)
        .construct(0)
        .setlocal(3)
        .getlocal(0)
        .getlocal(3)
        .callpropvoid(add_child, 1)
        .getlocal(0)
        .getlocal(0)
        .getproperty(child_slot)
        .callpropvoid(remove_child, 1)
        .getlocal(0)
        .getlocal(3)
        .setproperty(child_slot)
        .returnvoid();
    let on_frame = Body { parameters: 1, max_stack: 6, locals: 6, code };
    abc.class(base, &sprite, constructor, &[probe_slot, hidden_slot, current_slot, child_slot], vec![(frame, on_frame)])?;

    let mut live_ancestry = sprite.clone();
    live_ancestry.push(base);
    for (number, classes) in numbers {
        let looks: Vec<u32> = classes.iter().map(|class| abc.class_name(class)).collect::<Option<_>>()?;
        let [probe, hidden] = [true, false].map(|on_screen| abc.string(&cap_probe(*number, on_screen)));
        // The title's own name too, for the icons it makes without the
        // lookup: by its class, or placing the sprite it was exported as.
        let title = title_named & (1u64 << number) != 0;
        for platform in [LIVE_PLATFORM, TITLE_PLATFORM].into_iter().take(1 + usize::from(title)) {
            let name = abc.class_name(&icon_class(platform, *number))?;
            let mut code = Code::new().getlocal(0).pushscope().getlocal(0);
            for &class in &looks {
                code = code.getlex(class);
            }
            let arguments = u32::from(HIDDEN);
            code = code.pushstring(probe).pushstring(hidden).constructsuper(arguments).returnvoid();
            let constructor = Body { parameters: 0, max_stack: arguments + 1, locals: 1, code };
            abc.class(name, &live_ancestry, constructor, &[], Vec::new())?;
        }
    }
    Some(())
}

/// `base` (an icon movie, as the title's or redrawn) with a copy of each
/// icon of every movie of `looks` (the title's icon movie and its redrawn
/// copies) exported again under that look's [`alternate_platform`], and a
/// live class for each icon ([`LIVE_PLATFORM`]) that shows the picture asked
/// for now, frame by frame; and the key library's pictures (`library`), under
/// their own classes. An icon is copied when it is one still frame of
/// shapes of its own; which were is returned, per look.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook serves the icon movie")
)]
pub(crate) fn with_alternates(
    base: &[u8],
    looks: &[(Option<Style>, &[u8])],
    library: &[CapPage],
) -> Result<(Vec<u8>, Vec<Exported>), Refusal> {
    let movie = Movie::parse(base).ok_or(Refusal::NotIconMovie)?;
    let read: Vec<(Option<Style>, Icons)> = looks
        .iter()
        .map(|&(style, bytes)| Ok((style, read_icons(bytes)?)))
        .collect::<Result<_, Refusal>>()?;
    let mut copies = Vec::new();
    let mut exported = Vec::with_capacity(read.len());
    for (style, icons) in &read {
        let mut sprites: HashMap<u32, u16> = HashMap::new();
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            if let Some(number) = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name)) {
                sprites.entry(number).or_insert(sprite);
            }
        }
        let mut numbers = 0u64;
        for &(number, _) in &icons.icons {
            let Some(&sprite) = sprites.get(&number) else {
                continue;
            };
            if number >= u64::BITS {
                continue;
            }
            let class = icon_class(alternate_platform(*style), number);
            copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class });
            numbers |= 1 << number;
        }
        exported.push(Exported { style: *style, numbers });
    }
    if copies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    // The key library, each picture under its own class.
    let pages: Vec<(Icons, &CapPage)> =
        library.iter().map(|page| Ok((read_icons(&page.movie)?, page))).collect::<Result<_, Refusal>>()?;
    let mut carried = vec![false; caps().len()];
    for (icons, page) in &pages {
        let mut sprites: HashMap<u32, u16> = HashMap::new();
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            if let Some(number) = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name)) {
                sprites.entry(number).or_insert(sprite);
            }
        }
        for &(number, at) in &page.caps {
            let Some(&sprite) = sprites.get(&number) else { continue };
            copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class: caps()[at].class.to_vec() });
            carried[at] = true;
        }
    }
    let mut abc = Abc::new();
    for copy in &copies {
        abc.sprite_asset(&copy.class).ok_or(Refusal::Unreadable)?;
    }
    // A live class for each icon some look has; a look without it shows the
    // first look that has it.
    let any = exported.iter().fold(0, |all, look| all | look.numbers);
    let live: Vec<_> = (0..u64::BITS)
        .filter(|number| any & (1 << number) != 0)
        .map(|number| {
            let first = exported
                .iter()
                .find(|look| look.numbers & (1 << number) != 0)
                .map_or(None, |look| look.style);
            let class = |style: Option<Style>| {
                let has = exported
                    .iter()
                    .any(|look| look.style == style && look.numbers & (1 << number) != 0);
                icon_class(alternate_platform(if has { style } else { first }), number)
            };
            (number, LOOKS.map(class))
        })
        .collect();
    // The title's own icon classes, and the names its icon sprites are
    // exported under, become live icons as well: hint boxes make icons from
    // those without the lookup, and kept the look the movie was loaded in.
    // The title's sprites keep a class and names of their own.
    let renames: Vec<(Vec<u8>, Vec<u8>)> = if live_symbols() {
        live.iter().map(|(number, _)| (icon_class(TITLE_PLATFORM, *number), before_class(*number))).collect()
    } else {
        Vec::new()
    };
    let renamed = if renames.is_empty() { None } else { movie.with_classes_renamed(&renames, BEFORE_EXPORT) };
    let renamed_movie = renamed.as_ref().and_then(|renamed| Movie::parse(&renamed.movie));
    let found: &[(Vec<u8>, Vec<Vec<u8>>)] = match (&renamed, &renamed_movie) {
        (Some(renamed), Some(_)) => &renamed.found,
        _ => &[],
    };
    let mut title_named = 0u64;
    let mut symbols = Vec::with_capacity(found.len());
    for (class, exports) in found {
        let Some(number) = icon_number(class).filter(|&number| number < u64::BITS) else {
            continue;
        };
        title_named |= 1 << number;
        symbols.push(gfx::EmptySymbol { class: class.clone(), exports: exports.clone() });
    }
    if !renames.is_empty() {
        let kept: Vec<String> = live.iter()
            .filter(|(number, _)| title_named & (1 << number) == 0)
            .map(|(number, _)| String::from_utf8_lossy(&icon_class(TITLE_PLATFORM, *number)).into_owned())
            .collect();
        if !kept.is_empty() {
            tracing::warn!(classes = kept.join(", "), "prompts: these icons of the title's could not be made live");
        }
    }
    live_classes(&mut abc, &live, title_named).ok_or(Refusal::Unreadable)?;
    let abc = abc.do_abc().ok_or(Refusal::Unreadable)?;
    let target = if symbols.is_empty() { &movie } else { renamed_movie.as_ref().unwrap_or(&movie) };
    let combined = target.with_sprite_copies_and_symbols(&copies, &symbols, &abc).ok_or(Refusal::Unreadable)?;
    LIVE_SYMBOLS.store(u32::try_from(symbols.len()).unwrap_or(u32::MAX), Ordering::Relaxed);
    if !library.is_empty() {
        for (cap, carried) in caps().iter().zip(carried) {
            cap.drawn.store(carried, Ordering::Relaxed);
        }
    }
    Ok((combined, exported))
}

/// Hand-built movies for the tests of this module and of [`hook`].
#[cfg(test)]
pub(crate) mod fixtures {
    use super::ICONS;

    pub(crate) const END: u16 = 0;
    pub(crate) const SHOW_FRAME: u16 = 1;
    pub(crate) const PLACE_OBJECT_2: u16 = 26;
    pub(crate) const DEFINE_SHAPE_3: u16 = 32;
    pub(crate) const DEFINE_SPRITE: u16 = 39;
    pub(crate) const PLACE_OBJECT_3: u16 = 70;
    pub(crate) const SYMBOL_CLASS: u16 = 76;

    /// The first sprite id the fixtures give.
    pub(crate) const FIRST_SPRITE: u16 = 60_000;

    pub(crate) fn tag(code: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = ((code << 6) | 0x3F).to_le_bytes().to_vec();
        bytes.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        bytes.extend(body);
        bytes
    }

    /// A placement of `shape` at `depth`, with a matrix.
    pub(crate) fn place(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0b110];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// A placement of `shape` at `depth` as a mask over deeper ones.
    pub(crate) fn mask(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0x46];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// The body a hand-built movie gives the shape `id`.
    pub(crate) fn picture(id: u16) -> Vec<u8> {
        [id.to_le_bytes(), [0xAB, 0xCD]].concat()
    }

    /// A movie of `shapes`, then sprites of their own tags, then a class
    /// table naming characters.
    pub(crate) fn movie(
        shapes: &[u16],
        sprites: &[(u16, Vec<Vec<u8>>)],
        classes: &[(u16, String)],
    ) -> Vec<u8> {
        let mut bytes = b"GFX\x0b\0\0\0\0\0\0\x1e\x01\0".to_vec();
        for &shape in shapes {
            bytes.extend(tag(DEFINE_SHAPE_3, &picture(shape)));
        }
        for (id, own) in sprites {
            let mut body = [id.to_le_bytes(), [0, 0]].concat();
            body.extend(own.concat());
            body.extend(tag(END, &[]));
            bytes.extend(tag(DEFINE_SPRITE, &body));
        }
        let mut table = u16::try_from(classes.len()).unwrap().to_le_bytes().to_vec();
        for (id, name) in classes {
            table.extend(id.to_le_bytes());
            table.extend(name.bytes());
            table.push(0);
        }
        bytes.extend(tag(SYMBOL_CLASS, &table));
        bytes.extend(tag(END, &[]));
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// Every known icon with three shapes of its own, placed back to
    /// front: 100 times its number, and the two after it.
    pub(crate) fn known_icons() -> Vec<(u32, Vec<u16>)> {
        ICONS
            .iter()
            .map(|&(number, _)| {
                let first = 100 * u16::try_from(number).unwrap();
                (number, vec![first, first + 1, first + 2])
            })
            .collect()
    }

    /// The parts of a movie, for a test to change before it is built.
    pub(crate) struct Parts {
        pub(crate) shapes: Vec<u16>,
        pub(crate) sprites: Vec<(u16, Vec<Vec<u8>>)>,
        pub(crate) classes: Vec<(u16, String)>,
    }

    impl Parts {
        pub(crate) fn movie(&self) -> Vec<u8> {
            movie(&self.shapes, &self.sprites, &self.classes)
        }
    }

    /// The parts of a movie of `icons`, each a sprite placing its shapes at
    /// depths 1, 2 and so on, with a class named for its number.
    pub(crate) fn parts(icons: &[(u32, Vec<u16>)]) -> Parts {
        let mut shapes: Vec<u16> = icons
            .iter()
            .flat_map(|(_, shapes)| shapes.clone())
            .collect();
        shapes.sort_unstable();
        shapes.dedup();
        let sprite = |index: usize| FIRST_SPRITE + u16::try_from(index).unwrap();
        let sprites = icons
            .iter()
            .enumerate()
            .map(|(index, (_, shapes))| {
                let placed = (1..).zip(shapes).map(|(depth, &shape)| place(depth, shape));
                (sprite(index), placed.collect())
            })
            .collect();
        let classes = icons
            .iter()
            .enumerate()
            .map(|(index, (number, _))| (sprite(index), format!("platform_xbsx.input_icons.Main_Button_{number}")))
            .collect();
        Parts {
            shapes,
            sprites,
            classes,
        }
    }

    pub(crate) fn icon_movie(icons: &[(u32, Vec<u16>)]) -> Vec<u8> {
        parts(icons).movie()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use larp_core::pad::{PadControl, VK_BACK, VK_RETURN, fallback_key};
    use larp_formats::gfx::{Contour, Edge, Point};

    use super::fixtures::{
        DEFINE_SHAPE_3, PLACE_OBJECT_3, SHOW_FRAME, icon_movie, known_icons, mask, parts, picture,
        place, tag,
    };
    use super::{Glyph, ICONS, Refusal, controls, icon_number, input_labels, key_caps, key_label, label};

    #[test]
    fn look_prompts_match_the_stock_controls() {
        use PadControl as C;
        let move_right_stick = [C::RightStickUp, C::RightStickLeft];
        assert_eq!(input_labels(&move_right_stick), Some(vec!["I", "J"]));
        assert_eq!(input_labels(&[C::RightStick]), Some(vec!["H"]));
    }

    /// A square half an em wide on the baseline, clockwise with y up.
    fn square(_: char) -> Option<Glyph> {
        Some(Glyph {
            contours: vec![Contour {
                start: [0.0, 0.0],
                edges: [[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]]
                    .map(Edge::Line)
                    .to_vec(),
            }],
            advance_ems: 0.6,
        })
    }

    /// [`key_caps`] with every control on a key that is spelled out.
    fn text_caps(movie: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> Result<Vec<u8>, Refusal> {
        super::draw_key_caps(movie, glyph, &|c| Some(vec!["Tab"; c.len()]))
    }

    /// A square glyph for each character of `text`.
    fn squares(text: &str) -> HashMap<char, Glyph> {
        text.chars()
            .filter_map(|character| Some((character, square(character)?)))
            .collect()
    }

    /// `movie` with `tag` as its first tag, after its 13-byte header.
    fn with_first_tag(movie: &[u8], tag: &[u8]) -> Vec<u8> {
        let mut bytes = [&movie[..13], tag, &movie[13..]].concat();
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// The tags of a fixture movie (all with long headers) after its
    /// 13-byte header: code and body.
    fn fixture_tags(movie: &[u8]) -> Vec<(u16, &[u8])> {
        let mut found = Vec::new();
        let mut at = 13;
        while at < movie.len() {
            let code = u16::from_le_bytes([movie[at], movie[at + 1]]) >> 6;
            let len = u32::from_le_bytes(movie[at + 2..at + 6].try_into().unwrap());
            let end = at + 6 + usize::try_from(len).unwrap();
            found.push((code, &movie[at + 6..end]));
            at = end;
        }
        found
    }

    /// The body after its id of the shape `id` of `movie`, whose tags may
    /// have short or long headers.
    fn drawing(movie: &[u8], id: u16) -> Vec<u8> {
        let mut at = 13;
        while at + 2 <= movie.len() {
            let header = u16::from_le_bytes([movie[at], movie[at + 1]]);
            at += 2;
            let mut len = usize::from(header & 0x3F);
            if len == 0x3F {
                len = u32::from_le_bytes(movie[at..at + 4].try_into().unwrap()) as usize;
                at += 4;
            }
            let body = &movie[at..at + len];
            if header >> 6 == DEFINE_SHAPE_3 && body.starts_with(&id.to_le_bytes()) {
                return body[2..].to_vec();
            }
            at += len;
        }
        panic!("no shape {id}");
    }

    /// The body of each shape tag of a fixture movie, by the shape's id.
    fn shape_bodies(movie: &[u8]) -> Vec<(u16, &[u8])> {
        fixture_tags(movie)
            .into_iter()
            .filter(|&(code, _)| code == DEFINE_SHAPE_3)
            .map(|(_, body)| (u16::from_le_bytes([body[0], body[1]]), body))
            .collect()
    }

    /// The fill a written shape has, after its id and 7 bytes of bounds.
    fn fill(body: &[u8]) -> &[u8] {
        &body[9..17]
    }

    const WHITE_FILL: [u8; 8] = [1, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0x10];
    const BLACK_FILL: [u8; 8] = [1, 0, 0, 0, 0, 0xFF, 0, 0x10];

    /// Checks that the shapes `redrawn` names were drawn anew and every
    /// other shape kept the fixtures' picture.
    fn redrawn_only(movie: &[u8], redrawn: impl Fn(u16) -> bool) {
        for (id, body) in shape_bodies(movie) {
            assert_eq!(body != picture(id), redrawn(id), "{id}");
        }
    }

    #[test]
    fn every_known_icon_becomes_a_white_cap_with_a_black_rim() {
        let mut icons = known_icons();
        // An icon whose number is not a gamepad control keeps its picture.
        icons.push((3, vec![1, 2]));
        let original = icon_movie(&icons);

        let redrawn = text_caps(&original, &square).unwrap();

        let bodies = shape_bodies(&redrawn);
        assert_eq!(bodies.len(), 3 * ICONS.len() + 2);
        for (id, body) in bodies {
            let empty = [
                &id.to_le_bytes()[..],
                &[0x08, 0x00, 1, 0, 0, 0, 0, 0xFF, 0, 0x10, 0x00],
            ]
            .concat();
            match (id < 100, id % 100) {
                (true, _) => assert_eq!(body, picture(id), "{id}"),
                (false, 0) => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                (false, 1) => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                (false, _) => assert_eq!(body, empty, "{id}"),
            }
        }
        assert_eq!(
            redrawn[4..8],
            u32::try_from(redrawn.len()).unwrap().to_le_bytes()
        );
        // Sprites, classes and the end tag are as they were.
        let others = |movie| {
            fixture_tags(movie)
                .into_iter()
                .filter(|&(code, _)| code != DEFINE_SHAPE_3)
                .map(|(code, body)| (code, body.to_vec()))
                .collect::<Vec<_>>()
        };
        assert_eq!(others(&redrawn), others(&original));
    }

    #[test]
    fn a_movie_with_few_known_icons_is_not_the_icon_movie() {
        // 19 known numbers, the face buttons among them.
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number >= 21);
        icons.truncate(19);
        icons.push((3, vec![1, 2]));

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
        assert_eq!(key_caps(b"GFX", &square), Err(Refusal::NotIconMovie));
    }

    #[test]
    fn a_movie_with_few_icons_of_two_shapes_is_not_the_icon_movie() {
        // Every number is known, but each icon is a single shape.
        let icons: Vec<(u32, Vec<u16>)> = known_icons()
            .into_iter()
            .map(|(number, shapes)| (number, shapes[..1].to_vec()))
            .collect();

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_with_a_button_leaves_its_icons_alone() {
        // A button's records name characters too.
        let button = tag(34, &[1, 0, 0, 0, 0, 0]);
        let movie = with_first_tag(&icon_movie(&known_icons()), &button);

        assert_eq!(key_caps(&movie, &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_movie_without_the_face_buttons_is_not_the_icon_movie() {
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number != 33);

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_where_no_icon_can_be_drawn_is_left_alone() {
        assert_eq!(
            text_caps(&icon_movie(&known_icons()), &|_| None),
            Err(Refusal::NothingDrawn)
        );
    }

    #[test]
    fn many_classes_and_sprites_are_looked_up_once_each() {
        // Classes that each named every sprite would take minutes here.
        let mut parts = parts(&known_icons());
        for id in 1..=59_999u16 {
            parts.classes.push((id, "extra_4".to_owned()));
            parts.sprites.push((id, Vec::new()));
        }

        let movie = parts.movie();

        let started = Instant::now();
        let redrawn = key_caps(&movie, &square);

        assert!(redrawn.is_ok());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn an_icon_that_shares_a_shape_with_any_sprite_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // A sprite with no class draws icon 4's back shape too.
        parts.sprites.push((100, vec![place(1, 400)]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_placing_something_other_than_a_shape_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4's label is no shape of the movie.
        parts.shapes.retain(|&shape| shape != 401);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_whose_shape_is_defined_twice_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.shapes.push(400);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_with_a_mask_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.sprites[0].1[2] = mask(3, 402);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn the_back_shape_is_found_by_depth_not_by_tag_order_or_id() {
        let icons = known_icons();
        let mut parts = parts(&icons);
        // Every icon places its shapes in id order, at depths 3, 2 and 1.
        for ((_, own), (_, shapes)) in parts.sprites.iter_mut().zip(&icons) {
            *own = (1..=3)
                .rev()
                .zip(shapes)
                .map(|(depth, &shape)| place(depth, shape))
                .collect();
        }

        let redrawn = text_caps(&parts.movie(), &square).unwrap();

        for (id, body) in shape_bodies(&redrawn) {
            match id % 100 {
                2 => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                1 => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                _ => assert_eq!(body.len(), 13, "{id}"),
            }
        }
    }

    #[test]
    fn an_icon_that_changes_over_frames_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4 places its last shape in a second frame.
        parts.sprites[0].1.insert(2, tag(SHOW_FRAME, &[]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn a_placement_that_cannot_be_read_leaves_the_movie_alone() {
        let mut parts = parts(&known_icons());
        parts
            .sprites
            .push((100, vec![tag(PLACE_OBJECT_3, &[0, 0, 1, 0])]));

        assert_eq!(key_caps(&parts.movie(), &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_second_icon_with_a_number_keeps_its_picture() {
        let mut icons = known_icons();
        icons.push((30, vec![1, 2]));

        let redrawn = key_caps(&icon_movie(&icons), &square).unwrap();

        redrawn_only(&redrawn, |id| id >= 100);
    }

    #[test]
    fn an_icon_whose_key_has_no_glyph_keeps_its_picture() {
        use PadControl as C;
        let no_t = |character: char| (character != 'T').then(|| square(character)).flatten();
        // The direction pad's keys need a "T", the others do not.
        let labels = |c: &[PadControl]| {
            let pad = matches!(c[0], C::Up | C::Down | C::Left | C::Right);
            Some(vec![if pad { "Tab" } else { "Esc" }; c.len()])
        };

        let redrawn = super::draw_key_caps(&icon_movie(&known_icons()), &no_t, &labels).unwrap();

        // Icons 4 to 11 are the direction pad's.
        redrawn_only(&redrawn, |id| !(4..=11).contains(&(id / 100)));
    }

    #[test]
    fn an_unclosed_glyph_preserves_its_whole_icon_only() {
        let glyph = |ch| {
            let mut glyph = square(ch)?;
            let _ = glyph.contours[0].edges.pop();
            Some(glyph)
        };
        let movie = icon_movie(&known_icons());
        let drawn = super::draw_key_caps(&movie, &glyph, &|controls| {
            Some(vec![if controls == [PadControl::A] { "Q" } else { "Space" }])
        }).unwrap();
        redrawn_only(&drawn, |id| id / 100 != 30);
    }

    #[test]
    fn the_enter_key_labels_the_a_button_and_backspace_the_b_button() {
        // Both are pictures, so no font is needed for them.
        let redrawn = key_caps(&icon_movie(&known_icons()), &|_| None).unwrap();

        let bodies: HashMap<u16, &[u8]> = shape_bodies(&redrawn).into_iter().collect();
        assert_ne!(bodies[&3001], picture(3001));
        assert_ne!(bodies[&3101], picture(3101));
        assert_ne!(bodies[&3001][2..], bodies[&3101][2..]);
        assert_eq!(key_label(VK_RETURN), Some("\u{21B5}"));
        assert_eq!(key_label(VK_BACK), Some("\u{232B}"));
        assert_eq!(controls(30), Some(&[PadControl::A][..]));
        assert_eq!(controls(31), Some(&[PadControl::B][..]));
    }

    #[test]
    fn each_character_is_asked_for_once() {
        let asked = Cell::new(0);
        let counting = |character| {
            asked.set(asked.get() + 1);
            square(character)
        };

        key_caps(&icon_movie(&known_icons()), &counting).unwrap();

        // Arrows 4, letters 16, "Esc" and "Tab" 5 more, Enter and Backspace 2.
        assert_eq!(asked.get(), 27);
    }

    #[test]
    fn every_key_of_the_stand_in_pad_has_a_label() {
        for control in ICONS.iter().flat_map(|(_, controls)| controls.iter()) {
            assert!(key_label(fallback_key(*control)).is_some(), "{control:?}");
        }
        assert_eq!(key_label(0x1B), Some("Esc"));
        assert_eq!(key_label(b'Q'), Some("Q"));
        assert_eq!(key_label(0x70), Some("F1"));
        assert_eq!(key_label(0xFF), None);
    }

    #[test]
    fn a_mouse_key_is_drawn_as_a_mouse_without_a_font() {
        use super::{BLACK, draw_key_caps, labels_for};
        use larp_formats::gfx::Movie;

        let bound = [
            (PadControl::RightTrigger, vec![0x01]),
            (PadControl::LeftTrigger, vec![0x02]),
            (PadControl::RightStick, vec![0x04]),
            (PadControl::LeftShoulder, vec![0x05]),
            (PadControl::RightShoulder, vec![0x06]),
        ];
        let redrawn = draw_key_caps(&icon_movie(&known_icons()), &|_| None, &|c| {
            labels_for(Some(&bound), c)
        })
        .unwrap();

        // Check the actual two-fill faces in the movie, including the wheel
        // click (25), side buttons (34/36) and mouse motion (21 through 24).
        let movie = Movie::parse(&redrawn).unwrap();
        let spec = std::env::var("LARP_OVERLAY_THEME").unwrap_or_default();
        let [r, g, b] = larp_overlay::Theme::prompt_accent(&spec).0;
        for id in [3400, 3500, 3600, 3700, 2500, 2100, 2200, 2300, 2400] {
            assert_eq!(movie.shape_look(id).unwrap().rgba, Some(BLACK), "{id}");
            let face = drawing(&redrawn, id + 1);
            let styles = (5 + 4 * usize::from(face[0] >> 3)).div_ceil(8);
            assert_eq!(
                &face[styles..styles + 13],
                &[2, 0, 255, 255, 255, 255, 0, r, g, b, 255, 0, 0x20],
                "{id}"
            );
        }
        assert_eq!(movie.shape_look(2601).unwrap().rgba, Some(super::WHITE));
        for label in [
            "LMB", "RMB", "MMB", "M4", "M5", "Space", "Mouse",
            "M\u{2191}", "M\u{2193}", "M\u{2190}", "M\u{2192}",
        ] {
            let picture = super::picture::picture(label).unwrap();
            assert!(larp_formats::gfx::shape(1, BLACK, &picture.back).is_some(), "{label}");
            let fills: Vec<_> = picture.front.iter().map(|(c, p)| (*c, p.as_slice())).collect();
            assert!(larp_formats::gfx::shape_fills(1, &fills).is_some(), "{label}");
        }
        assert_eq!(key_label(0x05), Some("M4"));
        assert_eq!(key_label(0x06), Some("M5"));
        assert_ne!(drawing(&redrawn, 3401), drawing(&redrawn, 3601));
        // Explicit directional bindings still take priority over mouse motion.
        let mapped = [(PadControl::RightStickUp, vec![0x05])];
        assert_eq!(labels_for(Some(&mapped), &[PadControl::RightStickUp]), Some(vec!["M4"]));
    }

    #[test]
    fn mouse_fronts_survive_sprite_copy_with_all_fills() {
        use super::{Style, alternate_platform, draw_key_caps, icon_class, labels_for, still_shapes, with_alternates};
        use larp_formats::gfx::Movie;

        let own = super::playstation::tests::title_like();
        let bound = [(PadControl::A, vec![1]), (PadControl::B, vec![2]), (PadControl::X, vec![4])];
        let keys = draw_key_caps(&own, &|_| None, &|c| labels_for(Some(&bound), c)).unwrap();
        let style = Some(Style::KeyCaps);
        let (combined, _) = with_alternates(&own, &[(None, &own), (style, &keys)], &[]).unwrap();
        let movie = Movie::parse(&combined).unwrap();
        let classes = movie.classes().unwrap();
        let sprites = movie.sprites().unwrap();
        let fronts = [30u16, 31, 32].map(|number| {
            let class = icon_class(alternate_platform(style), u32::from(number));
            let &(id, _) = classes.iter().find(|(_, name)| *name == class.as_slice()).unwrap();
            let sprite = sprites.iter().find(|s| s.id == id).unwrap();
            let front = still_shapes(sprite).unwrap()[1];
            let original = number * 100 + 1;
            assert_ne!(front, original);
            let copied = drawing(&combined, front);
            assert_eq!(copied, drawing(&keys, original));
            assert_ne!(copied, drawing(&own, original));
            copied
        });
        assert_ne!(fronts[0], fronts[1]);
        assert_ne!(fronts[0], fronts[2]);
        assert_ne!(fronts[1], fronts[2]);
    }

    #[test]
    fn shift_and_direction_keys_are_drawn_as_pictures() {
        use super::picture::{cluster, picture};
        use PadControl as C;
        for label in ["Shift", "LShift", "RShift", "\u{2191}", "\u{2193}", "\u{2190}", "\u{2192}"] {
            assert!(picture(label).is_some(), "{label}");
        }
        assert_eq!(key_label(0x10), Some("Shift"));
        assert_eq!(key_label(0xA0), Some("LShift"));
        assert_eq!(key_label(0xA1), Some("RShift"), "no L on the right key");

        // Face, hollow arrow and its island, then L or R (with a counter).
        let parts = [0x10, 0xA0, 0xA1]
            .map(|vk| picture(key_label(vk).unwrap()).unwrap().front[0].1.len());
        assert_eq!(parts, [3, 4, 5]);

        let glyphs = squares("WASD");
        let stick = [C::LeftStickUp, C::LeftStickLeft, C::LeftStickDown, C::LeftStickRight];
        let mut drawn = vec![
            cluster(&stick, &["W", "A", "S", "D"], &glyphs).unwrap(),
            cluster(&[C::Up, C::Down], &["\u{2191}", "\u{2193}"], &glyphs).unwrap(),
        ];
        assert_eq!(drawn[0].front.len(), 1, "all four keys are white");
        assert_eq!(drawn[1].front.len(), 2, "left and right are grey");
        drawn.extend(["Shift", "LShift", "RShift", "\u{21B5}", "\u{232B}", "\u{2191}"].map(|l| picture(l).unwrap()));
        for picture in drawn {
            assert!(larp_formats::gfx::shape(1, [0; 4], &picture.back).is_some());
            let fills: Vec<_> = picture.front.iter().map(|(c, p)| (*c, p.as_slice())).collect();
            assert!(larp_formats::gfx::shape_fills(1, &fills).is_some());
        }
        assert!(cluster(&stick, &["W", "A", "S", "D"], &HashMap::new()).is_none(), "no font");
        assert!(cluster(&[C::A, C::B], &["W", "A"], &glyphs).is_none(), "no directions");
    }

    #[test]
    fn remapped_arrow_tips_follow_the_keys_in_their_action_slots() {
        use super::picture::cluster;
        use PadControl as C;
        let glyphs = squares("W");
        let pad = [C::Up, C::Left, C::Down, C::Right];
        let pair = [C::Up, C::Down];
        let [left, up, right, down] = [0x25, 0x26, 0x27, 0x28].map(|vk| key_label(vk).unwrap());
        let tips = |controls: &[C], keys: &[&str]| {
            let group = cluster(controls, keys, &glyphs).unwrap();
            group.front[0].1.iter().skip(1).step_by(2)
                .map(|sign| [sign.start.x, sign.start.y]).collect::<Vec<_>>()
        };
        assert_eq!(tips(&pair, &[left, right]), [[565, 420], [715, 840]]);
        assert_eq!(tips(&pair, &["W", left])[1], [565, 840]);
        assert_eq!(
            tips(&pad, &[right, down, left, up]),
            [[715, 420], [220, 915], [565, 840], [1060, 765]]
        );
    }

    #[test]
    fn bound_keys_name_each_control_by_its_first_key_with_a_label() {
        use super::labels_for;
        let bound = vec![
            // Hotwire: 0x07 (no key cap); 0x0E is the mouse wheel's up notch now, which has one.
            (PadControl::A, vec![0x07, 0x10, 0x0D]),
            (PadControl::RightTrigger, vec![0x01]),
            (PadControl::X, vec![0x20]),
            (PadControl::Y, vec![b'5']),
        ];
        assert_eq!(labels_for(Some(&bound), &[PadControl::A]), Some(vec!["Shift"]));
        let wheel = vec![(PadControl::Up, vec![0x0E, 0x26])];
        assert_eq!(labels_for(Some(&wheel), &[PadControl::Up]), Some(vec!["MW\u{2191}"]));
        assert_eq!(labels_for(Some(&bound), &[PadControl::RightTrigger]), Some(vec!["LMB"]));
        assert_eq!(labels_for(Some(&bound), &[PadControl::X, PadControl::Y]), Some(vec!["Space", "5"]));
        // Not bound to keyboard keys (the right stick is the mouse): show Mouse key caps
        // instead of leaving the controller (R) stick icon.
        assert_eq!(labels_for(Some(&bound), &[PadControl::RightStickUp]), Some(vec!["M\u{2191}"]));
        assert_eq!(
            labels_for(
                Some(&bound),
                &[
                    PadControl::RightStickUp,
                    PadControl::RightStickLeft,
                    PadControl::RightStickDown,
                    PadControl::RightStickRight,
                ]
            ),
            Some(vec!["Mouse"])
        );
        // Unbound non-stick control still keeps its gamepad picture.
        assert_eq!(labels_for(Some(&bound), &[PadControl::View]), None);
        // Without bindings, the stand-in pad's keys.
        assert_eq!(labels_for(None, &[PadControl::A]), Some(vec!["\u{21B5}"]));
    }

    fn line(x: i32, y: i32) -> Edge {
        Edge::Line(Point { x, y })
    }

    #[test]
    fn one_character_is_centred_at_the_tallest_size() {
        // Half an em drawn 640 twips tall, around the middle of a 1280-twip
        // cell.
        assert_eq!(
            label(&["A"], &squares("A")),
            Some(vec![Contour {
                start: Point { x: 320, y: 960 },
                edges: vec![
                    line(320, 320),
                    line(960, 320),
                    line(960, 960),
                    line(320, 960)
                ],
            }])
        );
    }

    #[test]
    fn four_keys_are_set_in_two_rows_inside_the_margin() {
        let contours = label(&["A", "B", "C", "D"], &squares("ABCD")).unwrap();

        // 1.55 ems of height fill the 780 twips between the margins.
        let starts: Vec<Point> = contours.iter().map(|contour| contour.start).collect();
        assert_eq!(
            starts,
            [
                Point { x: 363, y: 502 },
                Point { x: 665, y: 502 },
                Point { x: 363, y: 1030 },
                Point { x: 665, y: 1030 },
            ]
        );
        assert_eq!(
            contours[0].edges,
            [
                line(363, 250),
                line(615, 250),
                line(615, 502),
                line(363, 502)
            ]
        );
    }

    #[test]
    fn two_keys_of_four_characters_stay_in_one_row() {
        let contours = label(&["Esc", "\u{21B5}"], &squares("Esc\u{21B5}")).unwrap();

        assert_eq!(contours.len(), 4);
        assert!(
            contours
                .iter()
                .all(|contour| contour.start.y == contours[0].start.y)
        );
    }

    #[test]
    fn a_label_with_a_character_without_a_glyph_is_not_drawn() {
        assert_eq!(label(&["A", "B"], &squares("A")), None);
        assert_eq!(label(&[], &squares("A")), None);
    }

    #[test]
    fn a_class_name_gives_the_number_after_its_last_underscore() {
        assert_eq!(icon_number(b"icon_12"), Some(12));
        assert_eq!(icon_number(b"a_b_7"), Some(7));
        assert_eq!(icon_number(b"7"), None);
        assert_eq!(icon_number(b"icon_"), None);
        assert_eq!(icon_number(b"icon_1a"), None);
        assert_eq!(icon_number(b""), None);
        assert_eq!(icon_number(b"icon_99999999999"), None);
    }

    #[test]
    fn a_prompt_shows_whichever_key_works_the_button_now() {
        use super::{ShownKeys, Style, alternate_platform, cap_library, icon_class, shown_class, with_alternates};
        use larp_formats::gfx::Movie;

        if !with_live_symbols(None) {
            return;
        }
        let mut wasd = ShownKeys::NONE;
        for (control, key) in [
            (PadControl::LeftStickUp, b'W'), (PadControl::LeftStickLeft, b'A'),
            (PadControl::LeftStickDown, b'S'), (PadControl::LeftStickRight, b'D'),
        ] {
            wasd.set(control, key);
        }
        assert!(super::use_situations(vec![wasd]));
        let own = super::playstation::tests::title_like();
        // The fonts of this test lack one letter: that key keeps the controller's picture.
        let glyph = |ch: char| if ch == 'Q' { None } else { square(ch) };
        let keys = Style::KeyCaps.redraw(&own, &glyph).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];
        let (movie, exported) = with_alternates(&keys, &looks, &cap_library(&own, &glyph)).unwrap();
        let parsed = Movie::parse(&movie).unwrap();
        let classes = parsed.classes().unwrap();
        let has = |class: &[u8]| classes.iter().filter(|(_, name)| *name == class).count() == 1;
        let numbers = [exported[0].numbers, exported[1].numbers, 0];
        let shown = |icon| shown_class(icon, Some(Style::KeyCaps), numbers, true).unwrap();
        let pad = |icon| icon_class(alternate_platform(None), icon);

        // Before the input path has said: the keyboard's own look.
        assert_eq!(shown(30), icon_class(alternate_platform(Some(Style::KeyCaps)), 30));

        // Every key there is, on any button, changing as often as it likes.
        let mut by_label = HashMap::new();
        for key in 1..=254u8 {
            for (icon, control) in [(30, PadControl::A), (37, PadControl::RightTrigger), (12, PadControl::LeftStickUp)] {
                let mut now = wasd;
                now.set(control, key);
                now.show();
                let class = shown(icon);
                assert!(has(class), "{key:#x}: {class:?}");
                match key_label(key) {
                    None | Some("Q") => assert_eq!(class, pad(icon), "{key:#x}"),
                    Some(label) => assert_eq!(*by_label.entry(label).or_insert(class), class, "one picture a key"),
                }
            }
        }
        let mut distinct: Vec<_> = by_label.values().collect();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), by_label.len());
        assert!(by_label.len() > 60, "{}", by_label.len());

        // Several keys in one picture: the ones the situations had at the start. Others keep the
        // controller's, never the old keys.
        wasd.show();
        let cluster = shown(17);
        assert!(cluster.starts_with(b"larp_cap.") && has(cluster), "{cluster:?}");
        let mut moved = wasd;
        moved.set(PadControl::LeftStickUp, b'E');
        moved.show();
        assert_eq!(shown(17), pad(17));
        // The mouse is the right stick.
        assert!(shown(26).starts_with(b"larp_cap.") && has(shown(26)));
        // A button nothing works says so once, with what it was for.
        super::take_unnamed();
        assert_eq!((shown(31), shown(31)), (&*pad(31), &*pad(31)));
        let missed = super::take_unnamed();
        assert_eq!(missed, [super::Unnamed { controls: &[PadControl::B], keys: vec![0] }]);
        assert!(super::take_unnamed().is_empty());
        // And a controller in hand.
        assert_eq!(shown_class(30, None, numbers, true), Some(&*pad(30)));
        assert_eq!(shown_class(30, Some(Style::PlayStation), numbers, true), Some(&*pad(30)), "not drawn: the title's");
        assert_eq!(shown_class(63, None, numbers, true), None);
    }

    #[test]
    fn an_icon_is_on_screen_while_it_keeps_asking() {
        assert!(!super::on_screen(PadControl::LeftTrigger));
        super::note_seen(35);
        assert!(super::on_screen(PadControl::LeftTrigger) && !super::on_screen(PadControl::RightTrigger));
        std::thread::sleep(std::time::Duration::from_millis(super::SEEN_FOR_MS + 50));
        assert!(!super::on_screen(PadControl::LeftTrigger));
    }

    /// Writes a movie for a Flash player that runs the live icon's code and traces what each of
    /// five asks for: shown, in something hidden every other frame, in something see-through,
    /// off the stage, and shown two deep. `LARP_LIVE_ICON_SWF=<file>`; the answers in Ruffle
    /// are Cap, Cap / Hid in turn, Hid, Hid, Cap.
    #[test]
    #[ignore = "writes a movie to look at in a Flash player"]
    fn the_live_icons_code_as_a_movie() {
        use larp_formats::abc::{Abc, Body, Code};
        let mut abc = Abc::new();
        let sprite = abc.ancestry(&super::SPRITE_ASSET_ANCESTRY[..6]);
        let empty = || Body { parameters: 0, max_stack: 1, locals: 1, code: Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0).returnvoid() };
        for name in [&b"t.LookA"[..], b"t.LookB", b"t.LookC", b"larp_look.Cap30", b"larp_look.Hid30"] {
            let name = abc.class_name(name).unwrap();
            abc.class(name, &sprite, empty(), &[], Vec::new()).unwrap();
        }
        let looks = [&b"t.LookA"[..], b"t.LookB", b"t.LookC"].map(<[u8]>::to_vec);
        super::live_classes(&mut abc, &[(30, looks)], 0).unwrap();
        let live = abc.class_name(&super::icon_class(super::LIVE_PLATFORM, 30)).unwrap();
        let sprite_class = abc.qname(b"flash.display", b"Sprite");
        let mut public = |name: &[u8]| abc.qname(b"", name);
        let [add, visible, alpha, trace, listen, tick, current] =
            [&b"addChild"[..], b"visible", b"alpha", b"trace", b"addEventListener", b"tick", b"larpCurrent"].map(&mut public);
        let icons = [&b"i0"[..], b"i1", b"i2", b"i3", b"i4"].map(&mut public);
        let boxes = [&b"b0"[..], b"b1", b"b2", b"b3", b"b4"].map(&mut public);
        let enter_frame = abc.string(b"enterFrame");
        let mut code = Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0);
        for i in 0..5 {
            code = code.getlocal(0).getlex(sprite_class).construct(0).setproperty(boxes[i])
                .getlocal(0).getlex(live).construct(0).setproperty(icons[i])
                .getlocal(0).getproperty(boxes[i]).getlocal(0).getproperty(icons[i]).callpropvoid(add, 1);
            if i == 4 {
                code = code.getlocal(0).getproperty(boxes[0]).getlocal(0).getproperty(boxes[4]).callpropvoid(add, 1);
            } else if i != 3 {
                code = code.getlocal(0).getlocal(0).getproperty(boxes[i]).callpropvoid(add, 1);
            }
        }
        code = code.getlocal(0).getproperty(boxes[2]).pushbyte(0).setproperty(alpha)
            .getlocal(0).pushstring(enter_frame).getlocal(0).getproperty(tick).callpropvoid(listen, 2).returnvoid();
        let constructor = Body { parameters: 0, max_stack: 4, locals: 1, code };
        let mut code = Code::new().getlocal(0).pushscope().findpropstrict(trace);
        for icon in icons {
            code = code.getlocal(0).getproperty(icon).getproperty(current);
        }
        code = code.callpropvoid(trace, 5)
            .getlocal(0).getproperty(boxes[1]).getlocal(0).getproperty(boxes[1]).getproperty(visible).not().setproperty(visible)
            .returnvoid();
        let on_tick = Body { parameters: 1, max_stack: 6, locals: 2, code };
        let main = abc.class_name(b"t.Main").unwrap();
        abc.class(main, &sprite, constructor, &[icons, boxes].concat(), vec![(tick, on_tick)]).unwrap();

        let tag = super::fixtures::tag;
        let mut movie = b"FWS\x0b\0\0\0\0\0\0\x1e\x01\0".to_vec();
        movie.extend(tag(69, &[8, 0, 0, 0]));
        movie.extend(tag(82, &abc.do_abc().unwrap()));
        movie.extend(tag(76, b"\x01\0\0\0t.Main\0"));
        movie.extend(tag(1, &[]));
        movie.extend(tag(0, &[]));
        let length = u32::try_from(movie.len()).unwrap().to_le_bytes();
        movie[4..8].copy_from_slice(&length);
        std::fs::write(std::env::var("LARP_LIVE_ICON_SWF").unwrap(), movie).unwrap();
    }

    #[test]
    fn a_probe_names_its_icon() {
        use super::{cap_number, cap_probe};
        for &(icon, _) in ICONS {
            assert_eq!(cap_number(&cap_probe(icon, true)), Some((icon, true)));
            assert_eq!(cap_number(&cap_probe(icon, false)), Some((icon, false)));
        }
        for other in [&b"larp_look.Cap"[..], b"larp_look.Cap7", b"larp_look.Cap300", b"larp_look.CapA1", b"flash.display.Sprite"] {
            assert_eq!(cap_number(other), None);
        }
    }

    /// Runs the calling test in a process of its own with
    /// `LARP_PROMPTS_LIVE_SYMBOLS` as given, which is read from the
    /// environment. True in that process: the test goes on there.
    fn with_live_symbols(value: Option<&str>) -> bool {
        const CHILD: &str = "LARP_TEST_PROMPTS_CHILD";
        if std::env::var_os(CHILD).is_some() {
            return true;
        }
        let current = std::thread::current();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", current.name().unwrap(), "--nocapture"])
            .env(CHILD, "1")
            .env_remove("LARP_PROMPTS_LIVE_SYMBOLS");
        if let Some(value) = value {
            child.env("LARP_PROMPTS_LIVE_SYMBOLS", value);
        }
        let output = child.output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && said.contains("1 passed;"), "{said}{}", String::from_utf8_lossy(&output.stderr));
        false
    }

    #[test]
    fn the_served_icon_movie_exports_every_look_under_its_own_classes() {
        use larp_formats::gfx::{Change, Movie};

        use super::playstation::tests::title_like;
        use super::{ICON_CLASS, Style, alternate_platform, with_alternates};

        if !with_live_symbols(Some("1")) {
            return;
        }
        let own = title_like();
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];

        let (combined, exported) = with_alternates(&keys, &looks, &[]).unwrap();

        let movie = Movie::parse(&combined).expect("a whole movie, its length in its header");
        let classes = movie.classes().unwrap();
        let sprites = movie.sprites().unwrap();
        let counts = movie.shape_counts();
        for look in &exported {
            assert!(look.numbers.count_ones() >= 20, "{look:?}");
            for number in (0..u64::BITS).filter(|n| look.numbers & (1 << n) != 0) {
                let mut name = alternate_platform(look.style).to_vec();
                name.extend(&ICON_CLASS[b"platform_xbsx".len()..]);
                name.extend(number.to_string().bytes());
                let (sprite, _) = classes.iter().find(|(_, class)| *class == name.as_slice()).unwrap();
                // A sprite of its own, placing shapes of its own.
                let sprite = sprites.iter().find(|s| s.id == *sprite).unwrap();
                for placement in &sprite.placements {
                    if let Change::Place(shape) = placement.change {
                        assert_eq!(counts.get(&shape), Some(&1), "{name:?}");
                    }
                }
            }
        }
        // The title's own icon classes are live icons now, on sprites of
        // their own that place nothing; its sprites keep their look under
        // the names before. Every other class is kept.
        let base = Movie::parse(&keys).unwrap();
        let mut live = 0;
        for (id, class) in base.classes().unwrap() {
            if classes.contains(&(id, class)) {
                assert!(!class.starts_with(ICON_CLASS) || exported.iter().all(|look| {
                    super::icon_number(class).is_none_or(|n| look.numbers & (1 << n) == 0)
                }), "{class:?}");
                continue;
            }
            let number = super::icon_number(class).unwrap();
            assert!(classes.contains(&(id, super::before_class(number).as_slice())));
            let (now, _) = classes.iter().find(|(_, name)| *name == class).unwrap();
            assert_ne!(*now, id);
            assert!(sprites.iter().find(|s| s.id == *now).unwrap().placements.is_empty());
            live += 1;
        }
        assert!(live >= 20, "{live}");
        assert_eq!(exported.iter().map(|look| look.style).collect::<Vec<_>>(), [None, Some(Style::KeyCaps)]);
    }

    #[test]
    fn the_title_keeps_its_own_classes_unless_live_symbols_are_asked_for() {
        use larp_formats::gfx::Movie;

        use super::playstation::tests::title_like;
        use super::{Style, with_alternates};

        let own = title_like();
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];
        if !with_live_symbols(None) {
            return;
        }
        let (combined, _) = with_alternates(&keys, &looks, &[]).unwrap();
        let classes = Movie::parse(&combined).unwrap().classes().unwrap();
        for (id, class) in Movie::parse(&keys).unwrap().classes().unwrap() {
            assert!(classes.contains(&(id, class)));
        }
        assert_eq!(super::live_symbol_count(), 0);
    }

}
