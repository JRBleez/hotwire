//! Hotwire: the Controls page's Advanced list: every control the game has, one by one, and
//! `hotwire-actions.ini` beside the key file, where a player's own keys for them are kept.
//!
//! The list and its rules are the engine's own (`hotwire_keymap.rs`), so the page shows what the
//! engine does. The engine reads the file when the game starts.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::controls::{
    ensure_controls_file,
    table::{self, keymap},
    write,
};

#[derive(Serialize)]
pub struct GroupInfo {
    pub id: &'static str,
    pub title: &'static str,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ControlInfo {
    /// The game's name for it, without `INPUT_`.
    pub control: &'static str,
    /// That name in plain words.
    pub name: String,
    /// The kind of action it is.
    pub label: &'static str,
    /// Where its default key comes from, in words.
    pub basis: &'static str,
    pub group: &'static str,
    /// The keys it has now, with the saved files.
    pub keys: Vec<String>,
    /// `own`, `linked`, `default`, `button` or `stick` (`keymap::How`).
    pub how: &'static str,
    /// The key it has without a line of the player's.
    pub default: Vec<String>,
    /// The action on the Keys page it follows.
    pub link: Option<&'static str>,
    /// The player's action that uses its default key instead.
    pub taken_by: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedPayload {
    pub path: PathBuf,
    pub groups: Vec<GroupInfo>,
    pub controls: Vec<ControlInfo>,
}

fn read(path: &Path) -> Result<String> {
    if !path.is_file() {
        return Ok(String::new());
    }
    fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))
}

/// Every control with its key, for the key file at `controls`.
pub fn load(controls: &Path) -> Result<AdvancedPayload> {
    ensure_controls_file(controls)?;
    let path = controls.with_file_name(keymap::FILE_NAME);
    let own = keymap::read_own(&read(&path)?);
    let text = if controls.is_file() { read(controls)? } else { table::default_text() };
    let keys = table::parse(&text);
    let none = keymap::Own::new();
    let list = keymap::ROWS
        .iter()
        .filter(|r| r.group != keymap::Group::Unused || own.contains_key(r.control))
        .map(|r| {
            let now = keymap::resolve(r, &keys, &own);
            let without = keymap::resolve(r, &keys, &none);
            ControlInfo {
                control: r.control,
                name: r.name(),
                label: r.label,
                basis: r.basis.words(),
                group: r.group.id(),
                keys: now.keys,
                how: now.how.id(),
                default: without.keys,
                link: r.link.split_once('.').and_then(|(section, id)| {
                    table::action(table::Section::from_id(section)?, id).map(|a| a.label)
                }),
                taken_by: now.taken_by,
            }
        })
        .collect::<Vec<_>>();
    let groups = keymap::Group::ALL
        .into_iter()
        .filter(|g| list.iter().any(|c| c.group == g.id()))
        .map(|g| GroupInfo { id: g.id(), title: g.title() })
        .collect();
    Ok(AdvancedPayload { path, groups, controls: list })
}

/// Writes changed controls: their keys (none: no key), or `None` for the default again.
pub fn save(controls: &Path, changes: &BTreeMap<String, Option<Vec<String>>>) -> Result<AdvancedPayload> {
    ensure_controls_file(controls)?;
    let path = controls.with_file_name(keymap::FILE_NAME);
    let old = read(&path)?;
    let mut text = old.clone();
    for (control, list) in changes {
        let names = match list {
            None => None,
            Some(list) => {
                let mut names = Vec::new();
                for k in list {
                    let Some(name) = table::canonical_key(k) else { bail!("The engine doesn't know the key {k}") };
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                Some(names)
            }
        };
        text = keymap::write_own(&text, control, names.as_deref()).map_err(anyhow::Error::msg)?;
    }
    if text != old {
        write(&path, &text)?;
    }
    load(controls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(p: &'a AdvancedPayload, control: &str) -> &'a ControlInfo {
        p.controls.iter().find(|c| c.control == control).unwrap()
    }

    #[test]
    fn lists_every_used_control_by_situation() {
        let temp = tempfile::tempdir().unwrap();
        let p = load(&temp.path().join(table::FILE_NAME)).unwrap();
        assert!(p.controls.len() > 650, "{}", p.controls.len());
        assert!(p.groups.iter().all(|g| g.id != "unused"));
        assert!(p.controls.iter().all(|c| p.groups.iter().any(|g| g.id == c.group)));
        let detonate = find(&p, "DETONATE");
        assert_eq!((detonate.how, detonate.keys.as_slice()), ("linked", ["G".to_owned()].as_slice()));
        assert_eq!(detonate.link, Some("Quick throw / detonate"));
        assert_eq!(find(&p, "ACCURATE_AIM").keys, ["Mouse3"]);
    }

    #[test]
    fn saves_one_control_and_puts_it_back() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(table::FILE_NAME);
        let own = temp.path().join(keymap::FILE_NAME);
        fs::write(&own, "# mine\r\nINPUT_VEH_ROOF = N\r\n").unwrap();
        let change = |v: Option<Vec<String>>| BTreeMap::from([("ACCURATE_AIM".to_owned(), v)]);
        let p = save(&file, &change(Some(vec!["x".to_owned()]))).unwrap();
        let aim = find(&p, "ACCURATE_AIM");
        assert_eq!((aim.how, aim.keys.as_slice(), aim.default.as_slice()), ("own", ["X".to_owned()].as_slice(), ["Mouse3".to_owned()].as_slice()));
        assert_eq!(fs::read_to_string(&own).unwrap(), "# mine\r\nINPUT_VEH_ROOF = N\r\nINPUT_ACCURATE_AIM = X\r\n");
        assert!(own.with_extension("ini.bak").is_file());
        assert_eq!(find(&save(&file, &change(Some(vec![]))).unwrap(), "ACCURATE_AIM").how, "own");
        assert_eq!(find(&save(&file, &change(None)).unwrap(), "ACCURATE_AIM").how, "default");
        assert_eq!(fs::read_to_string(&own).unwrap(), "# mine\r\nINPUT_VEH_ROOF = N\r\n");
        assert!(!file.exists(), "the key file isn't touched");
    }

    #[test]
    fn refuses_unknown_keys_and_controls() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(table::FILE_NAME);
        let one = |c: &str, k: &str| BTreeMap::from([(c.to_owned(), Some(vec![k.to_owned()]))]);
        assert!(save(&file, &one("ACCURATE_AIM", "Banana")).is_err());
        assert!(save(&file, &one("FLY_TO_THE_MOON", "X")).is_err());
        assert!(!temp.path().join(keymap::FILE_NAME).exists());
    }
}
