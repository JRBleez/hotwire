//! Hotwire: FasterMP, the multiplayer mod, as one of the mods on the Mods page.
//!
//! It comes from its authors' own site. `update.json` there names the newest build and the SHA-256
//! of its two files, and `update.sig` is their release key's signature of it; nothing is used that
//! doesn't match. It updates itself in game the same way, more often than the mod list does, so
//! what's installed is judged by its files and not by the list.
//!
//! The engine leaves FasterMP out unless it's started with [`ONLINE_ENV`], which Hotwire sets while
//! FasterMP is switched on.

use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    modstore::{self, FileRecord, Installed},
    mods::{self, Layout},
};

/// Its id in the mod list, from when it was called SixM.
pub const ID: &str = "sixm";
pub const NAME: &str = "FasterMP";
pub const ABOUT: &str = "Online play on other players' servers. In game, F8 opens the server list.";
/// The client, and the host the engine loads it with. Both sit in the mods folder.
pub const FILES: [&str; 2] = ["sixm.dll", "sixm_host.dll"];
pub const ONLINE_ENV: &str = "VODKA_PLAY_ONLINE";
/// FasterMP's note that it stays on the build of the server last played on. It lasts three days.
const PIN: &str = "sixm-server-build.txt";
const PIN_LASTS: Duration = Duration::from_secs(3 * 24 * 60 * 60);

const FROM: &str = "https://fastermp.app/downloads";
/// `RELEASE_KEY` in its `crates/larp-net/src/update.rs`.
const KEY: &str = "4ff860b1fac61cad8bddc5d74929ec740df2a81506e20d71ad8309efe26e0377";
const MAX_FILE: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Release {
    pub build: u32,
    sha256: String,
    host_sha256: String,
    /// Both downloads together.
    #[serde(skip)]
    pub bytes: u64,
}

impl Release {
    fn hashes(&self) -> [&str; 2] {
        [&self.sha256, &self.host_sha256]
    }

    pub fn version(&self) -> String {
        format!("build {}", self.build)
    }

    /// The two files in `dir` are this build.
    pub fn is_in(&self, dir: &Path) -> bool {
        FILES.iter().zip(self.hashes()).all(|(name, sha)| modstore::hash_file(&dir.join(name)).is_ok_and(|h| h.eq_ignore_ascii_case(sha)))
    }
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    (text.len() == N * 2 && text.is_ascii()).then_some(())?;
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Reads a manifest its authors signed.
fn read_release(manifest: &[u8], signature: &str) -> Result<Release> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let bad = "FasterMP's release isn't signed by its authors, so Hotwire won't use it. Try again later";
    let key = VerifyingKey::from_bytes(&unhex(KEY).context(bad)?)?;
    key.verify_strict(manifest, &Signature::from_bytes(&unhex(signature).context(bad)?)).ok().context(bad)?;
    let release: Release = serde_json::from_slice(manifest).context("FasterMP's release note can't be read")?;
    ensure!(release.hashes().iter().all(|h| unhex::<32>(h).is_some()), "FasterMP's release note can't be read");
    Ok(release)
}

fn fetch() -> Result<Release> {
    let client = mods::client_for(Duration::from_secs(20))?;
    // Past any copy kept on the way.
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs() / 20);
    let get = |name: &str| modstore::fetch(&client, &format!("{FROM}/{name}?release_check={stamp}"), 4096);
    let mut release = read_release(&get("update.json")?, &String::from_utf8(get("update.sig")?)?)?;
    for name in FILES {
        let head = client.head(format!("{FROM}/{name}")).send().and_then(|r| r.error_for_status());
        release.bytes += head.ok().and_then(|r| r.headers().get("content-length")?.to_str().ok()?.parse::<u64>().ok()).unwrap_or(0);
    }
    Ok(release)
}

static SEEN: Mutex<Option<(Instant, Option<Release>)>> = Mutex::new(None);

/// The newest build, asked for at most every ten minutes; `None` when its site can't be reached.
pub fn newest() -> Option<Release> {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, release)) = &*seen
        && at.elapsed() < Duration::from_secs(600)
    {
        return release.clone();
    }
    let release = fetch().ok();
    *seen = Some((Instant::now(), release.clone()));
    release
}

/// The newest build if it's known already.
pub fn known() -> Option<Release> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|(_, r)| r.clone())
}

