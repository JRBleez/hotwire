// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mouselook`.
//
// Whether the mouse is over the map's side list (missions, waypoints, ammunition,
// Pay 'n' Spray...), so Hotwire's pointer shows there and nowhere else on the map
// (`modules/gameinput/hotwire_cursor.rs`), and the item under the mouse is selected,
// as VODKA does on the pause menu (a click is then A, the wheel scrolls the list).
// The places come from the game's own widgets, so the text size and each category's
// layout don't matter.
//
// It walks the same focus trees as VODKA's menu hover (`walk_focus`): a list item
// under the cursor, or a small focusable widget (not the map itself, which covers
// the screen), counts. If the list isn't reachable this way the answer stays "no",
// which only means no pointer on the map, never a broken map.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use super::{
    BASE, FWUI_CTRL_PROCESS_FOCUS, FWUI_CTRL_SET_TARGET, FWUI_MGR_PROCESS_FOCUS, FWUI_MGR_SET_TARGET, HitTarget, Hover, Regs,
    mm, ptr_ok, top_root_widget, walk_focus, widget_bounds, widget_from_holder, widget_visible,
};

/// A widget smaller than this share of the screen is part of the side list, not the map.
const SMALL_WIDGET: f32 = 0.15;

static OVER_LIST: AtomicBool = AtomicBool::new(false);

/// The box of the list last under the pointer (screen units, padded): between its items
/// (the strip's icons are 16 px apart, the side list's rows touch) the pointer stays the
/// list's, so the map's cursor doesn't come back for a moment in each gap.
static LIST_BOX: std::sync::Mutex<Option<[f32; 4]>> = std::sync::Mutex::new(None);

/// Padding around a list's box that still counts as on it.
const LIST_PAD: f32 = 12.0;

fn list_box() -> std::sync::MutexGuard<'static, Option<[f32; 4]>> {
    LIST_BOX.lock().unwrap_or_else(|e| e.into_inner())
}

/// The mouse is over the map's side list.
pub fn pointer_over_list() -> bool {
    OVER_LIST.load(Ordering::Relaxed)
}

/// The list and item the pointer was last on (to log each change), and lines logged.
static LAST_ITEM: AtomicU64 = AtomicU64::new(0);
static ITEM_LINES: AtomicU32 = AtomicU32::new(0);

/// The map's own cursor let go because the pointer is on the strip or the list.
pub(super) fn note_cursor_let_go() {
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) < 20 {
        tracing::info!("hotwire cursor: the map's cursor lets go while the pointer is on the map's lists");
    }
}

/// Logs the item under the pointer when it changes (the icon strip and the side list
/// are different lists), at most 200 lines.
fn note_item(list: u64, id0: i32) {
    let key = (list << 16) ^ (id0 as u32 as u64);
    if LAST_ITEM.swap(key, Ordering::Relaxed) != key && ITEM_LINES.fetch_add(1, Ordering::Relaxed) < 200 {
        tracing::info!(list = format_args!("{list:x}"), item = id0, "hotwire cursor: pointer on a map list item");
    }
}

/// Not on the map.
pub(super) fn clear() {
    *list_box() = None;
    if OVER_LIST.swap(false, Ordering::Relaxed) {
        tracing::debug!("hotwire cursor: map closed");
    }
}

fn set(over: bool, what: &'static str, share: f32) {
    if OVER_LIST.swap(over, Ordering::Relaxed) != over {
        tracing::info!(over, what, share, "hotwire cursor: mouse over the map's side list");
    }
}

