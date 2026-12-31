//! Hotwire: the engine's own key file, `hotwire-controls.ini`: separate keys for
//! each situation (on foot, driving, flying, menus & map, everywhere).
//!
//! The list of actions is the engine's own (`hotwire_controls.rs`, compiled here
//! too), so the Controls page always matches what the engine reads. Edits keep
//! comments and lines Hotwire doesn't know. The engine reloads the file while the
//! game runs.
//!
//! This never touches VODKA's `bindings.ini` (another format; see `bindings.rs`).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

#[path = "../../../engine/crates/larp-hle/src/modules/gameinput/hotwire_controls.rs"]
pub(crate) mod table;

pub use table::FILE_NAME;
use table::{Out, Section};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionInfo {
    /// `section.id`, e.g. `driving.gas`.
    pub key: String,
    pub section: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub about: &'static str,
    pub default: Vec<String>,
    pub single: bool,
    /// The controller input it presses, by VODKA's name (`A`, `MoveUp`, `Horn`...).
    pub pad: &'static str,
}

/// One interfering key, for the Controls editor (`table::Issue`).
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IssueInfo {
    /// `clash`, `shadowed` or `reserved`.
    pub kind: &'static str,
    /// The situation it happens in (`foot`, `driving`...).
    pub section: &'static str,
    pub key: String,
    /// The actions involved, `section.id`, the one that wins first.
    pub actions: Vec<String>,
    pub note: String,
}

fn issues_of(controls: &table::Controls) -> Vec<IssueInfo> {
    controls
        .interference()
        .into_iter()
        .map(|i| IssueInfo {
            kind: i.kind.id(),
            section: i.section.id(),
            key: i.key,
            actions: i.actions.iter().map(|(s, id)| format!("{}.{id}", s.id())).collect(),
            note: i.note,
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlsPayload {
    pub path: PathBuf,
    pub exists: bool,
    pub sections: Vec<SectionInfo>,
    pub actions: Vec<ActionInfo>,
    /// Every action's keys by `section.id` (defaults where the file has none).
    pub keys: BTreeMap<String, Vec<String>>,
    /// Every setting's value (defaults where the file has none).
    pub settings: BTreeMap<String, String>,
    /// Lines in the file Hotwire doesn't know.
    pub ignored: Vec<String>,
    /// Keys that interfere, as saved.
    pub issues: Vec<IssueInfo>,
}

pub(crate) fn ensure_controls_file(path: &Path) -> Result<()> {
    ensure!(
        path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FILE_NAME)),
        "Hotwire's keys are in a file called {FILE_NAME}"
    );
    Ok(())
}

fn split_key(key: &str) -> Result<(Section, &str)> {
    let (section, id) = key.split_once('.').with_context(|| format!("Not an action: {key}"))?;
    let section = Section::from_id(section).with_context(|| format!("No situation called {section}"))?;
    ensure!(table::action(section, id).is_some(), "{} has no action called {id}", section.title());
    Ok((section, id))
}

fn payload(path: &Path, exists: bool, text: &str) -> ControlsPayload {
    let controls = table::parse(text);
    let mut keys = BTreeMap::new();
    let actions = table::ACTIONS
        .iter()
        .map(|a| {
            let key = format!("{}.{}", a.section.id(), a.id);
            keys.insert(key.clone(), controls.keys(a.section, a.id).to_vec());
            ActionInfo {
                key,
                section: a.section.id(),
                label: a.label,
                short: a.short,
                about: a.about,
                default: table::split_keys(a.default),
                single: a.single,
                pad: match a.out {
                    Out::Pad(name) => name,
                    Out::MouseOr { mouse, .. } => mouse,
                },
            }
        })
        .collect();
    let settings = table::SETTINGS
        .iter()
        .map(|(name, _)| ((*name).to_owned(), controls.setting(name).unwrap_or_default().to_owned()))
        .collect();
    ControlsPayload {
        path: path.to_owned(),
        exists,
        sections: Section::ALL
            .into_iter()
            .map(|s| SectionInfo { id: s.id(), title: s.title(), about: s.about() })
            .collect(),
        actions,
        keys,
        settings,
        issues: issues_of(&controls),
        ignored: controls.ignored,
    }
}

/// The file's keys, or the defaults when there is no file yet.
pub fn load(path: &Path) -> Result<ControlsPayload> {
    ensure_controls_file(path)?;
    if !path.is_file() {
        return Ok(payload(path, false, &table::default_text()));
    }
    let text = fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?;
    Ok(payload(path, true, &text))
}

/// Writes Hotwire's default file if there is none yet (the engine reads it at start).
pub fn ensure_file(path: &Path) -> Result<()> {
    ensure_controls_file(path)?;
    if !path.is_file() {
        write(path, &table::default_text())?;
    }
    Ok(())
}

/// A setting value the engine accepts.
fn check_setting(name: &str, value: &str) -> Result<()> {
    let v = value.trim();
    let ok = match name {
        "AimSensitivity" | "Sensitivity" | "MouseFlightSensitivity" => v.parse::<f32>().is_ok_and(|n| n.is_finite() && n > 0.0),
        "Prompts" => matches!(v, "auto" | "keys" | "xbox" | "playstation"),
        "VehicleAutoCenter" => matches!(v, "auto" | "on" | "off"),
        "SprintMode" => matches!(v, "tap" | "holda" | "click" | "hold"),
        _ => matches!(v, "0" | "1"),
    };
    ensure!(ok, "{name} can't be {value}");
    Ok(())
}

/// The copy of the file as it was before Hotwire's last write (`hotwire-controls.ini.bak`).
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("ini.bak")
}

