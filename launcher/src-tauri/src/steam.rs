//! Hotwire in Steam: a non-Steam game entry with Hotwire's artwork.
//!
//! - **The entry** goes in `Steam\userdata\<account>\config\shortcuts.vdf` (Steam's binary VDF). Steam
//!   only reads that file when it starts, and writes its own copy when it closes, so Steam is closed
//!   for a moment while Hotwire writes it and opened again afterwards. Every other entry in the file
//!   is kept byte for byte.
//! - **Steam runs `Hotwire.exe --steam`.** What that does is a launcher setting (`steam.json` beside
//!   the launcher's config): open the launcher, or start the game with the saved settings and close
//!   when it ends. Changing it needs no Steam restart.
//! - **It always runs the newest Hotwire.** Each launcher start records its copy in
//!   `%LOCALAPPDATA%\Hotwire\latest-copy.txt` unless a newer version is recorded there. A copy that
//!   Steam starts hands off to the recorded one when that one is a different, existing copy. Updates
//!   that replace Hotwire in its folder keep the same path anyway. If the copy Steam points at is
//!   gone, the next launcher start points Steam at the copy that's running (at once when Steam is
//!   closed; otherwise the launcher offers it).
//! - **Artwork** (`steam/` in this crate): capsule, wide capsule, hero and logo, written to Steam's
//!   `grid` folder under the entry's app id. Art a person set themselves in Steam is kept.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::updater;

pub const APP_NAME: &str = "Hotwire";
pub const STEAM_ARG: &str = "--steam";
const EXE_NAME: &str = "hotwire.exe";
const HANDOFF_ENV: &str = "HOTWIRE_HANDOFF";

const ART: &[(&str, &str, &[u8])] = &[
    ("p", "jpg", include_bytes!("../steam/capsule.jpg")),
    ("", "jpg", include_bytes!("../steam/wide.jpg")),
    ("_hero", "jpg", include_bytes!("../steam/hero.jpg")),
    ("_logo", "png", include_bytes!("../steam/logo.png")),
];
const ART_EXTS: &[&str] = &["png", "jpg", "jpeg"];

/* ------------------------------------------------------------ start mode */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartMode {
    /// Steam opens the launcher.
    #[default]
    Launcher,
    /// Steam starts the game with the launcher's saved settings; the launcher stays hidden.
    Game,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SteamPrefs {
    start: StartMode,
}

fn prefs_path(base: &Path) -> PathBuf {
    base.join("steam.json")
}

pub fn start_mode(base: &Path) -> StartMode {
    fs::read_to_string(prefs_path(base))
        .ok()
        .and_then(|text| serde_json::from_str::<SteamPrefs>(&text).ok())
        .map(|p| p.start)
        .unwrap_or_default()
}

pub fn set_start_mode(base: &Path, start: StartMode) -> Result<()> {
    fs::create_dir_all(base)?;
    let text = serde_json::to_string_pretty(&SteamPrefs { start })?;
    fs::write(prefs_path(base), text).context("Saving the Steam start choice")
}

/* ---------------------------------------------------- the newest copy */

fn latest_record() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Hotwire").join("latest-copy.txt"))
}

/// `version\npath` from the record.
fn read_record(path: &Path) -> Option<(String, PathBuf)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_owned();
    let exe = PathBuf::from(lines.next()?.trim());
    (!version.is_empty() && !exe.as_os_str().is_empty()).then_some((version, exe))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

/// Whether this copy should become the recorded one: nothing usable is recorded, or this
/// version is the same or newer than the recorded one.
fn should_record(recorded: Option<&(String, PathBuf)>, version: &str) -> bool {
    match recorded {
        None => true,
        Some((v, exe)) => !exe.is_file() || !updater::is_newer(version, v),
    }
}

/// Records this copy as the newest one (unless a newer version is recorded).
pub fn note_this_copy() {
    let (Some(record), Ok(exe)) = (latest_record(), std::env::current_exe()) else { return };
    let recorded = read_record(&record);
    if !should_record(recorded.as_ref(), updater::CURRENT_VERSION) {
        return;
    }
    if recorded.as_ref().is_some_and(|(v, p)| v == updater::CURRENT_VERSION && same_file(p, &exe)) {
        return;
    }
    if let Some(dir) = record.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&record, format!("{}\n{}\n", updater::CURRENT_VERSION, exe.display()));
}

