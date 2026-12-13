// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mouselook`.
//
// Whether the mouse is over the map's side list (missions, waypoints, ammunition,
// Pay 'n' Spray...), so Hotwire's pointer shows there and nowhere else on the map
// (`modules/gameinput/hotwire_cursor.rs`). It looks only: it never moves the map's
// or the list's selection.
//
// It walks the same focus trees as VODKA's menu hover (`walk_focus`): a list item
// under the cursor, or a small focusable widget (not the map itself, which covers
// the screen), counts. If the list isn't reachable this way the answer stays "no",
// which only means no pointer on the map, never a broken map.

use std::sync::atomic::{AtomicBool, Ordering};

use super::{BASE, Hover, Regs, mm, ptr_ok, top_root_widget, walk_focus, widget_bounds, widget_from_holder, widget_visible};

/// A widget smaller than this share of the screen is part of the side list, not the map.
const SMALL_WIDGET: f32 = 0.15;

static OVER_LIST: AtomicBool = AtomicBool::new(false);

/// The mouse is over the map's side list.
pub fn pointer_over_list() -> bool {
    OVER_LIST.load(Ordering::Relaxed)
}

/// Not on the map.
pub(super) fn clear() {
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
                walk_focus(base, kind == 1, obj, obj, px, py, 0, &mut best);
            }
            match best {
                Some((_, Hover::ListItem { .. })) => (true, "list item", 0.0),
                Some((area, Hover::Widget { .. })) if screen_area > 0.0 => {
                    let share = area / screen_area;
                    (share < SMALL_WIDGET, "widget", share)
                }
                _ => (false, "nothing", 0.0),
            }
        }
    });
    let (over, what, share) = found.unwrap_or((false, "failed", 0.0));
    set(over, what, share);
}
