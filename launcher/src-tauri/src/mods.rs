//! Hotwire: one-click Kerosene (the story-mode mod menu by ACDevkit) and `.asi` add-ons.
//!
//! Layout, from Kerosene's own INSTALL.txt:
//! - VODKA and Hotwire's engine (VODKA-based): `xinput1_4.dll` (the loader) and `mods\` beside the
//!   engine program (vodka.exe or hotwire-core.exe).
//!
//! `mods\` holds `ViceHook.dll` (the script hook), `Kerosene.asi` (the menu), `Kerosene\` (its data,
//! including the user's own settings, which release zips never contain) and any add-on `.asi` files.
//! Everything Hotwire replaces or removes is moved into `Kerosene-backup\<time>\` first.
//!
//! Hotwire's engine loads `mods\*.dll` and `mods\*.asi` itself, so the loader DLL is only one way in:
//! switching every mod off also leaves a marker ([`Layout::off_marker`]) that makes the launcher start
//! the game with `LARP_NO_MODS=1`. While VISE is on (see `modstore`), Kerosene and the add-ons that run
//! on ViceHook live in `plugins\` instead ([`Layout::hook_dir`]).

use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::config::Config;

const MAX_ZIP: u64 = 128 * 1024 * 1024;
const MAX_ENTRY: u64 = 64 * 1024 * 1024;
const MAX_TOTAL: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_SUMS: u64 = 64 * 1024;
const FEEDS: &[(&str, &str)] = &[
    ("GitHub", "https://api.github.com/repos/ACDevkit/Kerosene/releases?per_page=20"),
    ("git.kerosene.gg", "https://git.kerosene.gg/api/v1/repos/ACDevKit/Kerosene/releases?limit=20"),
];
const PROGRESS_ID: &str = "kerosene";
/// Kerosene's own files: never written by an add-on import.
const CORE_FILES: &[&str] = &["Kerosene.asi", "ViceHook.dll"];

#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
    pub loader_dir: PathBuf,
    pub mods_dir: PathBuf,
}

impl Layout {
    pub fn for_config(config: &Config) -> Result<Self> {
        let exe = &config.paths.larp_exe;
        ensure!(exe.is_file(), "Set up the engine first: Hotwire needs to know where the engine program is");
        let exe_dir = exe.parent().context("The engine path has no folder")?.to_owned();
        Ok(Self { mods_dir: exe_dir.join("mods"), loader_dir: exe_dir.clone(), root: exe_dir })
    }

    fn loader(&self) -> PathBuf {
        self.loader_dir.join("xinput1_4.dll")
    }

    /// Hotwire: the loader while every mod is switched off.
    fn loader_off(&self) -> PathBuf {
        self.loader_dir.join("xinput1_4.dll.off")
    }

    /// Hotwire: there while every mod is switched off.
    fn off_marker(&self) -> PathBuf {
        self.root.join("hotwire-mods-off.txt")
    }

    /// Where ViceHook mods (Kerosene and its add-ons) are now.
    fn hook_dir(&self) -> PathBuf {
        if crate::modstore::hosted(&self.root) { self.root.join("plugins") } else { self.mods_dir.clone() }
    }