/// When Steam started an older copy, runs the newest one instead and waits for it (so Steam
/// still sees the game running). Returns the exit code to leave with.
pub fn hand_off(args: &[OsString]) -> Option<i32> {
    if std::env::var_os(HANDOFF_ENV).is_some() {
        return None;
    }
    let (_, newest) = read_record(&latest_record()?)?;
    let me = std::env::current_exe().ok()?;
    if !newest.is_file() || same_file(&newest, &me) {
        return None;
    }
    let status = std::process::Command::new(&newest)
        .args(args)
        .current_dir(newest.parent()?)
        .env(HANDOFF_ENV, "1")
        .status()
        .ok()?;
    Some(status.code().unwrap_or(0))
}

/// Whether Steam's Big Picture (or a Steam Deck) started Hotwire, for the Automatic layout: from
/// the variables Steam gives what it starts, else from Big Picture's window being open.
pub fn from_big_picture() -> bool {
    big_picture_env(|name| std::env::var(name).ok())
        || (std::env::args_os().any(|a| a == STEAM_ARG) && big_picture_window())
}

fn big_picture_env(get: impl Fn(&str) -> Option<String>) -> bool {
    ["SteamTenfoot", "SteamGamepadUI", "SteamDeck"].iter().any(|name| get(name).is_some_and(|v| v == "1"))
}

/// Big Picture's window, by its title (English Steam; other languages rely on the variables).
#[cfg(windows)]
fn big_picture_window() -> bool {
    use windows::{Win32::UI::WindowsAndMessaging::FindWindowW, core::{PCWSTR, w}};
    unsafe { FindWindowW(PCWSTR::null(), w!("Steam Big Picture Mode")) }.is_ok()
}

#[cfg(not(windows))]
fn big_picture_window() -> bool {
    false
}

/* ---------------------------------------------------------- binary VDF */

/// One value in Steam's binary VDF. Values Hotwire doesn't change are kept as their bytes.
#[derive(Clone, Debug, PartialEq)]
pub enum Vdf {
    Map(Vec<(Vec<u8>, Vdf)>),
    Str(Vec<u8>),
    Int(u32),
    /// Any other fixed-size value: its type byte and bytes.
    Raw(u8, Vec<u8>),
}

const T_MAP: u8 = 0x00;
const T_STR: u8 = 0x01;
const T_INT: u8 = 0x02;
const T_END: u8 = 0x08;

fn fixed_size(kind: u8) -> Option<usize> {
    match kind {
        0x03 | 0x04 | 0x06 => Some(4), // float, pointer, colour
        0x07 | 0x0A => Some(8),        // uint64, int64
        _ => None,
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let b = *self.bytes.get(self.at).context("shortcuts.vdf ends early")?;
        self.at += 1;
        Ok(b)
    }

    fn take(&mut self, n: usize) -> Result<&[u8]> {
        ensure!(self.at + n <= self.bytes.len(), "shortcuts.vdf ends early");
        let out = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(out)
    }

    fn cstr(&mut self) -> Result<Vec<u8>> {
        let rest = &self.bytes[self.at..];
        let end = rest.iter().position(|&b| b == 0).context("shortcuts.vdf has an unended name")?;
        let out = rest[..end].to_vec();
        self.at += end + 1;
        Ok(out)
    }

    /// Entries until the map's end byte (or the end of the file at the top level).
    fn map(&mut self, top: bool) -> Result<Vec<(Vec<u8>, Vdf)>> {
        let mut out = Vec::new();
        loop {
            if top && self.at == self.bytes.len() {
                return Ok(out);
            }
            let kind = self.byte()?;
            if kind == T_END {
                return Ok(out);
            }
            let key = self.cstr()?;
            let value = match kind {
                T_MAP => Vdf::Map(self.map(false)?),
                T_STR => Vdf::Str(self.cstr()?),
                T_INT => Vdf::Int(u32::from_le_bytes(self.take(4)?.try_into()?)),
                k => match fixed_size(k) {
                    Some(n) => Vdf::Raw(k, self.take(n)?.to_vec()),
                    None => bail!("shortcuts.vdf has a value Hotwire doesn't know (type {k:#04x}); left it alone"),
                },
            };
            out.push((key, value));
        }
    }
}

pub fn parse_vdf(bytes: &[u8]) -> Result<Vec<(Vec<u8>, Vdf)>> {
    let mut reader = Reader { bytes, at: 0 };
    let root = reader.map(true)?;
    // Steam ends the file with the root's end byte; anything after it would be lost.
    ensure!(reader.at == bytes.len(), "shortcuts.vdf has data after its end; left it alone");
    Ok(root)
}

