//! Hotwire: download, update and roll back the engines (LarpCity and VODKA) from their official
//! GitHub releases.
//!
//! - **LarpCity** (github.com/larpcity/larp) publishes a release per graphics-card build. A file's
//!   build comes from its name: `larp-v1.3.1-windows-FULL.zip` is NVIDIA, `...-windows-amd-...` AMD,
//!   `...-arc-...` / `...-intel-...` Intel Arc; Linux and ARM files are skipped. A FULL zip is the
//!   whole `Larp` folder; an UPDATE zip only has what changed since the release just before it. The
//!   installed version and build are on the first line of `BUILD.txt`. An update keeps `bin` as
//!   `bin.previous` (one-step roll back) and never touches saves, settings, caches, controls or mods.
//! - **VODKA** (github.com/skuza-oss/vodka, mirror git.gtahub.st) publishes `vodka-win64.zip` with a
//!   `SHA256SUMS.txt`. Its files go straight into the folder with vodka.exe. The installed version is
//!   the first `## x.y.z` heading of the `CHANGELOG.md` it ships. An update keeps what it replaces in
//!   `vodka.previous`.
//!
//! Every download is checked against the SHA-256 the release publishes; nothing is installed without it.

use std::{
    collections::HashSet,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

const MAX_ZIP: u64 = 768 * 1024 * 1024;
const MAX_ENTRY: u64 = 512 * 1024 * 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;
const MAX_SUMS: u64 = 256 * 1024;
const MAX_NOTES: usize = 6000;

const LARPCITY_FEEDS: &[(&str, &str)] = &[("GitHub", "https://api.github.com/repos/larpcity/larp/releases?per_page=40")];
const VODKA_FEEDS: &[(&str, &str)] = &[
    ("GitHub", "https://api.github.com/repos/skuza-oss/vodka/releases?per_page=20"),
    ("git.gtahub.st", "https://git.gtahub.st/api/v1/repos/skuza/vodka/releases?limit=20"),
];
const VODKA_ZIP: &str = "vodka-win64.zip";

/// Kept as they are by a LarpCity update: saves, settings, caches, logs, mods and the user's own files.
const LARP_KEEP: &[&str] = &[
    "data",
    "cache",
    "logs",
    "mods",
    "mfg",
    "game-dir.txt",
    "controls.ini",
    "save-backups",
    "downloads",
    "bin.previous",
    "user.ps1",
    "user.env",
    "Kerosene-backup",
    "launcher-settings.json",
];
/// Written only when missing (the zip's copy is a default).
const LARP_KEEP_IF_THERE: &[&str] = &["options.ini"];
/// The top-level files and folders a VODKA release may write (the same list VODKA's own updater uses).
const VODKA_FILES: &[&str] = &["vodka.exe", "vodka-launcher.exe", "LICENSE", "README.md", "CHANGELOG.md"];
const VODKA_DIRS: &[&str] = &["scripts", "licenses", "shader-replace"];
/// In `vodka.previous`: the files the update added (they didn't exist before it).
const ADDED_LIST: &str = ".hotwire-added";

/* ------------------------------------------------------------------ types */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    LarpCity,
    Vodka,
}

impl Engine {
    pub fn parse(id: &str) -> Result<Self> {
        match id {
            "larpcity" => Ok(Self::LarpCity),
            "vodka" => Ok(Self::Vodka),
            _ => bail!("Unknown engine {id}"),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::LarpCity => "larpcity",
            Self::Vodka => "vodka",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::LarpCity => "LarpCity",
            Self::Vodka => "VODKA",
        }
    }

    fn feeds(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::LarpCity => LARPCITY_FEEDS,
            Self::Vodka => VODKA_FEEDS,
        }
    }
}

/// The kind of graphics card a LarpCity build is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Flavor {
    Nvidia,
    Amd,
    Arc,
}

impl Flavor {
    /// From the GPU name Windows reports.
    pub fn for_gpu(gpu: &str) -> Self {
        let g = gpu.to_ascii_lowercase();
        if ["nvidia", "geforce", "rtx", "gtx", "quadro"].iter().any(|t| g.contains(t)) {
            Self::Nvidia
        } else if g.contains("radeon") || has_word(&g, "amd") {
            Self::Amd
        } else if has_word(&g, "arc") || g.contains("intel") {
            Self::Arc
        } else {
            Self::Nvidia
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Arc => "Intel Arc",
        }
    }
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == word)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub bytes: u64,
    #[serde(skip)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub engine: String,
    pub version: String,
    pub tag: String,
    pub title: String,
    pub published: String,
    pub notes: String,
    pub page: String,
    pub test_build: bool,
    pub source: String,
    /// LarpCity: the graphics-card build picked for this PC.
    pub flavor: Option<Flavor>,
    pub full: Asset,
    /// LarpCity: the smaller zip with only what changed since `update_from`.
    pub update: Option<Asset>,
    pub update_from: Option<String>,
    /// Checksum list to look the hash up in when an asset has no digest.
    #[serde(skip)]
    pub sums_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub found: bool,
    pub dir: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub version: Option<String>,
    /// LarpCity: the build on disk, and the one this PC needs.
    pub flavor: Option<Flavor>,
    pub want_flavor: Option<Flavor>,
    pub wrong_build: bool,
    /// What `BUILD.txt` (LarpCity) or the changelog (VODKA) says, for display.
    pub build_line: Option<String>,
    /// The version a roll back would go to, when one is kept.
    pub previous: Option<String>,
    pub can_roll_back: bool,
}

#[derive(Serialize, Clone)]
struct Progress<'a> {
    id: String,
    message: &'a str,
    bytes: u64,
    total: Option<u64>,
}

