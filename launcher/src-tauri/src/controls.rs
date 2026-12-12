//! Hotwire: LarpCity's `controls.ini` (its keyboard and mouse keys), read and
//! written the way LarpCity's own F10 -> Controls page does: `key = value`
//! lines, comments and unknown keys kept, missing keys appended.
//!
//! This never touches VODKA's `bindings.ini` (another format; see `bindings.rs`).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

/// The Classic PC layout LarpCity's F10 -> Controls -> Classic PC writes.
pub const CLASSIC: &[(&str, &str)] = &[
    ("profile", "classic"),
    ("keyboard_driving", "1"),
    ("vehicle_auto_center", "auto"),
    ("enabled", "1"),
    ("move_up", "W"),
    ("move_down", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("walk", "G"),
    ("sprint", "SPACE"),
    ("jump", "B"),
    ("crouch", "SHIFT"),
    ("reload", "CTRL"),
    ("enter_vehicle", "F, E"),
    ("interact", "none"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q, MOUSE3"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("confirm", "ENTER"),
    ("cancel", "BACKSPACE"),
    ("view", "V, M"),
    ("menu", "ESC"),
    ("pause", "P"),
    ("map", "none"),
    ("dpad_up", "UP, T"),
    ("dpad_down", "DOWN"),
    ("dpad_left", "LEFT"),
    ("dpad_right", "RIGHT"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("handbrake", "SPACE"),
    ("right_stick_mouse", "ALT"),
    ("horn", "G"),
    ("radio_wheel", "Q"),
    ("headlights", "H"),
    ("left_stick_drag", "MOUSE4"),
    ("right_stick_drag", "R, MOUSE5"),
    ("flight_throttle_up", "W, NUMADD"),
    ("flight_throttle_down", "S, NUMSUBTRACT"),
    ("flight_yaw_left", "A, NUM7"),
    ("flight_yaw_right", "D, NUM9"),
    ("flight_pitch_down", "NUM8, I"),
    ("flight_pitch_up", "NUM5, K"),
    ("flight_roll_left", "NUM4, J"),
    ("flight_roll_right", "NUM6, L"),
    ("flight_fire", "SPACE, NUM0"),
    ("flight_gear", "G"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlsPayload {
    pub path: PathBuf,
    pub exists: bool,
    /// Every `key = value` in the file (or the Classic PC layout when there is no file yet).
    pub values: BTreeMap<String, String>,
}

fn ensure_controls_file(path: &Path) -> Result<()> {
    ensure!(
        path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("controls.ini")),
        "LarpCity's keys are in a file called controls.ini"
    );
    Ok(())
}

fn parse_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    let (key, rest) = trimmed.split_once('=')?;
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let value = rest.split([';', '#']).next().unwrap_or("").trim();
    Some((key.to_ascii_lowercase(), value.to_owned()))
}

pub fn load(path: &Path) -> Result<ControlsPayload> {
    ensure_controls_file(path)?;
    if !path.is_file() {
        return Ok(ControlsPayload {
            path: path.to_owned(),
            exists: false,
            values: CLASSIC.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        });
    }
    let text = fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?;
    let values = text.lines().filter_map(parse_line).collect();
    Ok(ControlsPayload { path: path.to_owned(), exists: true, values })
}

/// Writes `changes` into the file: each existing `key = value` line is replaced in
/// place (comments and every other line kept), keys the file lacks are appended.
/// A missing file starts as the Classic PC layout.
pub fn save(path: &Path, changes: &BTreeMap<String, String>) -> Result<ControlsPayload> {
    ensure_controls_file(path)?;
    for (key, value) in changes {
        ensure!(
            !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "Not a controls key: {key}"
        );
        ensure!(!value.contains(['\n', '\r']), "A key value cannot span lines");
    }
    let text = if path.is_file() {
        fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?
    } else {
        let mut start = String::from("# Mouse & Keyboard controls for larp (editable live via F10 -> Controls)\n");
        for (k, v) in CLASSIC {
            start.push_str(&format!("{k} = {v}\n"));
        }
        start
    };
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut left: BTreeMap<String, String> = changes
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
        .collect();
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some((key, _)) = parse_line(line)
            && let Some(value) = left.remove(&key)
        {
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            let original_key = line.trim_start().split('=').next().unwrap_or(&key).trim().to_owned();
            out.push(format!("{indent}{original_key} = {value}"));
            continue;
        }
        out.push(line.to_owned());
    }
    for (key, value) in left {
        out.push(format!("{key} = {value}"));
    }
    let mut body = out.join(newline);
    body.push_str(newline);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).ok();
    }
    let temp = path.with_extension("ini.hotwire-tmp");
    fs::write(&temp, body).with_context(|| format!("Writing {}", temp.display()))?;
    fs::rename(&temp, path).with_context(|| format!("Saving {}", path.display()))?;
    load(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_keeps_comments_and_appends_missing_keys() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("controls.ini");
        fs::write(&file, "# header\r\nprofile = classic\r\n; note\r\nsprint = SPACE ; space jumps\r\n").unwrap();
        let mut changes = BTreeMap::new();
        changes.insert("sprint".to_owned(), "SPACE, MOUSE4".to_owned());
        changes.insert("sensitivity".to_owned(), "1.25".to_owned());
        let payload = save(&file, &changes).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# header\r\n"));
        assert!(text.contains("; note\r\n"));
        assert!(text.contains("sprint = SPACE, MOUSE4\r\n"));
        assert!(text.contains("sensitivity = 1.25\r\n"));
        assert_eq!(payload.values["profile"], "classic");
    }

    #[test]
    fn refuses_other_files() {
        assert!(load(Path::new("C:/Game/bindings.ini")).is_err());
        assert!(save(Path::new("C:/Game/bindings.ini"), &BTreeMap::new()).is_err());
    }

    #[test]
    fn missing_file_reads_as_classic() {
        let temp = tempfile::tempdir().unwrap();
        let payload = load(&temp.path().join("controls.ini")).unwrap();
        assert!(!payload.exists);
        assert_eq!(payload.values["crouch"], "SHIFT");
    }
}
