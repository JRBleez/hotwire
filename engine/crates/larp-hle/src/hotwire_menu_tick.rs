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
const MAX_LINES: u32 = 120;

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

/// The thread that ran the screen stack's message handler last (the menus' UI thread).
static MSG_THREAD: AtomicU32 = AtomicU32::new(0);

fn thread_id() -> u32 {
    // SAFETY: no arguments.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

unsafe extern "C" fn screen_msg(regs: *mut Regs) {
    MSG_THREAD.store(thread_id(), Ordering::Relaxed);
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
    if at < 0x1_0000 || (at >> 47) != 0 {
        return false;
    }
    let end = at + len as u64;
    // Regions Windows already confirmed this frame: a menu's widgets sit in a few of
    // them, so the walk asks the kernel a handful of times, not once per read
    // (0.8.2.18 asked for every read and dropped menus to 11 FPS while hovering).
    if REGIONS.with(|r| r.borrow().hit(at, end)) {
        return true;
    }
    let Some((start, region_end)) = query(at) else { return false };
    REGIONS.with(|r| r.borrow_mut().add(start, region_end));
    end <= region_end || readable(region_end, (end - region_end) as usize)
}

/// One `VirtualQuery`: the readable, committed region holding `at`.
fn query(at: u64) -> Option<(u64, u64)> {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: VirtualQuery only describes the address.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    if n == 0 || info.State != MEM_COMMIT || info.Protect & (PAGE_NOACCESS | PAGE_GUARD) != 0 {
        return None;
    }
    let start = info.BaseAddress as u64;
    Some((start, start + info.RegionSize as u64))
}

/// The readable regions confirmed during this frame's tick, on this thread.
struct Regions {
    frame: u64,
    spans: Vec<(u64, u64)>,
}

impl Regions {
    fn hit(&self, at: u64, end: u64) -> bool {
        self.frame == FRAME.load(Ordering::Relaxed) && self.spans.iter().any(|&(s, e)| at >= s && end <= e)
    }

    fn add(&mut self, start: u64, end: u64) {
        let frame = FRAME.load(Ordering::Relaxed);
        if self.frame != frame {
            self.frame = frame;
            self.spans.clear();
        }
        if self.spans.len() < 64 {
            self.spans.push((start, end));
        }
    }
}

thread_local! {
    static REGIONS: std::cell::RefCell<Regions> = const { std::cell::RefCell::new(Regions { frame: 0, spans: Vec::new() }) };
}

/// The tick's frame: confirmed regions last one frame, since memory can be freed.
static FRAME: AtomicU64 = AtomicU64::new(1);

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

/// Hotwire's walk: a focus node it may read (its first 0x1b0 bytes, its +0x48 block).
pub(crate) fn node_ok(node: u64) -> bool {
    readable(node, 0x1b0) && read_u64(node + 0x48).is_some_and(|p| readable(p, 0x28))
}

/// Hotwire's walk: a widget it may read (through its child list at +0x170).
pub(crate) fn widget_readable(w: u64) -> bool {
    readable(w, 0x178) && read_u64(w + 0x170).is_none_or(|c| c == 0 || readable(c, 8))
}

/// Hotwire's walk: a widget whose class is the title's and whose context table
/// (+0x78, what the focusable check looks up) is readable.
pub(crate) fn widget_ok(base: u64, w: u64) -> bool {
    let size = image_size(base);
    readable(w, 0x158)
        && read_u64(w).is_some_and(|vt| vt >= base && vt < base + size)
        && read_u64(w + 0x78).is_some_and(|t| readable(t, 0x10))
}

/// The image's size, from its PE header.
fn image_size(base: u64) -> u64 {
    static SIZE: AtomicU64 = AtomicU64::new(0);
    let known = SIZE.load(Ordering::Relaxed);
    if known != 0 {
        return known;
    }
    let nt = read_u32(base + 0x3c).map_or(0, u64::from);
    let size = read_u32(base + nt + 0x50).map_or(0, u64::from);
    SIZE.store(size, Ordering::Relaxed);
    size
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


/// One node of a focus tree as the probe writes it, its children after it (read-only).
fn dump_node(base: u64, size: u64, node: u64, depth: usize, out: &mut String, budget: &mut u32) {
    if *budget == 0 || depth > 5 {
        return;
    }
    *budget -= 1;
    let vt = read_u64(node).unwrap_or(0);
    let count = read_u32(node + 0x68).map_or(0, |v| v & 0xffff);
    let children = read_u64(node + 0x60).unwrap_or(0);
    let list = read_u32(node + 0x1a8);
    let input = read_u64(node + 0x48).and_then(|p| read_u8(p + 0x20));
    let holder = read_u64(node + 0x30).unwrap_or(0);
    let widget = read_u64(holder + 0x10).unwrap_or(0);
    let wvt = read_u64(widget).unwrap_or(0);
    let wflags = read_u32(widget + 0x148);
    let wvis = (read_u8(widget + 0x153), read_u8(widget + 0x155));
    let _ = write!(
        out,
        "\n  {:indent$}node {} vt={} n={count} list={list:?} input={input:?} widget={} wvt={} wflags={wflags:x?} wvis={wvis:?}",
        "",
        show(base, size, node),
        show(base, size, vt),
        show(base, size, widget),
        show(base, size, wvt),
        indent = depth * 2
    );
    if (1..=64).contains(&count) {
        for i in 0..count as u64 {
            if let Some(child) = read_u64(children + i * 8) {
                dump_node(base, size, child, depth + 1, out, budget);
            }
        }
    }
}

/// A widget and its child widgets (+0x16c count, +0x170 list) as the probe writes them:
/// class, visibility, whether the title calls it a list, and its box on screen.
fn dump_widgets(base: u64, size: u64, w: u64, depth: usize, out: &mut String, budget: &mut u32) {
    if *budget == 0 || depth > 4 || !widget_readable(w) {
        return;
    }
    *budget -= 1;
    let vt = read_u64(w).unwrap_or(0);
    let in_image = vt >= base && vt < base + size;
    let count = read_u32(w + 0x16c).unwrap_or(0);
    let children = read_u64(w + 0x170).unwrap_or(0);
    let vis = (read_u32(w + 0x148).map(|f| f & 0x400 == 0), read_u8(w + 0x153), read_u8(w + 0x155));
    // SAFETY: a readable widget of one of the title's classes; getters only.
    let (list, bounds) = if in_image {
        unsafe {
            let dyn_list: unsafe extern "C" fn(u64) -> u64 =
                std::mem::transmute(base as usize + super::FWUI_DYN_LIST_WIDGET);
            (dyn_list(w) != 0, super::widget_bounds(base as usize, w))
        }
    } else {
        (false, None)
    };
    let b = bounds.map_or("-".to_owned(), |[x, y, bw, bh]| format!("{x:.0},{y:.0},{bw:.0},{bh:.0}"));
    let _ = write!(
        out,
        "\n  {:indent$}widget {} vt={} n={count} list={list} vis={vis:?} box={b}",
        "",
        show(base, size, w),
        show(base, size, vt),
        indent = depth * 2
    );
    if in_image && (1..=64).contains(&count) {
        for i in 0..count as u64 {
            if let Some(c) = read_u64(children + i * 8) {
                dump_widgets(base, size, c, depth + 1, out, budget);
            }
        }
    }
}

/// The row of a fixed list (a list node with no child nodes, like the pause menu or
/// the map's side list) under the point: its position among the list widget's rows
/// (children with the row highlight, `ROW_HIGHLIGHT_VTABLE`) and the row's area.
/// Hidden rows don't count, so the position matches the list's own count.
pub(crate) fn static_row_at(base: u64, list_widget: u64, px: f32, py: f32) -> Option<(i32, f32)> {
    let size = image_size(base);
    let count = read_u32(list_widget + 0x16c)?;
    let rows = read_u64(list_widget + 0x170)?;
    if !(1..=64).contains(&count) {
        return None;
    }
    let mut index = 0;
    for i in 0..count as u64 {
        let Some(row) = read_u64(rows + i * 8) else { continue };
        if !widget_readable(row) || !read_u64(row).is_some_and(|vt| vt >= base && vt < base + size) {
            continue;
        }
        // SAFETY: a readable widget of the title's.
        let shown = unsafe { super::widget_visible(row) };
        if !shown || !unsafe { super::row_has_highlight(base as usize, row) } {
            continue;
        }
        // SAFETY: as above; a getter.
        if let Some(b) = unsafe { super::widget_bounds(base as usize, row) }
            && let Some(area) = super::rect_area_at(b, px, py)
        {
            return Some((index, area));
        }
        index += 1;
    }
    None
}

/// The focus block of the top screen's controller (+0x160..+0x1b0) last logged.
static LAST_FOCUS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Logs the controller's focus block each time it changes (W/S moving the highlight).
fn watch_focus(base: u64, size: u64, obj: u64) {
    let now: Vec<u32> = (0..20u64).map(|k| read_u32(obj + 0x160 + k * 4).unwrap_or(0xdead_beef)).collect();
    let mut last = LAST_FOCUS.lock().unwrap_or_else(|e| e.into_inner());
    // At most one line every 300 ms and 60 in all, in case part of it ticks each frame.
    static FOCUS_LINES: AtomicU32 = AtomicU32::new(0);
    static LAST_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if *last == now || FOCUS_LINES.load(Ordering::Relaxed) >= 60 {
        return;
    }
    let mut at = LAST_AT.lock().unwrap_or_else(|e| e.into_inner());
    if at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(300)) {
        return;
    }
    *at = Some(std::time::Instant::now());
    FOCUS_LINES.fetch_add(1, Ordering::Relaxed);
    let words: Vec<String> = now.iter().map(|v| format!("{v:x}")).collect();
    let _ = size;
    tracing::info!(
        obj = %show(base, size, obj),
        block = %words.join(","),
        tick_thread = thread_id(),
        ui_thread = MSG_THREAD.load(Ordering::Relaxed),
        "hotwire: menu probe: focus block +0x160"
    );
    *last = now;
}

/// The hover walk on every layer on screen at once (their screens in one list, as the
/// title's own loop sees a stack), every frame from the title's input update. One walk
/// a frame: on the map, two managers' layers are up together (the map and its side
/// list) and walking them one at a time made each overwrite the other (0.8.2.17).
fn hover(entries: &[u64]) {
    static SAID: AtomicBool = AtomicBool::new(false);
    // The title runs its input update and its UI messages on a pool of worker threads
    // (0.8.2.15's log: both change from frame to frame), so "the same thread" is no test;
    // the input update is its own stage of the frame, before the menus take their input.
    if !SAID.swap(true, Ordering::Relaxed) {
        tracing::info!(thread = thread_id(), ui_thread = MSG_THREAD.load(Ordering::Relaxed), screens = entries.len(), "hotwire: menu hover: hovering every frame");
    }
    let mut regs = Regs {
        r11: 0,
        r10: 0,
        r9: 0,
        r8: 0,
        rdx: entries.as_ptr() as u64,
        rcx: entries.len() as u64,
        rax: 0,
        flags: 0,
        ret: 0,
    };
    // SAFETY: a screens list like the one the screens loop gets (entries read from the
    // live layers this frame); the walk checks each node and widget it reads.
    unsafe { super::ui_screens_before(&mut regs) };
}

/// Each frame from the title's input update: the hover walk on every layer on screen,
/// and the probe's log of each new top layer (read-only).
pub(crate) fn tick() {
    // Frame generation pauses while a menu or the map is up (HOTWIRE_FG_IN_MENUS=1 keeps it).
    static KEEP_FG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let keep = *KEEP_FG.get_or_init(|| std::env::var("HOTWIRE_FG_IN_MENUS").is_ok_and(|v| v.trim() == "1"));
    larp_gpu::dlssfg::hotwire_pause_for_menu(!keep && ui_mode() != UiMode::None);
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return;
    }
    if ui_mode() == UiMode::None {
        // The 25 Dec probe answered it: the layer that shows in a car is the weapon
        // panel (Tab / LB), not the pump menu. Kept for later, off unless asked for.
        static GAMEPLAY_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *GAMEPLAY_PROBE.get_or_init(|| std::env::var("HOTWIRE_GAMEPLAY_PROBE").is_ok_and(|v| v.trim() == "1")) {
            gameplay_layers(base);
        }
        return;
    }
    FRAME.fetch_add(1, Ordering::Relaxed);
    let started = std::time::Instant::now();
    let size = image_size(base);
    let logging = LINES.load(Ordering::Relaxed) < MAX_LINES;
    let mut entries: Vec<u64> = Vec::new();
    for (m, last) in MGRS.iter().zip(&LAST_LAYER) {
        let mgr = m.load(Ordering::Acquire);
        if mgr == 0 || !is_mgr(base, mgr) {
            continue;
        }
        let Some((layer, n, screens)) = top_layer(mgr) else { continue };
        // The first screen's focus object, if it is a controller (kind 0) taking input.
        let obj = read_u64(screens)
            .filter(|&e| read_u8(e + 8) == Some(0))
            .and_then(read_u64)
            .filter(|&o| read_u64(o + 0x48).and_then(|p| read_u8(p + 0x20)) == Some(1));
        if obj.is_some() {
            for e in (0..n as u64).filter_map(|i| read_u64(screens + i * 8)) {
                if !entries.contains(&e) {
                    entries.push(e);
                }
            }
        }
        if !logging {
            continue;
        }
        if let Some(obj) = obj {
            watch_focus(base, size, obj);
        }
        if last.swap(layer, Ordering::Relaxed) == layer {
            continue;
        }
        if !LOGGED.swap(true, Ordering::Relaxed) {
            tracing::info!(tick_thread = thread_id(), ui_thread = MSG_THREAD.load(Ordering::Relaxed), "hotwire: menu probe: reading the screen stack (read-only)");
        }
        LINES.fetch_add(1, Ordering::Relaxed);
        log_layer(base, size, mgr, layer, n, screens);
        if let Some(obj) = obj {
            let mut tree = String::new();
            let mut budget = 60;
            dump_node(base, size, obj, 0, &mut tree, &mut budget);
            // A list node with no child nodes keeps its items as its widget's children.
            if let Some(w) = read_u64(obj + 0x30).and_then(|h| read_u64(h + 0x10)) {
                tree.push_str("\n  widgets:");
                let mut wb = 80;
                dump_widgets(base, size, w, 1, &mut tree, &mut wb);
            }
            tracing::info!(screen = crate::mouselook::menu_or_paused().unwrap_or("?"), "hotwire: menu probe: tree{tree}");
        }
    }
    if !entries.is_empty() && entries.len() <= 64 {
        hover(&entries);
    }
    if crate::mouselook::menu_or_paused() == Some("shop_menu") {
        shop_hover(base, size, &entries);
        shop_probe(base, size, &entries);
    }
    note_cost(started.elapsed());
}