fn progress(app: &AppHandle, engine: Engine, message: &str, bytes: u64, total: Option<u64>) {
    let _ = app.emit("runtime-progress", Progress { id: format!("engine-{}", engine.id()), message, bytes, total });
}

/* --------------------------------------------------------------- versions */

/// Sort key: (major, minor, patch, rank, n). A release (rank 9) beats its alpha/beta/rc builds.
type VersionKey = (u32, u32, u32, u8, u32);

/// `v1.2.6-rc.1`, `v1.2.4-amd`, `v1.2.6-linux-rc.1`, `0.7.0` → version text and sort key.
/// Build-name suffixes (amd, arc, linux...) aren't part of the version.
fn parse_version(text: &str) -> Option<(String, VersionKey)> {
    let t = text.trim();
    let start = t.find(|c: char| c.is_ascii_digit())?;
    let rest = &t[start..];
    let core_end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let core = rest[..core_end].trim_end_matches('.');
    let mut nums = core.split('.').map(|n| n.parse::<u32>());
    let major = nums.next()?.ok()?;
    let minor = nums.next()?.ok()?;
    let patch = nums.next()?.ok()?;
    let tail = rest[core_end..].to_ascii_lowercase();
    let mut rank = 9u8;
    let mut n = 0u32;
    let mut label = String::new();
    for (word, r) in [("alpha", 1u8), ("beta", 2), ("rc", 3), ("pre", 0), ("test", 0)] {
        if let Some(at) = tail.split(['-', '_', ' ']).position(|part| part.starts_with(word)) {
            let part = tail.split(['-', '_', ' ']).nth(at).unwrap_or_default();
            let digits: String = part[word.len()..].trim_start_matches('.').chars().take_while(char::is_ascii_digit).collect();
            rank = r;
            n = digits.parse().unwrap_or(0);
            label = if digits.is_empty() { format!("-{word}") } else { format!("-{word}.{digits}") };
            break;
        }
    }
    Some((format!("{major}.{minor}.{patch}{label}"), (major, minor, patch, rank, n)))
}

fn key_of(text: &str) -> Option<VersionKey> {
    parse_version(text).map(|(_, k)| k)
}

pub fn is_newer(latest: &str, installed: &str) -> bool {
    match (key_of(latest), key_of(installed)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/* ------------------------------------------------------------- installed */

/// LarpCity's folder (the one with `bin`), from the path to larp.exe.
fn larp_root(exe: &Path) -> Option<PathBuf> {
    let bin = exe.parent()?;
    Some(bin.parent().unwrap_or(bin).to_owned())
}

fn flavor_in_build_line(line: &str) -> Option<Flavor> {
    let l = line.to_ascii_lowercase();
    if l.contains("intel") || has_word(&l, "arc") {
        Some(Flavor::Arc)
    } else if has_word(&l, "amd") || l.contains("radeon") {
        Some(Flavor::Amd)
    } else if l.contains("nvidia") {
        Some(Flavor::Nvidia)
    } else {
        None
    }
}

fn first_line(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(200).collect())
}

/// The first `## x.y.z` heading of a changelog.
fn changelog_version(path: &Path) -> Option<(String, String)> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().filter_map(|l| l.trim().strip_prefix("##")).map(str::trim).find_map(|heading| {
        let first = heading.split_whitespace().next()?;
        let (version, _) = parse_version(first)?;
        Some((version, heading.chars().take(160).collect()))
    })
}

pub fn installed(engine: Engine, exe: &Path, gpu: &str) -> Installed {
    if exe.as_os_str().is_empty() || !exe.is_file() {
        return Installed {
            want_flavor: (engine == Engine::LarpCity).then(|| Flavor::for_gpu(gpu)),
            ..Default::default()
        };
    }
    match engine {
        Engine::LarpCity => {
            let root = larp_root(exe).unwrap_or_default();
            let line = first_line(&root.join("BUILD.txt"));
            let version = line.as_deref().and_then(parse_version).map(|(v, _)| v);
            let flavor = line.as_deref().and_then(flavor_in_build_line);
            let want = Flavor::for_gpu(gpu);
            let prev_dir = root.join("bin.previous");
            let can_roll_back = prev_dir.join("larp.exe").is_file();
            let previous = can_roll_back
                .then(|| first_line(&prev_dir.join("BUILD.txt")).unwrap_or_else(|| "the earlier version".to_owned()));
            Installed {
                found: true,
                dir: Some(root),
                exe: Some(exe.to_owned()),
                version,
                flavor,
                want_flavor: Some(want),
                wrong_build: flavor.is_some_and(|f| f != want),
                build_line: line,
                previous,
                can_roll_back,
            }
        }
        Engine::Vodka => {
            let dir = exe.parent().map(Path::to_owned).unwrap_or_default();
            let found = changelog_version(&dir.join("CHANGELOG.md"));
            let prev_dir = dir.join("vodka.previous");
            let can_roll_back = prev_dir.join("vodka.exe").is_file();
            let previous = can_roll_back.then(|| {
                changelog_version(&prev_dir.join("CHANGELOG.md")).map(|(v, _)| format!("VODKA {v}")).unwrap_or_else(|| "the earlier version".to_owned())
            });
            Installed {
                found: true,
                dir: Some(dir),
                exe: Some(exe.to_owned()),
                version: found.as_ref().map(|(v, _)| v.clone()),
                build_line: found.map(|(_, h)| h),
                previous,
                can_roll_back,
                ..Default::default()
            }
        }
    }
}

/* --------------------------------------------------------------- releases */

