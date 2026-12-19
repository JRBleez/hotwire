//! Hotwire: the small F9 counter, LarpCity's one-line frame-rate panel (the rate, the frame time
//! and the 1 % low), painted with Windows' own fonts and blended over the output with its own
//! see-through background. It is the F9 "simple" size (`perf`): F9 goes Off -> this -> the full
//! panel -> Off.
//!
//! Ported from LarpCity (github.com/larpcity/larp, GPL-3.0-or-later): `overlay/painted.rs`,
//! `painted/*` and the overlay's blend pass. Hotwire's own part is the look: the counter sits
//! anywhere on the screen (`counter_x` / `counter_y`, how far across and down, 0 to 100 %), and
//! its background (`counter_background`, `counter_opacity`), colours of the numbers, labels and
//! dividers (`counter_text`, `counter_labels`, `counter_dividers`), size
//! (`counter_size`) and the frame time and 1 % low (`counter_detail`) are settings of the F10
//! menu and the launcher (`larp_game::settings`, `Target::Counter`), applied at once.
//!
//! The frame thread only records frame times ([`frame`]); a thread of its own paints the line
//! twice a second into a picture; each present while it shows blends the picture over the back
//! buffer ([`record`]). Hidden, the present reads one flag here.

mod blend;
mod canvas;
mod small;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

/// How often the line is painted anew.
const EVERY: Duration = Duration::from_millis(500);
/// What the 1 % low is of.
const MINUTE_MS: f64 = 60_000.0;
/// After the counter opens, frames are not counted for this long (the first frames after a load
/// or a switch are not the game's usual ones).
const WARM_MS: f64 = 2000.0;
/// The shortest while a rate is figured over.
const MIN_RATE_MS: f64 = 100.0;
/// The screen shows this many times the title's frames, or more, while frame generation runs.
const GENERATED_ABOVE: f64 = 1.3;

/* ------------------------------------------------------------------ the look */

/// One of the counter's settings (`larp_game::settings` `Counter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// How far across the screen, 0 (left edge) to 100 % (right edge).
    X,
    /// How far down the screen, 0 (top) to 100 % (bottom).
    Y,
    /// How solid the background is, 0 to 100 %.
    Opacity,
    /// The background's colour, an index into [`BACKGROUNDS`].
    Background,
    /// The numbers' colour, an index into [`COLOURS`].
    Text,
    /// The labels' colour (FPS, FG, ms, 1%), an index into [`COLOURS`].
    Labels,
    /// The dividers' colour (the `|` between the parts), an index into [`COLOURS`].
    Dividers,
    /// The size, 50 to 200 %.
    Size,
    /// The frame time and the 1 % low after the rate: 0 hidden, 1 shown.
    Detail,
}

/// The defaults: near the top left corner, half see-through black, white numbers, grey labels and
/// dark grey dividers, normal size, with the frame time and the 1 % low.
const DEFAULT_X: u8 = 1;
const DEFAULT_Y: u8 = 1;
const DEFAULT_OPACITY: u8 = 50;
const DEFAULT_SIZE: u8 = 100;
const DEFAULT_TEXT: u8 = 0;
const DEFAULT_LABELS: u8 = 8;
const DEFAULT_DIVIDERS: u8 = 11;

static X: AtomicU8 = AtomicU8::new(DEFAULT_X);
static Y: AtomicU8 = AtomicU8::new(DEFAULT_Y);
static OPACITY: AtomicU8 = AtomicU8::new(DEFAULT_OPACITY);
static BACKGROUND: AtomicU8 = AtomicU8::new(0);
static TEXT: AtomicU8 = AtomicU8::new(DEFAULT_TEXT);
static LABELS: AtomicU8 = AtomicU8::new(DEFAULT_LABELS);
static DIVIDERS: AtomicU8 = AtomicU8::new(DEFAULT_DIVIDERS);
static SIZE: AtomicU8 = AtomicU8::new(DEFAULT_SIZE);
static DETAIL: AtomicBool = AtomicBool::new(true);