fn write_map(out: &mut Vec<u8>, entries: &[(Vec<u8>, Vdf)]) {
    for (key, value) in entries {
        let kind = match value {
            Vdf::Map(_) => T_MAP,
            Vdf::Str(_) => T_STR,
            Vdf::Int(_) => T_INT,
            Vdf::Raw(k, _) => *k,
        };
        out.push(kind);
        out.extend_from_slice(key);
        out.push(0);
        match value {
            Vdf::Map(inner) => write_map(out, inner),
            Vdf::Str(s) => {
                out.extend_from_slice(s);
                out.push(0);
            }
            Vdf::Int(n) => out.extend_from_slice(&n.to_le_bytes()),
            Vdf::Raw(_, bytes) => out.extend_from_slice(bytes),
        }
    }
    out.push(T_END);
}

pub fn write_vdf(root: &[(Vec<u8>, Vdf)]) -> Vec<u8> {
    let mut out = Vec::new();
    write_map(&mut out, root);
    out
}

fn get<'a>(map: &'a [(Vec<u8>, Vdf)], key: &str) -> Option<&'a Vdf> {
    map.iter().find(|(k, _)| k.eq_ignore_ascii_case(key.as_bytes())).map(|(_, v)| v)
}

fn get_str(map: &[(Vec<u8>, Vdf)], key: &str) -> Option<String> {
    match get(map, key)? {
        Vdf::Str(s) => Some(String::from_utf8_lossy(s).into_owned()),
        _ => None,
    }
}

/// Sets `key` (keeping the file's spelling and place when it has it).
fn set(map: &mut Vec<(Vec<u8>, Vdf)>, key: &str, value: Vdf) {
    match map.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key.as_bytes())) {
        Some((_, v)) => *v = value,
        None => map.push((key.as_bytes().to_vec(), value)),
    }
}

fn s(text: &str) -> Vdf {
    Vdf::Str(text.as_bytes().to_vec())
}

/* ------------------------------------------------------- the entry */

/// Steam's id for a non-Steam game: CRC-32 of the quoted exe and the name, top bit set.
pub fn shortcut_appid(exe_quoted: &str, name: &str) -> u32 {
    crc32(format!("{exe_quoted}{name}").as_bytes()) | 0x8000_0000
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFF_u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn unquote(text: &str) -> &str {
    text.trim().trim_matches('"')
}

/// A Windows path's file name and folder, split as text (works the same in tests on any OS).
fn split_path(path: &str) -> (&str, &str) {
    match path.rfind(['\\', '/']) {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    }
}

/// Whether a shortcut entry starts a Hotwire.exe (whatever its name in Steam).
fn is_hotwire(entry: &[(Vec<u8>, Vdf)]) -> bool {
    get_str(entry, "Exe").is_some_and(|exe| split_path(unquote(&exe)).1.eq_ignore_ascii_case(EXE_NAME))
}

fn appid_of(entry: &[(Vec<u8>, Vdf)]) -> Option<u32> {
    match get(entry, "appid")? {
        Vdf::Int(n) => Some(*n),
        _ => None,
    }
}

fn shortcuts_mut(root: &mut Vec<(Vec<u8>, Vdf)>) -> &mut Vec<(Vec<u8>, Vdf)> {
    if !matches!(get(root, "shortcuts"), Some(Vdf::Map(_))) {
        set(root, "shortcuts", Vdf::Map(Vec::new()));
    }
    match root.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(b"shortcuts")) {
        Some((_, Vdf::Map(m))) => m,
        _ => unreachable!(),
    }
}

fn shortcuts(root: &[(Vec<u8>, Vdf)]) -> &[(Vec<u8>, Vdf)] {
    match get(root, "shortcuts") {
        Some(Vdf::Map(m)) => m,
        _ => &[],
    }
}

/// What `put_entry` did.
#[derive(Debug, PartialEq, Eq)]
pub struct Put {
    pub appid: u32,
    pub new: bool,
}