fn client(timeout: Duration) -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .user_agent(concat!("Hotwire/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

/// What a release file is: its graphics-card build (None = not a Windows x64 file) and FULL/UPDATE.
fn classify_larp_asset(name: &str) -> Option<(Flavor, bool)> {
    let lower = name.to_ascii_lowercase();
    let full = lower.ends_with("-full.zip");
    let update = lower.ends_with("-update.zip");
    if !full && !update {
        return None;
    }
    let tokens: Vec<&str> = lower.split(['-', '_', '.', ' ']).collect();
    if !tokens.contains(&"windows") {
        return None;
    }
    if ["linux", "proton", "steamos", "macos", "arm64", "aarch64", "arm"].iter().any(|bad| tokens.contains(bad)) {
        return None;
    }
    let flavor = if tokens.contains(&"amd") || tokens.contains(&"radeon") {
        Flavor::Amd
    } else if tokens.contains(&"arc") || tokens.contains(&"intel") {
        Flavor::Arc
    } else {
        Flavor::Nvidia
    };
    Some((flavor, full))
}

fn asset_from(json: &serde_json::Value) -> Option<Asset> {
    let name = json["name"].as_str()?.to_owned();
    let url = json["browser_download_url"].as_str()?.to_owned();
    if !url.starts_with("https://") {
        return None;
    }
    let sha256 = json["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase);
    Some(Asset { name, url, bytes: json["size"].as_u64().unwrap_or(0), sha256 })
}

fn trim_notes(body: &str) -> String {
    let body = body.replace('\r', "");
    if body.chars().count() <= MAX_NOTES {
        return body.trim().to_owned();
    }
    let cut: String = body.chars().take(MAX_NOTES).collect();
    format!("{}\n…", cut.trim_end())
}

struct Candidate {
    key: VersionKey,
    published: String,
    release: Release,
}

fn candidates(engine: Engine, releases: &serde_json::Value, source: &str, flavor: Flavor, include_test: bool) -> Vec<Candidate> {
    let mut out = Vec::new();
    for r in releases.as_array().into_iter().flatten() {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let test_build = r["prerelease"].as_bool().unwrap_or(false);
        if test_build && !include_test {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or_default();
        let Some((version, key)) = parse_version(tag) else { continue };
        let assets: Vec<Asset> = r["assets"].as_array().into_iter().flatten().filter_map(asset_from).collect();
        let sums_url = assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n == "sha256sums.txt" || n == "sha256.txt" || n.ends_with("sha256sums.txt")
            })
            .map(|a| a.url.clone());
        let (full, update, flavor_out) = match engine {
            Engine::LarpCity => {
                let pick = |want_full: bool| {
                    assets.iter().find(|a| classify_larp_asset(&a.name) == Some((flavor, want_full))).cloned()
                };
                let Some(full) = pick(true) else { continue };
                (full, pick(false), Some(flavor))
            }
            Engine::Vodka => {
                let Some(full) = assets.iter().find(|a| a.name.eq_ignore_ascii_case(VODKA_ZIP)).cloned() else { continue };
                (full, None, None)
            }
        };
        let published = r["published_at"].as_str().unwrap_or_default().to_owned();
        out.push(Candidate {
            key,
            published: published.clone(),
            release: Release {
                engine: engine.id().to_owned(),
                version,
                tag: tag.to_owned(),
                title: r["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(tag).to_owned(),
                published,
                notes: trim_notes(r["body"].as_str().unwrap_or_default()),
                page: r["html_url"].as_str().unwrap_or_default().to_owned(),
                test_build,
                source: source.to_owned(),
                flavor: flavor_out,
                full,
                update,
                update_from: None,
                sums_url,
            },
        });
    }
    out.sort_by(|a, b| b.key.cmp(&a.key).then_with(|| b.published.cmp(&a.published)));
    out
}

/// The newest release for this engine (and, for LarpCity, this PC's graphics card).
fn pick_latest(engine: Engine, releases: &serde_json::Value, source: &str, flavor: Flavor, include_test: bool) -> Option<Release> {
    let list = candidates(engine, releases, source, flavor, include_test);
    let mut iter = list.into_iter();
    let mut latest = iter.next()?;
    // An UPDATE zip only holds the changes since the release just before it.
    if latest.release.update.is_some() {
        latest.release.update_from = iter.find(|c| c.key < latest.key).map(|c| c.release.version);
        if latest.release.update_from.is_none() {
            latest.release.update = None;
        }
    }
    Some(latest.release)
}

fn fetch_json(client: &Client, url: &str) -> Result<serde_json::Value> {
    let text = client.get(url).header("Accept", "application/json").send()?.error_for_status()?.text()?;
    serde_json::from_str(&text).context("Reading the release list")
}

pub fn latest(engine: Engine, gpu: &str, include_test: bool) -> Result<Release> {
    let client = client(Duration::from_secs(30))?;
    let flavor = Flavor::for_gpu(gpu);
    let mut errors = Vec::new();
    for (source, url) in engine.feeds() {
        match fetch_json(&client, url) {
            Ok(json) => match pick_latest(engine, &json, source, flavor, include_test) {
                Some(release) => return Ok(release),
                None => {
                    let what = match engine {
                        Engine::LarpCity => format!("No {} build of LarpCity", flavor.label()),
                        Engine::Vodka => "No VODKA build".to_owned(),
                    };
                    let hint = if include_test { "" } else { " Switch on \"Include test builds\" to see test releases." };
                    bail!("{what} in the recent releases.{hint}");
                }
            },
            Err(error) => errors.push(format!("{source}: {error:#}")),
        }
    }
    bail!("Couldn't reach {}'s releases ({})", engine.name(), errors.join("; "))
}

/* ---------------------------------------------------------------- download */

fn sha256_of(file: &mut fs::File) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    std::io::copy(file, &mut hash)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn parse_sums(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
        (name.eq_ignore_ascii_case(file) && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn download(app: &AppHandle, engine: Engine, client: &Client, url: &str, label: &str, limit: u64) -> Result<NamedTempFile> {
    let mut response = client.get(url).send()?.error_for_status().with_context(|| format!("Downloading {label}"))?;
    let total = response.content_length();
    ensure!(total.is_none_or(|t| t <= limit), "{label} is bigger than expected");
    let mut file = NamedTempFile::new()?;
    let mut buffer = vec![0u8; 256 * 1024];
    let mut bytes = 0u64;
    let mut last = Instant::now();
    let message = format!("Downloading {label}");
    loop {
        let read = response.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        ensure!(bytes <= limit, "{label} is bigger than expected");
        file.write_all(&buffer[..read])?;
        if last.elapsed() >= Duration::from_millis(150) {
            progress(app, engine, &message, bytes, total);
            last = Instant::now();
        }
    }
    progress(app, engine, &message, bytes, total);
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

/// Downloads the asset and checks it against the release's published SHA-256.
fn download_verified(app: &AppHandle, engine: Engine, release: &Release, asset: &Asset) -> Result<NamedTempFile> {
    let client = client(Duration::from_secs(1800))?;
    let want = match &asset.sha256 {
        Some(hash) => hash.clone(),
        None => {
            let url = release.sums_url.as_deref().context("This release publishes no checksum, so Hotwire won't install it")?;
            let mut sums_file = download(app, engine, &client, url, "the checksum list", MAX_SUMS)?;
            let mut sums = String::new();
            sums_file.as_file_mut().read_to_string(&mut sums)?;
            parse_sums(&sums, &asset.name).with_context(|| format!("{} isn't in the release's checksum list", asset.name))?
        }
    };
    let label = format!("{} {}", engine.name(), release.version);
    let mut file = download(app, engine, &client, &asset.url, &label, MAX_ZIP)?;
    progress(app, engine, "Checking the download", 0, None);
    let got = sha256_of(file.as_file_mut())?;
    ensure!(got == want, "The download doesn't match the checksum {} publishes, so nothing was changed. Try again.", engine.name());
    Ok(file)
}

/* ---------------------------------------------------------------- unpacking */

fn clean_rel(name: &str) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for c in Path::new(&normalized).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Writes a file through a temp file. A file Windows has locked (a running exe) is renamed out of
/// the way first, which Windows allows.
fn write_file(mut source: impl Read, dest: &Path, total: &mut u64) -> Result<()> {
    let parent = dest.parent().context("Bad destination")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut temp = NamedTempFile::new_in(parent)?;
    let bytes = std::io::copy(&mut (&mut source).take(MAX_ENTRY + 1), &mut temp)?;
    ensure!(bytes <= MAX_ENTRY, "{} is too big", dest.display());
    *total += bytes;
    ensure!(*total <= MAX_TOTAL, "The release unpacks to more than Hotwire allows");
    temp.as_file().sync_all()?;
    match temp.persist(dest) {
        Ok(_) => Ok(()),
        Err(error) => {
            let aside = dest.with_extension(format!(
                "{}hotwire-old",
                dest.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()
            ));
            let _ = fs::remove_file(&aside);
            fs::rename(dest, &aside).map_err(|_| error.error).with_context(|| format!("Writing {} (is it open?)", dest.display()))?;
            error.file.persist(dest).map_err(|e| e.error).with_context(|| format!("Writing {}", dest.display()))?;
            let _ = fs::remove_file(&aside);
            Ok(())
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &dest).with_context(|| format!("Copying {}", entry.path().display()))?;
        }
    }
    Ok(())
}

fn remove_any(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path).with_context(|| format!("Removing {}", path.display()))
    } else if path.exists() {
        fs::remove_file(path).with_context(|| format!("Removing {}", path.display()))
    } else {
        Ok(())
    }
}

/// The folder in a LarpCity zip that holds `bin\larp.exe` (usually `Larp/`).
fn larp_prefix<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Option<PathBuf> {
    let mut fallback: Option<PathBuf> = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index_raw(i) else { continue };
        let Some(rel) = clean_rel(entry.name()) else { continue };
        if rel.file_name().is_some_and(|n| n.eq_ignore_ascii_case("larp.exe"))
            && rel.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("bin"))
        {
            return Some(rel.parent()?.parent().map(Path::to_owned).unwrap_or_default());
        }
        if fallback.is_none() {
            fallback = Some(rel.components().next().map(|c| PathBuf::from(c.as_os_str())).unwrap_or_default());
        }
    }
    // An UPDATE zip without larp.exe: everything sits under one top folder.
    let top = fallback?;
    let all_under = (0..archive.len()).all(|i| {
        archive.by_index_raw(i).ok().and_then(|e| clean_rel(e.name())).is_none_or(|r| r.starts_with(&top) && r != top)
    });
    Some(if all_under { top } else { PathBuf::new() })
}

fn top_name(rel: &Path) -> String {
    rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default()
}

fn in_list(list: &[&str], name: &str) -> bool {
    list.iter().any(|k| k.eq_ignore_ascii_case(name))
}

/// LarpCity, update in place: keeps `bin` as `bin.previous`, then writes the zip over the folder,
/// leaving the user's own files alone.
fn larp_apply(zip: &mut fs::File, root: &Path) -> Result<()> {
    zip.seek(SeekFrom::Start(0))?;
    let mut archive = ZipArchive::new(zip).context("Opening the downloaded zip")?;
    let prefix = larp_prefix(&mut archive).context("That zip isn't a LarpCity release")?;
    let bin = root.join("bin");
    ensure!(bin.join("larp.exe").is_file(), "{} doesn't look like a LarpCity folder", root.display());

    let prev = root.join("bin.previous");
    remove_any(&prev)?;
    copy_dir(&bin, &prev).context("Keeping a copy of the current version")?;
    if root.join("BUILD.txt").is_file() {
        fs::copy(root.join("BUILD.txt"), prev.join("BUILD.txt"))?;
    }

    // Replacement shaders are mirrored, so a shader the new version drops isn't left behind.
    let ships_shaders = (0..archive.len()).any(|i| {
        archive.by_index_raw(i).ok().and_then(|e| clean_rel(e.name())).and_then(|r| r.strip_prefix(&prefix).ok().map(Path::to_owned)).is_some_and(|r| {
            r.starts_with(Path::new("bin").join("shader-replace"))
        })
    });
    if ships_shaders {
        remove_any(&bin.join("shader-replace"))?;
    }

    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = clean_rel(entry.name()) else { continue };
        let Ok(inner) = rel.strip_prefix(&prefix) else { continue };
        if inner.as_os_str().is_empty() {
            continue;
        }
        let top = top_name(inner);
        if in_list(LARP_KEEP, &top) {
            continue;
        }
        let dest = root.join(inner);
        if in_list(LARP_KEEP_IF_THERE, &top) && dest.exists() {
            continue;
        }
        write_file(entry, &dest, &mut total)?;
    }
    Ok(())
}

