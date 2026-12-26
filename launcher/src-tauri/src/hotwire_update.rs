//! Hotwire's own updates: the launcher and its engine, from Hotwire's GitHub releases.
//!
//! - **Check:** `JRBleez/hotwire`'s latest release, newer than this version, with `Hotwire-windows-x64.zip`
//!   and `SHA256SUMS.txt`.
//! - **Install:** download the zip, check its SHA-256 against `SHA256SUMS.txt`, then write the release over
//!   this copy, in its own folder: the engine (`engine\…`, replacement shaders a release no longer ships are
//!   removed), LICENSE / README.md / CREDITS.md, and last Hotwire.exe (the running one is renamed to
//!   `Hotwire.exe.old`, removed at the next start). Then Hotwire starts again.
//! - The folder stays the same, so the Steam entry keeps working; settings, saves, the key file and mods
//!   are elsewhere and are never touched. Only a release folder (with `engine\hotwire-core.exe`) updates.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::updater::{self, CURRENT_VERSION, INSTALLED_VERSION};

pub const REPO: &str = "JRBleez/hotwire";
pub const ASSET: &str = "Hotwire-windows-x64.zip";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_ZIP: u64 = 512 * 1024 * 1024;
const MAX_MEMBER: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotwireUpdate {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub name: String,
    pub page: String,
    pub notes: String,
    pub published: String,
    pub bytes: Option<u64>,
    #[serde(skip)]
    asset_url: Option<String>,
    #[serde(skip)]
    sums_url: Option<String>,
    /// Why this copy can't update itself (not a release folder), if so.
    pub blocked: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .user_agent(format!("Hotwire/{CURRENT_VERSION}"))
        .build()
        .context("Creating the update client")
}

/// This copy's folder, if it's a Hotwire release folder (Hotwire.exe beside engine\hotwire-core.exe).
fn install_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("Finding Hotwire.exe")?;
    let dir = exe.parent().context("Hotwire.exe has no folder")?.to_owned();
    ensure!(
        dir.join("engine").join("hotwire-core.exe").is_file(),
        "This copy isn't a Hotwire release folder (no engine\\hotwire-core.exe beside it), so it can't update itself. Download the release zip instead."
    );
    Ok(dir)
}

fn parse(release: Release) -> HotwireUpdate {
    parse_with(release, false)
}

/// A release as an update. Test builds (pre-releases tagged `test-<version>`, made by every
/// push to main) count only with `test` (Updates -> Get test builds).
fn parse_with(release: Release, test: bool) -> HotwireUpdate {
    let tag = release.tag_name.trim();
    let latest = tag.strip_prefix("test-").unwrap_or(tag).trim_start_matches(['v', 'V']).to_owned();
    let asset = release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(ASSET));
    let sums = release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(SUMS));
    let usable = !release.draft && (!release.prerelease || test) && asset.is_some() && sums.is_some();
    HotwireUpdate {
        current: INSTALLED_VERSION.to_owned(),
        available: usable && updater::is_newer(INSTALLED_VERSION, &latest),
        name: if release.name.trim().is_empty() { release.tag_name.clone() } else { release.name },
        page: release.html_url,
        notes: release.body,
        published: release.published_at,
        bytes: asset.map(|a| a.size),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        sums_url: sums.map(|a| a.browser_download_url.clone()),
        blocked: install_dir().err().map(|e| e.to_string()),
        latest,
    }
}

/// Hotwire: a release's notes, for the "What's new" window after an update.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseNotes {
    pub name: String,
    pub body: String,
    pub page: String,
    pub test: bool,
}

