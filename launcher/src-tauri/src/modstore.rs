//! Hotwire: the mod browser. Finds mods in aVIary's signed list, installs them with whatever they
//! need, switches them on and off, updates and removes them, and installs whole packs.
//!
//! **Where mods come from.** `aVIary-registry` (MIT) on GitHub lists each mod's versions, the
//! download on the mod's own GitHub or git.gtahub.st page, its SHA-256 and where its files go.
//! The list is only used when its ed25519 signature matches [`LIST_KEY`], and a download only when
//! its size and SHA-256 match the list. Hotwire never runs anything that comes with a mod: programs
//! and scripts are left out, and a mod that needs its own installer or program only gets a link.
//!
//! **Where files go.** `{exe}` is the engine's folder and `{mods}` its `mods` folder. Mods run on
//! one of two script hooks: VISE (`xinput1_4.dll` + `plugins\`, `scripts\`, `packages\`) or ViceHook
//! (`mods\ViceHook.dll`, which loads the `.asi` files beside it). Only one ViceHook can run, and
//! VISE brings its own: while VISE is on, the ViceHook mods sit in `plugins\` instead and the
//! separate ViceHook waits (`State::hosted`).
//!
//! **Off is a move.** A mod that's off has its files in `hotwire-mods\off\<id>\`, so nothing is kept
//! twice and settings you changed in its files survive. Every change is worked out first
//! ([`Store::transition`]) and undone when one file can't be moved.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64_URL},
};
use globset::GlobBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{
    fastermp,
    mods::{self, Layout},
};

const LIST_URL: &str = "https://raw.githubusercontent.com/CrumbleCode/aVIary-registry/published/index.json";
/// The key aVIary signs its list with (`OFFICIAL_PUBLIC_KEY` in its `crates/core/src/crypto.rs`).
const LIST_KEY: &str = "KKw72u6HhVBbzhwQ3R2Joe+0QqtFpDpha4jct1qmIPM=";
const LIST_MAX: u64 = 64 * 1024 * 1024;
/// Hotwire's engine takes mods the way this build in the list does (same folders, same loader).
pub const BUILD: &str = "vodka";

const MAX_DOWNLOAD: u64 = 3 * 1024 * 1024 * 1024;
const MAX_UNPACKED: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 60_000;

/// Hosts a mod may be downloaded from.
const HOSTS: &[&str] = &["https://github.com/", "https://git.gtahub.st/"];
/// Never placed, whatever a mod's rules say: programs and scripts Windows would run.
const PROGRAMS: &[&str] =
    &["exe", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "hta", "msi", "msix", "scr", "com", "pif", "lnk", "url", "reg", "jar", "sh", "py"];
/// Files that are left out on purpose: VISE's own keyboard and mouse layer would fight Hotwire's
/// keys, and ViceHook's sample menu opens on Kerosene's key.
const LEFT_OUT: &[(&str, &str)] = &[("vise", "{exe}/plugins/vise-mnk.asi"), ("vicehook", "{mods}/ViceMenu.asi")];
/// Mods that replace the controls. Hotwire has its own keys for every action.
const CONTROL_MODS: &[&str] = &[
    "truekeys", "jf-pc-native-controls", "advance-control", "vise-context-controls", "car-controls", "flight-controls",
    "controller-icons", "steadyscope",
];
/// Loader files beside the engine that a loader may replace (the old one goes to the backup folder).
const LOADER_FILES: &[&str] = &["xinput1_4.dll", "vise_core.dll", "vise-bundle.json", "vise.ini", "vicehook.dll", "vicehook.ini"];
/// Folders under `{exe}` that belong to mods.
const MOD_DIRS: &[&str] = &["mods", "plugins", "scripts", "packages", "profiles"];

const PACKS: &str = include_str!("modpacks.json");

/* -------------------------------------------------------------------- list */

type Text = BTreeMap<String, String>;

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub program: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IniSetting {
    pub file: String,
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub version: String,
    #[serde(default)]
    pub released: String,
    pub asset: Asset,
    #[serde(default)]
    pub builds: BTreeMap<String, String>,
    #[serde(default)]
    pub install: Vec<Rule>,
    #[serde(default)]
    pub keep_on_update: Vec<String>,
    #[serde(default)]
    pub ini: Vec<IniSetting>,
    #[serde(default)]
    pub installer: Option<serde_json::Value>,
    #[serde(default)]
    pub launch: Vec<serde_json::Value>,
    #[serde(default = "yes")]
    pub available: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Need {
    pub id: String,
    #[serde(default)]
    pub min: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Claims {
    #[serde(default)]
    pub hotkeys: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub category: Vec<String>,
    #[serde(default)]
    pub summary: Text,
    #[serde(default)]
    pub description: Text,
    #[serde(default)]
    pub how_to_use: Text,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub claims: Claims,
    #[serde(default)]
    pub requires: Vec<Need>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    pub versions: Vec<Version>,
    #[serde(default)]
    pub downloads: Option<u64>,
    #[serde(default)]
    pub stars: Option<u64>,
}

fn yes() -> bool {
    true
}

impl Entry {
    /// The newest version that can still be downloaded.
    pub fn newest(&self) -> Option<&Version> {
        self.versions
            .iter()
            .filter(|v| v.available)
            .max_by(|a, b| a.released.cmp(&b.released).then_with(|| numbers(&a.version).cmp(&numbers(&b.version))))
    }

    /// Why Hotwire can't install it itself, if so.
    pub fn by_hand(&self) -> Option<&'static str> {
        let Some(v) = self.newest() else { return Some("Its download is gone") };
        // Installed from its authors' signed release (`fastermp.rs`), not by the list.
        if self.id == fastermp::ID {
            return None;
        }
        if self.category.iter().any(|c| c == "coop" || c == "multiplayer") {
            return Some("Multiplayer mods are set up on their own page");
        }
        if v.installer.is_some() {
            return Some("It comes with its own installer");
        }
        if !v.launch.is_empty() || v.install.iter().any(|r| r.program) {
            return Some("It needs a program of its own");
        }
        if !HOSTS.iter().any(|h| v.asset.url.starts_with(h)) || v.asset.size > MAX_DOWNLOAD {
            return Some("Its download is somewhere Hotwire doesn't fetch from");
        }
        None
    }

    fn adult(&self) -> bool {
        let t = format!("{} {} {}", self.id, english(&self.summary), english(&self.description)).to_ascii_lowercase();
        // Not "nudity": the mods that take it out say that too.
        ["18+", "nsfw"].iter().any(|w| t.contains(w))
    }
}

fn english(t: &Text) -> &str {
    t.get("en").map(String::as_str).unwrap_or_default()
}

/// The numbers in a version, for comparing: `v1.10.2-win.3` -> [1, 10, 2, 3].
fn numbers(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
}

#[derive(Debug, Clone, Default)]
pub struct List {
    pub mods: Vec<Entry>,
}

impl List {
    /// The mod and version whose download is exactly this file.
    pub fn by_file(&self, sha256: &str) -> Option<(&Entry, &Version)> {
        self.mods.iter().find_map(|e| Some((e, e.versions.iter().find(|v| v.asset.sha256.eq_ignore_ascii_case(sha256))?)))
    }

    /// The mod a plugin belongs to by its file name (lower case), when only one in the list has it.
    pub fn by_plugin(&self, name: &str) -> Option<&Entry> {
        let has = |e: &&Entry| {
            e.versions.iter().flat_map(|v| &v.install).any(|r| r.from.rsplit(['/', '\\']).next().is_some_and(|f| f.eq_ignore_ascii_case(name)))
        };
        let mut found = self.mods.iter().filter(has);
        found.next().filter(|_| found.next().is_none() && !LOADERS.contains(&name))
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.mods.iter().find(|m| m.id == id)
    }

    /// Reads the list; an entry Hotwire can't read is left out, not the whole list.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Raw {
            schema: u32,
            mods: Vec<serde_json::Value>,
        }
        let raw: Raw = serde_json::from_slice(bytes).context("The mod list can't be read")?;
        ensure!(raw.schema == 1, "The mod list has a newer format; update Hotwire");
        let mods = raw
            .mods
            .into_iter()
            .filter_map(|m| serde_json::from_value::<Entry>(m).ok())
            .filter(|m| good_id(&m.id) && !m.adult())
            .map(|mut m| {
                if m.id == fastermp::ID {
                    m.name = fastermp::NAME.to_owned();
                }
                m
            })
            .collect();
        Ok(Self { mods })
    }
}

fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !id.starts_with('-')
}

fn signed(body: &[u8], signature: &str) -> Result<()> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let bad = "The mod list isn't signed by aVIary, so Hotwire won't use it. Try again in a few minutes";
    let key: [u8; 32] = B64.decode(LIST_KEY)?.try_into().ok().context(bad)?;
    let sig: [u8; 64] = B64.decode(signature.trim()).ok().and_then(|b| b.try_into().ok()).context(bad)?;
    VerifyingKey::from_bytes(&key)?.verify_strict(body, &Signature::from_bytes(&sig)).ok().context(bad)
}

pub fn fetch(client: &reqwest::blocking::Client, url: &str, limit: u64) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    client.get(url).send()?.error_for_status()?.take(limit + 1).read_to_end(&mut body)?;
    ensure!(body.len() as u64 <= limit, "{url} is bigger than expected");
    Ok(body)
}

/// The list: from `cache` when it's younger than an hour (and `fresh` isn't asked for), else from
/// GitHub, else whatever copy is in `cache`. Every copy is checked against its signature.
pub fn load_list(cache: &Path, fresh: bool) -> Result<List> {
    let (file, sig_file) = (cache.join("mod-list.json"), cache.join("mod-list.json.sig"));
    let kept = || -> Result<List> {
        let body = fs::read(&file)?;
        signed(&body, &fs::read_to_string(&sig_file)?)?;
        List::parse(&body)
    };
    let young = fs::metadata(&file)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age < Duration::from_secs(3600)));
    if young && !fresh && let Ok(list) = kept() {
        return Ok(list);
    }
    let online = || -> Result<List> {
        let client = mods::client()?;
        let sig = String::from_utf8(fetch(&client, &format!("{LIST_URL}.sig"), 4096)?)?;
        let body = fetch(&client, LIST_URL, LIST_MAX)?;
        signed(&body, &sig)?;
        let list = List::parse(&body)?;
        fs::create_dir_all(cache)?;
        fs::write(&file, &body)?;
        fs::write(&sig_file, &sig)?;
        Ok(list)
    };
    online().or_else(|error| kept().map_err(|_| error.context("Couldn't get the mod list")))
}

/* ----------------------------------------------------------------- reports */

/// PortWatch's public list of mods, with which engines its testers saw them work on.
const REPORTS_URL: &str = "https://portwatch-vi.xyz/data/mods.json";
const REPORTS_MAX: u64 = 8 << 20;

/// Players who tried a mod, and how many of them say it works.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Tally {
    pub works: u32,
    pub of: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Report {
    /// On engines built from the same source as Hotwire's.
    pub near: Tally,
    /// On every engine.
    pub all: Tally,
}

/// By repository, `owner/name` in lower case. Only the numbers are used, never the list's text.
#[derive(Debug, Clone, Default)]
pub struct Reports(BTreeMap<String, Report>);

impl Reports {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Raw {
            mods: Vec<serde_json::Value>,
        }
        #[derive(Deserialize)]
        struct Mod {
            repo: String,
            /// Left out for GitHub.
            forge: Option<String>,
            #[serde(default)]
            works: Vec<Works>,
        }
        #[derive(Deserialize)]
        struct Works {
            build: String,
            yes: u32,
            n: u32,
        }
        let raw: Raw = serde_json::from_slice(bytes).context("PortWatch's reports can't be read")?;
        let mut out = BTreeMap::new();
        let mut twice = BTreeSet::new();
        for m in raw.mods.into_iter().filter_map(|m| serde_json::from_value::<Mod>(m).ok()).filter(|m| m.forge.is_none()) {
            let mut report = Report::default();
            for w in m.works.iter().filter(|w| w.yes <= w.n && w.n < 100_000) {
                let near = w.build.starts_with(BUILD);
                for tally in [Some(&mut report.all), near.then_some(&mut report.near)].into_iter().flatten() {
                    tally.works += w.yes;
                    tally.of += w.n;
                }
            }
            let repo = m.repo.to_ascii_lowercase();
            if out.insert(repo.clone(), report).is_some() {
                twice.insert(repo);
            }
        }
        // Several mods from one repository: the reports can't be told apart.
        out.retain(|repo, report| !twice.contains(repo) && report.all.of > 0);
        Ok(Self(out))
    }

    fn get(&self, homepage: &str) -> Option<Report> {
        self.0.get(&github_repo(homepage)?).copied()
    }
}