/* ---- Hotwire: the shop pointer ----
 * From the 25 Dec probe: a shop's list is a list widget (the dynamic-list class) whose rows
 * are its own child widgets (+0x16c count, +0x170 list), each with a box on screen and an
 * item id (`FWUI_LIST_ITEM_ID0`), and the screen controller's focus block holds the
 * selected item (+0x16c, +0x170 and +0x178 the same index, +0x168 the item's hash). The
 * row under the pointer is stepped to with Up / Down, one step at a time, paced like the
 * wheel, so the shop's own sounds, prices and camera all follow as with the keys. */

/// The selected item's index in a shop controller's focus block, when it reads as one.
/// A list just opened reads as no selection (all -1) until the first step, with the first
/// row highlighted: that counts as row 0, so the pointer works at once (26 Dec: it waited
/// for a wheel notch on every new list).
/// A side-by-side list (the respray colours, 26 Dec) keeps its index at +0x174 where an
/// up-and-down one keeps it at +0x178; either counts.
fn shop_selected(obj: u64) -> Option<i32> {
    let hash = read_u32(obj + 0x168)?;
    let (a, b) = (read_u32(obj + 0x16c)?, read_u32(obj + 0x170)?);
    let (side, down) = (read_u32(obj + 0x174)?, read_u32(obj + 0x178)?);
    if hash == 0 && a == u32::MAX && b == u32::MAX && side == u32::MAX && down == u32::MAX {
        return Some(0);
    }
    (hash != 0 && a == b && (down == a || side == a) && a < 512).then_some(a as i32)
}