/// LarpCity, fresh install: unpacks the FULL zip's `Larp` folder into `parent\Larp`.
fn larp_fresh(zip: &mut fs::File, parent: &Path, version: &str) -> Result<PathBuf> {
    zip.seek(SeekFrom::Start(0))?;
    let mut archive = ZipArchive::new(zip).context("Opening the downloaded zip")?;
    let prefix = larp_prefix(&mut archive).context("That zip isn't a LarpCity release")?;
    let mut dest_root = parent.join("Larp");
    if dest_root.exists() {
        dest_root = parent.join(format!("Larp-{version}"));
    }
    ensure!(!dest_root.exists(), "There's already a folder at {}. Pick another place.", dest_root.display());
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = clean_rel(entry.name()) else { continue };
        let Ok(inner) = rel.strip_prefix(&prefix) else { continue };
        if inner.as_os_str().is_empty() {
            continue;
        }
        write_file(entry, &dest_root.join(inner), &mut total)?;
    }
    let exe = dest_root.join("bin").join("larp.exe");
    ensure!(exe.is_file(), "The zip had no bin\\larp.exe");
    Ok(exe)
}

/// VODKA's allowed files, as (top-level name, path inside the folder).
fn vodka_entry(name: &str) -> Option<(String, PathBuf)> {
    let rel = clean_rel(name)?;
    let top = top_name(&rel);
    let depth = rel.components().count();
    if (depth == 1 && in_list(VODKA_FILES, &top)) || (depth > 1 && in_list(VODKA_DIRS, &top)) {
        Some((top, rel))
    } else {
        None
    }
}