/// `https://github.com/Owner/Name/...` -> `owner/name`.
fn github_repo(page: &str) -> Option<String> {
    let page = page.to_ascii_lowercase();
    let mut parts = page.strip_prefix("https://github.com/")?.split(['/', '#', '?']);
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    (!owner.is_empty() && !name.is_empty()).then(|| format!("{owner}/{name}"))
}

/// The players' reports, asked for at most every six hours. They're an extra: without them the list
/// shows no reports, and nothing fails.
pub fn load_reports(cache: &Path) -> Reports {
    let file = cache.join("mod-reports.json");
    let kept = || Reports::parse(&fs::read(&file).ok()?).ok();
    let young = fs::metadata(&file)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age < Duration::from_secs(6 * 3600)));
    if young && let Some(reports) = kept() {
        return reports;
    }
    let online = || -> Result<Reports> {
        let body = fetch(&mods::client_for(Duration::from_secs(15))?, REPORTS_URL, REPORTS_MAX)?;
        let reports = Reports::parse(&body)?;
        fs::create_dir_all(cache)?;
        fs::write(&file, &body)?;
        Ok(reports)
    };
    online().ok().or_else(kept).unwrap_or_default()
}

/* ------------------------------------------------------------------- state */

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FileRecord {
    /// Where it belongs: `{exe}/...` or `{mods}/...`.
    pub to: String,
    pub sha256: String,
    /// Yours once it's there (settings): an update leaves it alone.
    #[serde(default)]
    pub keep: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct IniRecord {
    pub file: String,
    pub section: String,
    pub key: String,
    pub value: String,
    /// The value before, while the mod is on.
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Installed {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    /// From a file the player picked, not from the list.
    #[serde(default)]
    pub own_file: bool,
    /// What it is, in a sentence, for one from a file (the list has the others').
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub needs: Vec<String>,
    pub enabled: bool,
    /// Runs on ViceHook: its files move to `plugins\` while VISE is on.
    #[serde(default)]
    pub hooked: bool,
    pub files: Vec<FileRecord>,
    #[serde(default)]
    pub ini: Vec<IniRecord>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub schema: u32,
    /// VISE is on and hosts the ViceHook mods.
    #[serde(default)]
    pub hosted: bool,
    /// Mods Hotwire didn't install (Kerosene, dropped `.asi` files) that moved to `plugins\` with it.
    #[serde(default)]
    pub moved: Vec<String>,
    #[serde(default)]
    pub mods: BTreeMap<String, Installed>,
}

fn state_file(root: &Path) -> PathBuf {
    root.join("hotwire-mods").join("installed.json")
}

pub fn read_state(root: &Path) -> Result<State> {
    match fs::read(state_file(root)) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("hotwire-mods\\installed.json is damaged"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(State { schema: 1, ..State::default() }),
        Err(error) => Err(error).context("Reading hotwire-mods\\installed.json"),
    }
}

fn write_state(root: &Path, state: &State) -> Result<()> {
    let file = state_file(root);
    let dir = file.parent().context("Bad folder")?;
    fs::create_dir_all(dir)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(&serde_json::to_vec_pretty(state)?)?;
    temp.as_file().sync_all()?;
    temp.persist(&file).context("Writing hotwire-mods\\installed.json")?;
    Ok(())
}

/// VISE is on and runs the ViceHook mods from `plugins\`.
pub fn hosted(root: &Path) -> bool {
    read_state(root).is_ok_and(|s| s.hosted)
}

/* ------------------------------------------------------------------- store */

pub struct Store<'a> {
    pub layout: &'a Layout,
}

/// Renames done so far, undone in reverse when one fails.
#[derive(Default)]
struct Moves(Vec<(PathBuf, PathBuf)>);

fn rename(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    }
    fs::rename(from, to)
        .or_else(|error| {
            // Another drive behind a linked folder: copy, then remove.
            if from.is_file() && !to.exists() {
                fs::copy(from, to)?;
                fs::remove_file(from)
            } else {
                Err(error)
            }
        })
        .with_context(|| format!("Moving {} to {}", from.display(), to.display()))
}

impl Moves {
    fn mv(&mut self, from: &Path, to: &Path) -> Result<()> {
        rename(from, to)?;
        self.0.push((from.to_owned(), to.to_owned()));
        Ok(())
    }

    fn undo(self) {
        for (from, to) in self.0.into_iter().rev() {
            let _ = rename(&to, &from);
        }
    }
}

/// `{exe}/plugins/a.asi` -> (`{exe}`, `plugins/a.asi`), refusing anything that leaves its folder.
fn token(path: &str) -> Result<(&'static str, PathBuf)> {
    let (root, rest) = if let Some(rest) = path.strip_prefix("{mods}/") {
        ("{mods}", rest)
    } else if let Some(rest) = path.strip_prefix("{exe}/") {
        ("{exe}", rest)
    } else {
        bail!("{path} isn't a place Hotwire puts mods");
    };
    if rest.is_empty() {
        return Ok((root, PathBuf::new()));
    }
    ensure!(!rest.contains([':', '\\', '*', '?', '"', '<', '>', '|']), "{path} isn't a safe file name");
    ensure!(
        rest.split('/').all(|p| p != ".." && p != "." && !p.ends_with([' ', '.'])),
        "{path} isn't a safe file name"
    );
    Ok((root, mods::clean_rel(rest).with_context(|| format!("{path} leaves its folder"))?))
}

/// The same file always as the same text: `{exe}/mods/x` is `{mods}/x`.
fn canonical(path: &str) -> String {
    match path.get(.."{exe}/mods/".len()) {
        Some(head) if head.eq_ignore_ascii_case("{exe}/mods/") => format!("{{mods}}/{}", &path["{exe}/mods/".len()..]),
        _ => path.to_owned(),
    }
}

pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn is_program(path: &Path) -> bool {
    PROGRAMS.contains(&extension(path).as_str())
}