/// Whether a list's rows sit side by side (row 1 to the right of row 0, same line).
fn rows_side_by_side(base: u64, size: u64, w: u64) -> bool {
    let row = |i: u64| -> Option<[f32; 4]> {
        let r = read_u64(read_u64(w + 0x170)? + i * 8)?;
        if !widget_readable(r) || !read_u64(r).is_some_and(|vt| vt >= base && vt < base + size) {
            return None;
        }
        // SAFETY: a readable widget of the title's; a getter.
        unsafe { super::widget_bounds(base as usize, r) }
    };
    matches!((row(0), row(1)), (Some(a), Some(b)) if (b[0] - a[0]).abs() > 1.0 && (b[1] - a[1]).abs() < 1.0)
}

/// The item id of the shop row under the normalized pointer `norm`, rows fully inside
/// the list's box only (a row half scrolled out would scroll the list under a still pointer).
fn shop_row_at(base: u64, size: u64, root: u64, w: u64, norm: [f32; 2]) -> Option<i32> {
    // SAFETY: readable widgets of the title's; getters only (as `static_row_at`).
    unsafe {
        let screen = super::widget_bounds(base as usize, super::top_root_widget(root))?;
        let [rx, ry, rw, rh] = screen;
        let (px, py) = (rx + norm[0] * rw, ry + norm[1] * rh);
        let mut clip = super::widget_bounds(base as usize, w);
        let count = read_u32(w + 0x16c)?;
        let rows = read_u64(w + 0x170)?;
        if !(1..=64).contains(&count) {
            return None;
        }
        // The respray swatches (26 Dec): the box getter puts the list and its rows below
        // the screen (x ~1580, y ~2966 on a 3840x2160 layout) while the list's own place
        // (+0x120 x, +0x124 y) is where it shows (64, 1699; the screenshot agrees). Then
        // the rows go where they show: by their place from the first row, from the list's.
        let mut shift = (0.0f32, 0.0f32);
        if let Some(lb) = clip
            && !super::rect_inside(lb, Some(screen))
        {
            let place = (read_u32(w + 0x120).map(f32::from_bits), read_u32(w + 0x124).map(f32::from_bits));
            let first = read_u64(rows).filter(|&r| widget_readable(r)).and_then(|r| super::widget_bounds(base as usize, r));
            let (Some(x), Some(y)) = place else { return None };
            let Some(first) = first else { return None };
            if !(x.is_finite() && y.is_finite()) {
                return None;
            }
            shift = (x - first[0], y - first[1]);
            clip = Some([x, y, lb[2], lb[3]]);
        }
        let item_id0: unsafe extern "C" fn(u64, i32) -> i32 = std::mem::transmute(base as usize + super::FWUI_LIST_ITEM_ID0);
        for i in 0..count as u64 {
            let Some(row) = read_u64(rows + i * 8) else { continue };
            if !widget_readable(row) || !read_u64(row).is_some_and(|vt| vt >= base && vt < base + size) {
                continue;
            }
            let Some(mut b) = super::widget_bounds(base as usize, row) else { continue };
            b[0] += shift.0;
            b[1] += shift.1;
            if super::rect_inside(b, clip) && super::rect_area_at(b, px, py).is_some() {
                let id = item_id0(w, i as i32);
                return (id >= 0).then_some(id);
            }
        }
        None
    }
}