    fn backup_dir(&self, what: &str) -> PathBuf {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        self.root.join("Kerosene-backup").join(format!("{what}-{stamp}"))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Addon {
    pub name: String,
    pub enabled: bool,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsStatus {
    pub mods_dir: PathBuf,
    pub loader_dir: PathBuf,
    /// Installed Kerosene version ("unknown" when Kerosene.asi has no version tag).
    pub kerosene: Option<String>,
    /// Hotwire: Kerosene is switched on (`Kerosene.asi`, not `Kerosene.asi.off`).
    pub kerosene_on: bool,
    /// Hotwire: mods load at all (the loader is `xinput1_4.dll`, not `xinput1_4.dll.off`).
    pub mods_on: bool,
    pub vice_hook: bool,
    pub loader: bool,
    /// An xinput1_4.dll is there but Kerosene's script hook isn't: probably another mod's loader.
    pub foreign_loader: bool,
    pub addons: Vec<Addon>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub source: String,
    pub zip_name: String,
    pub zip_url: String,
    pub zip_bytes: u64,
    pub sums_url: String,
}

#[derive(Serialize, Clone)]
struct Progress<'a> {
    id: &'a str,
    message: &'a str,
    bytes: u64,
    total: Option<u64>,
}

pub fn progress(app: &AppHandle, message: &str, bytes: u64, total: Option<u64>) {
    let _ = app.emit("runtime-progress", Progress { id: PROGRESS_ID, message, bytes, total });
}

/* ------------------------------------------------------------------ status */

pub fn status(layout: &Layout) -> ModsStatus {
    let hosted = crate::modstore::hosted(&layout.root);
    let asi = layout.hook_dir().join("Kerosene.asi");
    let asi_off = layout.hook_dir().join("Kerosene.asi.off");
    let kerosene_on = asi.is_file();
    let kerosene = [&asi, &asi_off]
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| asi_version(p).unwrap_or_else(|| "unknown".to_owned()));
    let vice_hook = hosted || layout.mods_dir.join("ViceHook.dll").is_file();
    let loader = layout.loader().is_file() || layout.loader_off().is_file();
    ModsStatus {
        mods_dir: layout.mods_dir.clone(),
        loader_dir: layout.loader_dir.clone(),
        kerosene,
        kerosene_on,
        mods_on: mods_on(layout),
        vice_hook,
        loader,
        foreign_loader: loader && !vice_hook && !layout.root.join("vise_core.dll").is_file(),
        addons: addons(layout),
    }
}

/// The `.asi` and `.dll` files the player put there; the mod browser's own are listed with their mod.
pub fn addons(layout: &Layout) -> Vec<Addon> {
    let owned = crate::modstore::Store::new(layout).owned_paths();
    let mut dirs = vec![layout.mods_dir.clone()];
    if layout.hook_dir() != layout.mods_dir {
        dirs.push(layout.hook_dir());
    }
    let mut out: Vec<Addon> = dirs
        .iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter(|entry| !owned.contains(&entry.path().to_string_lossy().to_ascii_lowercase()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let enabled = if lower.ends_with(".asi") || lower.ends_with(".dll") {
                true
            } else if lower.ends_with(".asi.off") || lower.ends_with(".dll.off") {
                false
            } else {
                return None;
            };
            let shown = if enabled { name.clone() } else { name[..name.len() - 4].to_owned() };
            if CORE_FILES.iter().chain(&crate::fastermp::FILES).any(|c| shown.eq_ignore_ascii_case(c)) {
                return None;
            }
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            entry.file_type().ok().filter(|t| t.is_file())?;
            Some(Addon { name: shown, enabled, bytes })
        })
        .collect();
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

/// Kerosene's version, read the way its own update.bat does: a `KEROSENE-VERSION:x:` tag, else `\0vX.Y.Z\0`.
fn asi_version(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    version_in(&bytes)
}

fn version_in(bytes: &[u8]) -> Option<String> {
    let tag = b"KEROSENE-VERSION:";
    if let Some(at) = find(bytes, tag) {
        let rest = &bytes[at + tag.len()..];
        let end = rest.iter().take(40).position(|&b| b == b':')?;
        let v = std::str::from_utf8(&rest[..end]).ok()?;
        if !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) {
            return Some(v.to_owned());
        }
    }
    let mut i = 0;
    while let Some(at) = find(&bytes[i..], b"\0v") {
        let start = i + at + 2;
        let rest = &bytes[start..];
        if let Some(end) = rest.iter().take(32).position(|&b| b == 0) {
            if let Ok(v) = std::str::from_utf8(&rest[..end])
                && version_key(v).is_some()
            {
                return Some(v.to_owned());
            }
        }
        i = start;
    }
    None
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Sort key for `X.Y.Z[-alpha|beta|rcN]`: a release beats its pre-releases.
fn version_key(v: &str) -> Option<(u32, u32, u32, u8, u32)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let (rank, n) = match pre {
        None => (9, 0),
        Some(p) => {
            let digits = p.find(|c: char| c.is_ascii_digit()).unwrap_or(p.len());
            let (word, num) = p.split_at(digits);
            if !word.chars().all(|c| c.is_ascii_alphabetic()) {
                return None;
            }
            let rank = match word.to_ascii_lowercase().as_str() {
                "alpha" => 1,
                "beta" => 2,
                "rc" => 3,
                _ => 0,
            };
            (rank, if num.is_empty() { 0 } else { num.parse().ok()? })
        }
    };
    Some((major, minor, patch, rank, n))
}

/* ----------------------------------------------------------------- release */

pub fn client() -> Result<Client> {
    client_for(Duration::from_secs(600))
}

/// A client that gives one download at most `limit`.
pub fn client_for(limit: Duration) -> Result<Client> {
    let builder = Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(limit)
        .user_agent(concat!("Hotwire/", env!("CARGO_PKG_VERSION")));
    // Only the online tests, which may run behind a proxy with its own certificate.
    #[cfg(test)]
    let builder = match std::env::var("SSL_CERT_FILE") {
        Ok(file) => reqwest::Certificate::from_pem_bundle(&fs::read(file)?)?.into_iter().fold(builder, |b, cert| b.add_root_certificate(cert)),
        Err(_) => builder,
    };
    Ok(builder.build()?)
}

/// The newest Kerosene release with a LarpCity/VODKA zip and its SHA-256 list (GitHub, else the mirror).
pub fn latest() -> Result<Release> {
    let client = client()?;
    let mut errors = Vec::new();
    for (source, url) in FEEDS {
        match fetch_feed(&client, source, url) {
            Ok(Some(release)) => return Ok(release),
            Ok(None) => errors.push(format!("{source}: no release with the LarpCity zip and its checksums")),
            Err(error) => errors.push(format!("{source}: {error:#}")),
        }
    }
    bail!("Couldn't find Kerosene's newest release ({})", errors.join("; "))
}

fn fetch_feed(client: &Client, source: &str, url: &str) -> Result<Option<Release>> {
    let text = client
        .get(url)
        .header("Accept", "application/json")
        .send()?
        .error_for_status()?
        .text()?;
    let releases: serde_json::Value = serde_json::from_str(&text).context("Reading the release list")?;
    Ok(pick_release(&releases, source))
}

fn pick_release(releases: &serde_json::Value, source: &str) -> Option<Release> {
    let mut best: Option<((u32, u32, u32, u8, u32), Release)> = None;
    for r in releases.as_array()? {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else { continue };
        let version = tag.trim_start_matches('v').to_owned();
        let Some(key) = version_key(&version) else { continue };
        let zip_name = format!("kerosene-{}-larp.zip", version.to_ascii_lowercase());
        let sums_name = format!("kerosene-{}-sha256sums.txt", version.to_ascii_lowercase());
        let assets = r["assets"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let find_asset = |name: &str| {
            assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        };
        let (Some(zip), Some(sums)) = (find_asset(&zip_name), find_asset(&sums_name)) else { continue };
        let (Some(zip_url), Some(sums_url)) = (zip["browser_download_url"].as_str(), sums["browser_download_url"].as_str()) else {
            continue;
        };
        if !zip_url.starts_with("https://") || !sums_url.starts_with("https://") {
            continue;
        }
        let release = Release {
            version,
            source: source.to_owned(),
            zip_name: zip["name"].as_str().unwrap_or(&zip_name).to_owned(),
            zip_url: zip_url.to_owned(),
            zip_bytes: zip["size"].as_u64().unwrap_or(0),
            sums_url: sums_url.to_owned(),
        };
        if best.as_ref().is_none_or(|(k, _)| key > *k) {
            best = Some((key, release));
        }
    }
    best.map(|(_, r)| r)
}

fn expected_hash(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
        (name.eq_ignore_ascii_case(file) && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn download(app: &AppHandle, client: &Client, url: &str, label: &str, limit: u64) -> Result<NamedTempFile> {
    let mut response = client.get(url).send()?.error_for_status().with_context(|| format!("Downloading {label}"))?;
    let total = response.content_length();
    ensure!(total.is_none_or(|t| t <= limit), "{label} is bigger than expected");
    let mut file = NamedTempFile::new()?;
    let mut buffer = vec![0u8; 128 * 1024];
    let mut bytes = 0u64;
    let mut last = Instant::now();
    loop {
        let read = response.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        ensure!(bytes <= limit, "{label} is bigger than expected");
        file.write_all(&buffer[..read])?;
        if last.elapsed() >= Duration::from_millis(100) {
            progress(app, &format!("Downloading {label}"), bytes, total);
            last = Instant::now();
        }
    }
    progress(app, &format!("Downloading {label}"), bytes, total);
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

pub fn sha256_of(file: &mut fs::File) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    std::io::copy(file, &mut hash)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads the newest release, checks it against the release's SHA-256 list and installs it.
pub fn install_latest(app: &AppHandle, layout: &Layout, replace_loader: bool) -> Result<String> {
    progress(app, "Finding the newest Kerosene", 0, None);
    let release = latest()?;
    let client = client()?;
    let mut sums_file = download(app, &client, &release.sums_url, "the checksum list", MAX_SUMS)?;
    let mut sums = String::new();
    sums_file.as_file_mut().read_to_string(&mut sums)?;
    let want = expected_hash(&sums, &release.zip_name)
        .with_context(|| format!("{} isn't in the release's checksum list", release.zip_name))?;
    let mut zip = download(app, &client, &release.zip_url, &format!("Kerosene {}", release.version), MAX_ZIP)?;
    let got = sha256_of(zip.as_file_mut())?;
    ensure!(got == want, "The download doesn't match Kerosene's published checksum, so nothing was installed. Try again later.");
    progress(app, "Installing", 0, None);
    let version = install_zip_file(layout, zip.as_file_mut(), replace_loader)?;
    progress(app, "Done", 0, None);
    Ok(version)
}

/* ----------------------------------------------------------------- install */

fn is_kerosene_zip<R: Read + Seek>(archive: &mut ZipArchive<R>) -> bool {
    archive.by_name("mods/Kerosene.asi").is_ok() && archive.by_name("bin/xinput1_4.dll").is_ok()
}

/// The version in a Kerosene release zip for engines like Hotwire's; `None` for any other file.
pub fn kerosene_zip(path: &Path) -> Option<String> {
    let mut archive = ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    if !is_kerosene_zip(&mut archive) {
        return None;
    }
    let mut bytes = Vec::new();
    archive.by_name("mods/Kerosene.asi").ok()?.take(MAX_ENTRY).read_to_end(&mut bytes).ok()?;
    Some(version_in(&bytes).unwrap_or_default())
}

/// A path inside the zip, as plain relative components (no `..`, no drive or root).
pub fn clean_rel(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

pub struct Writer {
    root: PathBuf,
    backup: PathBuf,
    total: u64,
    backed_up: bool,
}

impl Writer {
    pub fn new(layout: &Layout, what: &str) -> Self {
        Self { root: layout.root.clone(), backup: layout.backup_dir(what), total: 0, backed_up: false }
    }

    /// Moves an existing file or folder into the backup folder, keeping its path under the engine root.
    pub fn stash(&mut self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }
        let rel = path.strip_prefix(&self.root).map(Path::to_owned).unwrap_or_else(|_| PathBuf::from(path.file_name().unwrap_or_default()));
        let dest = self.backup.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(path, &dest).or_else(|_| {
            if path.is_dir() {
                bail!("Couldn't move {} to the backup folder", path.display())
            }
            fs::copy(path, &dest)?;
            fs::remove_file(path)?;
            Ok(())
        })
        .with_context(|| format!("Backing up {}", path.display()))?;
        self.backed_up = true;
        Ok(())
    }

    fn write(&mut self, mut source: impl Read, dest: &Path) -> Result<()> {
        let parent = dest.parent().context("Bad destination")?;
        fs::create_dir_all(parent)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        let bytes = std::io::copy(&mut (&mut source).take(MAX_ENTRY + 1), &mut temp)?;
        ensure!(bytes <= MAX_ENTRY, "{} is too big", dest.display());
        self.total += bytes;
        ensure!(self.total <= MAX_TOTAL, "The zip unpacks to more than Hotwire allows");
        if dest.is_file() {
            temp.seek(SeekFrom::Start(0))?;
            if same_contents(temp.as_file_mut(), dest)? {
                return Ok(());
            }
            self.stash(dest)?;
        }
        temp.as_file().sync_all()?;
        temp.persist(dest).with_context(|| format!("Writing {}", dest.display()))?;
        Ok(())
    }
}

fn same_contents(file: &mut fs::File, path: &Path) -> Result<bool> {
    let meta = fs::metadata(path)?;
    if meta.len() != file.metadata()?.len() {
        return Ok(false);
    }
    let a = sha256_of(file)?;
    let b = sha256_of(&mut fs::File::open(path)?)?;
    Ok(a == b)
}

fn install_zip_file(layout: &Layout, file: &mut fs::File, replace_loader: bool) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut archive = ZipArchive::new(file).context("That isn't a zip file Hotwire can open")?;
    ensure!(is_kerosene_zip(&mut archive), "That zip isn't a Kerosene release for Hotwire or VODKA (it needs bin\\xinput1_4.dll and mods\\Kerosene.asi). Use the Kerosene-…-larp.zip, not the victory-darner one.");
    ensure!(archive.len() <= MAX_ENTRIES, "That zip has too many files");
    switch_on_for_install(layout)?;
    let before = status(layout);
    ensure!(
        !before.foreign_loader || replace_loader,
        "Another mod's xinput1_4.dll is already next to the engine. Confirm to replace it (it's kept in Kerosene-backup)."
    );
    let version = {
        let mut asi = archive.by_name("mods/Kerosene.asi")?;
        let mut bytes = Vec::new();
        (&mut asi).take(MAX_ENTRY).read_to_end(&mut bytes)?;
        version_in(&bytes).unwrap_or_else(|| "unknown".to_owned())
    };
    // VISE has a loader and a ViceHook of its own; a ViceHook from the mod browser is newer than this one.
    let hosted = crate::modstore::hosted(&layout.root);
    let own_hook = !hosted && !crate::modstore::read_state(&layout.root)?.mods.contains_key("vicehook");
    let hook_dir = layout.hook_dir();
    let mut writer = Writer::new(layout, "kerosene");
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = clean_rel(entry.name()) else { continue };
        let mut parts = rel.components();
        let first = parts.next().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let rest: PathBuf = parts.collect();
        let dest = match first.as_str() {
            "mods" if rest == Path::new("ViceHook.dll") && !own_hook => continue,
            "bin" if hosted => continue,
            "mods" if !rest.as_os_str().is_empty() => hook_dir.join(&rest),
            "bin" if rest == Path::new("xinput1_4.dll") => layout.loader(),
            // Kerosene's SDL3 is only for engines that ship none; never replace the engine's own.
            "sdl3" if rest == Path::new("SDL3.dll") => {
                let dest = layout.loader_dir.join("SDL3.dll");
                if dest.exists() {
                    continue;
                }
                dest
            }
            "licenses" if !rest.as_os_str().is_empty() => hook_dir.join("Kerosene").join("licenses").join(&rest),
            _ => continue,
        };
        writer.write(entry, &dest)?;
    }
    Ok(version)
}

/// Installs Kerosene from a zip the user picked (for offline installs).
pub fn install_from_zip(layout: &Layout, path: &Path, replace_loader: bool) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("Opening {}", path.display()))?;
    ensure!(file.metadata()?.len() <= MAX_ZIP, "That zip is bigger than a Kerosene release");
    install_zip_file(layout, &mut file, replace_loader)
}

/// Moves Kerosene (loader, script hook, menu and its folder, settings included) into Kerosene-backup.
/// Add-ons stay in the mods folder.
pub fn uninstall(layout: &Layout) -> Result<PathBuf> {
    let st = status(layout);
    ensure!(st.kerosene.is_some() || st.vice_hook, "Kerosene isn't installed for this engine");
    let state = crate::modstore::read_state(&layout.root)?;
    let needed: Vec<&str> = state.mods.values().filter(|m| m.needs.iter().any(|n| n == "kerosene")).map(|m| m.name.as_str()).collect();
    ensure!(needed.is_empty(), "Kerosene is needed by {}. Remove those first, or switch Kerosene off instead", needed.join(", "));
    let mut writer = Writer::new(layout, "uninstalled");
    if st.loader && st.vice_hook && !state.hosted {
        writer.stash(&layout.loader())?;
        writer.stash(&layout.loader_off())?;
    }
    for name in ["Kerosene.asi", "Kerosene.asi.off", "Kerosene"] {
        writer.stash(&layout.hook_dir().join(name))?;
    }
    // Its script hook stays while other mods run on it.
    if !state.mods.values().any(|m| m.hooked) && !state.mods.contains_key("vicehook") {
        writer.stash(&layout.mods_dir.join("ViceHook.dll"))?;
        writer.stash(&layout.mods_dir.join("ViceHook.dll.off"))?;
    }
    Ok(writer.backup)
}

/* ------------------------------------------------------------------ add-ons */

fn plain_name(name: &str) -> Result<&str> {
    ensure!(
        !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != "..",
        "Bad mod name"
    );
    Ok(name)
}

/// Whether mods load at all.
pub fn mods_on(layout: &Layout) -> bool {
    // (Hotwire up to 0.8.3 only renamed the loader.)
    !layout.off_marker().is_file() && (layout.loader().is_file() || !layout.loader_off().is_file())
}

/// Switches every mod on or off at once. The marker makes the launcher start the game with
/// `LARP_NO_MODS=1`, since the engine loads the mods folder itself; the loader DLL (Kerosene's or
/// VISE's `xinput1_4.dll`) is kept as `xinput1_4.dll.off` meanwhile. Nothing else moves.
pub fn set_mods_on(layout: &Layout, on: bool) -> Result<()> {
    let (dll, off, marker) = (layout.loader(), layout.loader_off(), layout.off_marker());
    if on {
        if dll.is_file() {
            // Both: the plain one is newer (an install while off); the old copy goes.
            if off.is_file() {
                fs::remove_file(&off).with_context(|| format!("Removing {}", off.display()))?;
            }
        } else if off.is_file() {
            fs::rename(&off, &dll).with_context(|| format!("Renaming {}", off.display()))?;
        }
        if marker.is_file() {
            fs::remove_file(&marker).with_context(|| format!("Removing {}", marker.display()))?;
        }
        return Ok(());
    }
    if dll.is_file() {
        if off.is_file() {
            fs::remove_file(&off).with_context(|| format!("Removing {}", off.display()))?;
        }
        fs::rename(&dll, &off).with_context(|| format!("Renaming {}", dll.display()))?;
    }
    fs::write(&marker, "Hotwire: every mod is switched off (Mods, All mods). Hotwire removes this file when you switch them on.\r\n")
        .with_context(|| format!("Writing {}", marker.display()))
}

/// An install puts the files back on: a switched-off Kerosene or loader is switched on first,
/// so the new files don't land beside an `.off` copy.
fn switch_on_for_install(layout: &Layout) -> Result<()> {
    let asi = layout.hook_dir().join("Kerosene.asi");
    let asi_off = layout.hook_dir().join("Kerosene.asi.off");
    if asi_off.is_file() && !asi.exists() {
        fs::rename(&asi_off, &asi).with_context(|| format!("Renaming {}", asi_off.display()))?;
    }
    set_mods_on(layout, true)
}

/// The folder a plain add-on is in (`mods`, or `plugins` while VISE runs it).
fn dir_of(layout: &Layout, name: &str) -> PathBuf {
    let hook = layout.hook_dir();
    if hook.join(name).exists() || hook.join(format!("{name}.off")).exists() { hook } else { layout.mods_dir.clone() }
}

/// Where an add-on's file is, on or off.
pub fn addon_path(layout: &Layout, name: &str) -> PathBuf {
    let on = dir_of(layout, name).join(name);
    if on.is_file() { on } else { on.with_file_name(format!("{name}.off")) }
}

pub fn set_enabled(layout: &Layout, name: &str, enabled: bool) -> Result<()> {
    let name = plain_name(name)?;
    let lower = name.to_ascii_lowercase();
    ensure!(lower.ends_with(".asi") || lower.ends_with(".dll"), "Only .asi and .dll add-ons can be switched on and off");
    let dir = dir_of(layout, name);
    let on = dir.join(name);
    let off = dir.join(format!("{name}.off"));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    if !from.exists() {
        return Ok(());
    }
    ensure!(!to.exists(), "Both {name} and {name}.off exist; remove one first");
    fs::rename(&from, &to).with_context(|| format!("Renaming {}", from.display()))
}

pub fn remove(layout: &Layout, name: &str) -> Result<()> {
    let name = plain_name(name)?;
    ensure!(!CORE_FILES.iter().any(|c| c.eq_ignore_ascii_case(name)), "Uninstall Kerosene instead");
    let mut writer = Writer::new(layout, "removed");
    let dir = dir_of(layout, name);
    for path in [dir.join(name), dir.join(format!("{name}.off"))] {
        writer.stash(&path)?;
    }
    ensure!(writer.backed_up, "{name} isn't in the mods folder");
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub added: Vec<String>,
    /// Helpers (list ids) the new mods need that aren't there yet.
    pub missing: Vec<String>,
    /// Programs that came with a mod and were left out.
    pub programs: Vec<String>,
}

/// Installs mods from files the player picked. A Kerosene release zip is installed as Kerosene;
/// everything else goes through the mod store, which works out where its files belong.
pub fn import(layout: &Layout, files: &[PathBuf], replace_loader: bool, list: Option<&crate::modstore::List>) -> Result<ImportResult> {
    ensure!(!files.is_empty(), "Pick at least one file");
    let mut out = ImportResult::default();
    for path in files {
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let shown = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ensure!(path.is_file(), "{} isn't a file", path.display());
        match ext.as_str() {
            "asi" | "dll" | "luau" | "zip" => {
                ensure!(!CORE_FILES.iter().any(|c| c.eq_ignore_ascii_case(&shown)), "To install or update Kerosene itself, use its Install button or its release zip");
                if ext == "zip" {
                    let mut file = fs::File::open(path).with_context(|| format!("Opening {}", path.display()))?;
                    let mut archive = ZipArchive::new(&mut file).with_context(|| format!("{shown} isn't a zip Hotwire can open"))?;
                    if is_kerosene_zip(&mut archive) {
                        drop(archive);
                        let version = install_zip_file(layout, &mut file, replace_loader)?;
                        out.added.push(format!("Kerosene {version}"));
                        continue;
                    }
                }
                let one = crate::modstore::Store::new(layout).import(path, list).with_context(|| format!("Installing {shown}"))?;
                out.added.push(one.name);
                out.programs.extend(one.programs);
                for need in one.missing {
                    if !out.missing.contains(&need) {
                        out.missing.push(need);
                    }
                }
            }
            "7z" | "rar" => bail!("{shown}: Hotwire can't open .{ext} files. Unpack it, zip the folder (right-click, Compress to ZIP file) and drop that here"),
            _ => bail!("{shown}: Hotwire installs .zip, .asi, .dll and .luau mods"),
        }
    }
    Ok(out)
}

/// Kerosene's extra hotkeys (clean screen, Ghost Observer, noclip, first person). Hotwire leaves them unbound by
/// default (JRadBleez, Dec 13): set one in Kerosene's Settings > Hotkeys and it stays. The menu key is Kerosene's own
/// choice (it treats Hotwire like VODKA: F4).
const KEROSENE_UNBOUND: [&str; 4] = ["clean_key", "ghost_key", "noclip_key", "first_person_key"];

/// The keys Hotwire 0.5 wrote for those, cleared once by `kerosene_hotkeys`.
const KEROSENE_OLD_KEYS: [(&str, &str); 4] =
    [("clean_key", "F3"), ("ghost_key", "F2"), ("noclip_key", "F11"), ("first_person_key", "F12")];

/// Marks that the keys Hotwire 0.5 wrote were cleared, so a key the user later picks (even the same one) stays.
const KEROSENE_CLEARED_MARK: &str = ".hotwire-hotkeys-cleared";

/// Leaves Kerosene's extra hotkeys unbound in `mods\Kerosene\settings.ini` wherever they are still automatic
/// (missing, empty or `auto`), and once clears the ones Hotwire 0.5 filled in. Keys the user picked in Kerosene are
/// kept. Nothing happens without Kerosene. True when the file changed.
pub fn kerosene_hotkeys(layout: &Layout) -> Result<bool> {
    if !layout.hook_dir().join("Kerosene.asi").is_file() {
        return Ok(false);
    }
    let dir = layout.hook_dir().join("Kerosene");
    let file = dir.join("settings.ini");
    let mark = dir.join(KEROSENE_CLEARED_MARK);
    let text = fs::read_to_string(&file).unwrap_or_default();
    let (out, changed) = with_unbound_hotkeys(&text, !mark.is_file());
    fs::create_dir_all(&dir).with_context(|| format!("Creating {}", dir.display()))?;
    if changed {
        fs::write(&file, out).with_context(|| format!("Writing {}", file.display()))?;
    }
    if !mark.is_file() {
        fs::write(&mark, "Hotwire cleared the Kerosene hotkeys it had filled in (F2, F3, F11, F12) once.\n")
            .with_context(|| format!("Writing {}", mark.display()))?;
    }
    Ok(changed)
}

fn with_unbound_hotkeys(text: &str, clear_old: bool) -> (String, bool) {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut changed = false;
    for key in KEROSENE_UNBOUND {
        let old = KEROSENE_OLD_KEYS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let found = lines.iter().position(|l| {
            l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)) && !l.trim_start().starts_with(['#', ';'])
        });
        match found {
            Some(i) => {
                let current = lines[i].split_once('=').map(|(_, v)| v.trim().to_owned()).unwrap_or_default();
                let automatic = current.is_empty() || current.eq_ignore_ascii_case("auto");
                let ours = clear_old && old.is_some_and(|o| current.eq_ignore_ascii_case(o));
                if automatic || ours {
                    lines[i] = format!("{key}=none");
                    changed = true;
                }
            }
            None => {
                if lines.is_empty() {
                    lines.push("# Kerosene settings (written by the menu; safe to edit while the game is closed)".to_owned());
                }
                lines.push(format!("{key}=none"));
                changed = true;
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kerosene_extra_hotkeys_start_unbound_and_keys_you_pick_stay() {
        // What Hotwire 0.5 wrote: cleared once.
        let (out, changed) = with_unbound_hotkeys("menu_key=F4\nclean_key=F3\nghost_key=F2\nnoclip_key=F11\nfirst_person_key=F12\nmenu_x=0.1\n", true);
        assert!(changed);
        assert_eq!(out, "menu_key=F4\nclean_key=none\nghost_key=none\nnoclip_key=none\nfirst_person_key=none\nmenu_x=0.1\n");
        // After that, a key you pick stays, even one of the old ones.
        let (again, changed) = with_unbound_hotkeys("menu_key=F6\nclean_key=F2\nghost_key=K\nnoclip_key=none\nfirst_person_key=auto\n", false);
        assert!(changed);
        assert_eq!(again, "menu_key=F6\nclean_key=F2\nghost_key=K\nnoclip_key=none\nfirst_person_key=none\n");
        let (same, changed) = with_unbound_hotkeys(&again, false);
        assert!(!changed);
        assert_eq!(same, again);
        // A fresh Kerosene: the four unbound, the menu key left to Kerosene.
        let (fresh, _) = with_unbound_hotkeys("", true);
        assert!(fresh.starts_with("# Kerosene settings") && fresh.contains("ghost_key=none\n") && !fresh.contains("menu_key"));
    }

    #[test]
    fn mods_and_kerosene_switch_off_and_on_by_renaming() {
        let dir = std::env::temp_dir().join(format!("hotwire-mods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        let layout = Layout { root: dir.clone(), loader_dir: dir.clone(), mods_dir: dir.join("mods") };
        fs::write(layout.loader(), b"loader").unwrap();
        fs::write(dir.join("mods/ViceHook.dll"), b"hook").unwrap();
        fs::write(dir.join("mods/Kerosene.asi"), b"\0v1.2.3\0").unwrap();
        let st = status(&layout);
        assert!(st.mods_on && st.kerosene_on && st.loader);
        // Every mod off: the loader is kept as .off, and Kerosene still shows as installed.
        set_mods_on(&layout, false).unwrap();
        let st = status(&layout);
        assert!(!st.mods_on && st.loader && !st.foreign_loader);
        assert!(layout.loader_off().is_file() && !layout.loader().exists());
        set_mods_on(&layout, true).unwrap();
        assert!(status(&layout).mods_on);
        // The engine loads the mods folder itself, so the switch works without a loader DLL too.
        fs::remove_file(layout.loader()).unwrap();
        set_mods_on(&layout, false).unwrap();
        assert!(!mods_on(&layout));
        set_mods_on(&layout, true).unwrap();
        assert!(mods_on(&layout));
        fs::write(layout.loader(), b"loader").unwrap();
        // Kerosene (the mod menu) off on its own.
        set_enabled(&layout, "Kerosene.asi", false).unwrap();
        let st = status(&layout);
        assert!(!st.kerosene_on);
        assert_eq!(st.kerosene.as_deref(), Some("1.2.3"));
        assert!(st.addons.is_empty(), "Kerosene isn't listed as an add-on");
        // An install switches both back on first.
        set_mods_on(&layout, false).unwrap();
        switch_on_for_install(&layout).unwrap();
        let st = status(&layout);
        assert!(st.mods_on && st.kerosene_on);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reads_kerosene_version_tags() {
        assert_eq!(version_in(b"xx?KEROSENE-VERSION:0.11.0-alpha:yy").as_deref(), Some("0.11.0-alpha"));
        assert_eq!(version_in(b"ab\0v0.9.2-alpha\0cd").as_deref(), Some("0.9.2-alpha"));
        assert_eq!(version_in(b"nothing here"), None);
    }

    #[test]
    fn orders_versions_like_kerosene() {
        assert!(version_key("0.11.0-alpha") > version_key("0.9.2-alpha"));
        assert!(version_key("1.0.0") > version_key("1.0.0-rc2"));
        assert!(version_key("1.0.0-beta") > version_key("1.0.0-alpha3"));
        assert!(version_key("junk").is_none());
    }

    #[test]
    fn picks_newest_release_with_zip_and_sums() {
        let feed = serde_json::json!([
            { "tag_name": "v0.12.0-alpha", "draft": true, "assets": [] },
            { "tag_name": "v0.11.0-alpha", "draft": false, "assets": [
                { "name": "Kerosene-0.11.0-alpha-larp.zip", "size": 10, "browser_download_url": "https://github.com/a/b.zip" },
                { "name": "Kerosene-0.11.0-alpha-SHA256SUMS.txt", "size": 1, "browser_download_url": "https://github.com/a/s.txt" } ] },
            { "tag_name": "v0.9.2-alpha", "draft": false, "assets": [
                { "name": "Kerosene-0.9.2-alpha-larp.zip", "size": 10, "browser_download_url": "https://github.com/a/c.zip" } ] }
        ]);
        let r = pick_release(&feed, "GitHub").unwrap();
        assert_eq!(r.version, "0.11.0-alpha");
        assert_eq!(r.zip_url, "https://github.com/a/b.zip");
    }

    #[test]
    fn finds_hash_in_sums() {
        let h = "a".repeat(64);
        let sums = format!("{h}  Kerosene-0.11.0-alpha-larp.zip\n{}  other.zip\n", "b".repeat(64));
        assert_eq!(expected_hash(&sums, "Kerosene-0.11.0-alpha-larp.zip"), Some(h));
        assert_eq!(expected_hash(&sums, "missing.zip"), None);
    }

    #[test]
    fn rejects_unsafe_zip_paths() {
        assert!(clean_rel("../evil.asi").is_none());
        assert!(clean_rel("/abs.asi").is_none());
        assert_eq!(clean_rel("mods/Foo.asi"), Some(PathBuf::from("mods").join("Foo.asi")));
    }

    fn zip_with(files: &[(&str, &[u8])]) -> NamedTempFile {
        let mut tmp = NamedTempFile::new().unwrap();
        {
            let mut w = zip::ZipWriter::new(tmp.as_file_mut());
            for (name, data) in files {
                w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }
        tmp
    }

    fn vodka_layout(dir: &Path) -> Layout {
        Layout { root: dir.to_owned(), loader_dir: dir.to_owned(), mods_dir: dir.join("mods") }
    }

    #[test]
    fn installs_kerosene_zip_and_keeps_user_settings() {
        let dir = tempfile::tempdir().unwrap();
        let layout = vodka_layout(dir.path());
        fs::create_dir_all(layout.mods_dir.join("Kerosene")).unwrap();
        fs::write(layout.mods_dir.join("Kerosene").join("settings.ini"), "mine").unwrap();
        fs::write(dir.path().join("SDL3.dll"), "engine sdl").unwrap();
        let zip = zip_with(&[
            ("bin/xinput1_4.dll", b"loader"),
            ("sdl3/SDL3.dll", b"kerosene sdl"),
            ("mods/ViceHook.dll", b"hook"),
            ("mods/Kerosene.asi", b"..KEROSENE-VERSION:0.11.0-alpha:.."),
            ("mods/Kerosene/peds.txt", b"peds"),
            ("install.bat", b"@echo off"),
        ]);
        let v = install_from_zip(&layout, zip.path(), false).unwrap();
        assert_eq!(v, "0.11.0-alpha");
        assert_eq!(fs::read(dir.path().join("xinput1_4.dll")).unwrap(), b"loader");
        assert_eq!(fs::read(dir.path().join("SDL3.dll")).unwrap(), b"engine sdl");
        assert_eq!(fs::read_to_string(layout.mods_dir.join("Kerosene").join("settings.ini")).unwrap(), "mine");
        assert!(!dir.path().join("install.bat").exists());
        let st = status(&layout);
        assert_eq!(st.kerosene.as_deref(), Some("0.11.0-alpha"));
        assert!(st.vice_hook && st.loader && !st.foreign_loader);
    }

    #[test]
    fn foreign_loader_needs_confirmation_and_is_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let layout = vodka_layout(dir.path());
        fs::write(dir.path().join("xinput1_4.dll"), "other mod").unwrap();
        let zip = zip_with(&[("bin/xinput1_4.dll", b"loader"), ("mods/ViceHook.dll", b"h"), ("mods/Kerosene.asi", b"a")]);
        assert!(install_from_zip(&layout, zip.path(), false).is_err());
        install_from_zip(&layout, zip.path(), true).unwrap();
        let backups: Vec<_> = fs::read_dir(dir.path().join("Kerosene-backup")).unwrap().collect();
        assert_eq!(backups.len(), 1);
    }

    #[test]
    fn imports_addon_zip_toggles_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let layout = vodka_layout(dir.path());
        let zip = zip_with(&[
            ("MyAddon-1.0/README.txt", b"hi"),
            ("MyAddon-1.0/mods/MyAddon.asi", b"addon"),
            ("MyAddon-1.0/mods/MyAddon/data.ini", b"x=1"),
            ("MyAddon-1.0/mods/Kerosene.asi", b"must not overwrite"),
        ]);
        let picked = dir.path().join("MyAddon.zip");
        fs::copy(zip.path(), &picked).unwrap();
        let done = import(&layout, &[picked], false, None).unwrap();
        assert_eq!(done.added, vec!["MyAddon"]);
        assert!(layout.mods_dir.join("MyAddon.asi").is_file());
        assert!(layout.mods_dir.join("MyAddon").join("data.ini").is_file());
        assert!(!layout.mods_dir.join("Kerosene.asi").exists());
        // It's in the mod store, so it isn't listed twice; one the player put there by hand is.
        assert!(status(&layout).addons.is_empty());
        fs::write(layout.mods_dir.join("MyAddon2.asi"), "by hand").unwrap();
        assert_eq!(status(&layout).addons.len(), 1);
        fs::remove_file(layout.mods_dir.join("MyAddon2.asi")).unwrap();
        crate::modstore::Store::new(&layout).remove("file-myaddon").unwrap();
        assert!(!layout.mods_dir.join("MyAddon").exists());
        fs::write(layout.mods_dir.join("MyAddon.asi"), "by hand").unwrap();
        set_enabled(&layout, "MyAddon.asi", false).unwrap();
        assert!(!status(&layout).addons[0].enabled);
        set_enabled(&layout, "MyAddon.asi", true).unwrap();
        remove(&layout, "MyAddon.asi").unwrap();
        assert!(status(&layout).addons.is_empty());
        assert!(set_enabled(&layout, "../x.asi", false).is_err());
    }
}