pub(crate) fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).ok();
    }
    // Keep the previous version, so no save or reset can lose your keys for good.
    if path.is_file() && fs::read_to_string(path).is_ok_and(|old| old != text) {
        fs::copy(path, backup_path(path)).with_context(|| format!("Backing up {}", path.display()))?;
    }
    let temp = path.with_extension("ini.hotwire-tmp");
    fs::write(&temp, text).with_context(|| format!("Writing {}", temp.display()))?;
    fs::rename(&temp, path).with_context(|| format!("Saving {}", path.display()))
}

/// Writes changed actions (`section.id` -> keys) and settings into the file,
/// starting from the defaults if there is none yet.
pub fn save(
    path: &Path,
    keys: &BTreeMap<String, Vec<String>>,
    settings: &BTreeMap<String, String>,
) -> Result<ControlsPayload> {
    ensure_controls_file(path)?;
    let mut text = if path.is_file() {
        fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?
    } else {
        table::default_text()
    };
    text = apply_keys(text, keys)?;
    for (name, value) in settings {
        let (canonical, _) = table::SETTINGS
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .with_context(|| format!("Not a setting: {name}"))?;
        check_setting(canonical, value)?;
        ensure!(!value.contains(['\n', '\r']), "A setting can't span lines");
        text = table::set_setting(&text, canonical, value).map_err(anyhow::Error::msg)?;
    }
    write(path, &text)?;
    load(path)
}