pub fn hash_file(path: &Path) -> Result<String> {
    mods::sha256_of(&mut fs::File::open(path).with_context(|| format!("Reading {}", path.display()))?)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

impl<'a> Store<'a> {
    pub fn new(layout: &'a Layout) -> Self {
        Self { layout }
    }

    fn root(&self) -> &Path {
        &self.layout.root
    }

    fn off_dir(&self, id: &str) -> PathBuf {
        self.root().join("hotwire-mods").join("off").join(id)
    }

    /// Where a file is while its mod is off.
    fn off_path(&self, id: &str, to: &str) -> Result<PathBuf> {
        let (root, rel) = token(to)?;
        Ok(self.off_dir(id).join(root.trim_matches(['{', '}'])).join(rel))
    }

    /// Where the game finds a file.
    fn on_path(&self, to: &str, in_plugins: bool) -> Result<PathBuf> {
        let (root, rel) = token(to)?;
        Ok(match root {
            "{mods}" if in_plugins => self.root().join("plugins").join(rel),
            "{mods}" => self.layout.mods_dir.join(rel),
            _ => self.root().join(rel),
        })
    }

    fn place(&self, state: &State, id: &str, m: &Installed, file: &FileRecord) -> Result<PathBuf> {
        // VISE brings its own ViceHook, so the separate one waits.
        if !m.enabled || (id == "vicehook" && state.hosted) {
            self.off_path(id, &file.to)
        } else {
            self.on_path(&file.to, m.hooked && state.hosted)
        }
    }

    fn places(&self, state: &State) -> Result<BTreeMap<(String, String), PathBuf>> {
        let mut out = BTreeMap::new();
        for (id, m) in &state.mods {
            for f in &m.files {
                out.insert((id.clone(), f.to.clone()), self.place(state, id, m, f)?);
            }
        }
        Ok(out)
    }

    /// Whether a file that isn't Hotwire's may be moved aside for a mod.
    fn may_replace(&self, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(self.root()) else { return true };
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if rel.components().count() == 1 { LOADER_FILES.contains(&first.as_str()) } else { MOD_DIRS.contains(&first.as_str()) }
    }

    /// Goes from the state on disk to what `change` makes of it, moving every file that has to move.
    /// Either all of it happens or none of it.
    fn transition(&self, change: impl FnOnce(&mut State) -> Result<()>) -> Result<State> {
        let old = read_state(self.root())?;
        let mut new = old.clone();
        change(&mut new)?;
        new.schema = 1;
        new.hosted = new.mods.get("vise").is_some_and(|m| m.enabled);
        // Two mods that are on can't own the same file.
        let mut owners: HashMap<String, &str> = HashMap::new();
        for (id, m) in new.mods.iter().filter(|(_, m)| m.enabled) {
            for f in &m.files {
                let at = self.place(&new, id, m, f)?;
                if let Some(other) = owners.insert(at.to_string_lossy().to_ascii_lowercase(), id)
                    && other != id
                {
                    let name = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    bail!("{} and {} both bring {name}, so only one of them can be on", new.mods[other].name, m.name);
                }
            }
        }
        let mut moves = Moves::default();
        let done = self.move_all(&old, &mut new, &mut moves).and_then(|()| write_state(self.root(), &new));
        if let Err(error) = done {
            moves.undo();
            return Err(error);
        }
        // Empty folders left behind.
        for (from, _) in &moves.0 {
            self.prune(from);
        }
        Ok(new)
    }

    fn prune(&self, file: &Path) {
        let mut dir = file.parent();
        while let Some(d) = dir {
            if d == self.root() || d == self.layout.mods_dir || !d.starts_with(self.root()) || fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
    }

    fn move_all(&self, old: &State, new: &mut State, moves: &mut Moves) -> Result<()> {
        // ini values of mods that go off come back first, while the file is where it was.
        for (id, m) in &old.mods {
            if m.enabled && !new.mods.get(id).is_some_and(|n| n.enabled) {
                for i in &m.ini {
                    self.write_ini(old, i, i.before.as_deref())?;
                }
            }
        }
        let before = self.places(old)?;
        let after = self.places(new)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let backup = self.root().join("Kerosene-backup").join(format!("replaced-{stamp}"));
        let mut todo: Vec<(&(String, String), &PathBuf, &PathBuf)> = after
            .iter()
            .filter_map(|(k, to)| before.get(k).filter(|from| *from != to).map(|from| (k, from, to)))
            .collect();
        // Files that make room go first.
        let off = self.root().join("hotwire-mods");
        todo.sort_by_key(|(_, _, to)| !to.starts_with(&off));
        if !old.hosted && new.hosted {
            self.unmanaged_to_plugins(new, moves, &backup)?;
        }
        for ((id, name), from, to) in todo {
            if !from.exists() {
                // Deleted by hand: nothing to move, and nothing to stop for.
                continue;
            }
            if to.exists() {
                let keep = new.mods[id].files.iter().any(|f| &f.to == name && f.keep);
                if to.starts_with(&off) {
                    fs::remove_file(to)?;
                } else if keep {
                    // Settings that are there already stay.
                    continue;
                } else {
                    ensure!(self.may_replace(to), "{} would replace one of the engine's own files ({name}), so it wasn't switched on", new.mods[id].name);
                    let rel = to.strip_prefix(self.root()).map(Path::to_owned).unwrap_or_else(|_| to.file_name().unwrap_or_default().into());
                    moves.mv(to, &backup.join(rel))?;
                }
            }
            moves.mv(from, to)?;
        }
        if old.hosted != new.hosted {
            self.follow(new, moves)?;
        }
        if old.hosted && !new.hosted {
            self.unmanaged_to_mods(new, moves)?;
        }
        let snapshot = new.clone();
        for (id, m) in &mut new.mods {
            if m.enabled && !old.mods.get(id).is_some_and(|o| o.enabled) {
                for i in &mut m.ini {
                    i.before = self.write_ini(&snapshot, i, Some(&i.value))?;
                }
            }
        }
        Ok(())
    }

    /// Files ViceHook mods made themselves (their saved settings) go along when they change folder.
    fn follow(&self, new: &State, moves: &mut Moves) -> Result<()> {
        let plugins = self.root().join("plugins");
        let (from, to) = if new.hosted { (&self.layout.mods_dir, &plugins) } else { (&plugins, &self.layout.mods_dir) };
        let mut names = BTreeSet::new();
        for m in new.mods.values().filter(|m| m.enabled && m.hooked) {
            for f in m.files.iter().filter(|f| f.to.starts_with("{mods}/")) {
                let (_, rel) = token(&f.to)?;
                match rel.components().count() {
                    1 if extension(&rel) == "asi" => {
                        let stem = rel.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                        names.insert(stem.clone());
                        names.extend(["ini", "json", "cfg", "toml", "txt"].map(|e| format!("{stem}.{e}")));
                    }
                    1 => {}
                    _ => {
                        names.insert(rel.components().next().unwrap().as_os_str().to_string_lossy().into_owned());
                    }
                }
            }
        }
        for name in names {
            merge(moves, &from.join(&name), &to.join(&name), 0)?;
        }
        Ok(())
    }

    /// Kerosene and dropped-in `.asi` files that run on ViceHook move to VISE's `plugins\`.
    fn unmanaged_to_plugins(&self, new: &mut State, moves: &mut Moves, backup: &Path) -> Result<()> {
        let (mods_dir, plugins) = (&self.layout.mods_dir, self.root().join("plugins"));
        let owned = self.owned(new)?;
        new.moved.clear();
        for entry in fs::read_dir(mods_dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            if !path.is_file() || owned.contains(&path.to_string_lossy().to_ascii_lowercase()) {
                continue;
            }
            if lower == "vicehook.dll" {
                let off = mods_dir.join("ViceHook.dll.off");
                if off.exists() {
                    moves.mv(&off, &backup.join("mods").join("ViceHook.dll.off"))?;
                }
                moves.mv(&path, &off)?;
            } else if (lower.ends_with(".asi") || lower.ends_with(".asi.off")) && contains(&fs::read(&path)?, b"ViceHook.dll") {
                ensure!(!plugins.join(&name).exists(), "There's a {name} in both the mods and plugins folders; remove one first");
                moves.mv(&path, &plugins.join(&name))?;
                let stem = name[..lower.find(".asi").unwrap_or(name.len())].to_owned();
                merge(moves, &mods_dir.join(&stem), &plugins.join(&stem), 0)?;
                new.moved.push(name);
            }
        }
        Ok(())
    }

    fn unmanaged_to_mods(&self, new: &mut State, moves: &mut Moves) -> Result<()> {
        let (mods_dir, plugins) = (&self.layout.mods_dir, self.root().join("plugins"));
        for name in std::mem::take(&mut new.moved) {
            let stem = name.trim_end_matches(".off").trim_end_matches(".asi").to_owned();
            for file in [format!("{stem}.asi"), format!("{stem}.asi.off")] {
                if plugins.join(&file).is_file() && !mods_dir.join(&file).exists() {
                    moves.mv(&plugins.join(&file), &mods_dir.join(&file))?;
                }
            }
            merge(moves, &plugins.join(&stem), &mods_dir.join(&stem), 0)?;
        }
        let (hook, off) = (mods_dir.join("ViceHook.dll"), mods_dir.join("ViceHook.dll.off"));
        if off.is_file() && !hook.exists() {
            moves.mv(&off, &hook)?;
        }
        Ok(())
    }

    /// Full paths (lower case) of every file the store placed.
    fn owned(&self, state: &State) -> Result<BTreeSet<String>> {
        Ok(self.places(state)?.into_values().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect())
    }

    /// Sets (or, with `None`, takes out) one value in a mod's ini file; returns the value before.
    fn write_ini(&self, state: &State, i: &IniRecord, value: Option<&str>) -> Result<Option<String>> {
        let path = self.on_path(&i.file, state.hosted && !i.file.starts_with("{exe}"))?;
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) if value.is_none() => return Ok(None),
            Err(_) => String::new(),
        };
        let (out, before) = set_ini(&text, &i.section, &i.key, value);
        if out != text {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(&path, out).with_context(|| format!("Writing {}", path.display()))?;
        }
        Ok(before)
    }

    /* ------------------------------------------------------------ changes */

    /// Takes over a FasterMP that was put in the mods folder by hand, where it is.
    fn claim(&self, id: &str) -> Result<()> {
        if id != fastermp::ID || !fastermp::present(self.layout) || !self.loose_fastermp(&read_state(self.root())?)? {
            return Ok(());
        }
        let found = fastermp::by_hand(self.layout)?;
        self.transition(|s| {
            s.mods.insert(id.to_owned(), found);
            Ok(())
        })
        .map(drop)
    }

    /// The FasterMP in the mods folder isn't one the store put there.
    fn loose_fastermp(&self, state: &State) -> Result<bool> {
        let owned = self.owned(state)?;
        Ok(!state.mods.contains_key(fastermp::ID)
            && !fastermp::FILES.iter().any(|f| owned.contains(&self.layout.mods_dir.join(f).to_string_lossy().to_ascii_lowercase())))
    }

    /// Switches a mod on (with what it needs) or off.
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<()> {
        self.claim(id)?;
        self.with_mods_on(|| {
            self.transition(|s| {
                ensure!(s.mods.contains_key(id), "That mod isn't installed");
                switch(s, id, on, 0);
                Ok(())
            })
            .map(drop)
        })
    }

    /// Takes a mod out. Files you changed, and files of a mod you added yourself, go to the backup folder.
    pub fn remove(&self, id: &str) -> Result<()> {
        self.claim(id)?;
        let state = read_state(self.root())?;
        let m = state.mods.get(id).context("That mod isn't installed")?;
        let users: Vec<&str> = state.mods.values().filter(|o| o.needs.iter().any(|n| n == id)).map(|o| o.name.as_str()).collect();
        // ViceHook can go while VISE runs its mods.
        if !(id == "vicehook" && state.hosted) {
            ensure!(users.is_empty(), "{} is needed by {}. Remove those first, or switch it off instead", m.name, users.join(", "));
        }
        self.with_mods_on(|| {
            let state = self.transition(|s| {
                s.mods.get_mut(id).unwrap().enabled = false;
                Ok(())
            })?;
            let m = &state.mods[id];
            let mut writer = mods::Writer::new(self.layout, "removed");
            for f in &m.files {
                let path = self.off_path(id, &f.to)?;
                // FasterMP replaces its own files when it updates; nobody's settings are in them.
                if path.is_file() && id != fastermp::ID && (m.own_file || hash_file(&path)? != f.sha256) {
                    writer.stash(&path)?;
                }
            }
            let dir = self.off_dir(id);
            if dir.is_dir() {
                fs::remove_dir_all(&dir).with_context(|| format!("Removing {}", dir.display()))?;
            }
            self.transition(|s| {
                s.mods.remove(id);
                Ok(())
            })
            .map(drop)
        })
    }

    /// Mod files only move while mods are switched on; the switch goes back afterwards.
    fn with_mods_on<T>(&self, job: impl FnOnce() -> Result<T>) -> Result<T> {
        let off = !mods::mods_on(self.layout);
        if off {
            mods::set_mods_on(self.layout, true)?;
        }
        let out = job();
        if off {
            mods::set_mods_on(self.layout, false)?;
        }
        out
    }

    /// Puts an unpacked mod (already in `staged`, laid out like [`Store::off_path`]) in place of the
    /// installed one, keeping settings, and switches it on.
    fn adopt(&self, id: &str, staged: &Path, mut fresh: Installed, on: bool) -> Result<()> {
        let old = read_state(self.root())?.mods.get(id).cloned();
        if let Some(old) = &old {
            // The old version steps aside first, so all its files are in one place.
            self.transition(|s| {
                s.mods.get_mut(id).unwrap().enabled = false;
                Ok(())
            })?;
            for f in &old.files {
                let Some(new) = fresh.files.iter_mut().find(|n| n.to.eq_ignore_ascii_case(&f.to)) else { continue };
                let path = self.off_path(id, &f.to)?;
                let text = matches!(extension(&path).as_str(), "ini" | "json" | "cfg" | "toml" | "txt" | "xml");
                if path.is_file() && (new.keep || text) && hash_file(&path)? != f.sha256 {
                    let (root, rel) = token(&new.to)?;
                    fs::copy(&path, staged.join(root.trim_matches(['{', '}'])).join(rel))?;
                }
            }
            let dir = self.off_dir(id);
            if dir.is_dir() {
                fs::remove_dir_all(&dir)?;
            }
        }
        rename(staged, &self.off_dir(id))?;
        fresh.enabled = false;
        self.transition(|s| {
            s.mods.insert(id.to_owned(), fresh);
            Ok(())
        })?;
        if on {
            self.transition(|s| {
                switch(s, id, true, 0);
                Ok(())
            })?;
        }
        Ok(())
    }

    /* --------------------------------------------------------------- plan */

    /// What installing `ids` takes: everything they need that isn't there yet, and what can't go in.
    pub fn plan(&self, list: &List, ids: &[String]) -> Result<Plan> {
        let state = read_state(self.root())?;
        let mut plan = Plan::default();
        for id in ids {
            let mut add = Vec::new();
            match self.wants(list, &state, id, &mut add, 0) {
                Ok(()) => {
                    for a in add {
                        if !plan.install.contains(&a) {
                            plan.install.push(a);
                        }
                    }
                }
                Err(error) => plan.skipped.push(Skipped { id: id.clone(), name: list.get(id).map_or(id.clone(), |e| e.name.clone()), why: format!("{error:#}") }),
            }
        }
        // Mods that can't be on together: inside the plan the first one wins, installed ones are named.
        let mut kept: Vec<String> = Vec::new();
        for id in std::mem::take(&mut plan.install) {
            let clash = kept.iter().find(|k| conflict(list, &id, k)).cloned();
            match clash {
                Some(k) => plan.skipped.push(Skipped {
                    name: list.get(&id).map_or(id.clone(), |e| e.name.clone()),
                    why: format!("It can't run together with {}", list.get(&k).map_or(k.clone(), |e| e.name.clone())),
                    id,
                }),
                None => kept.push(id),
            }
        }
        // A mod whose helper was left out can't go in either.
        let out: Vec<String> = plan.skipped.iter().map(|s| s.id.clone()).collect();
        kept.retain(|id| {
            let missing = list.get(id).and_then(|e| e.requires.iter().find(|n| out.contains(&n.id) && !state.mods.contains_key(&n.id)));
            if let Some(n) = missing {
                plan.skipped.push(Skipped { id: id.clone(), name: list.get(id).map_or(id.clone(), |e| e.name.clone()), why: format!("It needs {}", n.id) });
            }
            missing.is_none()
        });
        plan.install = kept;
        for (id, m) in state.mods.iter().filter(|(_, m)| m.enabled) {
            if plan.install.iter().any(|p| p != id && conflict(list, p, id)) {
                plan.switch_off.push(Named { id: id.clone(), name: m.name.clone() });
            }
        }
        plan.kerosene = plan.install.iter().any(|id| id == KEROSENE);
        plan.bytes = plan
            .install
            .iter()
            .filter_map(|id| {
                let size = list.get(id)?.newest()?.asset.size;
                Some(if id == fastermp::ID { fastermp::known().map_or(size, |r| r.bytes) } else { size })
            })
            .sum();
        plan.names = plan
            .install
            .iter()
            .map(|id| Named { id: id.clone(), name: list.get(id).map_or(id.clone(), |e| e.name.clone()) })
            .collect();
        Ok(plan)
    }

    fn wants(&self, list: &List, state: &State, id: &str, add: &mut Vec<String>, depth: usize) -> Result<()> {
        ensure!(depth < 8, "It needs too many other mods");
        if add.iter().any(|a| a == id) {
            return Ok(());
        }
        let entry = list.get(id).with_context(|| format!("{id} isn't in the mod list any more"))?;
        if let Some(why) = entry.by_hand() {
            bail!("{why}");
        }
        for need in &entry.requires {
            if !self.has(state, need) && !(need.id == "vicehook" && add.iter().any(|a| a == "vise")) {
                self.wants(list, state, &need.id, add, depth + 1)
                    .with_context(|| format!("It needs {}", list.get(&need.id).map_or(need.id.as_str(), |e| e.name.as_str())))?;
            }
        }
        add.push(id.to_owned());
        Ok(())
    }

    /// Whether something a mod needs is there already, and new enough.
    fn has(&self, state: &State, need: &Need) -> bool {
        if need.id == "vicehook" && state.hosted {
            return true;
        }
        if need.id == KEROSENE {
            return mods::status(self.layout).kerosene.is_some();
        }
        state.mods.get(&need.id).is_some_and(|m| need.min.as_ref().is_none_or(|min| numbers(&m.version) >= numbers(min)))
    }

    /* ------------------------------------------------------------ install */

    /// Installs a plan. Each mod is on its own: one that fails is reported and the rest go on,
    /// except those that need it.
    pub fn install(&self, list: &List, ids: &[String], tell: &dyn Fn(&str, u64, Option<u64>), kerosene: &dyn Fn() -> Result<()>) -> Result<Outcome> {
        let plan = self.plan(list, ids)?;
        let mut out = Outcome { failed: plan.skipped.clone(), ..Outcome::default() };
        self.with_mods_on(|| {
            if !plan.switch_off.is_empty() {
                self.transition(|s| {
                    plan.switch_off.iter().for_each(|m| switch(s, &m.id, false, 0));
                    Ok(())
                })?;
                out.switched_off = plan.switch_off.iter().map(|m| m.name.clone()).collect();
            }
            for id in &plan.install {
                let entry = list.get(id).context("That mod isn't in the list any more")?;
                let broken = entry.requires.iter().find(|n| out.failed.iter().any(|f| f.id == n.id));
                let result = match broken {
                    Some(n) => Err(anyhow::anyhow!("It needs {}, which couldn't be installed", n.id)),
                    None if id == KEROSENE => kerosene(),
                    None if id == fastermp::ID => self.install_fastermp(tell),
                    None => self.install_one(list, entry, tell),
                };
                match result {
                    Ok(()) => out.installed.push(entry.name.clone()),
                    Err(error) => out.failed.push(Skipped { id: id.clone(), name: entry.name.clone(), why: format!("{error:#}") }),
                }
            }
            Ok(())
        })?;
        Ok(out)
    }

    fn install_fastermp(&self, tell: &dyn Fn(&str, u64, Option<u64>)) -> Result<()> {
        self.claim(fastermp::ID)?;
        let work = self.root().join("hotwire-mods");
        fs::create_dir_all(&work)?;
        let staged = tempfile::Builder::new().prefix("new-").tempdir_in(&work)?;
        let fresh = fastermp::stage(&staged.path().join("mod"), tell)?;
        let was_on = read_state(self.root())?.mods.get(fastermp::ID).is_none_or(|m| m.enabled);
        self.adopt(fastermp::ID, &staged.path().join("mod"), fresh, was_on)?;
        fastermp::unpin(self.layout);
        Ok(())
    }

    fn install_one(&self, list: &List, entry: &Entry, tell: &dyn Fn(&str, u64, Option<u64>)) -> Result<()> {
        let version = entry.newest().context("Its download is gone")?;
        let work = self.root().join("hotwire-mods");
        fs::create_dir_all(&work)?;
        let mut file = download(&version.asset, &entry.name, &work, tell)?;
        tell(&format!("Installing {}", entry.name), 0, None);
        self.put(list, entry, version, file.as_file_mut())
    }

    /// Installs a version from its download.
    fn put(&self, list: &List, entry: &Entry, version: &Version, file: &mut fs::File) -> Result<()> {
        let work = self.root().join("hotwire-mods");
        fs::create_dir_all(&work)?;
        let staged = tempfile::Builder::new().prefix("new-").tempdir_in(&work)?;
        let files = unpack(entry, version, file, &staged.path().join("mod"))?;
        let hooked = runs_on_vicehook(list, &entry.id, 0) && !files.iter().any(|f| {
            f.to.strip_prefix("{mods}/").is_some_and(|r| !r.contains('/') && r.to_ascii_lowercase().ends_with(".dll"))
        });
        let was_on = read_state(self.root())?.mods.get(&entry.id).is_none_or(|m| m.enabled);
        let fresh = Installed {
            name: shown_name(entry),
            author: entry.author.clone(),
            version: version.version.clone(),
            needs: entry.requires.iter().map(|n| n.id.clone()).collect(),
            hooked: hooked && entry.id != "vicehook",
            files,
            ini: version
                .ini
                .iter()
                .map(|i| {
                    let file = canonical(&i.file);
                    ensure!(file.to_ascii_lowercase().ends_with(".ini"), "It changes a file that isn't an ini");
                    token(&file)?;
                    Ok(IniRecord { file, section: i.section.clone(), key: i.key.clone(), value: i.value.clone(), before: None })
                })
                .collect::<Result<_>>()?,
            ..Installed::default()
        };
        self.adopt(&entry.id, &staged.path().join("mod"), fresh, was_on)
    }

    /// Installs a mod from a file the player picked (`.zip`, `.asi`, `.dll` or `.luau`). One that's
    /// in the list, by its fingerprint, goes in as that mod and gets its updates. Returns its name and
    /// the helpers it still needs.
    pub fn import(&self, path: &Path, list: Option<&List>) -> Result<Imported> {
        let shown = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let known = list.and_then(|l| Some((l, l.by_file(&hash_file(path).ok()?)?)));
        if let Some((list, (entry, version))) = known
            && entry.by_hand().is_none()
            && ![KEROSENE, fastermp::ID].contains(&entry.id.as_str())
        {
            self.with_mods_on(|| {
                self.transition(|s| {
                    let clash: Vec<String> = s.mods.iter().filter(|(id, m)| m.enabled && **id != entry.id && conflict(list, &entry.id, id)).map(|(id, _)| id.clone()).collect();
                    clash.iter().for_each(|id| switch(s, id, false, 0));
                    Ok(())
                })?;
                self.put(list, entry, version, &mut fs::File::open(path)?)
            })?;
            let state = read_state(self.root())?;
            let missing = entry.requires.iter().filter(|n| !self.has(&state, n)).map(|n| n.id.clone()).collect();
            return Ok(Imported { name: shown_name(entry), missing, programs: Vec::new() });
        }
        let work = self.root().join("hotwire-mods");
        fs::create_dir_all(&work)?;
        let staged = tempfile::Builder::new().prefix("new-").tempdir_in(&work)?;
        let mut source = open(path)?;
        let guess = guess(source.as_mut(), &shown)?;
        let mut files = Vec::new();
        let mut total = 0;
        for (index, to) in &guess.files {
            let to = canonical(to);
            files.push(FileRecord { sha256: self.stage(source.as_mut(), *index, &to, &staged.path().join("mod"), &mut total)?, keep: false, to });
        }
        ensure!(!files.is_empty(), "{shown} has no mod Hotwire could find");
        let name = guess.name.unwrap_or(stem);
        let mut id = own_id(&name);
        // FasterMP from its own zip is the same mod as from the list.
        let fastermp = fastermp::FILES.iter().all(|n| files.iter().any(|f| f.to.eq_ignore_ascii_case(&format!("{{mods}}/{n}"))));
        let name = if fastermp { fastermp::NAME.to_owned() } else { name };
        if fastermp {
            id = fastermp::ID.to_owned();
            self.claim(&id)?;
        }
        let fresh = Installed {
            name: name.clone(),
            version: guess.version.filter(|_| !fastermp).unwrap_or_default(),
            own_file: !fastermp,
            about: guess.about.unwrap_or_default(),
            needs: guess.needs.clone(),
            hooked: guess.needs.iter().any(|n| n == "vicehook"),
            files,
            ..Installed::default()
        };
        self.with_mods_on(|| self.adopt(&id, &staged.path().join("mod"), fresh, true))?;
        let state = read_state(self.root())?;
        let hook = state.hosted || mods::status(self.layout).vice_hook;
        let missing = guess.needs.into_iter().filter(|n| if n == "vicehook" { !hook } else { !state.mods.contains_key(n) }).collect();
        Ok(Imported { name, missing, programs: guess.programs })
    }

    fn stage(&self, source: &mut dyn Source, index: usize, to: &str, dir: &Path, total: &mut u64) -> Result<String> {
        let (root, rel) = token(to)?;
        let dest = dir.join(root.trim_matches(['{', '}'])).join(rel);
        fs::create_dir_all(dest.parent().context("Bad folder")?)?;
        let mut hash = Sha256::new();
        let mut file = fs::File::create(&dest).with_context(|| format!("Writing {}", dest.display()))?;
        source.read(index, &mut |bytes| {
            *total += bytes.len() as u64;
            ensure!(*total <= MAX_UNPACKED, "It unpacks to more than Hotwire allows");
            hash.update(bytes);
            Ok(file.write_all(bytes)?)
        })?;
        Ok(hex(hash))
    }

    /* ------------------------------------------------------------- status */

    /// The store's mods for the page, with what's newer in `list`.
    /// `online`: a FasterMP put there by hand is switched on (`fastermp::on`).
    pub fn view(&self, list: Option<&List>, online: bool) -> Result<Vec<InstalledView>> {
        let mut state = read_state(self.root())?;
        if fastermp::present(self.layout) && self.loose_fastermp(&state)? {
            state.mods.insert(fastermp::ID.to_owned(), Installed { enabled: online, ..fastermp::by_hand(self.layout)? });
        }
        let kerosene = mods::status(self.layout).kerosene.is_some();
        Ok(state
            .mods
            .iter()
            .map(|(id, m)| {
                let entry = list.and_then(|l| l.get(id));
                let update = entry
                    .and_then(Entry::newest)
                    .filter(|v| !m.own_file && v.version != m.version && numbers(&v.version) >= numbers(&m.version))
                    .map(|v| v.version.clone());
                let (version, update) = if id == fastermp::ID { self.fastermp_build(&state, m) } else { (m.version.clone(), update) };
                let missing = m
                    .needs
                    .iter()
                    .filter(|n| match n.as_str() {
                        "vicehook" => !state.hosted && !state.mods.get("vicehook").is_some_and(|v| v.enabled) && !self.layout.mods_dir.join("ViceHook.dll").is_file(),
                        KEROSENE => !kerosene,
                        n => !state.mods.get(n).is_some_and(|v| v.enabled),
                    })
                    .map(|n| Named { id: n.clone(), name: list.and_then(|l| l.get(n)).map_or(n.clone(), |e| e.name.clone()) })
                    .collect();
                let about = if id == fastermp::ID { fastermp::ABOUT.to_owned() } else { entry.map_or_else(|| m.about.clone(), about) };
                InstalledView {
                    id: id.clone(),
                    name: m.name.clone(),
                    about,
                    author: m.author.clone(),
                    version,
                    enabled: m.enabled,
                    own_file: m.own_file,
                    waiting: id == "vicehook" && state.hosted,
                    helper: entry.is_some_and(|e| e.kind == "framework"),
                    update,
                    missing,
                }
            })
            .collect())
    }

    /// The plugins somebody put in the mods folder by hand.
    pub fn addons(&self, list: Option<&List>) -> Vec<AddonView> {
        mods::addons(self.layout)
            .into_iter()
            .map(|a| {
                let path = mods::addon_path(self.layout, &a.name);
                let exact = list.and_then(|l| l.by_file(&hash_file(&path).ok()?));
                let entry = exact.map(|(e, _)| e).or_else(|| list?.by_plugin(&a.name.to_ascii_lowercase()));
                let stem = Path::new(&a.name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                AddonView {
                    id: entry.map(|e| e.id.clone()),
                    name: entry.map_or(stem, shown_name),
                    author: entry.map(|e| e.author.clone()).unwrap_or_default(),
                    about: entry.map(about).unwrap_or_default(),
                    version: exact.map(|(_, v)| v.version.clone()).unwrap_or_default(),
                    update: exact
                        .filter(|(e, _)| a.enabled && e.by_hand().is_none())
                        .and_then(|(e, v)| e.newest().filter(|n| n.version != v.version && numbers(&n.version) >= numbers(&v.version)))
                        .map(|n| n.version.clone()),
                    file: a.name,
                    enabled: a.enabled,
                    bytes: a.bytes,
                }
            })
            .collect()
    }

    /// FasterMP's build, by its files (it updates itself in game), and the newer one if there is one.
    fn fastermp_build(&self, state: &State, m: &Installed) -> (String, Option<String>) {
        let places: Vec<PathBuf> = m.files.iter().filter_map(|f| self.place(state, fastermp::ID, m, f).ok()).collect();
        // One that's there by hand is in the mods folder, on or not.
        let dir = places.first().filter(|p| p.is_file()).and_then(|p| p.parent()).unwrap_or(&self.layout.mods_dir);
        let same = m.files.iter().zip(&places).all(|(f, p)| hash_file(p).is_ok_and(|h| h == f.sha256));
        let newest = fastermp::known();
        match newest {
            Some(r) if r.is_in(dir) => (r.version(), None),
            Some(r) if !fastermp::pinned(self.layout) => (if same { m.version.clone() } else { String::new() }, Some(r.version())),
            _ => (if same { m.version.clone() } else { String::new() }, None),
        }
    }

    /// `.asi` files the store placed, lower case, so the plain add-on list leaves them out.
    pub fn owned_paths(&self) -> BTreeSet<String> {
        read_state(self.root()).and_then(|s| self.owned(&s)).unwrap_or_default()
    }
}

const KEROSENE: &str = "kerosene";

fn switch(state: &mut State, id: &str, on: bool, depth: usize) {
    let Some(m) = state.mods.get_mut(id) else { return };
    m.enabled = on;
    if on && depth < 8 {
        for need in m.needs.clone() {
            switch(state, &need, true, depth + 1);
        }
    }
}

pub fn conflict(list: &List, a: &str, b: &str) -> bool {
    let names = |x: &str, y: &str| list.get(x).is_some_and(|e| e.conflicts.iter().any(|c| c == y));
    names(a, b) || names(b, a)
}

fn runs_on_vicehook(list: &List, id: &str, depth: usize) -> bool {
    depth < 8
        && list.get(id).is_some_and(|e| {
            e.requires.iter().any(|n| n.id == "vicehook" || (n.id != "vise" && runs_on_vicehook(list, &n.id, depth + 1)))
        })
}

/// Moves what's in folder (or file) `from` into `to`, leaving files that are in `to` already.
fn merge(moves: &mut Moves, from: &Path, to: &Path, depth: usize) -> Result<()> {
    ensure!(depth < 16, "{} is nested too deep", from.display());
    if from.is_dir() {
        for entry in fs::read_dir(from)?.flatten() {
            merge(moves, &entry.path(), &to.join(entry.file_name()), depth + 1)?;
        }
    } else if from.is_file() && !to.exists() {
        moves.mv(from, to)?;
    }
    Ok(())
}

/// Sets `key` in `[section]` of an ini text (`None` takes it out); returns the text and the old value.
fn set_ini(text: &str, section: &str, key: &str, value: Option<&str>) -> (String, Option<String>) {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = |l: &str| l.trim().strip_prefix('[').and_then(|l| l.split_once(']')).map(|(n, _)| n.trim().to_owned());
    let start = if section.is_empty() { Some(0) } else { lines.iter().position(|l| header(l).is_some_and(|h| h.eq_ignore_ascii_case(section))).map(|i| i + 1) };
    let Some(start) = start else {
        if let Some(v) = value {
            lines.extend([format!("[{section}]"), format!("{key} = {v}")]);
        }
        return (joined(&lines, newline, text), None);
    };
    let end = lines[start..].iter().position(|l| header(l).is_some()).map_or(lines.len(), |i| start + i);
    let at = (start..end).find(|&i| {
        !lines[i].trim_start().starts_with([';', '#']) && lines[i].split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    });
    let before = at.and_then(|i| lines[i].split_once('=').map(|(_, v)| v.trim().to_owned()));
    match (at, value) {
        (Some(i), Some(v)) => lines[i] = format!("{key} = {v}"),
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(v)) => lines.insert(start, format!("{key} = {v}")),
        (None, None) => {}
    }
    (joined(&lines, newline, text), before)
}