/// Hotwire: each menu tick in a shop: tells the mouse code the rows are there (so the
/// pointer shows), and after the pointer moves, steps the selection to the row under it.
fn shop_hover(base: u64, size: u64, entries: &[u64]) {
    // (the item the pointer last asked for, the pointer move count it was asked at)
    static WANT: std::sync::Mutex<(Option<i32>, u32)> = std::sync::Mutex::new((None, 0));
    let Some(obj) = entries.first().and_then(|&e| read_u64(e)) else { return };
    let Some(root) = read_u64(obj + 0x30).and_then(|h| read_u64(h + 0x10)) else { return };
    let Some((w, _)) = find_list_widget(base, size, root, 0) else { return };
    let rows = read_u32(w + 0x16c).unwrap_or(0);
    if !(1..=64).contains(&rows) {
        return;
    }
    // SAFETY: a readable widget of the title's; a getter.
    if unsafe { super::widget_bounds(base as usize, w) }.is_none() {
        return;
    }
    crate::modules::gameinput::menumouse::shop_rows_seen();
    if !crate::modules::gameinput::menumouse::shop_pointer_live() {
        return;
    }
    let (norm, seq) = crate::modules::gameinput::menumouse::shop_pointer();
    let mut want = WANT.lock().unwrap_or_else(|e| e.into_inner());
    // A new list (another menu, or back out after buying) forgets the row asked for and
    // waits a moment: its selection can still read as the old menu's for a few frames
    // (26 Dec: after a respray it stepped a few times on its own). Only a pointer move
    // after that picks a row.
    static LIST: std::sync::Mutex<(u64, u32, Option<std::time::Instant>)> = std::sync::Mutex::new((0, 0, None));
    {
        let mut list = LIST.lock().unwrap_or_else(|e| e.into_inner());
        if list.0 != w || list.1 != rows {
            *list = (w, rows, Some(std::time::Instant::now()));
            *want = (None, seq);
            return;
        }
        if list.2.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(300)) {
            want.1 = seq;
            return;
        }
    }
    if want.1 != seq {
        // A move: the row under the pointer now (none over a gap or off the list: leave
        // the selection where it is).
        *want = (shop_row_at(base, size, root, w, norm), seq);
    }
    let Some(target) = want.0 else { return };
    let Some(selected) = shop_selected(obj) else { return };
    if selected == target {
        want.0 = None;
        return;
    }
    // A selection far from any row on screen is another list's: leave it.
    if (selected - target).unsigned_abs() > rows + 8 {
        want.0 = None;
        return;
    }
    // All the steps to the row go at once, at the quick pace (about 66 ms each); a new
    // batch waits until the last one has had time to show, so a slow update doesn't send
    // steps past the row.
    static SENT: std::sync::Mutex<Option<(i32, std::time::Instant)>> = std::sync::Mutex::new(None);
    let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((n, at)) = *sent
        && at.elapsed() < std::time::Duration::from_millis(66 * n.unsigned_abs() as u64 + 90)
    {
        return;
    }
    let steps = selected - target;
    let taken = if rows_side_by_side(base, size, w) {
        // Side by side: right is a higher item.
        crate::modules::gameinput::menumouse::shop_side_steps(target - selected)
    } else {
        crate::modules::gameinput::menumouse::shop_steps(steps)
    };
    if taken {
        *sent = Some((steps, std::time::Instant::now()));
    }
}