/// The notes of the release (`v<version>`) or test build (`test-<version>`) of `version`;
/// `None` when GitHub has neither.
pub fn release_notes(version: &str) -> Result<Option<ReleaseNotes>> {
    let version = version.trim().trim_start_matches(['v', 'V']);
    ensure!(
        !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'),
        "Not a Hotwire version: {version}"
    );
    for tag in [format!("v{version}"), format!("test-{version}")] {
        let response = client(Duration::from_secs(15))?
            .get(format!("https://api.github.com/repos/{REPO}/releases/tags/{tag}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .context("Asking GitHub for this version's notes")?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            continue;
        }
        ensure!(response.status().is_success(), "GitHub answered HTTP {} for the notes", response.status());
        let release: Release = serde_json::from_str(&response.text()?).context("Reading the release notes")?;
        return Ok(Some(ReleaseNotes {
            name: if release.name.trim().is_empty() { release.tag_name.clone() } else { release.name },
            body: release.body,
            page: release.html_url,
            test: release.prerelease,
        }));
    }
    Ok(None)
}

/// Hotwire: the newest release, or with `test` the newest of the releases and test builds.
pub fn check_with(test: bool) -> Result<HotwireUpdate> {
    if !test {
        return check();
    }
    let response = client(Duration::from_secs(20))?
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=30"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .context("Asking GitHub for Hotwire's releases and test builds")?;
    ensure!(response.status().is_success(), "GitHub answered HTTP {} for Hotwire's releases", response.status());
    let releases: Vec<Release> =
        serde_json::from_str(&response.text()?).context("Reading Hotwire's release information")?;
    newest(releases, true).context("GitHub lists no Hotwire release or test build")
}

/// The newest usable release (with `test`, test builds too) by version.
fn newest(releases: Vec<Release>, test: bool) -> Option<HotwireUpdate> {
    releases
        .into_iter()
        .filter(|r| !r.draft && (test || !r.prerelease))
        .map(|r| parse_with(r, test))
        .filter(|u| u.asset_url.is_some() && u.sums_url.is_some())
        .reduce(|a, b| if updater::is_newer(&a.latest, &b.latest) { b } else { a })
}

/// The newest Hotwire release.
pub fn check() -> Result<HotwireUpdate> {
    let response = client(Duration::from_secs(20))?
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .context("Checking GitHub for a new Hotwire")?;
    ensure!(response.status().is_success(), "GitHub answered HTTP {} for Hotwire's releases", response.status());
    let release: Release =
        serde_json::from_str(&response.text()?).context("Reading Hotwire's release information")?;
    Ok(parse(release))
}

fn progress(app: &AppHandle, stage: &str, message: impl Into<String>, bytes: u64, total: Option<u64>) {
    let _ = app.emit(
        "hotwire-update-progress",
        updater::UpdateProgress { stage: stage.to_owned(), message: message.into(), bytes, total },
    );
}

fn download(app: &AppHandle, info: &HotwireUpdate, dir: &Path) -> Result<NamedTempFile> {
    let asset_url = info.asset_url.as_deref().context("The release has no Hotwire-windows-x64.zip")?;
    let sums_url = info.sums_url.as_deref().context("The release has no SHA256SUMS.txt, so it can't be checked")?;
    ensure!(
        updater::allowed_update_url(asset_url) && updater::allowed_update_url(sums_url),
        "Refusing a download from outside GitHub"
    );
    let client = client(Duration::from_secs(600))?;
    progress(app, "checking", "Fetching the checksum…", 0, info.bytes);
    let sums = client.get(sums_url).send().context("Downloading SHA256SUMS.txt")?;
    ensure!(sums.status().is_success(), "SHA256SUMS.txt download answered HTTP {}", sums.status());
    let expected = updater::parse_checksum(&sums.text()?, ASSET).context("SHA256SUMS.txt has no line for the zip")?;

    let mut response = client.get(asset_url).send().context("Downloading Hotwire")?;
    ensure!(response.status().is_success(), "The download answered HTTP {}", response.status());
    let total = response.content_length().or(info.bytes);
    ensure!(total.is_none_or(|t| t <= MAX_ZIP), "The download is larger than expected");
    let mut temp = NamedTempFile::new_in(dir).or_else(|_| NamedTempFile::new()).context("Creating the download file")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let (mut done, mut last) = (0u64, Instant::now());
    loop {
        let n = response.read(&mut buffer).context("Downloading Hotwire")?;
        if n == 0 {
            break;
        }
        done += n as u64;
        ensure!(done <= MAX_ZIP, "The download is larger than expected");
        hasher.update(&buffer[..n]);
        temp.write_all(&buffer[..n]).context("Saving the download")?;
        if last.elapsed() >= Duration::from_millis(100) {
            progress(app, "downloading", format!("Downloading Hotwire {}…", info.latest), done, total);
            last = Instant::now();
        }
    }
    temp.flush()?;
    temp.as_file_mut().seek(SeekFrom::Start(0))?;
    progress(app, "verifying", "Checking the download…", done, total);
    let actual = format!("{:x}", hasher.finalize());
    ensure!(actual.eq_ignore_ascii_case(&expected), "The download doesn't match its checksum; nothing was installed");
    Ok(temp)
}

/// Where a zip entry goes, relative to the Hotwire folder: `Hotwire.exe`, the three documents, or a file
/// under `engine\`. The zip's own top folder (`Hotwire\`) is dropped. Anything else is skipped.
pub fn entry_path(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for comp in Path::new(normalized.trim_start_matches("./")).components() {
        match comp {
            Component::Normal(p) => parts.push(p.to_str()?),
            _ => return None,
        }
    }
    if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("hotwire")) && parts.len() > 1 {
        parts.remove(0);
    }
    match parts.as_slice() {
        [name] if ["Hotwire.exe", "LICENSE", "README.md", "CREDITS.md"].iter().any(|n| n.eq_ignore_ascii_case(name)) => {
            Some(PathBuf::from(name))
        }
        [first, rest @ ..] if first.eq_ignore_ascii_case("engine") && !rest.is_empty() => {
            Some(parts.iter().collect())
        }
        _ => None,
    }
}