/// The title's screens on the map (`ui_screens_before`'s registers): looks under the
/// cursor when it moved.
///
/// # Safety
/// `regs` the screens hook's saved registers.
pub(super) unsafe fn screens(regs: *mut Regs) {
    let Some([nx, ny]) = mm::take_hover_if_moved() else { return };
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &*regs };
    let count = regs.rcx as u32 as usize;
    let screens = regs.rdx;
    if base == 0 || !(1..=64).contains(&count) || !ptr_ok(screens) {
        set(false, "no screens", 0.0);
        return;
    }
    let found = std::panic::catch_unwind(|| {
        // SAFETY: as VODKA's menu hover: the screens' live focus objects, checked as
        // read; every function called had its prologue checked at install.
        unsafe {
            let mut best = None;
            let mut screen_area = 0.0f32;
            let mut point = None;
            for i in 0..count {
                let wrapper = ((screens + (i * 8) as u64) as *const u64).read_unaligned();
                if !ptr_ok(wrapper) {
                    continue;
                }
                let kind = ((wrapper + 8) as *const u8).read();
                let obj = (wrapper as *const u64).read_unaligned();
                if kind > 1 || !super::focus_input_active(obj) {
                    continue;
                }
                let Some(root_w) = widget_from_holder(((obj + 0x30) as *const u64).read_unaligned()) else { continue };
                if !widget_visible(root_w) {
                    continue;
                }
                let (px, py) = match widget_bounds(base, top_root_widget(root_w)) {
                    Some([rx, ry, rw, rh]) => {
                        screen_area = screen_area.max(rw * rh);
                        (rx + nx * rw, ry + ny * rh)
                    }
                    None => (nx, ny),
                };
                point = Some((px, py));
                walk_focus(base, kind == 1, obj, obj, px, py, 0, &mut best);
            }
            let found = match best {
                Some((_, Hover::ListItem { list_widget, .. })) => {
                    *list_box() = widget_bounds(base, list_widget)
                        .map(|[x, y, w, h]| [x - LIST_PAD, y - LIST_PAD, w + 2.0 * LIST_PAD, h + 2.0 * LIST_PAD]);
                    (true, "list item", 0.0)
                }
                // Hotwire: between a list's items, still on the list (nothing new selected).
                _ if point.is_some_and(|(px, py)| {
                    list_box().is_some_and(|[x, y, w, h]| px >= x && px <= x + w && py >= y && py <= y + h)
                }) =>
                {
                    return (true, "between items", 0.0);
                }
                Some((area, Hover::Widget { .. })) if screen_area > 0.0 => {
                    let share = area / screen_area;
                    (share < SMALL_WIDGET, "widget", share)
                }
                _ => {
                    *list_box() = None;
                    (false, "nothing", 0.0)
                }
            };
            if found.0
                && let Some((_, hover)) = best
            {
                if let Hover::ListItem { list, id0, .. } = hover {
                    note_item(list, id0);
                }
                select(base, hover);
            }
            found
        }
    });
    let (over, what, share) = found.unwrap_or((false, "failed", 0.0));
    set(over, what, share);
}

/// Selects the hovered item, as VODKA's menu hover does (`ui_screens_before`).
///
/// # Safety
/// `hover` found this frame in the screens' live focus trees; the functions' prologues
/// were checked at install.
unsafe fn select(base: usize, hover: Hover) {
    // SAFETY: as above.
    unsafe {
        let set_target = |mgr: bool, root: u64, widget: u64| {
            let (at, how) = if mgr { (FWUI_MGR_SET_TARGET, 2) } else { (FWUI_CTRL_SET_TARGET, 3) };
            let f: unsafe extern "C" fn(u64, *const HitTarget, u32) = std::mem::transmute(base + at);
            let target = HitTarget::widget(widget);
            f(root, &target, how);
        };
        match hover {
            Hover::Widget { mgr, root, widget } => set_target(mgr, root, widget),
            Hover::ListItem { mgr, root, list, list_widget, id0 } => {
                if list != root {
                    set_target(mgr, root, list_widget);
                }
                let (current, wanted, how, process) =
                    if mgr { (0x190, 0x178, 2, FWUI_MGR_PROCESS_FOCUS) } else { (0x19c, 0x180, 3, FWUI_CTRL_PROCESS_FOCUS) };
                if ((list + current) as *const i32).read_unaligned() != id0 {
                    ((list + wanted) as *mut u32).write_unaligned(id0 as u32);
                    ((list + wanted + 4) as *mut u32).write_unaligned(u32::MAX);
                    let f: unsafe extern "C" fn(u64, u32, u8) = std::mem::transmute(base + process);
                    f(list, how, 1);
                }
            }
        }
    }
}