/* ---- Hotwire probe (25 Dec): the shop list's layout and the gas station's services menu ----
 *
 * Read-only. Shops show their list through one fwui list widget (class `0x631b060`) with no
 * child widgets and no box (its rows are drawn by the menu's Scaleform movie), so there's
 * nothing to hover yet. Each time the shop's list moves, the list widget's own bytes and its
 * dynamic list's are compared with the last time and the words that changed are logged:
 * the selected row, the row count and the scroll are among them. And in gameplay, a new top
 * layer on the screen stack is logged, to find whether the gas station's services menu (no
 * screen change today) is a screen of its own. */

/// Probe lines written so far (shop and gameplay together), at most `PROBE_LINES`.
static PROBE: AtomicU32 = AtomicU32::new(0);
const PROBE_LINES: u32 = 400;
/// The last bytes seen of the shop list widget and of its dynamic list.
static SHOP_LAST: std::sync::Mutex<(u64, Vec<u32>, u64, Vec<u32>)> = std::sync::Mutex::new((0, Vec::new(), 0, Vec::new()));
const WIDGET_WORDS: usize = 0x200 / 4;
const LIST_WORDS: usize = 0x300 / 4;

fn probe_line() -> bool {
    PROBE.fetch_add(1, Ordering::Relaxed) < PROBE_LINES
}

