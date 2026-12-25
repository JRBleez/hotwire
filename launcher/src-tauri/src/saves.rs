//! Hotwire: the story saves, one by one, and save snapshots.
//!
//! The engine keeps each save container in its own folder (xgamesave.rs): the highest committed
//! `v<N>` is current, with a `manifest` and blobs named `0`, `1`, ... A story slot is a `SARC####`
//! container; its blob `0` begins with a plain `ASAV` header before the encrypted save body:
//!
//! | offset | what |
//! | ------ | ---- |
//! | 0x00 | `ASAV` |
//! | 0x20 | when it was saved, Unix seconds (u32) |
//! | 0x28 | the last mission's name, UTF-16, up to 128 characters |
//! | 0x128 | the container name (`SARC0008`), ASCII |
//! | 0x158 | completion, percent (f32) |
//!
//! Checked against 13 real slots: names, dates and completion rise from Day Release (17.82 %) to
//! Dealer's Choice (40.59 %); slot 15 is the autosave ("(Autosave) Dealer's Choice").
//!
//! A snapshot is a copy of the whole saves folder under `<data>/hotwire-snapshots/<id>/`, laid out
//! like a data folder (`<id>/7952987A/saves`), so restoring one is an import of that folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::pcsetup::TITLE;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    /// The container: `SARC0008`.
    pub name: String,
    /// The slot number (the container's digits).
    pub number: u32,
    /// The last mission, as the game names it.
    pub mission: String,
    /// When it was saved, Unix seconds.
    pub saved: u64,
    pub completion: Option<f32>,
    /// The game's autosave slot.
    pub autosave: bool,
    pub bytes: u64,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
}

fn utf16_at(b: &[u8], at: usize, chars: usize) -> String {
    let units: Vec<u16> = b
        .get(at..(at + chars * 2).min(b.len()))
        .unwrap_or_default()
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units).trim().to_owned()
}

/// A slot from the start of its save data (`head`, at least 0x180 bytes).
pub(crate) fn parse_slot(name: &str, head: &[u8], bytes: u64) -> Option<Slot> {
    if head.get(..4) != Some(b"ASAV") || head.len() < 0x168 {
        return None;
    }
    let number = name.trim_start_matches("SARC").parse().ok()?;
    let completion = u32_at(head, 0x158).map(f32::from_bits).filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
    let raw = utf16_at(head, 0x28, 128);
    let autosave = raw.starts_with("(Autosave)");
    let mission = raw.trim_start_matches("(Autosave)").trim().to_owned();
    Some(Slot {
        name: name.to_owned(),
        number,
        mission,
        autosave,
        saved: u64::from(u32_at(head, 0x20)?),
        completion,
        bytes,
    })
}

/// The current version folder of a container: the highest committed `v<N>`.
fn current_version(container: &Path) -> Option<PathBuf> {
    fs::read_dir(container)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let n: u64 = name.strip_prefix('v')?.parse().ok()?;
            e.path().join("manifest").is_file().then_some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, p)| p)
}

/// The story slots under a data folder, newest first.
pub fn slots(data_dir: &Path) -> Vec<Slot> {
    let saves = data_dir.join(TITLE).join("saves");
    let mut out = Vec::new();
    // saves/<user>/<service configuration>/<container~hash>
    for user in fs::read_dir(&saves).into_iter().flatten().flatten() {
        for config in fs::read_dir(user.path()).into_iter().flatten().flatten() {
            for container in fs::read_dir(config.path()).into_iter().flatten().flatten() {
                let folder = container.file_name().to_string_lossy().into_owned();
                let name = folder.split('~').next().unwrap_or_default().to_owned();
                if !name.starts_with("SARC") {
                    continue;
                }
                let Some(version) = current_version(&container.path()) else { continue };
                let data = version.join("0");
                let bytes = fs::metadata(&data).map_or(0, |m| m.len());
                let mut head = vec![0; 0x180];
                let read = fs::File::open(&data).and_then(|mut f| {
                    use std::io::Read;
                    let n = f.read(&mut head)?;
                    head.truncate(n);
                    Ok(())
                });
                if read.is_ok() {
                    if let Some(slot) = parse_slot(&name, &head, bytes) {
                        out.push(slot);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.saved.cmp(&a.saved).then(a.number.cmp(&b.number)));
    out
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Its folder name, which is also its id.
    pub id: String,
    pub label: String,
    /// When it was taken, Unix seconds.
    pub taken: u64,
    /// The folder to restore from (a data folder).
    pub dir: PathBuf,
    pub slots: Vec<Slot>,
}

fn snapshots_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("hotwire-snapshots")
}

/// A label made safe for a folder name.
fn safe(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '-' })
        .collect();
    s.trim().chars().take(60).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Copies the saves of `data_dir` into a new snapshot.
pub fn take(data_dir: &Path, label: &str) -> Result<Snapshot> {
    let from = data_dir.join(TITLE).join("saves");
    if !from.is_dir() {
        bail!("No saves yet to snapshot.");
    }
    let taken = now();
    let label = if label.trim().is_empty() { "Snapshot".to_owned() } else { label.trim().to_owned() };
    let mut id = format!("{taken} {}", safe(&label));
    let mut n = 2;
    while snapshots_dir(data_dir).join(&id).exists() {
        id = format!("{taken} {} {n}", safe(&label));
        n += 1;
    }
    let dir = snapshots_dir(data_dir).join(&id);
    let to = dir.join(TITLE).join("saves");
    crate::pcsetup::copy_tree(&from, &to).context("Copying the saves")?;
    fs::write(dir.join("label.txt"), &label).ok();
    Ok(Snapshot { slots: slots(&dir), id, label, taken, dir })
}

/// Every snapshot, newest first.
pub fn list(data_dir: &Path) -> Vec<Snapshot> {
    let mut out: Vec<Snapshot> = fs::read_dir(snapshots_dir(data_dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(TITLE).join("saves").is_dir())
        .map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let dir = e.path();
            let taken = id.split(' ').next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let label = fs::read_to_string(dir.join("label.txt")).unwrap_or_else(|_| id.splitn(2, ' ').nth(1).unwrap_or(&id).to_owned());
            Snapshot { slots: slots(&dir), id, label, taken, dir }
        })
        .collect();
    out.sort_by(|a, b| b.taken.cmp(&a.taken));
    out
}

fn snapshot_dir(data_dir: &Path, id: &str) -> Result<PathBuf> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        bail!("Not a snapshot: {id}");
    }
    let dir = snapshots_dir(data_dir).join(id);
    if !dir.join(TITLE).join("saves").is_dir() {
        bail!("That snapshot is gone.");
    }
    Ok(dir)
}