/// Writes the release in `archive` into `dir`; returns Hotwire.exe's bytes for the caller to swap in last.
pub fn apply(archive: File, dir: &Path) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(archive).context("Opening the downloaded zip")?;
    let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut launcher = None;
    for i in 0..zip.len() {
        let mut member = zip.by_index(i)?;
        if member.is_dir() {
            continue;
        }
        let Some(rel) = entry_path(member.name()) else { continue };
        ensure!(member.size() <= MAX_MEMBER, "{} is larger than expected", rel.display());
        let mut bytes = Vec::with_capacity(member.size() as usize);
        member.by_ref().take(MAX_MEMBER + 1).read_to_end(&mut bytes)?;
        if rel.as_os_str().eq_ignore_ascii_case("Hotwire.exe") {
            launcher = Some(bytes);
        } else {
            files.push((rel, bytes));
        }
    }
    let launcher = launcher.context("The download has no Hotwire.exe; nothing was installed")?;
    ensure!(
        files.iter().any(|(rel, _)| rel == Path::new("engine/hotwire-core.exe")),
        "The download has no engine; nothing was installed"
    );
    // The engine program first: if the game holds it open, stop before anything else changes.
    files.sort_by_key(|(rel, _)| rel != Path::new("engine/hotwire-core.exe"));
    let mut shaders = HashSet::new();
    for (rel, bytes) in &files {
        if let Ok(inner) = rel.strip_prefix("engine/shader-replace")
            && let Some(name) = inner.file_name()
        {
            shaders.insert(name.to_ascii_lowercase());
        }
        updater::write_atomic_file(&dir.join(rel), bytes).map_err(|e| {
            if rel == Path::new("engine/hotwire-core.exe") {
                e.context("The engine is in use: close the game and try again")
            } else {
                e
            }
        })?;
    }
    if !shaders.is_empty()
        && let Ok(entries) = fs::read_dir(dir.join("engine").join("shader-replace"))
    {
        for entry in entries.flatten() {
            if entry.path().is_file() && !shaders.contains(&entry.file_name().to_ascii_lowercase()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    Ok(launcher)
}

/// Downloads, checks and installs the newest release, then starts the new Hotwire.
/// Hotwire: the finished releases older than this copy, newest first (to go back to one).
pub fn versions() -> Result<Vec<HotwireUpdate>> {
    let response = client(Duration::from_secs(20))?
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=40"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .context("Asking GitHub for Hotwire's releases")?;
    ensure!(response.status().is_success(), "GitHub answered HTTP {} for Hotwire's releases", response.status());
    let releases: Vec<Release> =
        serde_json::from_str(&response.text()?).context("Reading Hotwire's release information")?;
    Ok(older_than(releases, INSTALLED_VERSION))
}

/// The finished releases (zip and checksums, not a draft or pre-release) older than `current`.
fn older_than(releases: Vec<Release>, current: &str) -> Vec<HotwireUpdate> {
    releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .map(parse)
        .filter(|u| u.asset_url.is_some() && u.sums_url.is_some() && updater::is_newer(&u.latest, current))
        .collect()
}

/// Hotwire: installs the older release `version` over this copy and starts it again.
pub fn install_version(app: &AppHandle, version: &str) -> Result<()> {
    let wanted = version.trim().trim_start_matches(['v', 'V']);
    let info = versions()?
        .into_iter()
        .find(|u| u.latest == wanted)
        .with_context(|| format!("Hotwire {wanted} isn't an older release that can be installed"))?;
    install_release(app, &info)
}

pub fn install(app: &AppHandle, test: bool) -> Result<()> {
    let info = check_with(test)?;
    if !info.available {
        bail!("Hotwire {} is the newest version", info.current);
    }
    install_release(app, &info)
}

fn install_release(app: &AppHandle, info: &HotwireUpdate) -> Result<()> {
    let dir = install_dir()?;
    let temp = download(app, info, &dir)?;
    progress(app, "installing", format!("Installing Hotwire {}…", info.latest), 0, None);
    let launcher = apply(temp.reopen()?, &dir)?;
    drop(temp);
    let exe = std::env::current_exe()?;
    updater::self_replace_executable(&exe, &launcher)?;
    progress(app, "restarting", format!("Updated to {}. Starting Hotwire again…", info.latest), 0, None);
    std::process::Command::new(&exe)
        .current_dir(&dir)
        .spawn()
        .with_context(|| format!("Starting {}", exe.display()))?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, draft: bool, prerelease: bool, full: bool) -> Release {
        let mut assets = vec![Asset { name: ASSET.into(), browser_download_url: "u".into(), size: 1 }];
        if full {
            assets.push(Asset { name: SUMS.into(), browser_download_url: "s".into(), size: 1 });
        }
        Release {
            tag_name: tag.into(),
            name: String::new(),
            body: String::new(),
            html_url: String::new(),
            published_at: String::new(),
            draft,
            prerelease,
            assets,
        }
    }

    #[test]
    fn test_builds_count_only_when_asked() {
        let list = || {
            vec![
                release("test-0.8.3.62", false, true, true),
                release("v0.8.3.60", false, false, true),
                release("test-0.8.3.61", false, true, true),
            ]
        };
        assert_eq!(newest(list(), true).unwrap().latest, "0.8.3.62");
        assert_eq!(newest(list(), false).unwrap().latest, "0.8.3.60");
        let test = parse_with(release("test-0.8.3.62", false, true, true), false);
        assert!(!test.available);
    }

    #[test]
    fn only_finished_older_releases_can_be_gone_back_to() {
        let list = older_than(
            vec![
                release("v0.8.4", false, false, true),
                release("v0.8.3.41", false, false, true),
                release("v0.8.3", false, true, true),
                release("v0.8.2", true, false, true),
                release("v0.8.1", false, false, false),
                release("v0.8.0", false, false, true),
            ],
            "0.8.3.55",
        );
        let tags: Vec<&str> = list.iter().map(|u| u.latest.as_str()).collect();
        assert_eq!(tags, ["0.8.3.41", "0.8.0"]);
    }

    #[test]
    fn only_hotwires_own_files_come_out_of_the_zip() {
        assert_eq!(entry_path("Hotwire/Hotwire.exe"), Some(PathBuf::from("Hotwire.exe")));
        assert_eq!(entry_path("Hotwire\\engine\\shader-replace\\a.dxil"), Some(PathBuf::from("engine/shader-replace/a.dxil")));
        assert_eq!(entry_path("engine/hotwire-core.exe"), Some(PathBuf::from("engine/hotwire-core.exe")));
        assert_eq!(entry_path("Hotwire/README.md"), Some(PathBuf::from("README.md")));
        for bad in ["Hotwire/../evil.exe", "/abs/Hotwire.exe", "Hotwire/data/save.sav", "Hotwire/engine", "other.exe", "Hotwire/"] {
            assert_eq!(entry_path(bad), None, "{bad}");
        }
    }

    fn zip_of(files: &[(&str, &[u8])]) -> File {
        let mut temp = tempfile::tempfile().unwrap();
        {
            let mut w = zip::ZipWriter::new(&mut temp);
            for (name, bytes) in files {
                w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(bytes).unwrap();
            }
            w.finish().unwrap();
        }
        temp.seek(SeekFrom::Start(0)).unwrap();
        temp
    }

    #[test]
    fn a_release_replaces_the_engine_and_prunes_old_shaders_but_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::create_dir_all(d.join("engine/shader-replace")).unwrap();
        fs::write(d.join("engine/hotwire-core.exe"), b"old").unwrap();
        fs::write(d.join("engine/shader-replace/retired.dxil"), b"x").unwrap();
        fs::write(d.join("launcher-config.json"), b"{mine}").unwrap();
        let zip = zip_of(&[
            ("Hotwire/Hotwire.exe", b"new launcher"),
            ("Hotwire/engine/hotwire-core.exe", b"new engine"),
            ("Hotwire/engine/shader-replace/kept.dxil", b"k"),
            ("Hotwire/LICENSE", b"GPL"),
        ]);
        let launcher = apply(zip, d).unwrap();
        assert_eq!(launcher, b"new launcher");
        assert_eq!(fs::read(d.join("engine/hotwire-core.exe")).unwrap(), b"new engine");
        assert!(d.join("engine/shader-replace/kept.dxil").is_file());
        assert!(!d.join("engine/shader-replace/retired.dxil").exists(), "a shader the release dropped is removed");
        assert_eq!(fs::read(d.join("launcher-config.json")).unwrap(), b"{mine}", "settings are never touched");
        assert!(!d.join("Hotwire.exe").exists(), "the launcher is swapped in by the caller, last");
    }

    #[test]
    fn a_zip_without_the_engine_or_launcher_installs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(apply(zip_of(&[("Hotwire/engine/hotwire-core.exe", b"e")]), dir.path()).is_err());
        assert!(apply(zip_of(&[("Hotwire/Hotwire.exe", b"l")]), dir.path()).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn only_a_finished_newer_release_with_both_files_counts() {
        let rel = |tag: &str, assets: &[&str], pre: bool| Release {
            tag_name: tag.into(),
            name: String::new(),
            body: String::new(),
            html_url: String::new(),
            published_at: String::new(),
            draft: false,
            prerelease: pre,
            assets: assets
                .iter()
                .map(|n| Asset { name: (*n).into(), browser_download_url: format!("https://github.com/x/{n}"), size: 1 })
                .collect(),
        };
        assert!(parse(rel("v99.0.0", &[ASSET, SUMS], false)).available);
        assert!(!parse(rel("v99.0.0", &[ASSET], false)).available, "no checksum, no update");
        assert!(!parse(rel("v99.0.0", &[ASSET, SUMS], true)).available, "no pre-releases");
        assert!(!parse(rel("v0.0.1", &[ASSET, SUMS], false)).available);
        assert_eq!(parse(rel("v99.0.0", &[ASSET, SUMS], false)).name, "v99.0.0");
    }
}