fn joined(lines: &[String], newline: &str, was: &str) -> String {
    let mut out = lines.join(newline);
    if !out.is_empty() && (was.is_empty() || was.ends_with('\n')) {
        out.push_str(newline);
    }
    out
}

pub fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/* ---------------------------------------------------------------- download */

fn download(asset: &Asset, name: &str, dir: &Path, tell: &dyn Fn(&str, u64, Option<u64>)) -> Result<NamedTempFile> {
    ensure!(HOSTS.iter().any(|h| asset.url.starts_with(h)), "Its download is somewhere Hotwire doesn't fetch from");
    ensure!(asset.size <= MAX_DOWNLOAD, "It's bigger than Hotwire allows");
    let client = mods::client_for(Duration::from_secs(3 * 3600))?;
    let mut response = client.get(&asset.url).send()?.error_for_status().with_context(|| format!("Downloading {name}"))?;
    let mut file = NamedTempFile::new_in(dir)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let (mut bytes, mut last) = (0u64, Instant::now());
    let label = format!("Downloading {name}");
    tell(&label, 0, Some(asset.size));
    loop {
        let read = response.read(&mut buffer).with_context(|| format!("Downloading {name}"))?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        ensure!(bytes <= asset.size, "The download of {name} isn't the file that was checked, so it wasn't installed");
        hash.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        if last.elapsed() >= Duration::from_millis(150) {
            tell(&label, bytes, Some(asset.size));
            last = Instant::now();
        }
    }
    ensure!(
        bytes == asset.size && hex(hash).eq_ignore_ascii_case(&asset.sha256),
        "The download of {name} isn't the file that was checked, so it wasn't installed"
    );
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

/// Places a download's files under `dir` by the version's rules.
fn unpack(entry: &Entry, version: &Version, file: &mut fs::File, dir: &Path) -> Result<Vec<FileRecord>> {
    let layout = Layout { root: PathBuf::new(), loader_dir: PathBuf::new(), mods_dir: PathBuf::new() };
    let store = Store::new(&layout);
    let url_name = version.asset.url.rsplit('/').next().unwrap_or_default().to_owned();
    let mut source: Box<dyn Source> = if url_name.to_ascii_lowercase().ends_with(".zip") {
        let archive = ZipArchive::new(file.try_clone()?).context("Its zip can't be opened")?;
        ensure!(archive.len() <= MAX_ENTRIES, "It has too many files");
        Box::new(archive)
    } else {
        Box::new(Stream(file.try_clone()?, url_name))
    };
    let names = source.names();
    let mut taken: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for rule in &version.install {
        let folder = rule.to.ends_with('/');
        let from = rule.from.trim_end_matches('/');
        let pattern = if rule.from.ends_with('/') { format!("{from}/**") } else { from.to_owned() };
        let glob = pattern.contains(['*', '?', '[', '{']);
        ensure!(folder || !glob, "One of its rules can't be followed ({} to {})", rule.from, rule.to);
        let matcher = GlobBuilder::new(&pattern).case_insensitive(true).literal_separator(true).build()?.compile_matcher();
        // What's before the first wildcard is left off.
        let base: PathBuf = pattern.split('/').take_while(|s| glob && !s.contains(['*', '?', '[', '{'])).collect();
        let depth = base.components().count();
        for (index, name) in names.iter().enumerate() {
            let Some(name) = name else { continue };
            if !(if glob { matcher.is_match(name) } else { name.to_string_lossy().replace('\\', "/").eq_ignore_ascii_case(from) }) || is_program(name) {
                continue;
            }
            let rel: PathBuf = if glob { name.components().skip(depth).collect() } else { name.file_name().unwrap_or_default().into() };
            let to = if folder { format!("{}{}", rule.to, rel.to_string_lossy().replace('\\', "/")) } else { rule.to.clone() };
            let to = canonical(&to);
            token(&to)?;
            if LEFT_OUT.iter().any(|(id, path)| *id == entry.id && path.eq_ignore_ascii_case(&to)) || is_program(Path::new(&to)) {
                continue;
            }
            taken.entry(to.to_ascii_lowercase()).or_insert((index, to));
        }
    }
    ensure!(!taken.is_empty(), "Its download has none of the files the list names");
    let keep: Vec<String> = version.keep_on_update.iter().map(|k| canonical(k).to_ascii_lowercase()).collect();
    let mut total = 0;
    taken
        .into_iter()
        .map(|(lower, (index, to))| {
            let sha256 = store.stage(source.as_mut(), index, &to, dir, &mut total)?;
            Ok(FileRecord { keep: keep.iter().any(|k| &lower == k || (k.ends_with('/') && lower.starts_with(k.as_str()))), to, sha256 })
        })
        .collect()
}

/* ------------------------------------------------------------------ source */

/// The id of a mod from the player's own file.
pub fn own_id(name: &str) -> String {
    let slug: String = name.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.trim_matches('-').chars().take(50).collect::<String>();
    format!("file-{}", if slug.is_empty() { "mod" } else { &slug })
}

/// Opens a file the player picked.
pub fn open(path: &Path) -> Result<Box<dyn Source>> {
    if extension(path) != "zip" {
        return Ok(Box::new(Single(path.to_owned())));
    }
    let shown = path.file_name().unwrap_or_default().to_string_lossy();
    let archive = ZipArchive::new(fs::File::open(path)?).with_context(|| format!("{shown} isn't a zip Hotwire can open"))?;
    ensure!(archive.len() <= MAX_ENTRIES, "{shown} has too many files");
    Ok(Box::new(archive))
}

/// Files to install: a zip, or one plain file.
pub trait Source {
    /// Every file by index; `None` for folders and names that aren't safe.
    fn names(&mut self) -> Vec<Option<PathBuf>>;
    fn read(&mut self, index: usize, write: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()>;
}

fn pump(mut from: impl Read, write: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        write(&buffer[..read])?;
    }
}

impl<R: Read + Seek> Source for ZipArchive<R> {
    fn names(&mut self) -> Vec<Option<PathBuf>> {
        (0..self.len())
            .map(|i| {
                let entry = self.by_index_raw(i).ok()?;
                (!entry.is_dir() && !entry.is_symlink()).then(|| mods::clean_rel(&entry.name().replace('\\', "/"))).flatten()
            })
            .collect()
    }

    fn read(&mut self, index: usize, write: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        pump(self.by_index(index).context("A file in the zip can't be read (is it password protected?)")?, write)
    }
}

struct Single(PathBuf);

impl Source for Single {
    fn names(&mut self) -> Vec<Option<PathBuf>> {
        vec![self.0.file_name().map(PathBuf::from)]
    }

    fn read(&mut self, _: usize, write: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        pump(fs::File::open(&self.0)?, write)
    }
}

struct Stream(fs::File, String);

impl Source for Stream {
    fn names(&mut self) -> Vec<Option<PathBuf>> {
        vec![mods::clean_rel(&self.1)]
    }

    fn read(&mut self, _: usize, write: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        self.0.seek(SeekFrom::Start(0))?;
        pump(&mut self.0, write)
    }
}

/* ------------------------------------------------------------------- guess */

#[derive(Debug, Default)]
pub struct Guess {
    /// File index in the source, and where it goes.
    pub files: Vec<(usize, String)>,
    pub needs: Vec<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub about: Option<String>,
    /// Programs and scripts that were left out.
    pub programs: Vec<String>,
}

const LOADERS: &[&str] = &["xinput1_4.dll", "vicehook.dll", "vise_core.dll", "kerosene.asi", "winmm.dll", "dinput8.dll", "sdl3.dll", "version.dll"];

fn is_paper(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    ["readme", "license", "licence", "changelog", "credits", "install.", "installation"].iter().any(|p| name.starts_with(p)) || extension(path) == "md"
}

/// Works out where the files of a mod that isn't in the list go, from how it's laid out and what
/// its plugins load.
pub fn guess(source: &mut dyn Source, shown: &str) -> Result<Guess> {
    let names = source.names();
    let mut g = Guess::default();
    let text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut files: Vec<(usize, PathBuf)> = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let Some(name) = name else { continue };
        if is_program(name) {
            g.programs.push(text(name));
        } else {
            files.push((i, name.clone()));
        }
    }
    ensure!(
        !files.iter().any(|(_, p)| extension(p) == "rpf" || p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vicerpf-mod.json"))),
        "{shown} replaces the game's own archives (.rpf). Hotwire doesn't install those"
    );
    // A loader by itself, not one that came along with a mod: it needs every file in its own place.
    let plugins: Vec<String> = files
        .iter()
        .filter(|(_, p)| matches!(extension(p).as_str(), "asi" | "dll"))
        .map(|(_, p)| p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase())
        .collect();
    let alone = plugins.iter().all(|p| LOADERS.contains(&p.as_str()) || p.starts_with("vise-") || p.starts_with("vise_"));
    for (file, name) in [("vise_core.dll", "VISE"), ("kerosene.asi", "Kerosene")] {
        ensure!(
            !alone || !plugins.iter().any(|p| p == file),
            "{shown} is a {name} that Hotwire doesn't know, maybe one for another engine. Get {name} under Browse"
        );
    }
    // Packages: a folder with a vise.mod.json is one mod.
    let manifests: Vec<(usize, PathBuf)> = files.iter().filter(|(_, p)| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vise.mod.json"))).cloned().collect();
    for (index, path) in manifests {
        #[derive(Deserialize)]
        struct Manifest {
            id: String,
            name: Option<String>,
            version: Option<String>,
            description: Option<String>,
        }
        let mut body = Vec::new();
        source.read(index, &mut |b| {
            ensure!(body.len() + b.len() <= 256 * 1024, "Its vise.mod.json is too big");
            body.extend_from_slice(b);
            Ok(())
        })?;
        let m: Manifest = serde_json::from_slice(body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&body)).context("Its vise.mod.json can't be read")?;
        ensure!(!m.id.is_empty() && m.id.len() <= 64 && m.id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && !m.id.starts_with('.') && !m.id.contains(".."), "Its vise.mod.json has a bad id");
        let dir = path.parent().unwrap_or(Path::new("")).to_owned();
        files.retain(|(i, p)| match p.strip_prefix(&dir) {
            Ok(rel) => {
                g.files.push((*i, format!("{{exe}}/packages/{}/{}", m.id, text(rel))));
                false
            }
            Err(_) => true,
        });
        g.name = g.name.or(m.name).or(Some(m.id));
        g.version = g.version.or(m.version);
        g.about = g.about.or(m.description.map(|d| d.chars().take(300).collect()));
    }
    let packages = !g.files.is_empty();
    // Files under a folder the loaders read keep their place.
    let mut loose = Vec::new();
    for (i, p) in files {
        let parts: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let anchor = parts[..parts.len() - 1].iter().position(|c| ["mods", "plugins", "scripts"].iter().any(|a| c.eq_ignore_ascii_case(a)));
        let last = parts.last().unwrap().to_ascii_lowercase();
        match anchor {
            Some(a) if !(LOADERS.contains(&last.as_str()) && a + 2 == parts.len()) && !parts[a + 1].eq_ignore_ascii_case("Kerosene") => {
                let root = parts[a].to_ascii_lowercase();
                let root = if root == "mods" { "{mods}".to_owned() } else { format!("{{exe}}/{root}") };
                g.files.push((i, format!("{root}/{}", parts[a + 1..].join("/"))));
            }
            Some(_) => {}
            None => loose.push((i, p)),
        }
    }
    let mut asis: Vec<(usize, String)> = g.files.iter().filter(|(_, to)| to.to_ascii_lowercase().ends_with(".asi")).cloned().collect();
    let mut own_hook = false;
    if g.files.is_empty() {
        // No such folder: a script goes to scripts, a plugin (with what's beside it) by what it loads.
        let plugin = loose
            .iter()
            .filter(|(_, p)| matches!(extension(p).as_str(), "asi" | "dll") && !LOADERS.contains(&p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase().as_str()))
            .min_by_key(|(_, p)| (extension(p) != "asi", p.components().count()))
            .cloned();
        if let Some((index, path)) = plugin {
            let bytes = read_all(source, index)?;
            own_hook = contains(&bytes, b"vise_plugin_init");
            let to = if own_hook { "{exe}/plugins" } else { "{mods}" };
            let base = path.parent().unwrap_or(Path::new("")).to_owned();
            for (i, p) in &loose {
                let Ok(rel) = p.strip_prefix(&base) else { continue };
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                if is_paper(p) || (rel.components().count() == 1 && LOADERS.contains(&name.as_str())) {
                    continue;
                }
                let to = if extension(p) == "luau" { "{exe}/scripts" } else { to };
                g.files.push((*i, format!("{to}/{}", text(rel))));
                if extension(p) == "asi" {
                    asis.push((*i, String::new()));
                }
            }
        } else if let Some(base) = loose.iter().filter(|(_, p)| extension(p) == "luau").min_by_key(|(_, p)| p.components().count()).map(|(_, p)| p.parent().unwrap_or(Path::new("")).to_owned()) {
            for (i, p) in &loose {
                if let Ok(rel) = p.strip_prefix(&base) && !is_paper(p) {
                    g.files.push((*i, format!("{{exe}}/scripts/{}", text(rel))));
                }
            }
        }
    }
    let mut vicehook = false;
    let mut vise = packages || own_hook || g.files.iter().any(|(_, to)| to.starts_with("{exe}/scripts/") || to.starts_with("{exe}/plugins/"));
    for (index, _) in asis {
        let bytes = read_all(source, index)?;
        vise |= contains(&bytes, b"vise_plugin_init");
        vicehook |= contains(&bytes, b"ViceHook.dll");
    }
    // Loose game files and textures are served by VISE's plugins.
    vise |= g.files.iter().any(|(_, to)| {
        to.strip_prefix("{mods}/").and_then(|r| r.split_once('/')).is_some_and(|(d, _)| ["stream", "textures", "common", "platform", "update"].iter().any(|v| d.eq_ignore_ascii_case(v)))
    });
    if vise {
        g.needs.push("vise".to_owned());
    } else if vicehook {
        g.needs.push("vicehook".to_owned());
    }
    ensure!(
        !g.files.is_empty(),
        "{shown} has no mod Hotwire knows how to install (it looks for .asi, .dll and .luau files, and mods, plugins, scripts or package folders)"
    );
    Ok(g)
}

pub fn read_all(source: &mut dyn Source, index: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    source.read(index, &mut |b| {
        ensure!(out.len() + b.len() <= 512 * 1024 * 1024, "One of its files is too big");
        out.extend_from_slice(b);
        Ok(())
    })?;
    Ok(out)
}

/* ------------------------------------------------------------------- packs */

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub name: String,
    #[serde(default)]
    pub about: String,
    pub mods: Vec<String>,
}

