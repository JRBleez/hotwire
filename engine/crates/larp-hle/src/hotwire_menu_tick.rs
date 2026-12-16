// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mouselook`.
//
// Hover-to-select every frame. VODKA runs its hover walk from the title's screens loop
// (`UI_SCREENS_LOOP`), but that loop only runs when the screen stack changes: one UI
// message handler (`SCREEN_MSG`, a method of the screen-stack manager) calls it to hand
// focus to the screens on top. So on the pause menu and the map the walk never ran.
//
// Here the manager is caught as `this` when that handler runs. Giving its top layer's
// screens to VODKA's walk every frame crashed on the pause menu (0.8.2.8: inside
// `FWUI_IS_FOCUSABLE_1` on a scrambled pointer), and that walk had never run on this
// game. So for now this is a read-only probe: every frame from the title's input update
// it reads the top layer, each read checked with `VirtualQuery` first, calls nothing of
// the title's, and logs each new layer's screens so their classes can be found in the
// executable.
//
// Layout (this build): manager vtable `MGR_VTABLE`; the stack's count at +0x5c and
// layers at +0x60 (the top is the last, as `0x583f380` reads it); a layer's screen
// count at +0x2c and screens at +0x30 (as `0x583fe00` passes them to the loop).
//
// Off with `HOTWIRE_MENU_HOVER=0`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use std::fmt::Write as _;
use std::sync::atomic::AtomicU32;

use super::{UiMode, ptr_ok, ui_mode};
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
/// The last top layer logged for each manager, and how many lines so far.
static LAST_LAYER: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static LINES: AtomicU32 = AtomicU32::new(0);
const MAX_LINES: u32 = 60;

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
    ptr_ok(at) && read_u64(at) == Some(base + MGR_VTABLE as u64)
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

/// Whether `len` bytes at `at` are committed, readable memory.
fn readable(at: u64, len: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    if at < 0x1_0000 || (at >> 47) != 0 {
        return false;
    }
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: VirtualQuery only describes the address.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    if n == 0 || info.State != MEM_COMMIT || info.Protect & (PAGE_NOACCESS | PAGE_GUARD) != 0 {
        return false;
    }
    let end = info.BaseAddress as u64 + info.RegionSize as u64;
    at + len as u64 <= end || readable(end, (at + len as u64 - end) as usize)
}

fn read_u64(at: u64) -> Option<u64> {
    // SAFETY: checked readable first.
    readable(at, 8).then(|| unsafe { (at as *const u64).read_unaligned() })
}

fn read_u32(at: u64) -> Option<u32> {
    // SAFETY: checked readable first.
    readable(at, 4).then(|| unsafe { (at as *const u32).read_unaligned() })
}

fn read_u8(at: u64) -> Option<u8> {
    // SAFETY: checked readable first.
    readable(at, 1).then(|| unsafe { (at as *const u8).read() })
}

/// The image's size, from its PE header.
fn image_size(base: u64) -> u64 {
    let nt = read_u32(base + 0x3c).map_or(0, u64::from);
    read_u32(base + nt + 0x50).map_or(0, u64::from)
}

/// A value as the probe writes it: an address in the image as `@rva`, else hex.
fn show(base: u64, size: u64, v: u64) -> String {
    if v >= base && v < base + size { format!("@{:x}", v - base) } else { format!("{v:x}") }
}

/// The top layer of a manager: (layer, its screen count, its screens).
fn top_layer(mgr: u64) -> Option<(u64, u32, u64)> {
    let count = read_u32(mgr + 0x5c)?;
    let layers = read_u64(mgr + 0x60)?;
    if !(1..=64).contains(&count) {
        return None;
    }
    let layer = read_u64(layers + (count as u64 - 1) * 8)?;
    let n = read_u32(layer + 0x2c)?;
    let screens = read_u64(layer + 0x30)?;
    (1..=64).contains(&n).then_some((layer, n, screens))
}

/// Logs one layer: each screen entry's kind and focus object, the object's vtable and
/// first words, and the `+0x48` / `+0x20` flag VODKA's walk reads as "takes input".
fn log_layer(base: u64, size: u64, mgr: u64, layer: u64, n: u32, screens: u64) {
    let mut out = String::new();
    for i in 0..n.min(8) as u64 {
        let Some(entry) = read_u64(screens + i * 8) else {
            let _ = write!(out, " [{i}: unreadable]");
            continue;
        };
        let kind = read_u8(entry + 8);
        let obj = read_u64(entry).unwrap_or(0);
        let _ = write!(out, " [{i}: entry={} kind={kind:?} obj={}", show(base, size, entry), show(base, size, obj));
        if let Some(vt) = read_u64(obj) {
            let _ = write!(out, " vtable={}", show(base, size, vt));
        }
        let words: Vec<String> = (1..16u64).filter_map(|k| read_u64(obj + k * 8).map(|v| show(base, size, v))).collect();
        let _ = write!(out, " words={}", words.join(","));
        if let Some(p) = read_u64(obj + 0x48) {
            let _ = write!(out, " input={:?}", read_u8(p + 0x20));
        }
        out.push(']');
    }
    tracing::info!(
        screen = crate::mouselook::menu_or_paused().unwrap_or("?"),
        mgr = %show(base, size, mgr),
        layer = %show(base, size, layer),
        screens = n,
        entries = %out,
        "hotwire: menu probe"
    );
}

/// Each frame from the title's input update: logs each new top layer (read-only).
pub(crate) fn tick() {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || ui_mode() == UiMode::None || LINES.load(Ordering::Relaxed) >= MAX_LINES {
        return;
    }
    let size = image_size(base);
    for (m, last) in MGRS.iter().zip(&LAST_LAYER) {
        let mgr = m.load(Ordering::Acquire);
        if mgr == 0 || !is_mgr(base, mgr) {
            continue;
        }
        let Some((layer, n, screens)) = top_layer(mgr) else { continue };
        if last.swap(layer, Ordering::Relaxed) == layer {
            continue;
        }
        if !LOGGED.swap(true, Ordering::Relaxed) {
            tracing::info!("hotwire: menu probe: reading the screen stack (read-only)");
        }
        LINES.fetch_add(1, Ordering::Relaxed);
        log_layer(base, size, mgr, layer, n, screens);
    }
}