/// Adds Hotwire's entry, or points the existing one at `exe`. An existing entry keeps its app id
/// (so its artwork, play time and collections stay), its name and its other launch options.
pub fn put_entry(root: &mut Vec<(Vec<u8>, Vdf)>, exe: &Path) -> Put {
    let exe_q = quoted(exe);
    let exe_text = exe.display().to_string();
    let dir_q = format!("\"{}\\\"", split_path(&exe_text).0);
    let list = shortcuts_mut(root);
    if let Some((_, Vdf::Map(entry))) = list.iter_mut().find(|(_, v)| matches!(v, Vdf::Map(e) if is_hotwire(e))) {
        let appid = appid_of(entry).unwrap_or_else(|| shortcut_appid(&exe_q, APP_NAME));
        set(entry, "appid", Vdf::Int(appid));
        set(entry, "Exe", s(&exe_q));
        set(entry, "StartDir", s(&dir_q));
        set(entry, "icon", s(&exe.display().to_string()));
        let options = get_str(entry, "LaunchOptions").unwrap_or_default();
        if !options.split_whitespace().any(|o| o == STEAM_ARG) {
            let joined = format!("{STEAM_ARG} {options}");
            set(entry, "LaunchOptions", s(joined.trim()));
        }
        return Put { appid, new: false };
    }
    let appid = shortcut_appid(&exe_q, APP_NAME);
    let next = list
        .iter()
        .filter_map(|(k, _)| std::str::from_utf8(k).ok()?.parse::<u32>().ok())
        .max()
        .map_or(0, |n| n + 1);
    let entry = vec![
        (b"appid".to_vec(), Vdf::Int(appid)),
        (b"AppName".to_vec(), s(APP_NAME)),
        (b"Exe".to_vec(), s(&exe_q)),
        (b"StartDir".to_vec(), s(&dir_q)),
        (b"icon".to_vec(), s(&exe.display().to_string())),
        (b"ShortcutPath".to_vec(), s("")),
        (b"LaunchOptions".to_vec(), s(STEAM_ARG)),
        (b"IsHidden".to_vec(), Vdf::Int(0)),
        (b"AllowDesktopConfig".to_vec(), Vdf::Int(1)),
        (b"AllowOverlay".to_vec(), Vdf::Int(1)),
        (b"OpenVR".to_vec(), Vdf::Int(0)),
        (b"Devkit".to_vec(), Vdf::Int(0)),
        (b"DevkitGameID".to_vec(), s("")),
        (b"DevkitOverrideAppID".to_vec(), Vdf::Int(0)),
        (b"LastPlayTime".to_vec(), Vdf::Int(0)),
        (b"FlatpakAppID".to_vec(), s("")),
        (b"tags".to_vec(), Vdf::Map(Vec::new())),
    ];
    list.push((next.to_string().into_bytes(), Vdf::Map(entry)));
    Put { appid, new: true }
}

/// Removes Hotwire's entries; returns their app ids.
pub fn remove_entries(root: &mut Vec<(Vec<u8>, Vdf)>) -> Vec<u32> {
    let list = shortcuts_mut(root);
    let mut ids = Vec::new();
    list.retain(|(_, v)| match v {
        Vdf::Map(e) if is_hotwire(e) => {
            ids.extend(appid_of(e));
            false
        }
        _ => true,
    });
    // Steam numbers the entries 0, 1, 2...
    for (i, (key, _)) in list.iter_mut().enumerate() {
        *key = i.to_string().into_bytes();
    }
    ids
}

/// Where Hotwire's entry points, if the file has one.
pub fn entry_target(root: &[(Vec<u8>, Vdf)]) -> Option<(u32, PathBuf)> {
    shortcuts(root).iter().find_map(|(_, v)| match v {
        Vdf::Map(e) if is_hotwire(e) => {
            Some((appid_of(e).unwrap_or(0), PathBuf::from(unquote(&get_str(e, "Exe").unwrap_or_default()))))
        }
        _ => None,
    })
}

/* ------------------------------------------------------- Steam itself */

#[derive(Clone, Debug)]
pub struct Account {
    pub id: String,
    pub name: Option<String>,
    pub config: PathBuf,
}

/// Steam's folder: the registry's SteamPath, then the usual place.
pub fn steam_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let out = crate::process::command("reg")
            .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
            .output()
            .ok()?;
        if let Some(dir) = reg_value(&String::from_utf8_lossy(&out.stdout), "SteamPath") {
            let dir = PathBuf::from(dir.replace('/', "\\"));
            if dir.join("steam.exe").is_file() {
                return Some(dir);
            }
        }
        let usual = PathBuf::from(r"C:\Program Files (x86)\Steam");
        usual.join("steam.exe").is_file().then_some(usual)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// A value from `reg query` output.