/// Hotwire's own starter packs.
pub fn packs() -> Vec<Pack> {
    serde_json::from_str(PACKS).unwrap_or_default()
}

const CODE: &str = "AVIARY-LIST:";

/// Reads a pack someone shared: a mod list code or link from aVIary, or one Hotwire made (the same
/// format). Mods from other places than the list are counted, not installed.
pub fn read_code(text: &str) -> Result<(Pack, usize)> {
    #[derive(Deserialize)]
    struct Shared {
        id: String,
        #[serde(default)]
        source: serde_json::Value,
    }
    #[derive(Deserialize)]
    struct Long {
        aviary_modlist: u32,
        name: String,
        mods: Vec<Shared>,
    }
    #[derive(Deserialize)]
    struct Short {
        n: String,
        #[serde(default)]
        o: Vec<String>,
        #[serde(default)]
        x: Vec<serde_json::Value>,
    }
    let bad = "That isn't a pack code. It starts with AVIARY-LIST:";
    let text = text.trim();
    let start = [CODE, "?list=", "&list=", "aviary://list/"].iter().find_map(|m| text.find(m).map(|p| p + m.len())).context(bad)?;
    let code: String = text[start..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    let (name, ids, others) = if let Some(short) = code.strip_prefix("z2") {
        let mut json = Vec::new();
        flate2::read::ZlibDecoder::new(&B64_URL.decode(short).ok().context(bad)?[..]).take(256 * 1024).read_to_end(&mut json).ok().context(bad)?;
        let s: Short = serde_json::from_slice(&json).ok().context(bad)?;
        (s.n, s.o, s.x.len())
    } else {
        let l: Long = serde_json::from_slice(&B64_URL.decode(&code).ok().context(bad)?).ok().context(bad)?;
        ensure!(l.aviary_modlist == 1, "That pack was made with a newer format; update Hotwire");
        let (own, others): (Vec<_>, Vec<_>) = l.mods.into_iter().partition(|m| m.source == "official");
        (l.name, own.into_iter().map(|m| m.id).collect(), others.len())
    };
    ensure!(ids.len() <= 500, "That pack is too long");
    let mods: Vec<String> = ids.into_iter().filter(|id| good_id(id)).collect();
    ensure!(!mods.is_empty(), "That pack has no mods from the list");
    let name = name.chars().filter(|c| !c.is_control()).take(60).collect::<String>();
    Ok((Pack { name: if name.trim().is_empty() { "Shared pack".to_owned() } else { name }, about: String::new(), mods }, others))
}

impl Store<'_> {
    /// The mods that are on, as a code other people can paste into Hotwire or aVIary.
    pub fn share_code(&self, name: &str) -> Result<String> {
        let state = read_state(self.root())?;
        let mut mods: Vec<serde_json::Value> = state
            .mods
            .iter()
            .filter(|(_, m)| m.enabled && !m.own_file)
            .map(|(id, m)| serde_json::json!({ "id": id, "name": m.name, "version": m.version, "source": "official" }))
            .collect();
        ensure!(!mods.is_empty(), "Switch on at least one mod from the list first");
        let st = mods::status(self.layout);
        if st.kerosene_on {
            mods.push(serde_json::json!({ "id": KEROSENE, "name": "Kerosene", "version": st.kerosene.unwrap_or_default(), "source": "official" }));
        }
        let list = serde_json::json!({ "aviary_modlist": 1, "name": name, "build": BUILD, "mods": mods });
        Ok(format!("{CODE}{}", B64_URL.encode(serde_json::to_vec(&list)?)))
    }
}

