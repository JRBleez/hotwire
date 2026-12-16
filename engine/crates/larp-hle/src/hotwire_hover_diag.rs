// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mouselook`.
//
// Diagnostics for hover-to-select on the title's menus (`ui_screens_before`): what the
// hook saw when the pointer moved on a menu, logged at most once a second and 80 times
// a session, so a menu whose items don't follow the pointer can be traced to the step
// that fails: the hook not running, no screen taking input, no item under the pointer,
// or an item found but the title not taking it.

use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// Times the menus' focus hook ran with a menu up.
pub(super) static MENU_CALLS: AtomicU64 = AtomicU64::new(0);
/// Times it ran at all (gameplay included).
pub(super) static ALL_CALLS: AtomicU64 = AtomicU64::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static LAST_US: AtomicU64 = AtomicU64::new(0);
const MAX_LINES: u32 = 80;

#[derive(Default)]
pub(super) struct Trace {
    pub point: [f32; 2],
    pub screens: String,
    pub nodes: u32,
    pub focusable: u32,
    pub lists: u32,
    pub list_hits: u32,
    pub bounded: u32,
    pub rects: String,
    pub result: &'static str,
}

static TRACE: Mutex<Option<Trace>> = Mutex::new(None);

fn now_us() -> u64 {
    super::now_us()
}

/// Starts a trace for this hover if a line is due (else the hook runs untraced).
pub(super) fn begin(nx: f32, ny: f32) -> bool {
    if LOGGED.load(Relaxed) >= MAX_LINES {
        return false;
    }
    let now = now_us();
    let last = LAST_US.load(Relaxed);
    if last != 0 && now.saturating_sub(last) < 1_000_000 {
        return false;
    }
    LAST_US.store(now, Relaxed);
    *TRACE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Trace { point: [nx, ny], ..Default::default() });
    true
}

/// Adds to the trace, if one is running.
pub(super) fn with(f: impl FnOnce(&mut Trace)) {
    if let Some(t) = TRACE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        f(t);
    }
}

pub(super) fn screen(i: usize, kind: u8, active: bool, visible: Option<bool>, bounds: Option<[f32; 4]>) {
    with(|t| {
        let _ = write!(t.screens, "[{i} kind={kind} input={active}");
        if let Some(v) = visible {
            let _ = write!(t.screens, " visible={v}");
        }
        if let Some([x, y, w, h]) = bounds {
            let _ = write!(t.screens, " root=({x:.3},{y:.3},{w:.3},{h:.3})");
        }
        t.screens.push(']');
    });
}

pub(super) fn rect(bounds: Option<[f32; 4]>) {
    with(|t| {
        if let Some([x, y, w, h]) = bounds {
            t.bounded += 1;
            if t.bounded <= 6 {
                let _ = write!(t.rects, "({x:.3},{y:.3},{w:.3},{h:.3})");
            }
        }
    });
}

/// Ends the trace and logs it.
pub(super) fn end(result: &'static str) {
    let Some(t) = TRACE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    LOGGED.fetch_add(1, Relaxed);
    let screen = super::menu_or_paused().unwrap_or("?");
    tracing::info!(
        screen,
        result = if t.result.is_empty() { result } else { t.result },
        cursor = %format!("{:.3},{:.3}", t.point[0], t.point[1]),
        screens = %t.screens,
        nodes = t.nodes,
        focusable = t.focusable,
        lists = t.lists,
        list_hits = t.list_hits,
        bounded = t.bounded,
        rects = %t.rects,
        "hotwire: menu hover"
    );
}

/// Logs once per screen that the pointer moved on a menu but the focus hook never ran.
pub(crate) fn note_hook_silent(screen: &str) {
    static LAST: Mutex<Option<String>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_deref() != Some(screen) && LOGGED.fetch_add(1, Relaxed) < MAX_LINES {
        *last = Some(screen.to_owned());
        tracing::info!(screen, "hotwire: menu hover: the pointer moved but the menus' focus hook isn't running here");
    }
}

pub(crate) fn all_calls() -> u64 {
    ALL_CALLS.load(Relaxed)
}

pub(crate) fn menu_calls() -> u64 {
    MENU_CALLS.load(Relaxed)
}
