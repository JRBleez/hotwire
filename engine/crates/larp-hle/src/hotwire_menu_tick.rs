// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mouselook`.
//
// Hover-to-select every frame. VODKA runs its hover walk from the title's screens loop
// (`UI_SCREENS_LOOP`), but that loop only runs when the screen stack changes: one UI
// message handler (`SCREEN_MSG`, a method of the screen-stack manager) calls it to hand
// focus to the screens on top. So on the pause menu and the map the walk never ran.
//
// Here the manager is caught as `this` when that handler runs, then every frame, from
// the title's input update (`native_actions`, the thread the menus navigate on), its
// top layer's screens go to the same walk the screens loop would have given them.
//
// Layout (this build): manager vtable `MGR_VTABLE`; the stack's count at +0x5c and
// layers at +0x60 (the top is the last, as `0x583f380` reads it); a layer's screen
// count at +0x2c and screens at +0x30 (as `0x583fe00` passes them to the loop).
//
// Off with `HOTWIRE_MENU_HOVER=0`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{UiMode, focus_input_active, ptr_ok, ui_mode, ui_screens_before};
use larp_loader::callhook::Regs;

/// The screen stack manager's UI message handler (vtable slot 4).
const SCREEN_MSG: usize = 0x0583_f9b0;
const SCREEN_MSG_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
/// The screen stack manager's vtable.
const MGR_VTABLE: usize = 0x0619_e180;

/// The managers seen (there can be a few), newest first.
static MGRS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static BASE: AtomicU64 = AtomicU64::new(0);
static LOGGED: AtomicBool = AtomicBool::new(false);

fn enabled() -> bool {
    !matches!(std::env::var("HOTWIRE_MENU_HOVER").as_deref(), Ok("0") | Ok("off") | Ok("false"))
}

/// Hooks the handler that hands over the manager. After `mouselook`'s own install.
pub(super) fn install(base: usize) {
    if !enabled() {
        tracing::info!("hotwire: menu hover every frame is off (HOTWIRE_MENU_HOVER=0)");
        return;
    }
    BASE.store(base as u64, Ordering::Release);
    // SAFETY: the title's mapped code, checked against its prologue.
    match unsafe { larp_loader::callhook::hook_entry(base + SCREEN_MSG, &SCREEN_MSG_PROLOGUE, screen_msg) } {
        Ok(()) => tracing::info!("hotwire: menu hover every frame: screen stack hooked"),
        Err(e) => {
            BASE.store(0, Ordering::Release);
            tracing::warn!("hotwire: menu hover every frame: not hooked ({e})");
        }
    }
}

fn is_mgr(base: u64, at: u64) -> bool {
    // SAFETY: an aligned, plausible address (checked first) the title gave us.
    ptr_ok(at) && unsafe { (at as *const u64).read_unaligned() } == base + MGR_VTABLE as u64
}

unsafe extern "C" fn screen_msg(regs: *mut Regs) {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: `callhook`'s saved registers.
    let mgr = unsafe { (*regs).rcx };
    if base == 0 || !is_mgr(base, mgr) || MGRS.iter().any(|m| m.load(Ordering::Relaxed) == mgr) {
        return;
    }
    // Newest first, the oldest drops off.
    for i in (1..MGRS.len()).rev() {
        MGRS[i].store(MGRS[i - 1].load(Ordering::Relaxed), Ordering::Relaxed);
    }
    MGRS[0].store(mgr, Ordering::Release);
    tracing::info!(mgr = %format!("{mgr:#x}"), "hotwire: menu hover every frame: screen stack found");
}

/// The top layer's (screen count, screens) of a manager, if one of its screens takes input.
unsafe fn top_layer(mgr: u64) -> Option<(u32, u64)> {
    // SAFETY (all reads): addresses checked plausible first; the manager is long-lived.
    unsafe {
        let count = ((mgr + 0x5c) as *const u32).read_unaligned();
        let layers = ((mgr + 0x60) as *const u64).read_unaligned();
        if !(1..=64).contains(&count) || !ptr_ok(layers) {
            return None;
        }
        let layer = ((layers + (count as u64 - 1) * 8) as *const u64).read_unaligned();
        if !ptr_ok(layer) {
            return None;
        }
        let n = ((layer + 0x2c) as *const u32).read_unaligned();
        let screens = ((layer + 0x30) as *const u64).read_unaligned();
        if !(1..=64).contains(&n) || !ptr_ok(screens) {
            return None;
        }
        // One of its screens takes input (the walk skips the others the same way).
        let takes = (0..n as u64).any(|i| {
            let wrapper = ((screens + i * 8) as *const u64).read_unaligned();
            if !ptr_ok(wrapper) || ((wrapper + 8) as *const u8).read() > 1 {
                return false;
            }
            let obj = (wrapper as *const u64).read_unaligned();
            ptr_ok(obj) && focus_input_active(obj)
        });
        takes.then_some((n, screens))
    }
}

/// Each frame from the title's input update: the hover walk on the top screens.
pub(crate) fn tick() {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || ui_mode() == UiMode::None {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        for m in &MGRS {
            let mgr = m.load(Ordering::Acquire);
            if mgr == 0 || !is_mgr(base, mgr) {
                continue;
            }
            // SAFETY: a manager the title handed us, its vtable checked just now.
            let Some((n, screens)) = (unsafe { top_layer(mgr) }) else { continue };
            if !LOGGED.swap(true, Ordering::Relaxed) {
                tracing::info!(mgr = %format!("{mgr:#x}"), screens = n, "hotwire: menu hover every frame: running");
            }
            let mut regs = Regs { r11: 0, r10: 0, r9: 0, r8: 0, rdx: screens, rcx: n as u64, rax: 0, flags: 0, ret: 0 };
            // SAFETY: the registers the screens loop would have had for this layer.
            unsafe { ui_screens_before(&mut regs) };
            return;
        }
    });
}