fn read_words(at: u64, n: usize) -> Option<Vec<u32>> {
    if !readable(at, n * 4) {
        return None;
    }
    // SAFETY: just confirmed readable.
    Some((0..n).map(|i| unsafe { ((at + i as u64 * 4) as *const u32).read_unaligned() }).collect())
}

/// The first list widget (a dynamic list) under `w`, depth first.
fn find_list_widget(base: u64, size: u64, w: u64, depth: usize) -> Option<(u64, u64)> {
    if depth > 4 || !widget_readable(w) || !read_u64(w).is_some_and(|vt| vt >= base && vt < base + size) {
        return None;
    }
    // SAFETY: a readable widget of the title's; a getter.
    let dl = unsafe {
        let dyn_list: unsafe extern "C" fn(u64) -> u64 = std::mem::transmute(base as usize + super::FWUI_DYN_LIST_WIDGET);
        dyn_list(w)
    };
    if dl != 0 {
        return Some((w, dl));
    }
    let count = read_u32(w + 0x16c).unwrap_or(0);
    let children = read_u64(w + 0x170).unwrap_or(0);
    (0..count.min(64) as u64).filter_map(|i| read_u64(children + i * 8)).find_map(|c| find_list_widget(base, size, c, depth + 1))
}

fn diff(old: &[u32], new: &[u32]) -> String {
    let mut out = String::new();
    let mut n = 0;
    for (i, (a, b)) in old.iter().zip(new).enumerate() {
        if a != b {
            n += 1;
            if n <= 24 {
                let _ = write!(out, " +{:#x}:{a:#x}->{b:#x}", i * 4);
            }
        }
    }
    if n > 24 {
        let _ = write!(out, " (+{} more)", n - 24);
    }
    out
}