/// Downloads the newest build into `staged`, laid out as the store wants it.
pub fn stage(staged: &Path, tell: &dyn Fn(&str, u64, Option<u64>)) -> Result<Installed> {
    let release = fetch().context("Couldn't get FasterMP's newest build from its site")?;
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), Some(release.clone())));
    let dir = staged.join("mods");
    fs::create_dir_all(&dir)?;
    let client = mods::client_for(Duration::from_secs(3600))?;
    let total = (release.bytes > 0).then_some(release.bytes);
    let label = format!("Downloading {NAME}");
    let mut done = 0;
    for (name, sha) in FILES.iter().zip(release.hashes()) {
        let mut from = client.get(format!("{FROM}/{name}")).send()?.error_for_status().with_context(|| label.clone())?.take(MAX_FILE + 1);
        let mut file = fs::File::create(dir.join(name))?;
        let (mut hash, mut buffer, mut size, mut last) = (Sha256::new(), vec![0u8; 256 * 1024], 0u64, Instant::now());
        tell(&label, done, total);
        loop {
            let read = from.read(&mut buffer).with_context(|| label.clone())?;
            if read == 0 {
                break;
            }
            size += read as u64;
            ensure!(size <= MAX_FILE, "{name} is bigger than expected");
            hash.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
            if last.elapsed() >= Duration::from_millis(150) {
                tell(&label, done + size, total);
                last = Instant::now();
            }
        }
        done += size;
        ensure!(modstore::hex(hash).eq_ignore_ascii_case(sha), "The download of {name} isn't the file its authors signed, so it wasn't installed. Try again in a few minutes");
    }
    Ok(Installed { version: release.version(), files: records(&dir)?, ..blank() })
}

fn blank() -> Installed {
    Installed { name: NAME.into(), author: NAME.into(), enabled: true, ..Installed::default() }
}

fn records(dir: &Path) -> Result<Vec<FileRecord>> {
    FILES.iter().map(|name| Ok(FileRecord { to: format!("{{mods}}/{name}"), sha256: modstore::hash_file(&dir.join(name))?, keep: false })).collect()
}

/// Asks again next time, whatever was seen before.
pub fn forget() {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Both files are in the mods folder.
pub fn present(layout: &Layout) -> bool {
    FILES.iter().all(|name| layout.mods_dir.join(name).is_file())
}

/// A copy that was put in the mods folder by hand, as the store would have it.
pub fn by_hand(layout: &Layout) -> Result<Installed> {
    Ok(Installed { files: records(&layout.mods_dir)?, ..blank() })
}

/// FasterMP wants to stay on the build of the server last played on.
pub fn pinned(layout: &Layout) -> bool {
    fs::metadata(layout.mods_dir.join(PIN)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < PIN_LASTS)
}

pub fn unpin(layout: &Layout) {
    let _ = fs::remove_file(layout.mods_dir.join(PIN));
}

/// Whether the game starts with FasterMP: it's switched on under Mods, or it was put there by hand
/// with its line in the test switches (how it was switched on before it was on that page).
pub fn on(layout: &Layout, game_dir: &Path) -> bool {
    if !present(layout) {
        return false;
    }
    let host = format!("{{mods}}/{}", FILES[1]);
    let managed = modstore::read_state(&layout.root)
        .is_ok_and(|s| s.mods.values().any(|m| m.enabled && m.files.iter().any(|f| f.to.eq_ignore_ascii_case(&host))));
    managed || crate::process::switched_online(game_dir)
}

#[cfg(test)]
pub fn pretend(release: Option<Release>) {
    *SEEN.lock().unwrap() = Some((Instant::now(), release));
}

#[cfg(test)]
pub fn release_of(build: u32, client: &[u8], host: &[u8]) -> Release {
    let sha = |b: &[u8]| modstore::hex(Sha256::new_with_prefix(b));
    Release { build, sha256: sha(client), host_sha256: sha(host), bytes: 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build 216's own manifest.
    const MANIFEST: &str = r#"{"build":216,"host_sha256":"430a51f463d30af66ffbeed43a80d21a75ca9cd9dd93e0b9a642973ef47cd188","servers":{"sixm-server-linux-x86_64":"d3c0409f21659d2b76d676d63fecc9ff8f9fa0798b11b01fe0fce436e85e5b96","sixm-server.exe":"e27c5277c5af1ebdd9989b7c23b7e87922d46238db13d63f196581d348b3ee83"},"sha256":"051e470722920b6a7f059e3bae0227735dd30ad2fd4460331db1b74977386cc3"}"#;
    const SIG: &str = "e2a634ef97b8fd9ad9c13eacf440113441bb25e63a1e80f6881311bbab25aa4425e87a5577f53d5b3e86e61d87bb3e5270bfa9a2c34e9e82dbb20771ba0af502";

    #[test]
    fn only_a_signed_release_counts() {
        let release = read_release(MANIFEST.as_bytes(), SIG).unwrap();
        assert_eq!(release.version(), "build 216");
        assert!(read_release(MANIFEST.replace("216", "217").as_bytes(), SIG).is_err());
        assert!(read_release(MANIFEST.as_bytes(), "").is_err());
        assert!(read_release(MANIFEST.as_bytes(), &SIG.replace('e', "f")).is_err());
    }

    #[test]
    #[ignore = "goes online"]
    fn live_fastermp() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = stage(dir.path(), &|_, _, _| {}).unwrap();
        let release = newest().unwrap();
        assert!(release.is_in(&dir.path().join("mods")));
        println!("{} {} MB", fresh.version, release.bytes / 1_000_000);
    }
}