fn vodka_write(zip: &mut fs::File, dir: &Path, keep_previous: bool) -> Result<()> {
    zip.seek(SeekFrom::Start(0))?;
    let mut archive = ZipArchive::new(zip).context("Opening the downloaded zip")?;
    let mut tops = HashSet::new();
    let mut shaders = HashSet::new();
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index_raw(i) else { continue };
        if let Some((top, rel)) = vodka_entry(entry.name()) {
            if top.eq_ignore_ascii_case("shader-replace") {
                if let Some(n) = rel.file_name() {
                    shaders.insert(n.to_string_lossy().to_ascii_lowercase());
                }
            }
            tops.insert(top);
        }
    }
    ensure!(tops.iter().any(|t| t.eq_ignore_ascii_case("vodka.exe")), "That zip isn't a VODKA release (no vodka.exe)");

    if keep_previous {
        let prev = dir.join("vodka.previous");
        remove_any(&prev)?;
        fs::create_dir_all(&prev)?;
        let mut added = Vec::new();
        for top in &tops {
            let src = dir.join(top);
            if src.is_dir() {
                copy_dir(&src, &prev.join(top))?;
            } else if src.is_file() {
                fs::copy(&src, prev.join(top)).with_context(|| format!("Keeping a copy of {top}"))?;
            } else {
                added.push(top.clone());
            }
        }
        // What this update adds goes away again on a roll back.
        fs::write(prev.join(ADDED_LIST), added.join("\n"))?;
    }

    let mut total = 0u64;
    // vodka.exe first: if something holds it, stop before anything else changed.
    let mut order: Vec<usize> = (0..archive.len()).collect();
    order.sort_by_key(|&i| {
        let first = archive.by_index_raw(i).ok().is_some_and(|e| clean_rel(e.name()).is_some_and(|r| r == Path::new("vodka.exe")));
        if first { 0 } else { 1 }
    });
    for i in order {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some((_, rel)) = vodka_entry(entry.name()) else { continue };
        write_file(entry, &dir.join(&rel), &mut total)?;
    }
    if !shaders.is_empty() {
        for entry in fs::read_dir(dir.join("shader-replace")).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_file() && !shaders.contains(&entry.file_name().to_string_lossy().to_ascii_lowercase()) {
                let _ = fs::remove_file(&path);
            }
        }
    }
    Ok(())
}