fn hex_words(words: &[u32]) -> String {
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i % 8 == 0 {
            let _ = write!(out, "\n    +{:03x}:", i * 4);
        }
        let _ = write!(out, " {w:08x}");
    }
    out
}

fn shop_probe(base: u64, size: u64, entries: &[u64]) {
    if PROBE.load(Ordering::Relaxed) >= PROBE_LINES {
        return;
    }
    let Some(obj) = entries.first().and_then(|&e| read_u64(e)) else { return };
    let Some(root) = read_u64(obj + 0x30).and_then(|h| read_u64(h + 0x10)) else { return };
    let Some((w, dl)) = find_list_widget(base, size, root, 0) else { return };
    let (Some(ww), Some(lw)) = (read_words(w, WIDGET_WORDS), read_words(dl, LIST_WORDS)) else { return };
    let mut last = SHOP_LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 != w || last.2 != dl {
        if probe_line() {
            tracing::info!(
                widget = %show(base, size, w),
                list = %show(base, size, dl),
                "hotwire: shop probe: new list{}\n  list:{}",
                hex_words(&ww),
                hex_words(&lw)
            );
        }
        *last = (w, ww, dl, lw);
        return;
    }
    let (dw, dlist) = (diff(&last.1, &ww), diff(&last.3, &lw));
    let changed = !dw.is_empty() || !dlist.is_empty();
    if changed && probe_line() {
        tracing::info!(widget = %dw, list = %dlist, "hotwire: shop probe: list changed");
    }
    last.1 = ww;
    last.3 = lw;
    drop(last);
    // The list's rows (children at +0x170): where each sits on screen, whether it shows,
    // whether it has the row highlight, and its item id. On each change and every ~2 s.
    static ROW_TICKS: AtomicU32 = AtomicU32::new(0);
    if (changed || ROW_TICKS.fetch_add(1, Ordering::Relaxed) % 600 == 0) && probe_line() {
        let count = read_u32(w + 0x16c).unwrap_or(0);
        let rows = read_u64(w + 0x170).unwrap_or(0);
        let mut out = String::new();
        for i in 0..count.min(24) as u64 {
            let Some(row) = read_u64(rows + i * 8) else { continue };
            if !widget_readable(row) || !read_u64(row).is_some_and(|vt| vt >= base && vt < base + size) {
                let _ = write!(out, "\n    row {i}: unreadable");
                continue;
            }
            // SAFETY: readable widgets of the title's classes; getters only.
            let (b, shown, hl, id) = unsafe {
                let item_id0: unsafe extern "C" fn(u64, i32) -> i32 = std::mem::transmute(base as usize + super::FWUI_LIST_ITEM_ID0);
                (super::widget_bounds(base as usize, row), super::widget_visible(row), super::row_has_highlight(base as usize, row), item_id0(w, i as i32))
            };
            let b = b.map_or("-".to_owned(), |[x, y, bw, bh]| format!("{x:.0},{y:.0},{bw:.0},{bh:.0}"));
            let vt = read_u64(row).unwrap_or(0);
            let _ = write!(out, "\n    row {i}: vt={} box={b} shown={shown} highlight={hl} id={id} n={}", show(base, size, vt), read_u32(row + 0x16c).unwrap_or(0));
        }
        // SAFETY: as above.
        let lb = unsafe { super::widget_bounds(base as usize, w) }.map_or("-".to_owned(), |[x, y, bw, bh]| format!("{x:.0},{y:.0},{bw:.0},{bh:.0}"));
        tracing::info!(rows = count, list_box = %lb, "hotwire: shop probe: rows{out}");
        // The respray swatches (26 Dec) report boxes below the screen (y ~2966 on a 2160
        // high layout): something above them moves them. Log the parents' boxes and their
        // first floats, to find the scroll or offset that does.
        let mut chain = String::new();
        let mut p = w;
        for depth in 0..8 {
            let Some(up) = read_u64(p + 0x70) else { break };
            if !widget_readable(up) || up == p || !read_u64(up).is_some_and(|vt| vt >= base && vt < base + size) {
                break;
            }
            // SAFETY: a readable widget of the title's; a getter.
            let b = unsafe { super::widget_bounds(base as usize, up) }.map_or("-".to_owned(), |[x, y, bw, bh]| format!("{x:.0},{y:.0},{bw:.0},{bh:.0}"));
            let floats: Vec<String> = (0x80..0x140u64)
                .step_by(4)
                .filter_map(|o| read_u32(up + o).map(|v| (o, f32::from_bits(v))))
                .filter(|(_, f)| f.is_finite() && f.abs() > 0.5 && f.abs() < 10000.0)
                .map(|(o, f)| format!("+{o:#x}={f:.0}"))
                .collect();
            let _ = write!(chain, "\n    up {depth}: vt={} box={b} n={} {}", show(base, size, read_u64(up).unwrap_or(0)), read_u32(up + 0x16c).unwrap_or(0), floats.join(" "));
            p = up;
        }
        if probe_line() {
            tracing::info!("hotwire: shop probe: list parents{chain}");
        }
    }
}