pub(crate) fn reg_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.get(name.len()..).filter(|_| line[..name.len()].eq_ignore_ascii_case(name))?;
        let rest = rest.trim_start();
        let kind = rest.split_whitespace().next().filter(|k| k.starts_with("REG_"))?;
        Some(rest[kind.len()..].trim().to_owned())
    })
}

/// Quoted strings and braces of a text VDF (loginusers.vdf).
fn text_vdf_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => out.push(c.to_string()),
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => word.extend(chars.next()),
                        '"' => break,
                        c => word.push(c),
                    }
                }
                out.push(word);
            }
            _ => {}
        }
    }
    out
}

/// `(account id, persona name, most recent)` from loginusers.vdf.
fn login_users(text: &str) -> Vec<(String, Option<String>, bool)> {
    let tokens = text_vdf_tokens(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        if let Ok(id64) = tokens[i].parse::<u64>()
            && tokens[i + 1] == "{"
            && id64 > 76_561_197_960_265_728
        {
            let mut j = i + 2;
            let (mut name, mut recent) = (None, false);
            while j + 1 < tokens.len() && tokens[j] != "}" {
                match tokens[j].to_ascii_lowercase().as_str() {
                    "personaname" => name = Some(tokens[j + 1].clone()),
                    "mostrecent" => recent = tokens[j + 1] == "1",
                    _ => {}
                }
                j += 2;
            }
            out.push(((id64 - 76_561_197_960_265_728).to_string(), name, recent));
            i = j;
        }
        i += 1;
    }
    out
}

/// The accounts that have used Steam on this PC, the most recent first.
pub fn accounts(steam: &Path) -> Vec<Account> {
    let logins = fs::read_to_string(steam.join("config").join("loginusers.vdf"))
        .map(|t| login_users(&t))
        .unwrap_or_default();
    let mut out: Vec<(bool, Account)> = fs::read_dir(steam.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_string_lossy().into_owned();
            let config = entry.path().join("config");
            (id.parse::<u64>().is_ok_and(|n| n > 0) && config.is_dir()).then(|| {
                let login = logins.iter().find(|(lid, _, _)| *lid == id);
                (
                    login.is_some_and(|l| l.2),
                    Account { name: login.and_then(|l| l.1.clone()), id, config },
                )
            })
        })
        .collect();
    out.sort_by_key(|(recent, a)| (!recent, a.id.clone()));
    out.into_iter().map(|(_, a)| a).collect()
}