/* ------------------------------------------------------------------ public */

/// Updates (or repairs, or switches to the right graphics-card build) the engine at `exe`.
pub fn update(app: &AppHandle, engine: Engine, exe: &Path, gpu: &str, include_test: bool) -> Result<Installed> {
    let now = installed(engine, exe, gpu);
    ensure!(now.found, "Hotwire can't find {} at {}. Use Download instead.", engine.name(), exe.display());
    progress(app, engine, "Looking for the newest version", 0, None);
    let release = latest(engine, gpu, include_test)?;
    // The UPDATE zip is only right when the installed build is the release just before this one.
    let asset = match (&release.update, &release.update_from, &now.version) {
        (Some(update), Some(from), Some(have)) if !now.wrong_build && key_of(from) == key_of(have) => update.clone(),
        _ => release.full.clone(),
    };
    let mut zip = download_verified(app, engine, &release, &asset)?;
    progress(app, engine, "Installing", 0, None);
    match engine {
        Engine::LarpCity => larp_apply(zip.as_file_mut(), now.dir.as_deref().context("No LarpCity folder")?)?,
        Engine::Vodka => vodka_write(zip.as_file_mut(), now.dir.as_deref().context("No VODKA folder")?, true)?,
    }
    progress(app, engine, "Done", 0, None);
    Ok(installed(engine, exe, gpu))
}

/// Downloads the engine into a new folder under `parent` and returns the path to its program.
pub fn download_fresh(app: &AppHandle, engine: Engine, parent: &Path, gpu: &str, include_test: bool) -> Result<PathBuf> {
    ensure!(parent.is_dir(), "Pick a folder that exists");
    progress(app, engine, "Looking for the newest version", 0, None);
    let release = latest(engine, gpu, include_test)?;
    let mut zip = download_verified(app, engine, &release, &release.full)?;
    progress(app, engine, "Unpacking", 0, None);
    let exe = match engine {
        Engine::LarpCity => larp_fresh(zip.as_file_mut(), parent, &release.version)?,
        Engine::Vodka => {
            let mut dir = parent.join("Vodka");
            if dir.exists() {
                dir = parent.join(format!("Vodka-{}", release.version));
            }
            ensure!(!dir.exists(), "There's already a folder at {}. Pick another place.", dir.display());
            fs::create_dir_all(&dir)?;
            vodka_write(zip.as_file_mut(), &dir, false)?;
            dir.join("vodka.exe")
        }
    };
    progress(app, engine, "Done", 0, None);
    Ok(exe)
}