/// In gameplay: a new top layer on any screen stack (checked every 8th frame), with its tree.
fn gameplay_layers(base: u64) {
    static TICKS: AtomicU32 = AtomicU32::new(0);
    static SEEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    if PROBE.load(Ordering::Relaxed) >= PROBE_LINES || TICKS.fetch_add(1, Ordering::Relaxed) % 8 != 0 {
        return;
    }
    // A new frame for the readable-region cache (regions confirmed earlier may be freed).
    FRAME.fetch_add(1, Ordering::Relaxed);
    let size = image_size(base);
    for (m, seen) in MGRS.iter().zip(&SEEN) {
        let mgr = m.load(Ordering::Acquire);
        if mgr == 0 || !is_mgr(base, mgr) {
            continue;
        }
        let layer = top_layer(mgr);
        let id = layer.map_or(0, |(l, n, _)| l ^ u64::from(n) << 48);
        if seen.swap(id, Ordering::Relaxed) == id || !probe_line() {
            continue;
        }
        match layer {
            Some((layer, n, screens)) => {
                tracing::info!(mgr = %format!("{mgr:#x}"), "hotwire: gameplay probe: the top layer changed in gameplay");
                log_layer(base, size, mgr, layer, n, screens);
                if let Some(obj) = read_u64(screens).and_then(read_u64) {
                    let mut tree = String::new();
                    let mut budget = 40;
                    dump_node(base, size, obj, 0, &mut tree, &mut budget);
                    if let Some(w) = read_u64(obj + 0x30).and_then(|h| read_u64(h + 0x10)) {
                        tree.push_str("\n  widgets:");
                        let mut wb = 60;
                        dump_widgets(base, size, w, 1, &mut tree, &mut wb);
                    }
                    tracing::info!("hotwire: gameplay probe: tree{tree}");
                }
            }
            None => tracing::info!(mgr = %format!("{mgr:#x}"), "hotwire: gameplay probe: no top layer"),
        }
    }
}

/// Logs how long the menu tick takes, the slowest each 5 seconds while menus are up, so
/// a hover that costs frames shows in the log.
fn note_cost(took: std::time::Duration) {
    static WORST_US: AtomicU64 = AtomicU64::new(0);
    static SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    WORST_US.fetch_max(took.as_micros() as u64, Ordering::Relaxed);
    let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    match *since {
        Some(t) if now.duration_since(t) < std::time::Duration::from_secs(5) => {}
        _ => {
            if since.is_some() {
                let worst = WORST_US.swap(0, Ordering::Relaxed);
                tracing::info!(worst_us = worst, "hotwire: menu tick cost");
            }
            *since = Some(now);
        }
    }
}