pub fn steam_running() -> bool {
    #[cfg(windows)]
    {
        crate::process::command("tasklist")
            .args(["/FI", "IMAGENAME eq steam.exe", "/NH", "/FO", "CSV"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("\"steam.exe\""))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Asks Steam to close and waits for it (up to a minute).
fn close_steam(steam: &Path) -> Result<()> {
    crate::process::command(steam.join("steam.exe"))
        .arg("-shutdown")
        .spawn()
        .context("Asking Steam to close")?;
    let until = Instant::now() + Duration::from_secs(60);
    while steam_running() {
        ensure!(Instant::now() < until, "Steam didn't close. Close it yourself and try again.");
        thread::sleep(Duration::from_millis(500));
    }
    // Steam writes its files as it exits; give it a moment after the process is gone.
    thread::sleep(Duration::from_millis(1500));
    Ok(())
}

fn open_steam(steam: &Path) {
    let _ = std::process::Command::new(steam.join("steam.exe")).current_dir(steam).spawn();
}

/* ------------------------------------------------------- files */

fn read_root(file: &Path) -> Result<Vec<(Vec<u8>, Vdf)>> {
    match fs::read(file) {
        Ok(bytes) if !bytes.is_empty() => parse_vdf(&bytes).with_context(|| format!("Reading {}", file.display())),
        Ok(_) => Ok(Vec::new()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| format!("Reading {}", file.display())),
    }
}

fn write_root(file: &Path, root: &[(Vec<u8>, Vdf)]) -> Result<()> {
    if file.is_file() {
        fs::copy(file, file.with_extension("vdf.hotwire.bak")).context("Keeping a copy of shortcuts.vdf")?;
    }
    let tmp = file.with_extension("vdf.hotwire.tmp");
    fs::write(&tmp, write_vdf(root)).with_context(|| format!("Writing {}", tmp.display()))?;
    fs::rename(&tmp, file).with_context(|| format!("Writing {}", file.display()))
}

fn art_files(grid: &Path, appid: u32, slot: &str) -> Vec<PathBuf> {
    ART_EXTS.iter().map(|ext| grid.join(format!("{appid}{slot}.{ext}"))).filter(|p| p.is_file()).collect()
}

/// Writes Hotwire's artwork. A new entry gets all of it (replacing art left from an old entry
/// with the same id); an existing one only gets slots that have no art, so art set in Steam stays.
pub fn write_art(grid: &Path, appid: u32, new: bool) -> Result<()> {
    fs::create_dir_all(grid).with_context(|| format!("Creating {}", grid.display()))?;
    for (slot, ext, bytes) in ART {
        let existing = art_files(grid, appid, slot);
        if !new && !existing.is_empty() {
            continue;
        }
        for old in existing {
            let _ = fs::remove_file(old);
        }
        fs::write(grid.join(format!("{appid}{slot}.{ext}")), bytes).context("Writing the Steam artwork")?;
    }
    Ok(())
}

fn remove_art(grid: &Path, appid: u32) {
    for (slot, _, _) in ART {
        for file in art_files(grid, appid, slot) {
            let _ = fs::remove_file(file);
        }
    }
}

/* ------------------------------------------------------- what the UI uses */

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamStatus {
    /// Steam is installed and has an account on this PC.
    pub found: bool,
    pub running: bool,
    /// The Steam account Hotwire adds to (the most recent one).
    pub account: Option<String>,
    /// Hotwire has an entry in that account's library.
    pub added: bool,
    /// The entry starts this Hotwire.exe.
    pub points_here: bool,
    /// The entry's Hotwire.exe is missing (moved or deleted).
    pub target_missing: bool,
    pub target: Option<String>,
    pub start: StartMode,
}

pub fn status(base: &Path) -> SteamStatus {
    let start = start_mode(base);
    let me = std::env::current_exe().ok();
    let Some(steam) = steam_dir() else {
        return SteamStatus { found: false, running: false, account: None, added: false, points_here: false, target_missing: false, target: None, start };
    };
    let account = accounts(&steam).into_iter().next();
    let target = account
        .as_ref()
        .and_then(|a| read_root(&a.config.join("shortcuts.vdf")).ok())
        .and_then(|root| entry_target(&root));
    let points_here = matches!((&target, &me), (Some((_, t)), Some(me)) if same_file(t, me));
    SteamStatus {
        found: account.is_some(),
        running: steam_running(),
        account: account.as_ref().map(|a| a.name.clone().unwrap_or_else(|| a.id.clone())),
        added: target.is_some(),
        points_here,
        target_missing: target.as_ref().is_some_and(|(_, t)| !t.is_file()),
        target: target.map(|(_, t)| t.display().to_string()),
        start,
    }
}

/// Runs `edit` on the most recent account's shortcuts.vdf, closing Steam first when it's open
/// and opening it again after (even when the edit fails).
fn with_shortcuts<T>(edit: impl FnOnce(&Account, &mut Vec<(Vec<u8>, Vdf)>) -> Result<T>) -> Result<T> {
    let steam = steam_dir().context("Steam isn't installed on this PC (or Hotwire can't find it)")?;
    let account = accounts(&steam)
        .into_iter()
        .next()
        .context("Steam has no account on this PC yet. Sign in to Steam once, then try again.")?;
    let file = account.config.join("shortcuts.vdf");
    // Check the file reads before closing Steam over it.
    read_root(&file)?;
    let was_running = steam_running();
    if was_running {
        close_steam(&steam)?;
    }
    let result = (|| {
        let mut root = read_root(&file)?;
        let out = edit(&account, &mut root)?;
        write_root(&file, &root)?;
        Ok(out)
    })();
    if was_running {
        open_steam(&steam);
    }
    result
}

/// Adds Hotwire to Steam (or points its entry at this copy), with the artwork.
pub fn add(base: &Path, start: StartMode) -> Result<SteamStatus> {
    set_start_mode(base, start)?;
    let exe = std::env::current_exe().context("Finding Hotwire.exe")?;
    with_shortcuts(|account, root| {
        let put = put_entry(root, &exe);
        write_art(&account.config.join("grid"), put.appid, put.new)?;
        Ok(())
    })?;
    Ok(status(base))
}

pub fn remove(base: &Path) -> Result<SteamStatus> {
    with_shortcuts(|account, root| {
        for appid in remove_entries(root) {
            remove_art(&account.config.join("grid"), appid);
        }
        Ok(())
    })?;
    Ok(status(base))
}

/// At launcher start: if Steam's entry points at a Hotwire.exe that's gone, point it here,
/// but only while Steam is closed (the launcher offers it otherwise).
pub fn repair_quietly(base: &Path) {
    let st = status(base);
    if st.added && st.target_missing && !st.running {
        let _ = add(base, st.start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steam_file() -> Vec<u8> {
        // A file Steam wrote with one other game, including a float and a uint64 Hotwire never touches.
        let mut root = vec![(
            b"shortcuts".to_vec(),
            Vdf::Map(vec![(
                b"0".to_vec(),
                Vdf::Map(vec![
                    (b"appid".to_vec(), Vdf::Int(0x8123_4567)),
                    (b"AppName".to_vec(), s("Other Game \u{e9}")),
                    (b"Exe".to_vec(), s("\"D:\\Games\\other.exe\"")),
                    (b"Ratio".to_vec(), Vdf::Raw(0x03, vec![0, 0, 128, 63])),
                    (b"Big".to_vec(), Vdf::Raw(0x07, vec![1, 2, 3, 4, 5, 6, 7, 8])),
                    (b"tags".to_vec(), Vdf::Map(vec![(b"0".to_vec(), s("favorite"))])),
                ]),
            )]),
        )];
        let bytes = write_vdf(&root);
        root.clear();
        bytes
    }

    #[test]
    fn crc_and_appid_match_steam() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let id = shortcut_appid("\"C:\\Hotwire\\Hotwire.exe\"", "Hotwire");
        assert!(id & 0x8000_0000 != 0);
        assert_eq!(id, shortcut_appid("\"C:\\Hotwire\\Hotwire.exe\"", "Hotwire"));
    }

    #[test]
    fn a_file_reads_and_writes_back_byte_for_byte() {
        let bytes = steam_file();
        let root = parse_vdf(&bytes).unwrap();
        assert_eq!(write_vdf(&root), bytes);
        assert!(parse_vdf(&bytes[..bytes.len() - 3]).is_err(), "a cut file is refused, not rewritten");
        let mut odd = bytes.clone();
        odd[1 + b"shortcuts".len() + 1 + 2 + 1] = 0x0B; // an unknown type where an entry starts
        assert!(parse_vdf(&odd).is_err());
    }

    #[test]
    fn adding_keeps_other_games_and_a_second_add_updates_the_same_entry() {
        let mut root = parse_vdf(&steam_file()).unwrap();
        let first = put_entry(&mut root, Path::new(r"C:\Hotwire\Hotwire.exe"));
        assert!(first.new);
        let list = shortcuts(&root);
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].0, b"1");
        let Vdf::Map(entry) = &list[1].1 else { panic!() };
        assert_eq!(get_str(entry, "Exe").unwrap(), "\"C:\\Hotwire\\Hotwire.exe\"");
        assert_eq!(get_str(entry, "StartDir").unwrap(), "\"C:\\Hotwire\\\"");
        assert_eq!(get_str(entry, "LaunchOptions").unwrap(), "--steam");
        let other = list[0].clone();

        // The person renamed it in Steam and added an option; then Hotwire moved.
        let mut root = parse_vdf(&write_vdf(&root)).unwrap();
        if let Vdf::Map(entry) = &mut shortcuts_mut(&mut root)[1].1 {
            set(entry, "AppName", s("GTA VI (Hotwire)"));
            set(entry, "LaunchOptions", s("-windowed"));
        }
        let second = put_entry(&mut root, Path::new(r"E:\New\Hotwire.exe"));
        assert_eq!(second, Put { appid: first.appid, new: false }, "same id: art, play time and collections stay");
        let list = shortcuts(&root);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], other, "other games untouched");
        let Vdf::Map(entry) = &list[1].1 else { panic!() };
        assert_eq!(get_str(entry, "AppName").unwrap(), "GTA VI (Hotwire)");
        assert_eq!(get_str(entry, "LaunchOptions").unwrap(), "--steam -windowed");
        assert_eq!(entry_target(&root).unwrap(), (first.appid, PathBuf::from(r"E:\New\Hotwire.exe")));
    }

    #[test]
    fn an_empty_or_missing_file_gets_a_shortcuts_list_and_removing_renumbers() {
        let mut root = Vec::new();
        put_entry(&mut root, Path::new(r"C:\H\Hotwire.exe"));
        let bytes = write_vdf(&root);
        assert_eq!(&bytes[..11], b"\x00shortcuts\x00");
        assert_eq!(&bytes[bytes.len() - 2..], b"\x08\x08");

        let mut root = parse_vdf(&steam_file()).unwrap();
        let mut first = root.clone();
        first = {
            put_entry(&mut first, Path::new(r"C:\H\Hotwire.exe"));
            first
        };
        // Put Hotwire first, the other game second, then remove Hotwire.
        if let Vdf::Map(list) = &mut root[0].1 {
            let ours = shortcuts(&first)[1].1.clone();
            list.insert(0, (b"0".to_vec(), ours));
            list[1].0 = b"1".to_vec();
        }
        assert_eq!(remove_entries(&mut root).len(), 1);
        let list = shortcuts(&root);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].0, b"0");
        assert!(entry_target(&root).is_none());
    }

    #[test]
    fn art_fills_only_empty_slots_on_an_existing_entry() {
        let dir = tempfile::tempdir().unwrap();
        let grid = dir.path().join("grid");
        fs::create_dir_all(&grid).unwrap();
        fs::write(grid.join("77p.png"), b"mine").unwrap();
        write_art(&grid, 77, false).unwrap();
        assert_eq!(fs::read(grid.join("77p.png")).unwrap(), b"mine", "art set in Steam stays");
        assert!(!grid.join("77p.jpg").exists());
        assert!(grid.join("77_hero.jpg").is_file() && grid.join("77_logo.png").is_file() && grid.join("77.jpg").is_file());
        write_art(&grid, 77, true).unwrap();
        assert!(!grid.join("77p.png").exists() && grid.join("77p.jpg").is_file(), "a new entry replaces old art");
        remove_art(&grid, 77);
        assert_eq!(fs::read_dir(&grid).unwrap().count(), 0);
    }

    #[test]
    fn the_newest_copy_wins_and_an_older_one_never_takes_over() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Hotwire.exe");
        fs::write(&exe, b"").unwrap();
        assert!(should_record(None, "0.6.5"));
        let rec = ("0.7.0".to_owned(), exe.clone());
        assert!(!should_record(Some(&rec), "0.6.5"), "an older copy doesn't replace a newer one");
        assert!(should_record(Some(&rec), "0.7.0"));
        assert!(should_record(Some(&rec), "0.8.0"));
        let gone = ("0.9.0".to_owned(), dir.path().join("gone.exe"));
        assert!(should_record(Some(&gone), "0.6.5"), "a recorded copy that's gone is replaced");
        let file = dir.path().join("latest-copy.txt");
        fs::write(&file, format!("0.7.0\n{}\n", exe.display())).unwrap();
        assert_eq!(read_record(&file).unwrap(), rec);
    }

    #[test]
    fn reads_steam_accounts_and_registry_output() {
        let text = r#""users"
{
	"76561198000000001"
	{
		"AccountName"		"one"
		"PersonaName"		"JRadBleez"
		"MostRecent"		"1"
	}
	"76561198000000002"
	{
		"PersonaName"		"other \"quoted\""
		"MostRecent"		"0"
	}
}"#;
        let users = login_users(text);
        assert_eq!(users[0], ("39734273".to_owned(), Some("JRadBleez".to_owned()), true));
        assert_eq!(users[1].1.as_deref(), Some("other \"quoted\""));
        let reg = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n\r\n";
        assert_eq!(reg_value(reg, "SteamPath").as_deref(), Some("c:/program files (x86)/steam"));
    }

    #[test]
    fn big_picture_is_read_from_steams_variables() {
        let env = |set: &'static [(&str, &str)]| move |name: &str| set.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_owned());
        assert!(big_picture_env(env(&[("SteamTenfoot", "1")])));
        assert!(big_picture_env(env(&[("SteamDeck", "1")])));
        assert!(!big_picture_env(env(&[("SteamDeck", "0"), ("SteamAppId", "0")])), "plain Steam isn't Big Picture");
    }

    #[test]
    fn start_mode_defaults_to_the_launcher_and_saves() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(start_mode(dir.path()), StartMode::Launcher);
        set_start_mode(dir.path(), StartMode::Game).unwrap();
        assert_eq!(start_mode(dir.path()), StartMode::Game);
    }
}
