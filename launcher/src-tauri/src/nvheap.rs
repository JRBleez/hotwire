//! Hotwire: the NVIDIA shader heap upgrade card on Play. The engine (`hotwire-core.exe
//! nvprofile`) sets the driver's shader heap for itself at 1024 MiB at every start; the card
//! offers 2048 MiB on cards with 8 GB or more (1024 below) and the shader cache in a folder of
//! the engine's own with no size limit, so long sessions don't run the heap out (0x887A0005)
//! and other games can't evict the warm shaders. One Admin prompt. Idea and values from Vertex
//! (Neon and the Vertex Team), adapted by them from larp (CNF) and larp-rtx (Darner).

use std::path::Path;

use serde::Serialize;

use crate::process::command;

/// What the card shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NvHeap {
    /// NVIDIA's driver settings are here (an NVIDIA card on Windows).
    pub nvidia: bool,
    /// The heap the engine's driver profile has now, in MiB (512 is the driver's default).
    pub heap_mib: u32,
    /// The heap recommended for this card, in MiB.
    pub target_mib: u32,
    /// The shader cache is in the engine's own folder.
    pub cache_own: bool,
    /// The shader cache has no size limit (or 4 GiB or more).
    pub cache_unlimited: bool,
    /// Nothing left to do.
    pub done: bool,
    /// Why the status couldn't be read, if it couldn't.
    pub problem: Option<String>,
}

/// 2048 MiB on cards with 8 GB or more (or unknown), 1024 MiB below.
pub fn target_mib(vram_gb: f64) -> u32 {
    if vram_gb > 0.0 && vram_gb < 7.5 { 1024 } else { 2048 }
}

/// Reads `hotwire-core.exe nvprofile --status`'s line.
pub fn parse(line: &str, target: u32) -> NvHeap {
    let mut heap = NvHeap { target_mib: target, ..NvHeap::default() };
    let Some(rest) = line.lines().find_map(|l| l.trim().strip_prefix("hotwire-nvprofile ")) else {
        heap.problem = Some("the engine gave no NVIDIA profile status (needs the newest engine)".into());
        return heap;
    };
    if rest.starts_with("not_here") || rest.starts_with("refused") {
        heap.problem = Some(rest.to_owned());
        return heap;
    }
    heap.nvidia = true;
    for part in rest.split_whitespace() {
        match part.split_once('=') {
            Some(("heap_mib", v)) => heap.heap_mib = v.parse().unwrap_or(0),
            Some(("cache", v)) => heap.cache_own = v != "-",
            Some(("unlimited", v)) => heap.cache_unlimited = v == "1",
            _ => {}
        }
    }
    // A cache path with spaces splits into more words; any value but "-" counts.
    if let Some(after) = rest.split_once(" cache=") {
        heap.cache_own = !after.1.starts_with("- ") && after.1 != "-";
    }
    heap.done = heap.heap_mib >= target && heap.cache_own && heap.cache_unlimited;
    heap
}

/// The card's status for the engine at `exe`, on a card with `vram_gb`.
pub fn status(exe: &Path, root: &Path, vram_gb: f64) -> NvHeap {
    let target = target_mib(vram_gb);
    match command(exe).current_dir(root).args(["nvprofile", "--status"]).output() {
        Ok(out) => parse(&String::from_utf8_lossy(&out.stdout), target),
        Err(e) => NvHeap { target_mib: target, problem: Some(format!("couldn't run the engine: {e}")), ..NvHeap::default() },
    }
}

/// Applies the target heap and the engine's own shader cache, as Administrator (one prompt).
pub fn apply(exe: &Path, root: &Path, vram_gb: f64) -> NvHeap {
    let args = format!("nvprofile --heap-mb {} --isolate-cache", target_mib(vram_gb));
    let _ = crate::process::run_elevated(exe, root, &args);
    status(exe, root, vram_gb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_line_is_read() {
        let fresh = parse("hotwire-nvprofile heap_mib=1024 cache=- unlimited=0 in_profile=1\n", 2048);
        assert!(fresh.nvidia && !fresh.done && !fresh.cache_own);
        assert_eq!((fresh.heap_mib, fresh.target_mib), (1024, 2048));
        let done = parse(
            r"hotwire-nvprofile heap_mib=2048 cache=E:\Games\Hotwire App\engine\cache\nv-dxcache unlimited=1 in_profile=1",
            2048,
        );
        assert!(done.done && done.cache_own && done.cache_unlimited);
        let other = parse("hotwire-nvprofile not_here (no NVAPI)", 2048);
        assert!(!other.nvidia && other.problem.is_some());
        assert!(parse("something else", 2048).problem.is_some());
    }

    #[test]
    fn small_cards_get_1024() {
        assert_eq!(target_mib(6.0), 1024);
        assert_eq!(target_mib(8.0), 2048);
        assert_eq!(target_mib(16.0), 2048);
        assert_eq!(target_mib(0.0), 2048);
    }
}