/// Puts a snapshot's saves back. The saves there now are snapshotted first, so nothing is lost.
pub fn restore(data_dir: &Path, id: &str) -> Result<String> {
    let dir = snapshot_dir(data_dir, id)?;
    let before = if data_dir.join(TITLE).join("saves").is_dir() { Some(take(data_dir, "Before restoring")?) } else { None };
    let from = dir.join(TITLE).join("saves");
    let to = data_dir.join(TITLE).join("saves");
    if to.exists() {
        fs::remove_dir_all(&to).with_context(|| format!("Clearing {}", to.display()))?;
    }
    let copied = crate::pcsetup::copy_tree(&from, &to).context("Copying the snapshot back")?;
    let kept = before.map_or(String::new(), |s| format!(" Your saves from before are kept as the snapshot \"{}\".", s.label));
    Ok(format!("Restored {copied} save files.{kept}"))
}

pub fn delete(data_dir: &Path, id: &str) -> Result<()> {
    let dir = snapshot_dir(data_dir, id)?;
    fs::remove_dir_all(&dir).with_context(|| format!("Deleting {}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(mission: &str, saved: u32, completion: f32, ms: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x180];
        b[..4].copy_from_slice(b"ASAV");
        b[0x20..0x24].copy_from_slice(&saved.to_le_bytes());
        for (i, u) in mission.encode_utf16().enumerate() {
            b[0x28 + i * 2..0x2a + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        b[0x158..0x15c].copy_from_slice(&completion.to_bits().to_le_bytes());
        b[0x160..0x164].copy_from_slice(&ms.to_le_bytes());
        b
    }

    #[test]
    fn reads_a_story_slot_header_like_the_game_writes_it() {
        // From a real save: "Thrillbillies", 24 Dec 2026 09:36 UTC, 36.63 %.
        let slot = parse_slot("SARC0008", &head("Thrillbillies", 1_798_104_989, 36.63, 43_793_239), 444_480).unwrap();
        assert_eq!(slot.number, 8);
        assert_eq!(slot.mission, "Thrillbillies");
        assert_eq!(slot.saved, 1_798_104_989);
        assert!((slot.completion.unwrap() - 36.63).abs() < 0.01);
        assert!(!slot.autosave);
        let auto = parse_slot("SARC0015", &head("(Autosave) Dealer's Choice", 1, 40.59, 0), 1).unwrap();
        assert!(auto.autosave);
        assert_eq!(auto.mission, "Dealer's Choice");
        assert!(parse_slot("SARC0001", b"nope", 4).is_none());
    }

    #[test]
    fn snapshots_copy_restore_and_keep_what_was_there() {
        let data = std::env::temp_dir().join(format!("hotwire-snap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let slot_dir = |root: &Path, name: &str| root.join(TITLE).join("saves").join("u").join("c").join(format!("{name}~x")).join("v1");
        let make = |root: &Path, name: &str, mission: &str, at: u32| {
            let v = slot_dir(root, name);
            fs::create_dir_all(&v).unwrap();
            fs::write(v.join("manifest"), b"m").unwrap();
            fs::write(v.join("0"), head(mission, at, 10.0, 60_000)).unwrap();
        };
        make(&data, "SARC0001", "First", 100);
        let snap = take(&data, "Before the heist").unwrap();
        assert_eq!(snap.slots.len(), 1);
        make(&data, "SARC0002", "Second", 200);
        assert_eq!(slots(&data).len(), 2);
        assert_eq!(slots(&data)[0].mission, "Second", "newest first");
        let note = restore(&data, &snap.id).unwrap();
        assert!(note.contains("Before restoring"), "{note}");
        assert_eq!(slots(&data).iter().map(|s| s.mission.as_str()).collect::<Vec<_>>(), ["First"]);
        let all = list(&data);
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|s| s.label == "Before restoring" && s.slots.len() == 2));
        delete(&data, &snap.id).unwrap();
        assert!(restore(&data, "../x").is_err());
        let _ = fs::remove_dir_all(&data);
    }
}
