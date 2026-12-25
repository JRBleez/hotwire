//! Hotwire: Discord shows you playing (Rich Presence) while the game runs: the mission you're
//! on (the last one saved) and how long you've played, with Hotwire's icon. Talks to the
//! Discord app on this PC over its local pipe (`\\.\pipe\discord-ipc-N`); nothing goes to the
//! internet from here, and without Discord running it does nothing. Settings: "Show in Discord".

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// Hotwire's application on Discord's developer portal.
const CLIENT_ID: &str = "1586039654069829655";
/// The art asset uploaded under Rich Presence → Art Assets.
const IMAGE: &str = "hotwire";
/// How often the mission is looked at again.
const EVERY: Duration = Duration::from_secs(15);

/// Running while the game runs; dropping it clears the card.
pub struct Presence {
    stop: Arc<AtomicBool>,
}

impl Drop for Presence {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts showing the game in Discord. `data_dir` is where the game's saves are.
pub fn start(data_dir: PathBuf) -> Presence {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || run(&data_dir, &flag));
    Presence { stop }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The mission of the newest save, without the autosave mark.
fn mission(data_dir: &std::path::Path) -> Option<String> {
    let newest = crate::saves::slots(data_dir).into_iter().max_by_key(|s| s.saved)?;
    let name = newest.mission.trim_start_matches("(Autosave)").trim().to_owned();
    (name.chars().count() >= 2).then(|| name.chars().take(120).collect())
}

/// The card: the mission (if a save has one) and the time since `started`.
pub fn activity(mission: Option<&str>, started: u64) -> Value {
    let mut activity = json!({
        "timestamps": { "start": started },
        "assets": { "large_image": IMAGE, "large_text": "Hotwire" },
    });
    if let Some(mission) = mission {
        activity["details"] = json!(mission);
    }
    activity
}

/// One message on Discord's pipe: opcode, length (both little-endian u32), JSON.
pub fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

fn send(pipe: &mut File, op: u32, body: &Value) -> std::io::Result<()> {
    pipe.write_all(&frame(op, body))?;
    // Discord answers each message; read it so the pipe never fills.
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let mut rest = vec![0u8; len.min(1 << 20)];
    pipe.read_exact(&mut rest)
}

fn connect() -> Option<File> {
    (0..10).find_map(|n| {
        let mut pipe = OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;
        send(&mut pipe, 0, &json!({ "v": 1, "client_id": CLIENT_ID })).ok()?;
        Some(pipe)
    })
}

fn set(pipe: &mut File, activity: Value) -> std::io::Result<()> {
    let body = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": format!("hotwire-{}", now()),
    });
    send(pipe, 1, &body)
}

fn run(data_dir: &std::path::Path, stop: &AtomicBool) {
    let started = now();
    let mut pipe: Option<File> = None;
    let mut shown: Option<Option<String>> = None;
    while !stop.load(Ordering::Relaxed) {
        if pipe.is_none() {
            pipe = connect();
            shown = None;
        }
        if let Some(p) = pipe.as_mut() {
            let current = mission(data_dir);
            if shown.as_ref() != Some(&current) {
                if set(p, activity(current.as_deref(), started)).is_ok() {
                    shown = Some(current);
                } else {
                    pipe = None;
                }
            }
        }
        // Wait, looking at the stop flag every second.
        for _ in 0..EVERY.as_secs() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    if let Some(p) = pipe.as_mut() {
        let _ = set(p, Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_has_the_mission_and_the_time() {
        let a = activity(Some("Dealer's Choice"), 1_798_200_000);
        assert_eq!(a["details"], "Dealer's Choice");
        assert_eq!(a["timestamps"]["start"], 1_798_200_000u64);
        assert_eq!(a["assets"]["large_image"], "hotwire");
        assert!(activity(None, 1).get("details").is_none());
    }

    #[test]
    fn a_frame_is_opcode_length_json() {
        let f = frame(1, &json!({ "a": 1 }));
        assert_eq!(&f[..4], &1u32.to_le_bytes());
        assert_eq!(&f[4..8], &7u32.to_le_bytes());
        assert_eq!(&f[8..], br#"{"a":1}"#);
    }
}