/// The backgrounds, in the order of the setting's choices: each at its corners (top left, top
/// right, bottom left, bottom right), a little lighter at the top right (LarpCity's look).
pub const BACKGROUNDS: [[[f32; 3]; 4]; 10] = [
    // black
    [[0.0, 0.0, 0.0], [22.0, 22.0, 26.0], [0.0, 0.0, 0.0], [8.0, 8.0, 10.0]],
    // graphite
    [[38.0, 40.0, 44.0], [62.0, 65.0, 70.0], [30.0, 32.0, 35.0], [44.0, 46.0, 50.0]],
    // red (Hotwire)
    [[70.0, 10.0, 12.0], [120.0, 24.0, 28.0], [52.0, 8.0, 10.0], [82.0, 14.0, 16.0]],
    // navy
    [[14.0, 24.0, 58.0], [32.0, 52.0, 104.0], [10.0, 18.0, 44.0], [18.0, 30.0, 70.0]],
    // plum
    [[90.0, 46.0, 99.0], [146.0, 77.0, 138.0], [69.0, 36.0, 86.0], [91.0, 37.0, 101.0]],
    // forest
    [[16.0, 52.0, 30.0], [34.0, 90.0, 52.0], [12.0, 40.0, 22.0], [20.0, 58.0, 34.0]],
    // wine
    [[76.0, 14.0, 30.0], [124.0, 30.0, 52.0], [58.0, 10.0, 22.0], [86.0, 18.0, 34.0]],
    // violet
    [[52.0, 26.0, 96.0], [90.0, 52.0, 150.0], [40.0, 18.0, 76.0], [60.0, 30.0, 106.0]],
    // midnight
    [[10.0, 12.0, 30.0], [26.0, 30.0, 64.0], [6.0, 8.0, 22.0], [14.0, 16.0, 38.0]],
    // white
    [[236.0, 236.0, 238.0], [255.0, 255.0, 255.0], [224.0, 224.0, 228.0], [240.0, 240.0, 242.0]],
];

/// The text colours, in the order of the settings' choices (numbers, labels and dividers each
/// pick one; new colours go at the end so saved choices keep their colour).
pub const COLOURS: [[u8; 3]; 12] = [
    [255, 255, 255], // white
    [229, 56, 59],   // red (Hotwire)
    [90, 220, 255],  // cyan
    [255, 214, 10],  // yellow
    [80, 230, 120],  // green
    [253, 116, 175], // pink
    [255, 140, 40],  // orange
    [12, 12, 14],    // black
    [190, 190, 198], // grey
    [168, 85, 247],  // purple
    [59, 130, 246],  // blue
    [110, 110, 120], // dark grey
];

/// Sets one of the counter's settings (`None`: back to its default), from the next paint on.
pub fn set(setting: Setting, value: Option<f64>) {
    let percent = |v: Option<f64>, default: u8, lo: f64, hi: f64| v.map_or(default, |v| (v * 100.0).round().clamp(lo, hi) as u8);
    let index = |v: Option<f64>, count: usize| v.map_or(0, |v| (v.round().max(0.0) as usize).min(count - 1) as u8);
    let colour = |v: Option<f64>, default: u8| v.map_or(default, |v| (v.round().max(0.0) as usize).min(COLOURS.len() - 1) as u8);
    match setting {
        Setting::X => X.store(percent(value, DEFAULT_X, 0.0, 100.0), Ordering::Relaxed),
        Setting::Y => Y.store(percent(value, DEFAULT_Y, 0.0, 100.0), Ordering::Relaxed),
        Setting::Opacity => OPACITY.store(percent(value, DEFAULT_OPACITY, 0.0, 100.0), Ordering::Relaxed),
        Setting::Background => BACKGROUND.store(index(value, BACKGROUNDS.len()), Ordering::Relaxed),
        Setting::Text => TEXT.store(colour(value, DEFAULT_TEXT), Ordering::Relaxed),
        Setting::Labels => LABELS.store(colour(value, DEFAULT_LABELS), Ordering::Relaxed),
        Setting::Dividers => DIVIDERS.store(colour(value, DEFAULT_DIVIDERS), Ordering::Relaxed),
        Setting::Size => SIZE.store(percent(value, DEFAULT_SIZE, 50.0, 200.0), Ordering::Relaxed),
        Setting::Detail => DETAIL.store(value.is_none_or(|v| v >= 0.5), Ordering::Relaxed),
    }
    REPAINT.store(true, Ordering::Relaxed);
}

