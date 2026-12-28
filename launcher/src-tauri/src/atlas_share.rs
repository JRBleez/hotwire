//! Hotwire: sharing the controls atlas, for players who said yes.
//!
//! The engine writes each control mode it sees for the first time in a session to a file the
//! launcher names (`HOTWIRE_ATLAS_FILE`): the mode's fingerprint, where the player was, and the
//! `source:control` pairs the game read. After the session the launcher keeps the modes it has
//! not sent before and uploads them to Hotwire's atlas endpoint. Nothing else is sent: no
//! names, no files, no paths. The endpoint keeps no IP addresses.
//!
//! This exists only to finish the atlas. Once every situation's controls are built into
//! Hotwire, an update removes it, or turns `ACTIVE` off (by default) in case it is needed again.

use std::collections::HashSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::blocking::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::Config;

/// Whether the launcher offers atlas sharing at all.
pub const ACTIVE: bool = true;

/// Where uploads go (tools/atlas-endpoint). When it can't be reached, modes wait in the pending
/// file and go with the next upload, so nothing a player agreed to share is lost.
pub const ENDPOINT: Option<&str> = Some("https://hotwire-atlas.hotwire-launcher.workers.dev/v1/atlas");

const SESSION: &str = "atlas-session.jsonl";
const PENDING: &str = "atlas-pending.jsonl";
const SENT: &str = "atlas-sent.txt";
const INSTALL: &str = "atlas-install.txt";
/// The most modes kept waiting; older ones are dropped first.
const MAX_PENDING: usize = 2000;

fn sharing(config: &Config) -> bool {
    ACTIVE && config.atlas_sharing == Some(true)
}

/// The file for this session's new modes, emptied first, or none when the player hasn't said yes.
pub fn session_file(base: &Path, config: &Config) -> Option<PathBuf> {
    sharing(config).then(|| {
        let path = base.join(SESSION);
        let _ = fs::remove_file(&path);
        path
    })
}

/// After a session: keep the modes not sent before, then try to send what waits.
pub fn after_session(base: &Path, config: &Config) -> Result<usize> {
    if !sharing(config) {
        let _ = fs::remove_file(base.join(SESSION));
        return Ok(0);
    }
    collect(base)?;
    upload(base, ENDPOINT)
}

/// At start: send what still waits (for example from before an update set the endpoint).
pub fn retry(base: &Path) {
    if let Ok(config) = Config::load(base) {
        if sharing(&config) && base.join(PENDING).is_file() {
            let _ = upload(base, ENDPOINT);
        }
    }
}

/// Moves this session's modes into the pending file, leaving out those already sent or waiting.
fn collect(base: &Path) -> Result<usize> {
    let session = base.join(SESSION);
    let Ok(text) = fs::read_to_string(&session) else { return Ok(0) };
    let sent = read_set(&base.join(SENT));
    let mut pending: Vec<String> = fs::read_to_string(base.join(PENDING))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    let mut known: HashSet<String> = pending.iter().filter_map(|l| fingerprint(l)).collect();
    known.extend(sent);
    let mut added = 0;
    for line in text.lines() {
        let Some(fp) = fingerprint(line) else { continue };
        if known.insert(fp) {
            pending.push(line.to_owned());
            added += 1;
        }
    }
    if pending.len() > MAX_PENDING {
        pending.drain(..pending.len() - MAX_PENDING);
    }
    write_lines(&base.join(PENDING), &pending)?;
    let _ = fs::remove_file(&session);
    Ok(added)
}