/* ------------------------------------------------------------ for the page */

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub id: String,
    pub name: String,
    pub why: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[serde(skip)]
    pub install: Vec<String>,
    /// What goes in, helpers first.
    pub names: Vec<Named>,
    pub switch_off: Vec<Named>,
    pub skipped: Vec<Skipped>,
    pub bytes: u64,
    pub kerosene: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub installed: Vec<String>,
    pub switched_off: Vec<String>,
    pub failed: Vec<Skipped>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub name: String,
    pub missing: Vec<String>,
    pub programs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledView {
    pub id: String,
    pub name: String,
    /// What it does, in a sentence; empty when nobody says.
    pub about: String,
    pub author: String,
    pub version: String,
    pub enabled: bool,
    pub own_file: bool,
    /// ViceHook, while VISE's own runs instead.
    pub waiting: bool,
    pub helper: bool,
    pub update: Option<String>,
    /// What it needs that isn't there or is switched off.
    pub missing: Vec<Named>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub name: String,
    pub author: String,
    pub homepage: String,
    pub license: String,
    pub category: Vec<String>,
    pub summary: String,
    pub description: String,
    pub how_to: String,
    pub image: Option<String>,
    pub version: String,
    pub released: String,
    pub bytes: u64,
    pub downloads: u64,
    pub stars: u64,
    /// `works`, `untested` or `broken` on engines like Hotwire's.
    pub status: String,
    /// PortWatch's testers.
    pub report: Option<Report>,
    pub needs: Vec<String>,
    pub hotkeys: Vec<String>,
    pub by_hand: Option<String>,
    pub controls: bool,
    pub helper: bool,
}

/// A mod's own words, with the engine it was made for not named: Hotwire's pages name only Hotwire's.
fn neutral(text: &str) -> String {
    let mut out = text.to_owned();
    for name in ["VODKA", "Vodka", "vodka"] {
        out = out.replace(name, "the engine");
    }
    out
}