/// `keys` (`section.id` -> keys) written into the file's text.
fn apply_keys(mut text: String, keys: &BTreeMap<String, Vec<String>>) -> Result<String> {
    for (key, list) in keys {
        let (section, id) = split_key(key)?;
        let mut names = Vec::new();
        for k in list {
            let Some(name) = table::canonical_key(k) else { bail!("The engine doesn't know the key {k}") };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        text = table::set_keys(&text, section, id, &names).map_err(anyhow::Error::msg)?;
    }
    Ok(text)
}

/// The interfering keys the file would have with `keys` changed (not saved).
pub fn check(path: &Path, keys: &BTreeMap<String, Vec<String>>) -> Result<Vec<IssueInfo>> {
    ensure_controls_file(path)?;
    let text = if path.is_file() {
        fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?
    } else {
        table::default_text()
    };
    Ok(issues_of(&table::parse(&apply_keys(text, keys)?)))
}

/// Every key back to Hotwire's defaults; the mouse settings stay.
pub fn reset_keys(path: &Path) -> Result<ControlsPayload> {
    ensure_controls_file(path)?;
    let mut text = table::default_text();
    if path.is_file() {
        let old = table::parse(&fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?);
        for (name, _) in table::SETTINGS {
            if let Some(value) = old.setting(name) {
                text = table::set_setting(&text, name, value).map_err(anyhow::Error::msg)?;
            }
        }
    }
    write(path, &text)?;
    load(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reads_as_the_defaults_with_every_situation() {
        let temp = tempfile::tempdir().unwrap();
        let payload = load(&temp.path().join(FILE_NAME)).unwrap();
        assert!(!payload.exists);
        assert_eq!(payload.sections.len(), Section::ALL.len());
        assert_eq!(payload.keys["swimming.up"], ["Space"]);
        assert_eq!(payload.keys["wheel.select"], ["E"]);
        assert_eq!(payload.keys["foot.sprint"], ["Shift"]);
        assert_eq!(payload.keys["driving.gas"], ["W"]);
        assert_eq!(payload.settings["AimSensitivity"], "0.0015");
        assert!(payload.actions.iter().any(|a| a.key == "driving.horn" && a.single && a.pad == "Horn"));
    }

    #[test]
    fn save_writes_one_situation_and_keeps_the_rest() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(FILE_NAME);
        ensure_file(&file).unwrap();
        fs::write(&file, format!("# mine\r\n{}", fs::read_to_string(&file).unwrap().replace('\n', "\r\n"))).unwrap();
        let mut keys = BTreeMap::new();
        keys.insert("driving.gas".to_owned(), vec!["up".to_owned(), "mouse1".to_owned()]);
        keys.insert("driving.horn".to_owned(), vec!["n".to_owned()]);
        let mut settings = BTreeMap::new();
        settings.insert("invertY".to_owned(), "1".to_owned());
        let payload = save(&file, &keys, &settings).unwrap();
        assert_eq!(payload.keys["driving.gas"], ["Up", "Mouse1"]);
        assert_eq!(payload.keys["foot.walk_forward"], ["W"]);
        assert_eq!(payload.keys["driving.horn"], ["N"]);
        assert_eq!(payload.settings["InvertY"], "1");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# mine\r\n"));
        assert!(text.contains("gas = Up, Mouse1\r\n"));
    }

    #[test]
    fn refuses_unknown_keys_settings_actions_and_other_files() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(FILE_NAME);
        let one = |k: &str, v: &str| BTreeMap::from([(k.to_owned(), vec![v.to_owned()])]);
        assert!(save(&file, &one("foot.jump", "Banana"), &BTreeMap::new()).is_err());
        assert!(save(&file, &one("foot.fly", "W"), &BTreeMap::new()).is_err());
        assert!(save(&file, &BTreeMap::new(), &BTreeMap::from([("Prompts".to_owned(), "maybe".to_owned())])).is_err());
        assert!(load(Path::new("C:/Game/bindings.ini")).is_err());
        assert!(!file.exists(), "nothing written by a refused save");
    }

    #[test]
    fn every_write_keeps_the_previous_file_as_a_backup() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(FILE_NAME);
        let one = |v: &str| BTreeMap::from([("foot.jump".to_owned(), vec![v.to_owned()])]);
        save(&file, &one("J"), &BTreeMap::new()).unwrap();
        assert!(!backup_path(&file).exists(), "nothing to back up the first time");
        save(&file, &one("K"), &BTreeMap::new()).unwrap();
        assert!(fs::read_to_string(backup_path(&file)).unwrap().contains("jump = J"));
        reset_keys(&file).unwrap();
        assert!(fs::read_to_string(backup_path(&file)).unwrap().contains("jump = K"));
        // Starting the game never touches an existing file.
        let before = fs::read_to_string(&file).unwrap();
        ensure_file(&file).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn reset_keeps_the_mouse_settings() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(FILE_NAME);
        let keys = BTreeMap::from([("foot.jump".to_owned(), vec!["J".to_owned()])]);
        let settings = BTreeMap::from([("AimSensitivity".to_owned(), "0.003".to_owned())]);
        save(&file, &keys, &settings).unwrap();
        let payload = reset_keys(&file).unwrap();
        assert_eq!(payload.keys["foot.jump"], ["Space"]);
        assert_eq!(payload.settings["AimSensitivity"], "0.003");
    }
}