/// Swaps the current version with the one kept by the last update (so it can be swapped back).
pub fn roll_back(engine: Engine, exe: &Path, gpu: &str) -> Result<Installed> {
    let now = installed(engine, exe, gpu);
    ensure!(now.can_roll_back, "There's no earlier version kept");
    let dir = now.dir.clone().context("No engine folder")?;
    match engine {
        Engine::LarpCity => {
            let bin = dir.join("bin");
            let prev = dir.join("bin.previous");
            let tmp = dir.join("bin.rollback-tmp");
            remove_any(&tmp)?;
            let build = dir.join("BUILD.txt");
            if build.is_file() {
                fs::copy(&build, bin.join("BUILD.txt"))?;
            }
            fs::rename(&bin, &tmp).context("Moving the current version aside (close anything using it)")?;
            if let Err(error) = fs::rename(&prev, &bin) {
                let _ = fs::rename(&tmp, &bin);
                return Err(error).context("Putting the earlier version back");
            }
            fs::rename(&tmp, &prev)?;
            if bin.join("BUILD.txt").is_file() {
                fs::copy(bin.join("BUILD.txt"), &build)?;
            }
        }
        Engine::Vodka => {
            let prev = dir.join("vodka.previous");
            let incoming = dir.join("vodka.rollback-tmp");
            remove_any(&incoming)?;
            fs::rename(&prev, &incoming).context("Reading the kept version")?;
            fs::create_dir_all(&prev)?;
            let listed: Vec<String> = fs::read_to_string(incoming.join(ADDED_LIST))
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && clean_rel(l).is_some_and(|r| r.components().count() == 1))
                .map(str::to_owned)
                .collect();
            let mut names: Vec<std::ffi::OsString> = fs::read_dir(&incoming)?
                .flatten()
                .map(|e| e.file_name())
                .filter(|n| n != ADDED_LIST)
                .collect();
            names.extend(listed.iter().map(std::ffi::OsString::from));
            let mut added_now = Vec::new();
            for name in names {
                let current = dir.join(&name);
                let kept = incoming.join(&name);
                if current.exists() {
                    fs::rename(&current, prev.join(&name)).with_context(|| format!("Moving {} aside (is it open?)", current.display()))?;
                } else {
                    added_now.push(name.to_string_lossy().into_owned());
                }
                if kept.exists() {
                    fs::rename(&kept, &current).with_context(|| format!("Putting back {}", current.display()))?;
                }
            }
            fs::write(prev.join(ADDED_LIST), added_now.join("\n"))?;
            remove_any(&incoming)?;
        }
    }
    Ok(installed(engine, exe, gpu))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(parse_version("v1.3.1").unwrap().0, "1.3.1");
        assert_eq!(parse_version("v1.2.4-amd").unwrap().0, "1.2.4");
        assert_eq!(parse_version("v1.2.6-linux-rc.1").unwrap().0, "1.2.6-rc.1");
        assert_eq!(parse_version("LarpCity v1.3.1 - Windows NVIDIA (FULL)").unwrap().0, "1.3.1");
        assert!(is_newer("1.3.1", "1.3.1-rc.4"));
        assert!(is_newer("v1.3.2", "1.3.1"));
        assert!(!is_newer("1.3.1", "1.3.1"));
        assert!(is_newer("0.7.0", "0.4.3"));
    }

    #[test]
    fn classifies_larp_files() {
        assert_eq!(classify_larp_asset("larp-v1.3.1-windows-FULL.zip"), Some((Flavor::Nvidia, true)));
        assert_eq!(classify_larp_asset("larp-v1.2.4-amd-windows-amd-UPDATE.zip"), Some((Flavor::Amd, false)));
        assert_eq!(classify_larp_asset("larp-v1.3.1-windows-arc-FULL.zip"), Some((Flavor::Arc, true)));
        assert_eq!(classify_larp_asset("larp-v1.3.1-windows-intel-FULL.zip"), Some((Flavor::Arc, true)));
        assert_eq!(classify_larp_asset("larp-v1.2.4-linux-linux-FULL.zip"), None);
        assert_eq!(classify_larp_asset("larp-v1.3.1-windows-arm64-FULL.zip"), None);
        assert_eq!(classify_larp_asset("sha256.txt"), None);
    }

    #[test]
    fn picks_gpu_flavor() {
        assert_eq!(Flavor::for_gpu("NVIDIA GeForce RTX 4070 Ti SUPER"), Flavor::Nvidia);
        assert_eq!(Flavor::for_gpu("AMD Radeon RX 7900 XTX"), Flavor::Amd);
        assert_eq!(Flavor::for_gpu("Intel(R) Arc(TM) A770 Graphics"), Flavor::Arc);
        assert_eq!(flavor_in_build_line("LarpCity v1.3.1 - Windows Intel Arc (UPDATE)"), Some(Flavor::Arc));
        assert_eq!(flavor_in_build_line("LarpCity v1.3.1 - Windows NVIDIA (FULL)"), Some(Flavor::Nvidia));
    }

    fn larp_feed() -> serde_json::Value {
        let asset = |name: &str, d: char| serde_json::json!({ "name": name, "size": 10, "digest": format!("sha256:{}", d.to_string().repeat(64)), "browser_download_url": format!("https://github.com/larpcity/larp/releases/download/x/{name}") });
        serde_json::json!([
            { "tag_name": "v1.3.2-rc.1", "prerelease": true, "draft": false, "published_at": "2026-12-13", "assets": [asset("larp-v1.3.2-rc.1-windows-FULL.zip", 'a')] },
            { "tag_name": "v1.3.1", "prerelease": false, "draft": false, "published_at": "2026-12-11", "name": "LarpCity v1.3.1", "body": "notes", "assets": [
                asset("larp-v1.3.1-windows-FULL.zip", 'b'), asset("larp-v1.3.1-windows-UPDATE.zip", 'c'),
                asset("larp-v1.3.1-windows-arc-FULL.zip", 'd'), asset("larp-v1.3.1-windows-arm64-FULL.zip", 'e') ] },
            { "tag_name": "v1.3.1-amd", "prerelease": true, "draft": false, "published_at": "2026-12-11", "assets": [asset("larp-v1.3.1-amd-windows-amd-FULL.zip", 'f')] },
            { "tag_name": "v1.3.0", "prerelease": false, "draft": false, "published_at": "2026-12-10", "assets": [asset("larp-v1.3.0-windows-FULL.zip", '1')] }
        ])
    }

    #[test]
    fn picks_latest_larp_release() {
        let feed = larp_feed();
        let r = pick_latest(Engine::LarpCity, &feed, "GitHub", Flavor::Nvidia, false).unwrap();
        assert_eq!(r.version, "1.3.1");
        assert_eq!(r.full.name, "larp-v1.3.1-windows-FULL.zip");
        assert_eq!(r.update.as_ref().unwrap().name, "larp-v1.3.1-windows-UPDATE.zip");
        assert_eq!(r.update_from.as_deref(), Some("1.3.0"));
        assert_eq!(r.full.sha256.as_deref(), Some("b".repeat(64).as_str()));
        let arc = pick_latest(Engine::LarpCity, &feed, "GitHub", Flavor::Arc, false).unwrap();
        assert_eq!(arc.full.name, "larp-v1.3.1-windows-arc-FULL.zip");
        assert!(arc.update.is_none());
        assert!(pick_latest(Engine::LarpCity, &feed, "GitHub", Flavor::Amd, false).is_none());
        let amd = pick_latest(Engine::LarpCity, &feed, "GitHub", Flavor::Amd, true).unwrap();
        assert!(amd.test_build);
        let test = pick_latest(Engine::LarpCity, &feed, "GitHub", Flavor::Nvidia, true).unwrap();
        assert_eq!(test.version, "1.3.2-rc.1");
    }

    #[test]
    fn picks_vodka_release() {
        let feed = serde_json::json!([
            { "tag_name": "v0.7.0", "prerelease": false, "draft": false, "published_at": "2026-12-12", "assets": [
                { "name": "SHA256SUMS.txt", "size": 83, "browser_download_url": "https://github.com/s/v/SHA256SUMS.txt" },
                { "name": "vodka-win64.zip", "size": 17000000, "browser_download_url": "https://github.com/s/v/vodka-win64.zip" } ] },
            { "tag_name": "v0.6.9", "prerelease": false, "draft": false, "assets": [] }
        ]);
        let r = pick_latest(Engine::Vodka, &feed, "GitHub", Flavor::Nvidia, false).unwrap();
        assert_eq!(r.version, "0.7.0");
        assert!(r.full.sha256.is_none());
        assert_eq!(r.sums_url.as_deref(), Some("https://github.com/s/v/SHA256SUMS.txt"));
        assert_eq!(parse_sums(&format!("{}  vodka-win64.zip\n", "ab".repeat(32)), "vodka-win64.zip"), Some("ab".repeat(32)));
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

    #[test]
    fn larp_update_keeps_user_files_and_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Larp");
        fs::create_dir_all(root.join("bin/shader-replace")).unwrap();
        fs::create_dir_all(root.join("data/7952987A/saves")).unwrap();
        fs::write(root.join("bin/larp.exe"), "old exe").unwrap();
        fs::write(root.join("bin/xinput1_4.dll"), "kerosene loader").unwrap();
        fs::write(root.join("bin/shader-replace/old.dxil"), "old shader").unwrap();
        fs::write(root.join("BUILD.txt"), "LarpCity v1.3.0 - Windows NVIDIA (FULL)\n").unwrap();
        fs::write(root.join("controls.ini"), "mine").unwrap();
        fs::write(root.join("options.ini"), "my options").unwrap();
        fs::write(root.join("data/7952987A/saves/slot0"), "save").unwrap();
        let mut zip = zip_with(&[
            ("Larp/bin/larp.exe", b"new exe"),
            ("Larp/bin/shader-replace/new.dxil", b"new shader"),
            ("Larp/BUILD.txt", b"LarpCity v1.3.1 - Windows NVIDIA (UPDATE)\n"),
            ("Larp/controls.ini", b"default"),
            ("Larp/options.ini", b"default options"),
            ("Larp/data/7952987A/settings.ini", b"default settings"),
            ("Larp/README.txt", b"readme"),
        ]);
        larp_apply(zip.as_file_mut(), &root).unwrap();
        assert_eq!(fs::read_to_string(root.join("bin/larp.exe")).unwrap(), "new exe");
        assert_eq!(fs::read_to_string(root.join("bin/xinput1_4.dll")).unwrap(), "kerosene loader");
        assert!(!root.join("bin/shader-replace/old.dxil").exists());
        assert!(root.join("bin/shader-replace/new.dxil").is_file());
        assert_eq!(fs::read_to_string(root.join("controls.ini")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(root.join("options.ini")).unwrap(), "my options");
        assert!(!root.join("data/7952987A/settings.ini").exists());
        assert_eq!(fs::read_to_string(root.join("data/7952987A/saves/slot0")).unwrap(), "save");
        let exe = root.join("bin/larp.exe");
        let now = installed(Engine::LarpCity, &exe, "NVIDIA GeForce RTX 4070");
        assert_eq!(now.version.as_deref(), Some("1.3.1"));
        assert!(now.can_roll_back);
        assert_eq!(now.previous.as_deref(), Some("LarpCity v1.3.0 - Windows NVIDIA (FULL)"));
        let back = roll_back(Engine::LarpCity, &exe, "NVIDIA").unwrap();
        assert_eq!(back.version.as_deref(), Some("1.3.0"));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old exe");
        assert!(back.can_roll_back);
        assert!(installed(Engine::LarpCity, &exe, "AMD Radeon RX 7800").wrong_build);
    }

    #[test]
    fn larp_fresh_install_picks_new_folder() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("Larp")).unwrap();
        let mut zip = zip_with(&[("Larp/bin/larp.exe", b"exe"), ("Larp/controls.ini", b"default"), ("../evil.txt", b"x")]);
        let exe = larp_fresh(zip.as_file_mut(), dir.path(), "1.3.1").unwrap();
        assert_eq!(exe, dir.path().join("Larp-1.3.1").join("bin").join("larp.exe"));
        assert!(dir.path().join("Larp-1.3.1/controls.ini").is_file());
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn vodka_update_keeps_previous_and_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::create_dir_all(d.join("shader-replace")).unwrap();
        fs::create_dir_all(d.join("mods")).unwrap();
        fs::write(d.join("vodka.exe"), "old").unwrap();
        fs::write(d.join("xinput1_4.dll"), "kerosene").unwrap();
        fs::write(d.join("CHANGELOG.md"), "# Changelog\n\n## 0.6.0 - Old\n").unwrap();
        fs::write(d.join("shader-replace/gone.dxil"), "x").unwrap();
        let mut zip = zip_with(&[
            ("vodka.exe", b"new"),
            ("vodka-launcher.exe", b"launcher"),
            ("CHANGELOG.md", b"# Changelog\n\n## 0.7.0 - Camera controls\n"),
            ("shader-replace/keep.dxil", b"k"),
            ("evil.dll", b"nope"),
            ("mods/x.asi", b"nope"),
        ]);
        vodka_write(zip.as_file_mut(), d, true).unwrap();
        assert_eq!(fs::read_to_string(d.join("vodka.exe")).unwrap(), "new");
        assert!(!d.join("evil.dll").exists());
        assert!(!d.join("mods/x.asi").exists());
        assert!(!d.join("shader-replace/gone.dxil").exists());
        assert_eq!(fs::read_to_string(d.join("xinput1_4.dll")).unwrap(), "kerosene");
        let exe = d.join("vodka.exe");
        let now = installed(Engine::Vodka, &exe, "");
        assert_eq!(now.version.as_deref(), Some("0.7.0"));
        assert_eq!(now.previous.as_deref(), Some("VODKA 0.6.0"));
        let back = roll_back(Engine::Vodka, &exe, "").unwrap();
        assert_eq!(back.version.as_deref(), Some("0.6.0"));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        assert!(d.join("shader-replace/gone.dxil").is_file());
        assert_eq!(back.previous.as_deref(), Some("VODKA 0.7.0"));
    }
}