/// A mod's name for Hotwire's pages, without the engine it was made for (see [`neutral`]).
pub fn shown_name(e: &Entry) -> String {
    let mut out = e.name.clone();
    for name in ["VODKA", "Vodka", "vodka"] {
        out = out.replace(&format!("({name})"), "").replace(&format!("for {name}"), "").replace(name, "");
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a mod in the list does, in a sentence.
fn about(e: &Entry) -> String {
    match e.id.as_str() {
        // Its sample menu is left out (`LEFT_OUT`).
        "vicehook" => "Loads .asi mods. Many mods need it.".to_owned(),
        _ => neutral(english(&e.summary)),
    }
}

/// An `.asi` or `.dll` somebody put in the mods folder, with what the list knows about it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonView {
    pub file: String,
    pub enabled: bool,
    pub bytes: u64,
    /// The mod in the list it is, by its fingerprint or its file name.
    pub id: Option<String>,
    pub name: String,
    pub author: String,
    pub about: String,
    pub version: String,
    /// A newer version, when it's known which one this is.
    pub update: Option<String>,
}

pub fn cards(list: &List, reports: &Reports) -> Vec<Card> {
    // A repository with several mods in the list: its reports could be about any of them.
    let mut per_repo: BTreeMap<String, usize> = BTreeMap::new();
    for repo in list.mods.iter().filter_map(|e| github_repo(&e.homepage)) {
        *per_repo.entry(repo).or_default() += 1;
    }
    let alone = |page: &str| github_repo(page).is_some_and(|repo| per_repo.get(&repo) == Some(&1));
    list.mods
        .iter()
        .filter(|e| !e.name.to_ascii_lowercase().contains("vodka"))
        .filter_map(|e| {
            let v = e.newest()?;
            let mut card = Card {
                id: e.id.clone(),
                name: e.name.clone(),
                author: e.author.clone(),
                homepage: e.homepage.clone(),
                license: e.license.clone(),
                category: e.category.clone(),
                summary: about(e),
                description: neutral(english(&e.description)),
                how_to: neutral(english(&e.how_to_use)),
                image: e.images.iter().find(|i| i.starts_with("https://raw.githubusercontent.com/")).cloned(),
                version: v.version.clone(),
                released: v.released.clone(),
                bytes: v.asset.size,
                downloads: e.downloads.unwrap_or(0),
                stars: e.stars.unwrap_or(0),
                status: v.builds.get(BUILD).cloned().unwrap_or_else(|| "untested".to_owned()),
                report: reports.get(&e.homepage).filter(|_| alone(&e.homepage)),
                needs: e.requires.iter().map(|n| list.get(&n.id).map_or(n.id.clone(), |r| r.name.clone())).collect(),
                hotkeys: e.claims.hotkeys.clone(),
                by_hand: e.by_hand().map(str::to_owned),
                controls: CONTROL_MODS.contains(&e.id.as_str()),
                helper: e.kind == "framework",
            };
            if e.id == fastermp::ID {
                card.author = fastermp::NAME.to_owned();
                if let Some(release) = fastermp::known() {
                    (card.version, card.bytes) = (release.version(), release.bytes);
                }
            }
            if e.id == "vicehook" {
                card.description = card.summary.clone();
                card.how_to = "There's nothing to open: other mods run on it. For a menu, install Kerosene.".to_owned();
                card.hotkeys.clear();
            }
            Some(card)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(dir: &Path) -> Layout {
        Layout { root: dir.to_owned(), loader_dir: dir.to_owned(), mods_dir: dir.join("mods") }
    }

    fn put(dir: &Path, name: &str, data: &[u8]) {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    fn zip(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut w = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
        path
    }

    /// Puts a mod in as an install would, without the download.
    fn install(store: &Store, id: &str, needs: &[&str], hooked: bool, files: &[(&str, &[u8], bool)]) -> Result<()> {
        let work = store.root().join("hotwire-mods");
        fs::create_dir_all(&work)?;
        let staged = tempfile::Builder::new().prefix("new-").tempdir_in(&work)?;
        let mut records = Vec::new();
        for (to, data, keep) in files {
            let (root, rel) = token(to)?;
            put(&staged.path().join("mod").join(root.trim_matches(['{', '}'])), &rel.to_string_lossy(), data);
            let mut hash = Sha256::new();
            hash.update(data);
            records.push(FileRecord { to: (*to).to_owned(), sha256: hex(hash), keep: *keep });
        }
        let m = Installed { name: id.to_uppercase(), needs: needs.iter().map(|n| (*n).to_owned()).collect(), hooked, files: records, version: "1.0".into(), ..Installed::default() };
        store.adopt(id, &staged.path().join("mod"), m, true)
    }

    fn vise(store: &Store) {
        install(store, "vise", &[], false, &[
            ("{exe}/xinput1_4.dll", b"vise loader", false),
            ("{exe}/vise_core.dll", b"core", false),
            ("{exe}/ViceHook.dll", b"vise hook", false),
            ("{exe}/vise.ini", b"[vise]\r\ntick_hz = 60\r\n", true),
        ])
        .unwrap();
    }

    fn text(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn vise_takes_over_the_vicehook_mods_and_gives_them_back() {
        let dir = tempfile::tempdir().unwrap();
        let (root, layout) = (dir.path(), layout(dir.path()));
        let store = Store::new(&layout);
        // Kerosene as its own card installs it, an add-on by hand, and one that needs no hook.
        put(root, "xinput1_4.dll", b"kerosene loader");
        put(root, "mods/ViceHook.dll", b"hook");
        put(root, "mods/Kerosene.asi", b"..ViceHook.dll..KEROSENE-VERSION:0.15.6-alpha:..");
        put(root, "mods/Kerosene/settings.ini", b"menu_key=F4");
        put(root, "mods/Hand.asi", b"..vicehook.dll..");
        put(root, "mods/Plain.asi", b"nothing");
        install(&store, "cam", &["vicehook"], true, &[("{mods}/Cam.asi", b"cam", false), ("{mods}/Cam/paths.txt", b"p", false)]).unwrap();
        put(root, "mods/Cam/saved.json", b"made by the mod");
        put(root, "mods/Cam.ini", b"made by the mod too");

        vise(&store);
        assert!(hosted(root));
        for moved in ["Kerosene.asi", "Kerosene/settings.ini", "Hand.asi", "Cam.asi", "Cam/paths.txt", "Cam/saved.json", "Cam.ini"] {
            assert!(root.join("plugins").join(moved).is_file(), "{moved} didn't move to plugins");
            assert!(!root.join("mods").join(moved).exists(), "{moved} is still in mods");
        }
        assert!(root.join("mods/Plain.asi").is_file());
        assert!(!root.join("mods/ViceHook.dll").exists(), "only one ViceHook may load");
        assert_eq!(text(root.join("xinput1_4.dll")), "vise loader");
        let st = mods::status(&layout);
        assert_eq!(st.kerosene.as_deref(), Some("0.15.6-alpha"));
        assert!(st.kerosene_on && st.vice_hook && !st.foreign_loader);
        assert_eq!(st.addons.len(), 2, "Hand and Plain");
        mods::set_enabled(&layout, "Hand.asi", false).unwrap();
        assert!(root.join("plugins/Hand.asi.off").is_file());

        store.set_enabled("vise", false).unwrap();
        assert!(!hosted(root));
        for back in ["ViceHook.dll", "Kerosene.asi", "Kerosene/settings.ini", "Hand.asi.off", "Cam.asi", "Cam/saved.json", "Cam.ini"] {
            assert!(root.join("mods").join(back).is_file(), "{back} didn't come back");
        }
        assert!(!root.join("plugins").exists() && !root.join("vise_core.dll").exists());
        assert_eq!(text(root.join("mods/ViceHook.dll")), "hook");
    }

    #[test]
    fn off_keeps_changes_and_updates_keep_settings() {
        let dir = tempfile::tempdir().unwrap();
        let (root, layout) = (dir.path(), layout(dir.path()));
        let store = Store::new(&layout);
        let files: &[(&str, &[u8], bool)] = &[("{exe}/plugins/a.asi", b"one", false), ("{exe}/plugins/a.ini", b"speed=1", false)];
        install(&store, "a", &[], false, files).unwrap();
        put(root, "plugins/a.ini", b"speed=9");
        store.set_enabled("a", false).unwrap();
        assert!(!root.join("plugins").exists());
        store.set_enabled("a", true).unwrap();
        assert_eq!(text(root.join("plugins/a.ini")), "speed=9");
        // An update brings new files but not over yours.
        install(&store, "a", &[], false, &[("{exe}/plugins/a.asi", b"two", false), ("{exe}/plugins/a.ini", b"speed=2", false)]).unwrap();
        assert_eq!(text(root.join("plugins/a.asi")), "two");
        assert_eq!(text(root.join("plugins/a.ini")), "speed=9");
        // Removed: the changed file is kept in the backup folder.
        store.remove("a").unwrap();
        assert!(!root.join("plugins").exists() && read_state(root).unwrap().mods.is_empty());
        let kept = fs::read_dir(root.join("Kerosene-backup")).unwrap().count();
        assert_eq!(kept, 1);
    }

    #[test]
    fn a_change_that_fails_leaves_everything_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let (root, layout) = (dir.path(), layout(dir.path()));
        let store = Store::new(&layout);
        install(&store, "a", &[], false, &[("{exe}/plugins/same.asi", b"a", false)]).unwrap();
        // The same file from a second mod.
        let error = install(&store, "b", &[], false, &[("{exe}/plugins/Same.asi", b"b", false)]).unwrap_err().to_string();
        assert!(error.contains("only one of them can be on"), "{error}");
        assert_eq!(text(root.join("plugins/same.asi")), "a");
        assert!(!read_state(root).unwrap().mods["b"].enabled);
        // An engine file is never replaced, and what had moved comes back.
        put(root, "SDL3.dll", b"engine's");
        let error = install(&store, "c", &[], false, &[("{exe}/plugins/c.asi", b"c", false), ("{exe}/SDL3.dll", b"theirs", false)]).unwrap_err().to_string();
        assert!(error.contains("engine's own files"), "{error}");
        assert_eq!(text(root.join("SDL3.dll")), "engine's");
        assert!(!root.join("plugins/c.asi").exists());
        put(root, "dlss/nvngx_dlss.dll", b"nvidia");
        assert!(install(&store, "d", &[], false, &[("{exe}/dlss/nvngx_dlss.dll", b"x", false)]).is_err());
    }

    #[test]
    fn helpers_stay_while_they_are_needed_and_come_on_with_the_mod() {
        let dir = tempfile::tempdir().unwrap();
        let layout = layout(dir.path());
        let store = Store::new(&layout);
        vise(&store);
        install(&store, "a", &["vise"], false, &[("{exe}/scripts/a.luau", b"a", false)]).unwrap();
        assert!(store.remove("vise").unwrap_err().to_string().contains("needed by A"));
        store.set_enabled("vise", false).unwrap();
        assert_eq!(store.view(None, false).unwrap().iter().find(|m| m.id == "a").unwrap().missing[0].id, "vise");
        store.set_enabled("a", true).unwrap();
        assert!(read_state(dir.path()).unwrap().mods["vise"].enabled);
    }

    #[test]
    fn every_mod_off_stays_off_through_an_install() {
        let dir = tempfile::tempdir().unwrap();
        let (root, layout) = (dir.path(), layout(dir.path()));
        let store = Store::new(&layout);
        vise(&store);
        mods::set_mods_on(&layout, false).unwrap();
        assert!(root.join("xinput1_4.dll.off").is_file());
        store.set_enabled("vise", false).unwrap();
        assert!(!mods::mods_on(&layout) && !root.join("xinput1_4.dll.off").exists());
        store.set_enabled("vise", true).unwrap();
        assert!(!mods::mods_on(&layout) && root.join("xinput1_4.dll.off").is_file() && !root.join("xinput1_4.dll").exists());
        mods::set_mods_on(&layout, true).unwrap();
        assert!(root.join("xinput1_4.dll").is_file());
    }

    fn list(mods: serde_json::Value) -> List {
        List::parse(&serde_json::to_vec(&serde_json::json!({ "schema": 1, "generated": "", "mods": mods })).unwrap()).unwrap()
    }

    fn entry(id: &str, needs: &[&str], conflicts: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "id": id, "name": id.to_uppercase(), "requires": needs.iter().map(|n| serde_json::json!({ "id": n })).collect::<Vec<_>>(), "conflicts": conflicts,
            "versions": [
                { "version": "1.9.0", "released": "2026-12-20", "asset": { "url": "https://github.com/a/b/a.zip", "sha256": "", "size": 10 }, "install": [] },
                { "version": "1.10.0", "released": "2026-12-20", "asset": { "url": "https://github.com/a/b/a.zip", "sha256": "", "size": 10 }, "install": [] },
                { "version": "2.0.0", "released": "2026-12-30", "available": false, "asset": { "url": "https://github.com/a/b/a.zip", "sha256": "", "size": 10 }, "install": [] }
            ]
        })
    }

    #[test]
    fn plans_bring_helpers_first_and_say_what_stays_out() {
        let dir = tempfile::tempdir().unwrap();
        let layout = layout(dir.path());
        let store = Store::new(&layout);
        let mut own = entry("own-installer", &[], &[]);
        own["versions"][1]["installer"] = serde_json::json!({ "file": "setup.exe" });
        let l = list(serde_json::json!([
            entry("vise", &[], &[]), entry("vicehook", &[], &[]), entry("a", &["vise"], &[]), entry("b", &["vicehook"], &[]),
            entry("c", &["vise"], &["a"]), own, entry("d", &["own-installer"], &[]), entry("nsfw-mod", &[], &[])
        ]));
        assert!(l.get("nsfw-mod").is_none());
        assert_eq!(l.get("a").unwrap().newest().unwrap().version, "1.10.0");
        let ids = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let plan = store.plan(&l, &ids(&["a", "b", "c", "d", "own-installer", "gone"])).unwrap();
        // VISE brings its own ViceHook only once it's on, so both go in here.
        assert_eq!(plan.install, ["vise", "a", "vicehook", "b"]);
        assert_eq!(plan.bytes, 40);
        assert_eq!(plan.skipped.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["d", "own-installer", "gone", "c"]);
        vise(&store);
        install(&store, "a", &["vise"], false, &[("{exe}/scripts/a.luau", b"a", false)]).unwrap();
        let plan = store.plan(&l, &ids(&["b", "c"])).unwrap();
        assert_eq!(plan.install, ["b", "c"]);
        assert_eq!(plan.switch_off.len(), 1, "a goes off for c");
    }

    #[test]
    fn places_files_by_the_rules_and_leaves_programs_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = zip(dir.path(), "m.zip", &[
            ("Mod-1.0/plugins/m.asi", b"m"), ("Mod-1.0/plugins/m/data/x.json", b"x"), ("Mod-1.0/run.bat", b"no"), ("Mod-1.0/plugins/m/tool.exe", b"no"),
            ("Mod-1.0/m.ini", b"i"), ("../evil.asi", b"no"),
        ]);
        let mut e = entry("m", &[], &[]);
        e["versions"][1]["install"] = serde_json::json!([
            { "from": "Mod-1.0/plugins/**", "to": "{exe}/plugins/" }, { "from": "mod-1.0/m.ini", "to": "{exe}/mods/renamed.ini" }, { "from": "**/*.bat", "to": "{exe}/" }
        ]);
        e["versions"][1]["keep_on_update"] = serde_json::json!(["{mods}/renamed.ini"]);
        let l = list(serde_json::json!([e]));
        let entry = l.get("m").unwrap();
        let out = dir.path().join("out");
        let mut files = unpack(entry, entry.newest().unwrap(), &mut fs::File::open(&path).unwrap(), &out).unwrap();
        files.sort_by(|a, b| a.to.cmp(&b.to));
        assert_eq!(files.iter().map(|f| (f.to.as_str(), f.keep)).collect::<Vec<_>>(), [
            ("{exe}/plugins/m.asi", false), ("{exe}/plugins/m/data/x.json", false), ("{mods}/renamed.ini", true)
        ]);
        assert!(out.join("exe/plugins/m/data/x.json").is_file() && out.join("mods/renamed.ini").is_file());
        for bad in ["{exe}/../x.dll", "{mods}/a/../../x", "C:/x", "{exe}/a:b", "{game}/x", "{exe}/a\\b"] {
            assert!(token(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn works_out_where_a_picked_file_goes() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let look = |name: &str, files: &[(&str, &[u8])]| {
            let path = zip(d, name, files);
            let mut archive = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
            guess(&mut archive, name).map(|g| (g.files.into_iter().map(|(_, to)| to).collect::<Vec<_>>(), g.needs, g.name, g.programs.len()))
        };
        // A VISE package, however deep.
        let (files, needs, name, _) = look("p.zip", &[("x/taxi/vise.mod.json", br#"{"schema":"vise.mod.v1","id":"taxi","name":"Taxi"}"#), ("x/taxi/scripts/main.luau", b"")]).unwrap();
        assert_eq!(files, ["{exe}/packages/taxi/vise.mod.json", "{exe}/packages/taxi/scripts/main.luau"]);
        assert_eq!((needs, name.as_deref()), (vec!["vise".to_owned()], Some("Taxi")));
        // Plain plugins, by what they load; a program with it is left out.
        let (files, needs, _, programs) = look("h.zip", &[("Cam/Cam.asi", b"..VICEHOOK.dll"), ("Cam/Cam/a.json", b""), ("Cam/README.txt", b""), ("Cam/setup.exe", b"")]).unwrap();
        assert_eq!((files, needs, programs), (vec!["{mods}/Cam.asi".to_owned(), "{mods}/Cam/a.json".to_owned()], vec!["vicehook".to_owned()], 1));
        let (files, needs, ..) = look("v.zip", &[("v.asi", b"vise_plugin_init"), ("lib.luau", b"")]).unwrap();
        assert_eq!((files, needs), (vec!["{exe}/plugins/v.asi".to_owned(), "{exe}/scripts/lib.luau".to_owned()], vec!["vise".to_owned()]));
        // Folders keep their place, without the loaders that come along.
        let (files, needs, ..) = look("f.zip", &[("Pack/mods/stream/car.zft", b""), ("Pack/mods/ViceHook.dll", b""), ("Pack/scripts/a.luau", b""), ("Pack/xinput1_4.dll", b"")]).unwrap();
        assert_eq!((files, needs), (vec!["{mods}/stream/car.zft".to_owned(), "{exe}/scripts/a.luau".to_owned()], vec!["vise".to_owned()]));
        // Not ours to install.
        assert!(look("r.zip", &[("common.rpf", b"")]).unwrap_err().to_string().contains(".rpf"));
        assert!(look("n.zip", &[("notes.txt", b"")]).is_err());
        assert!(look("only.zip", &[("setup.exe", b"")]).is_err());
    }

    #[test]
    fn ini_values_go_in_and_come_out() {
        let text = "; c\r\n[vise]\r\nkey=1\r\n[luau]\r\nmax = 5\r\n";
        let (out, before) = set_ini(text, "luau", "MAX", Some("9"));
        assert_eq!((out.as_str(), before.as_deref()), ("; c\r\n[vise]\r\nkey=1\r\n[luau]\r\nMAX = 9\r\n", Some("5")));
        let (out, before) = set_ini(text, "vise", "new", Some("a"));
        assert_eq!((out.as_str(), before), ("; c\r\n[vise]\r\nnew = a\r\nkey=1\r\n[luau]\r\nmax = 5\r\n", None));
        assert_eq!(set_ini(&out, "vise", "new", None).0, text);
        assert_eq!(set_ini("", "a", "b", Some("c")).0, "[a]\nb = c\n");
    }

    #[test]
    fn pack_codes_read_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let layout = layout(dir.path());
        let store = Store::new(&layout);
        assert!(store.share_code("Mine").is_err());
        install(&store, "a", &[], false, &[("{exe}/scripts/a.luau", b"a", false)]).unwrap();
        let (pack, others) = read_code(&format!("try this: {} !", store.share_code("Mine").unwrap())).unwrap();
        assert_eq!((pack.name.as_str(), pack.mods, others), ("Mine", vec!["a".to_owned()], 0));
        // aVIary's short link form.
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(br#"{"n":"Co-op","b":"vodka","o":["x3gps","vise"],"x":[{"id":"q"}]}"#).unwrap();
        let link = format!("https://aviary.at/open/?list=z2{}", B64_URL.encode(z.finish().unwrap()));
        let (pack, others) = read_code(&link).unwrap();
        assert_eq!((pack.name.as_str(), pack.mods.len(), others), ("Co-op", 2, 1));
        assert!(read_code("hello").is_err());
    }

    #[test]
    fn players_reports_are_counted_per_mod() {
        let reports = Reports::parse(&serde_json::to_vec(&serde_json::json!({ "mods": [
            { "repo": "Ann/Cam", "works": [{ "build": "vodka-continued", "yes": 3, "n": 4 }, { "build": "suspect", "yes": 1, "n": 1 }, { "build": "darner", "yes": 9, "n": 1 }] },
            { "repo": "ann/none", "works": [] },
            { "repo": "ann/two", "works": [{ "build": "suspect", "yes": 1, "n": 1 }] },
            { "repo": "Ann/Two", "works": [{ "build": "suspect", "yes": 0, "n": 1 }] },
            { "repo": "ann/lab", "forge": "gitlab", "works": [{ "build": "suspect", "yes": 1, "n": 1 }] },
            { "repo": "ann/shared", "works": [{ "build": "suspect", "yes": 1, "n": 1 }] },
            { "odd": true }
        ] })).unwrap()).unwrap();
        let on = |id: &str, page: &str| {
            let mut e = entry(id, &[], &[]);
            e["homepage"] = page.into();
            e
        };
        let l = list(serde_json::json!([
            on("cam", "https://github.com/ann/CAM/"), on("none", "https://github.com/ann/none"), on("two", "https://github.com/ann/two"),
            on("lab", "https://github.com/ann/lab"), on("s1", "https://github.com/ann/shared"), on("s2", "https://github.com/ann/shared/tree/main/s2"),
            on("else", "https://example.com/ann/cam")
        ]));
        let cards = cards(&l, &reports);
        let got: Vec<_> = cards.iter().filter_map(|c| Some((c.id.as_str(), c.report?))).collect();
        assert_eq!(got, [("cam", Report { near: Tally { works: 3, of: 4 }, all: Tally { works: 4, of: 5 } })]);
        assert!(Reports::parse(b"<html>").is_err());
    }

    #[test]
    fn a_list_that_was_changed_is_refused() {
        assert!(signed(b"{}", "AAAA").is_err());
        assert!(signed(b"{}", &B64.encode([7u8; 64])).is_err());
    }

    /// Goes online: `cargo test live_ -- --ignored`. The real list, every starter pack, and the rules
    /// of every version Hotwire would install.
    /// FasterMP updates itself and may have been put there by hand; the page keeps up with both.
    #[test]
    fn fastermp_is_managed_like_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let layout = layout(&root);
        let store = Store::new(&layout);
        let shown = |online: bool| store.view(None, online).unwrap().into_iter().find(|m| m.id == fastermp::ID);
        assert!(shown(true).is_none());
        fastermp::pretend(Some(fastermp::release_of(216, b"client 216", b"host 216")));
        put(&root, "mods/sixm.dll", b"client 216");
        put(&root, "mods/sixm_host.dll", b"host 216");
        // Looking changes nothing.
        let m = shown(true).unwrap();
        assert_eq!((m.name.as_str(), m.version.as_str(), m.enabled, m.update), ("FasterMP", "build 216", true, None));
        assert!(!shown(false).unwrap().enabled);
        assert!(read_state(&root).unwrap().mods.is_empty());
        // Off moves it out of the engine's reach, on brings it back.
        store.set_enabled(fastermp::ID, false).unwrap();
        assert!(!fastermp::present(&layout));
        let m = shown(true).unwrap();
        assert_eq!((m.version.as_str(), m.enabled), ("build 216", false));
        store.set_enabled(fastermp::ID, true).unwrap();
        assert!(fastermp::present(&layout));
        // A newer build is offered, unless FasterMP is staying on a server's build.
        fastermp::pretend(Some(fastermp::release_of(217, b"client 217", b"host 216")));
        assert_eq!(shown(true).unwrap().update.as_deref(), Some("build 217"));
        put(&root, "mods/sixm-server-build.txt", b"216");
        assert_eq!(shown(true).unwrap().update, None);
        fastermp::unpin(&layout);
        // It updated itself in game.
        put(&root, "mods/sixm.dll", b"client 217");
        let m = shown(true).unwrap();
        assert_eq!((m.version.as_str(), m.update), ("build 217", None));
        store.remove(fastermp::ID).unwrap();
        assert!(!fastermp::present(&layout) && shown(true).is_none());
        // Its own zip is the same mod, and is on.
        let file = zip(dir.path(), "sixm-mod-p11.zip", &[("sixm.dll", b"client 217"), ("sixm_host.dll", b"host 216"), ("INSTALL.txt", b"read me")]);
        assert_eq!(store.import(&file, None).unwrap().name, "FasterMP");
        let m = shown(false).unwrap();
        assert_eq!((m.version.as_str(), m.enabled, m.own_file), ("build 217", true, false));
    }

    #[test]
    #[ignore = "goes online"]
    fn live_list_and_packs() {
        let dir = tempfile::tempdir().unwrap();
        let l = load_list(dir.path(), true).unwrap();
        assert!(l.mods.len() > 400, "{}", l.mods.len());
        // The kept copy checks out too, and a changed one doesn't.
        assert_eq!(load_list(dir.path(), false).unwrap().mods.len(), l.mods.len());
        let layout = layout(&dir.path().join("engine"));
        let store = Store::new(&layout);
        for pack in packs() {
            let plan = store.plan(&l, &pack.mods).unwrap();
            assert!(plan.skipped.is_empty(), "{}: {:?}", pack.name, plan.skipped);
            println!("{}: {:?}, {} MB", pack.name, plan.install, plan.bytes >> 20);
        }
        let all: Vec<String> = l.mods.iter().map(|m| m.id.clone()).collect();
        let (mut ok, mut by_hand) = (0, 0);
        for id in &all {
            let e = l.get(id).unwrap();
            if e.by_hand().is_some() {
                by_hand += 1;
                continue;
            }
            for r in &e.newest().unwrap().install {
                token(&canonical(&r.to)).unwrap_or_else(|x| panic!("{id}: {x}"));
            }
            ok += 1;
        }
        let shown = cards(&l, &load_reports(dir.path()));
        let reported = shown.iter().filter(|c| c.report.is_some()).count();
        assert!(reported > 50, "{reported} mods with reports");
        println!("{reported} of {} with players' reports", shown.len());
        if let Ok(file) = std::env::var("HOTWIRE_LIVE_CARDS") {
            fs::write(file, serde_json::to_vec(&shown).unwrap()).unwrap();
        }
        println!("{ok} can be installed, {by_hand} by hand");
    }

    /// Goes online: installs the mods named in `HOTWIRE_LIVE` (comma separated) into `HOTWIRE_LIVE_DIR`.
    #[test]
    #[ignore = "goes online"]
    fn live_install() {
        let (Ok(ids), Ok(dir)) = (std::env::var("HOTWIRE_LIVE"), std::env::var("HOTWIRE_LIVE_DIR")) else { return };
        let dir = PathBuf::from(dir);
        fs::create_dir_all(dir.join("engine")).unwrap();
        let l = load_list(&dir, false).unwrap();
        let layout = layout(&dir.join("engine"));
        let store = Store::new(&layout);
        let ids: Vec<String> = ids.split(',').map(str::to_owned).collect();
        let out = store.install(&l, &ids, &|_, _, _| {}, &|| bail!("Kerosene isn't part of this test")).unwrap();
        println!("installed {:?}\nswitched off {:?}", out.installed, out.switched_off);
        for f in out.failed {
            println!("FAILED {}: {}", f.id, f.why);
        }
    }
}