/// Sends the waiting modes; on success they count as sent and the pending file is cleared.
fn upload(base: &Path, endpoint: Option<&str>) -> Result<usize> {
    let Some(endpoint) = endpoint else { return Ok(0) };
    let pending_path = base.join(PENDING);
    let lines: Vec<String> = fs::read_to_string(&pending_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    let modes: Vec<Value> = lines.iter().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect();
    if modes.is_empty() {
        return Ok(0);
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("Hotwire/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let mut fps = Vec::new();
    // The endpoint takes up to 200 modes an upload.
    for chunk in modes.chunks(200) {
        let body = json!({
            "v": 1,
            "install": install_id(base)?,
            "hotwire": crate::updater::INSTALLED_VERSION,
            "game_build": "",
            "modes": chunk,
        });
        let response = client
            .post(endpoint)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&body)?)
            .send()
            .context("Sending atlas data")?;
        if !response.status().is_success() {
            bail!("The atlas endpoint answered {}", response.status());
        }
        fps.extend(chunk.iter().filter_map(|m| m.get("fp").and_then(Value::as_str).map(str::to_owned)));
    }
    let mut sent = fs::OpenOptions::new().create(true).append(true).open(base.join(SENT))?;
    for fp in &fps {
        writeln!(sent, "{fp}")?;
    }
    let _ = fs::remove_file(&pending_path);
    Ok(fps.len())
}

/// A random id for this install (32 hex), made once, so one player counts once a mode.
fn install_id(base: &Path) -> Result<String> {
    let path = base.join(INSTALL);
    if let Ok(id) = fs::read_to_string(&path) {
        let id = id.trim().to_owned();
        if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(id);
        }
    }
    // Time, process id and a stack address: nothing about the player.
    let seed = format!(
        "{:?}{}{:p}",
        std::time::SystemTime::now(),
        std::process::id(),
        &path as *const PathBuf
    );
    let id: String = Sha256::digest(seed.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
    fs::write(&path, &id)?;
    Ok(id)
}

/// The mode's fingerprint (16 hex) from one of the engine's lines.
fn fingerprint(line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line).ok()?;
    let fp = value.get("fp")?.as_str()?;
    (fp.len() == 16 && fp.bytes().all(|b| b.is_ascii_hexdigit())).then(|| fp.to_owned())
}

fn read_set(path: &Path) -> HashSet<String> {
    fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
}

fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(fp: &str) -> String {
        format!(r#"{{"fp":"{fp}","situation":"screen=world seat=Driver","controls":["RT:0x12345678"]}}"#)
    }

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hotwire-atlas-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nothing_is_kept_or_sent_without_a_yes() {
        let base = temp();
        let mut config = Config::default();
        assert!(session_file(&base, &config).is_none());
        fs::write(base.join(SESSION), line("00000000000000aa")).unwrap();
        config.atlas_sharing = Some(false);
        assert_eq!(after_session(&base, &config).unwrap(), 0);
        assert!(!base.join(PENDING).exists());
        assert!(!base.join(SESSION).exists());
    }

    #[test]
    fn only_new_modes_wait_and_they_wait_until_there_is_an_endpoint() {
        let base = temp();
        fs::write(base.join(SENT), "00000000000000aa\n").unwrap();
        let session = [line("00000000000000aa"), line("00000000000000bb"), line("00000000000000bb"), "not json".to_owned()];
        fs::write(base.join(SESSION), session.join("\n")).unwrap();
        assert_eq!(collect(&base).unwrap(), 1);
        let pending = fs::read_to_string(base.join(PENDING)).unwrap();
        assert_eq!(pending.lines().count(), 1);
        assert!(pending.contains("00000000000000bb"));
        // No endpoint yet: nothing is sent and the mode keeps waiting.
        assert_eq!(upload(&base, None).unwrap(), 0);
        assert!(base.join(PENDING).exists());
        // The same mode in a later session isn't added twice.
        fs::write(base.join(SESSION), line("00000000000000bb")).unwrap();
        assert_eq!(collect(&base).unwrap(), 0);
    }

    #[test]
    fn the_install_id_is_random_hex_and_stays() {
        let base = temp();
        let id = install_id(&base).unwrap();
        assert_eq!(id.len(), 32);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(install_id(&base).unwrap(), id);
    }
}