/// Where a picture `panel` big goes on an output `output` big, `x` and `y` percent across and
/// down the room left beside it: always whole on the screen.
fn place((w, h): (u32, u32), (width, height): (u32, u32), x: u8, y: u8) -> (u32, u32) {
    let along = |room: u32, percent: u8| (u64::from(room) * u64::from(percent.min(100)) / 100) as u32;
    (along(width.saturating_sub(w), x), along(height.saturating_sub(h), y))
}

/* ------------------------------------------------------------------ frames */

/// The figures a line is drawn from, taken every half second.
#[derive(Clone)]
struct Snapshot {
    /// The title's frame rate, its frame time and the 1 % low's rate.
    fps: f64,
    frame_ms: f64,
    low1_fps: f64,
    /// Frame generation runs, and the frames a second the screen shows with it.
    generated: bool,
    screen_fps: f64,
    /// Whether enough frames count for the 1 % low.
    counted: bool,
    height: u32,
}

/// Whether the counter is the F9 size now.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// A setting changed: paint at the next frame rather than at the half second.
static REPAINT: AtomicBool = AtomicBool::new(false);
/// The output's size the counter was last drawn on, as `width << 32 | height` (0: not yet).
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The frames recorded while the counter shows.
struct Recorder {
    start: Instant,
    /// The last minute's counted frames: when each ended (ms since `start`) and its time.
    minute: VecDeque<(f64, f32)>,
    /// The presents' count and the time at the last paint, and the title's frames since.
    counts: (u64, f64, u32),
    last_paint: f64,
    last_frame: Option<Instant>,
    to_paint: Sender<Snapshot>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// F9 (or the start) made the counter the panel's size (`true`), or another size (`false`).
pub(super) fn sized(active: bool) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    ACTIVE.store(active, Ordering::Release);
    if !active {
        *held = None;
        HAS_PICTURE.store(false, Ordering::Release);
        *PICTURE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *UPLOAD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Whether the counter has a picture to draw.
pub(super) fn shown() -> bool {
    ACTIVE.load(Ordering::Acquire) && HAS_PICTURE.load(Ordering::Acquire)
}

/// One of the title's frames reached the host's present, with `presents` swap chain presents
/// made so far (frame generation's included).
pub(super) fn frame(presents: u64) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    // Read again under the lock that hiding takes: a present that read the size before F9
    // turned the counter off must not make a record (and a thread) anew.
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let r = held.get_or_insert_with(|| Recorder {
        start: Instant::now(),
        minute: VecDeque::new(),
        counts: (presents, 0.0, 0),
        last_paint: -1e9,
        last_frame: None,
        to_paint: painter(),
    });
    let at = Instant::now();
    let now = at.duration_since(r.start).as_secs_f64() * 1000.0;
    let ms = r.last_frame.replace(at).map_or(0.0, |last| at.duration_since(last).as_secs_f32() * 1000.0);
    r.counts.2 += 1;
    if ms > 0.0 && now >= WARM_MS {
        r.minute.push_back((now, ms));
        while r.minute.front().is_some_and(|f| now - f.0 > MINUTE_MS) {
            r.minute.pop_front();
        }
    }
    let due = now - r.last_paint >= EVERY.as_secs_f64() * 1000.0 || REPAINT.load(Ordering::Relaxed);
    // (Not at the first frames: a rate over a few milliseconds is not one.)
    if !due || now - r.counts.1 < MIN_RATE_MS {
        return;
    }
    REPAINT.store(false, Ordering::Relaxed);
    r.last_paint = now;
    let snapshot = r.snapshot(now, presents);
    let _ = r.to_paint.send(snapshot);
}

impl Recorder {
    fn snapshot(&mut self, now: f64, presents: u64) -> Snapshot {
        let (presents0, at0, frames) = self.counts;
        let secs = ((now - at0) / 1000.0).max(0.001);
        let title = f64::from(frames) / secs;
        let screen = presents.saturating_sub(presents0) as f64 / secs;
        self.counts = (presents, now, 0);
        let lows = super::perf::frame_lows(self.minute.iter().map(|f| f.1));
        Snapshot {
            fps: title,
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            low1_fps: lows.map_or(0.0, |l| 1000.0 / f64::from(l.one_percent_ms)),
            generated: title > 0.0 && screen >= title * GENERATED_ABOVE,
            screen_fps: screen,
            counted: lows.is_some(),
            height: output().1,
        }
    }
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

/* ------------------------------------------------------------------ painting */

/// A painted picture: its size, straight-alpha RGBA pixels, and the output height it is for.
struct Picture {
    w: u32,
    h: u32,
    px: Vec<[u8; 4]>,
    for_height: u32,
}

static PICTURE: Mutex<Option<Arc<Picture>>> = Mutex::new(None);
static HAS_PICTURE: AtomicBool = AtomicBool::new(false);

/// Starts the painting thread; it ends when the recorder (the sender) goes.
fn painter() -> Sender<Snapshot> {
    let (to, from) = std::sync::mpsc::channel::<Snapshot>();
    let _ = std::thread::Builder::new().name("hotwire-f9-counter".into()).spawn(move || paint_loop(from));
    to
}

fn paint_loop(from: Receiver<Snapshot>) {
    while let Ok(mut s) = from.recv() {
        // Only the newest.
        while let Ok(newer) = from.try_recv() {
            s = newer;
        }
        if !ACTIVE.load(Ordering::Acquire) {
            continue;
        }
        let pick = |c: &AtomicU8| COLOURS[usize::from(c.load(Ordering::Relaxed)).min(COLOURS.len() - 1)];
        let style = small::Style {
            size: f32::from(SIZE.load(Ordering::Relaxed)) / 100.0,
            detail: DETAIL.load(Ordering::Relaxed),
            figures: pick(&TEXT),
            labels: pick(&LABELS),
            dividers: pick(&DIVIDERS),
        };
        let mut canvas = small::paint(&s, s.height, &style);
        let background = BACKGROUNDS[usize::from(BACKGROUND.load(Ordering::Relaxed)).min(BACKGROUNDS.len() - 1)];
        shade(&mut canvas.px, canvas.w, background, f32::from(OPACITY.load(Ordering::Relaxed)) / 100.0);
        let picture = Arc::new(Picture { w: canvas.w, h: canvas.h, px: straight(&canvas.px), for_height: s.height });
        // Under the record's lock, which a change of size takes: a picture made as the counter
        // is hidden is not shown after.
        let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
        if held.is_some() && ACTIVE.load(Ordering::Acquire) {
            *PICTURE.lock().unwrap_or_else(|e| e.into_inner()) = Some(picture);
            HAS_PICTURE.store(true, Ordering::Release);
        }
    }
}

/// The background's colour gradient `colour` at `strength` (0 to 1) under a premultiplied
/// picture `w` wide.
fn shade(px: &mut [u8], w: u32, colour: [[f32; 3]; 4], strength: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.0 || w == 0 {
        return;
    }
    let rows = px.len() / (w as usize * 4);
    for (y, row) in px.chunks_exact_mut((w * 4) as usize).enumerate() {
        let fy = y as f32 / rows.max(2).saturating_sub(1) as f32;
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let fx = x as f32 / w.max(2).saturating_sub(1) as f32;
            let a = f32::from(p[3]) / 255.0;
            let under = s * (1.0 - a);
            for i in 0..3 {
                let top = colour[0][i] + (colour[1][i] - colour[0][i]) * fx;
                let bottom = colour[2][i] + (colour[3][i] - colour[2][i]) * fx;
                let at = top + (bottom - top) * fy;
                p[i] = (f32::from(p[i]) + under * at).round().min(255.0) as u8;
            }
            p[3] = ((a + under) * 255.0).round().min(255.0) as u8;
        }
    }
}

/// Premultiplied RGBA bytes as straight-alpha pixels.
fn straight(px: &[u8]) -> Vec<[u8; 4]> {
    px.chunks_exact(4)
        .map(|p| {
            let a = p[3];
            if a == 0 {
                [0, 0, 0, 0]
            } else {
                let un = |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                [un(p[0]), un(p[1]), un(p[2]), a]
            }
        })
        .collect()
}

/* ------------------------------------------------------------------ drawing */

/// The picture in an upload buffer the blend pass reads: a new buffer for each new picture (the
/// one before lives on with the lists that read it).
struct Upload {
    picture: Arc<Picture>,
    buffer: ID3D12Resource,
}

static UPLOAD: Mutex<Option<Upload>> = Mutex::new(None);

/// Records into `list` the counter blended over `back` (a render target, left so; `width` x
/// `height` of `format`). Returns the buffer read, which the caller keeps until the list has run.
pub(super) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    width: u32,
    height: u32,
) -> Option<ID3D12Resource> {
    if !shown() {
        return None;
    }
    OUTPUT.store((u64::from(width) << 32) | u64::from(height), Ordering::Relaxed);
    let picture = PICTURE.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    // Painted for another output height (a resize): wait for the next paint.
    if picture.for_height != height || picture.w == 0 || picture.h == 0 || picture.w > width || picture.h > height {
        return None;
    }
    let pitch = picture.w * 4;
    let mut upload = UPLOAD.lock().unwrap_or_else(|e| e.into_inner());
    if upload.as_ref().is_none_or(|u| !Arc::ptr_eq(&u.picture, &picture)) {
        let bytes = u64::from(pitch) * u64::from(picture.h);
        let (buffer, data) = host.upload_buffer(crate::hostmem::Pool::Upload, bytes)?;
        // SAFETY: the new mapped buffer holds `bytes` bytes; the picture holds w x h pixels of
        // four bytes, as many.
        unsafe { std::ptr::copy_nonoverlapping(picture.px.as_ptr().cast::<u8>(), data, bytes as usize) };
        *upload = Some(Upload { picture: picture.clone(), buffer });
    }
    let buffer = upload.as_ref()?.buffer.clone();
    drop(upload);
    let at = place((picture.w, picture.h), (width, height), X.load(Ordering::Relaxed), Y.load(Ordering::Relaxed));
    blend::draw(host, list, back, format, (width, height), &buffer, pitch, at, (picture.w, picture.h)).then_some(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counter_stays_whole_on_the_screen_wherever_it_is_put() {
        let panel = (300, 40);
        let screen = (1920, 1080);
        assert_eq!(place(panel, screen, 0, 0), (0, 0));
        assert_eq!(place(panel, screen, 100, 100), (1620, 1040));
        assert_eq!(place(panel, screen, 50, 50), (810, 520));
        // A value past 100 % is the edge, and a panel larger than the screen sits at 0.
        assert_eq!(place(panel, screen, 250, 100), (1620, 1040));
        assert_eq!(place((2000, 2000), screen, 50, 50), (0, 0));
    }

    #[test]
    fn settings_clamp_to_their_ranges_and_none_is_the_default() {
        set(Setting::Size, Some(5.0));
        assert_eq!(SIZE.load(Ordering::Relaxed), 200);
        set(Setting::Size, Some(0.1));
        assert_eq!(SIZE.load(Ordering::Relaxed), 50);
        set(Setting::Size, None);
        assert_eq!(SIZE.load(Ordering::Relaxed), DEFAULT_SIZE);
        set(Setting::Background, Some(99.0));
        assert_eq!(usize::from(BACKGROUND.load(Ordering::Relaxed)), BACKGROUNDS.len() - 1);
        set(Setting::Background, None);
        assert_eq!(BACKGROUND.load(Ordering::Relaxed), 0);
        set(Setting::Detail, Some(0.0));
        assert!(!DETAIL.load(Ordering::Relaxed));
        set(Setting::Detail, None);
        assert!(DETAIL.load(Ordering::Relaxed));
        set(Setting::Dividers, Some(1.0));
        assert_eq!(DIVIDERS.load(Ordering::Relaxed), 1);
        set(Setting::Dividers, None);
        assert_eq!(DIVIDERS.load(Ordering::Relaxed), DEFAULT_DIVIDERS);
        assert_eq!(COLOURS[usize::from(DEFAULT_LABELS)], [190, 190, 198]);
    }

    #[test]
    fn a_full_background_is_solid_and_none_leaves_the_picture_clear() {
        let black = BACKGROUNDS[0];
        let mut px = vec![0u8; 2 * 2 * 4];
        shade(&mut px, 2, black, 1.0);
        assert!(px.chunks_exact(4).all(|p| p[3] == 255));
        let mut clear = vec![0u8; 2 * 2 * 4];
        shade(&mut clear, 2, black, 0.0);
        assert!(clear.iter().all(|&b| b == 0));
        assert_eq!(straight(&[128, 64, 0, 128]), vec![[255, 128, 0, 128]]);
    }
}
