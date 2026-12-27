//! Hotwire: key layouts. Stock ones to start from (Hotwire's own, GTA V Classic, GTA V / FiveM, G502)
//! and the player's own, saved by name in `hotwire-layouts/` beside `hotwire-controls.ini`.
//!
//! A layout is keys only: applying one keeps the mouse settings in `[Settings]`. Nothing
//! here writes `hotwire-controls.ini` except [`apply`], which the player asks for; before it
//! does, keys that aren't saved anywhere are saved (as "My layout" the first time, then
//! "Before switching"), and the controls file's own `.bak` keeps the previous version too.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::controls::{self, ControlsPayload, table};

/// The folder beside the controls file.
pub const DIR_NAME: &str = "hotwire-layouts";
/// What the player's own keys are saved as the first time.
pub const FIRST_SAVE: &str = "My layout";
/// What keys that aren't saved anywhere are saved as before another layout replaces them.
pub const BEFORE: &str = "Before switching";

/// A layout that comes with Hotwire: Hotwire's defaults with these keys changed.
pub struct Stock {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Applied in order on top of the defaults: `(section.id, keys)`.
    pub keys: &'static [&'static [(&'static str, &'static str)]],
}

/// GTA V's PC keys, with GTA VI's new actions where V had spare keys.
const CLASSIC: &[(&str, &str)] = &[
    ("foot.cover", "Q"),
    ("foot.focus", "CapsLock"),
    ("everywhere.pause", "Esc, P"),
    ("everywhere.camera", "M"),
    ("everywhere.quick_nav", "Z"),
    ("menus.confirm", "Enter"),
    ("menus.tab_left", "Q"),
    ("menus.tab_right", "E"),
    ("menus.up", "W, Up"),
    ("menus.down", "S, Down"),
    ("menus.left", "A, Left"),
    ("menus.right", "D, Right"),
    ("shops.select", "Enter"),
    ("shops.back", "Backspace, Esc"),
    ("shops.tab_left", "Left"),
    ("shops.tab_right", "Right"),
    ("shops.up", "W, Up"),
    ("shops.down", "S, Down"),
    ("shops.left", "A"),
    ("shops.right", "D"),
    ("shops.option_x", "X"),
    ("shops.option_y", "F"),
    ("shops.trigger_left", "PageDown"),
    ("shops.trigger_right", "PageUp"),
];

/// GTA V's PC keys as FiveM players know them, on top of GTA V Classic: the horn on E (it
/// takes over Interact while driving, as in V), V's lean keys on the number pad too, V's
/// aircraft keys (number pad pitch and roll, Space to fire), the phone on the middle mouse
/// button too, and look behind on C alone. FiveM uses V's PC controls; its own extra keys
/// open server menus GTA VI doesn't have.
const FIVEM: &[(&str, &str)] = &[
    ("driving.horn", "E"),
    ("driving.lean_forward", "Shift, Num8"),
    ("driving.lean_back", "Ctrl, Num5"),
    ("flying.pitch_down", "Num8"),
    ("flying.pitch_up", "Num5"),
    ("flying.roll_left", "Num4"),
    ("flying.roll_right", "Num6"),
    ("flying.fire", "Space"),
    ("everywhere.phone", "Up, Mouse3"),
    ("everywhere.look_behind", "C"),
];

/// GTA V Classic plus a Logitech G502's extra buttons, set in G Hub to send these keys:
/// G6 (thumb) 5, G4 (side back) 6, G5 (side front) 7, G7 / G8 (beside left click) 8 / 9,
/// G9 (behind the wheel) Esc.
const G502: &[(&str, &str)] = &[
    ("foot.focus", "CapsLock, 5"),
    ("foot.cover", "Q, 6"),
    ("foot.quick_throw", "7"),
    ("driving.horn", "5"),
    ("driving.vehicle_menu", "Q, 6"),
    ("driving.headlights", "7"),
    ("flying.landing_gear", "5"),
    ("everywhere.phone", "Up, 8"),
    ("everywhere.camera", "M, 9"),
];

pub const STOCK: &[Stock] = &[
    Stock {
        id: "hotwire",
        name: "Hotwire",
        about: "Hotwire's own defaults.",
        keys: &[],
    },
    Stock {
        id: "gta5",
        name: "GTA V Classic",
        about: "GTA V's PC keys, with GTA VI's new actions where V had spare keys: Focus on CapsLock, \
                quick navigation on Z, swap shoulder on X, map on M, Q / E for menu tabs.",
        keys: &[CLASSIC],
    },
    Stock {
        id: "fivem",
        name: "GTA V / FiveM",
        about: "GTA V's PC keys, as on FiveM, as closely as GTA VI allows: E for the horn in vehicles (and Interact on foot), \
                Shift / Ctrl or Num 8 / Num 5 to lean, aircraft on the number pad with Space to fire, Q cover, CapsLock Focus, \
                the phone on Up or the middle mouse button, map on M, quick navigation on Z.",
        keys: &[CLASSIC, FIVEM],
    },
    Stock {
        id: "g502",
        name: "GTA V Classic + G502",
        about: "GTA V Classic, plus every button on a Logitech G502 (set in G Hub): G6 thumb 5 Focus / horn, \
                G4 6 cover / radio, G5 7 quick throw / headlights, G7 8 phone, G8 9 map, G9 Esc pause.",
        keys: &[CLASSIC, G502],
    },
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutsPayload {
    pub folder: PathBuf,
    pub stock: Vec<StockInfo>,
    /// The player's saved layouts, by name.
    pub saved: Vec<String>,
    /// The layout the controls file's keys match: `stock:<id>` or `saved:<name>`.
    pub current: Option<String>,
}

/// The layouts folder for a controls file.
pub fn folder(controls: &Path) -> PathBuf {
    controls.parent().map(|d| d.join(DIR_NAME)).unwrap_or_else(|| PathBuf::from(DIR_NAME))
}

/// A name the player can give a layout: letters, digits, spaces, `-` and `_`.
fn check_name(name: &str) -> Result<String> {
    let name = name.trim();
    ensure!(!name.is_empty(), "Give the layout a name");
    ensure!(name.chars().count() <= 40, "Keep the name to 40 characters");
    ensure!(
        name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')),
        "Use letters, numbers, spaces, - and _ in the name"
    );
    Ok(name.to_owned())
}

fn saved_path(controls: &Path, name: &str) -> PathBuf {
    folder(controls).join(format!("{name}.ini"))
}

/// A stock layout's file: Hotwire's defaults with its keys set.
pub fn stock_text(stock: &Stock) -> Result<String> {
    let mut text = table::default_text();
    for set in stock.keys {
        for (key, keys) in *set {
            let (section, id) = key.split_once('.').context("a stock key without a situation")?;
            let section = table::Section::from_id(section).context("a stock key's situation")?;
            text = table::set_keys(&text, section, id, &table::split_keys(keys)).map_err(anyhow::Error::msg)?;
        }
    }
    Ok(text)
}

/// Every action's keys, the same way for two files that bind the same keys.
fn keys_of(text: &str) -> BTreeMap<(&'static str, &'static str), Vec<String>> {
    let parsed = table::parse(text);
    table::ACTIONS
        .iter()
        .map(|a| {
            let mut keys: Vec<String> = parsed
                .keys(a.section, a.id)
                .iter()
                .map(|k| table::canonical_key(k).unwrap_or_else(|| k.trim().to_ascii_uppercase()))
                .collect();
            keys.sort();
            keys.dedup();
            ((a.section.id(), a.id), keys)
        })
        .collect()
}

fn saved_names(controls: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder(controls))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) && path.is_file())
                .then(|| path.file_stem()?.to_str().map(str::to_owned))
                .flatten()
        })
        .filter(|n| check_name(n).is_ok())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// The layout `text`'s keys match, if any (stock first).
fn matching(controls: &Path, text: &str) -> Option<String> {
    let keys = keys_of(text);
    for stock in STOCK {
        if stock_text(stock).is_ok_and(|t| keys_of(&t) == keys) {
            return Some(format!("stock:{}", stock.id));
        }
    }
    saved_names(controls).into_iter().find_map(|name| {
        let saved = fs::read_to_string(saved_path(controls, &name)).ok()?;
        (keys_of(&saved) == keys).then(|| format!("saved:{name}"))
    })
}

fn save_text(controls: &Path, name: &str, text: &str) -> Result<()> {
    let dir = folder(controls);
    fs::create_dir_all(&dir).with_context(|| format!("Making {}", dir.display()))?;
    let path = saved_path(controls, name);
    let temp = path.with_extension("ini.hotwire-tmp");
    fs::write(&temp, text).with_context(|| format!("Writing {}", temp.display()))?;
    fs::rename(&temp, &path).with_context(|| format!("Saving {}", path.display()))
}

/// Saves the controls file's keys if no stock or saved layout has them: as "My layout"
/// while there's none by that name, else as "Before switching". Returns the name used.
fn keep_unsaved(controls: &Path) -> Result<Option<String>> {
    if !controls.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(controls).with_context(|| format!("Reading {}", controls.display()))?;
    if matching(controls, &text).is_some() {
        return Ok(None);
    }
    let name = if saved_path(controls, FIRST_SAVE).is_file() { BEFORE } else { FIRST_SAVE };
    save_text(controls, name, &text)?;
    Ok(Some(name.to_owned()))
}

/// The layouts. The first time, the player's own keys are saved as "My layout" (unless
/// they are a stock layout's), so there's always a way back to them.
pub fn list(controls: &Path) -> Result<LayoutsPayload> {
    controls::ensure_controls_file(controls)?;
    if !folder(controls).is_dir() {
        keep_unsaved(controls)?;
    }
    let current = match fs::read_to_string(controls) {
        Ok(text) => matching(controls, &text),
        Err(_) => Some("stock:hotwire".to_owned()),
    };
    Ok(LayoutsPayload {
        folder: folder(controls),
        stock: STOCK.iter().map(|s| StockInfo { id: s.id, name: s.name, about: s.about }).collect(),
        saved: saved_names(controls),
        current,
    })
}

/// Saves the controls file's keys (and settings, though applying keeps the current ones) as `name`.
pub fn save(controls: &Path, name: &str) -> Result<LayoutsPayload> {
    controls::ensure_controls_file(controls)?;
    let name = check_name(name)?;
    let text = if controls.is_file() {
        fs::read_to_string(controls).with_context(|| format!("Reading {}", controls.display()))?
    } else {
        table::default_text()
    };
    save_text(controls, &name, &text)?;
    list(controls)
}

/// Removes a saved layout.
pub fn delete(controls: &Path, name: &str) -> Result<LayoutsPayload> {
    controls::ensure_controls_file(controls)?;
    let name = check_name(name)?;
    let path = saved_path(controls, &name);
    ensure!(path.is_file(), "There's no saved layout called {name}");
    fs::remove_file(&path).with_context(|| format!("Removing {}", path.display()))?;
    list(controls)
}

/// Puts layout `which` (`stock:<id>` or `saved:<name>`) in the controls file, keeping its
/// mouse settings. Keys not saved anywhere are saved first.
pub fn apply(controls: &Path, which: &str) -> Result<(ControlsPayload, Option<String>)> {
    controls::ensure_controls_file(controls)?;
    let mut text = match which.split_once(':') {
        Some(("stock", id)) => stock_text(STOCK.iter().find(|s| s.id == id).context("No such layout")?)?,
        Some(("saved", name)) => {
            let name = check_name(name)?;
            fs::read_to_string(saved_path(controls, &name)).with_context(|| format!("Reading the layout {name}"))?
        }
        _ => bail!("No such layout: {which}"),
    };
    ensure!(table::is_hotwire(&text), "That layout isn't a Hotwire key file");
    let kept = keep_unsaved(controls)?;
    if controls.is_file() {
        let old = table::parse(&fs::read_to_string(controls).with_context(|| format!("Reading {}", controls.display()))?);
        for (name, _) in table::SETTINGS {
            if let Some(value) = old.setting(name) {
                text = table::set_setting(&text, name, value).map_err(anyhow::Error::msg)?;
            }
        }
    }
    controls::write(controls, &text)?;
    Ok((controls::load(controls)?, kept))
}

#[cfg(test)]
mod tests {
    use super::*;
    use table::Section;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hotwire-layouts-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join(controls::FILE_NAME)
    }

    /// Situations that read the Everywhere keys alongside their own (menus, shops and the
    /// weapon wheel take over any key they set, so they may reuse one).
    fn reads_everywhere(s: Section) -> bool {
        matches!(s, Section::OnFoot | Section::Driving | Section::Flying)
    }

    #[test]
    fn no_stock_layout_puts_two_actions_on_one_key() {
        // The one shared key on purpose: crouch and dive (you can't crouch while swimming).
        // And in GTA V / FiveM, V's horn on E, which takes over Interact (Everywhere) while
        // driving, as in V.
        let allowed = |s: Section, ids: &[&str]| {
            (s == Section::OnFoot && ids == ["crouch", "dive"]) || (s == Section::Driving && ids == ["horn", "interact"])
        };
        for stock in STOCK {
            let parsed = table::parse(&stock_text(stock).unwrap());
            for section in Section::ALL {
                let mut by_key: BTreeMap<String, Vec<&str>> = BTreeMap::new();
                for a in table::ACTIONS.iter().filter(|a| {
                    a.section == section || (reads_everywhere(section) && a.section == Section::Everywhere)
                }) {
                    for k in parsed.keys(a.section, a.id) {
                        by_key.entry(table::canonical_key(k).unwrap()).or_default().push(a.id);
                    }
                }
                for (key, ids) in by_key {
                    assert!(
                        ids.len() == 1 || allowed(section, &ids),
                        "{}: {key} is on {ids:?} in {}",
                        stock.name,
                        section.title()
                    );
                }
            }
        }
    }

    #[test]
    fn every_stock_key_is_one_the_engine_reads() {
        for stock in STOCK {
            for set in stock.keys {
                for (key, keys) in *set {
                    let (section, id) = key.split_once('.').unwrap();
                    let section = Section::from_id(section).unwrap();
                    let action = table::action(section, id).unwrap_or_else(|| panic!("{key} in {}", stock.name));
                    let list = table::split_keys(keys);
                    assert!(!action.single || list.len() <= 1, "{key} takes one key ({})", stock.name);
                    for k in list {
                        assert!(table::canonical_key(&k).is_some(), "{k} in {}", stock.name);
                    }
                }
            }
        }
    }

    #[test]
    fn classic_has_v_s_keys_and_the_g502_adds_its_buttons() {
        let stock = |id: &str| table::parse(&stock_text(STOCK.iter().find(|s| s.id == id).unwrap()).unwrap());
        let classic = stock("gta5");
        assert_eq!(classic.keys(Section::Everywhere, "quick_nav"), ["Z"]);
        assert_eq!(classic.keys(Section::Menus, "tab_left"), ["Q"]);
        assert_eq!(classic.keys(Section::OnFoot, "reload"), ["R"]);
        let fivem = stock("fivem");
        assert_eq!(fivem.keys(Section::Driving, "horn"), ["E"]);
        assert_eq!(fivem.keys(Section::Flying, "roll_left"), ["Num4"]);
        assert_eq!(fivem.keys(Section::Flying, "fire"), ["Space"]);
        assert_eq!(fivem.keys(Section::OnFoot, "cover"), ["Q"]);
        assert_eq!(fivem.keys(Section::Everywhere, "look_behind"), ["C"]);
        let g502 = stock("g502");
        assert_eq!(g502.keys(Section::OnFoot, "focus"), ["CapsLock", "5"]);
        assert_eq!(g502.keys(Section::Everywhere, "camera"), ["M", "9"]);
        assert_eq!(g502.keys(Section::Driving, "horn"), ["5"]);
    }

    #[test]
    fn the_players_keys_are_saved_before_anything_replaces_them() {
        let file = temp();
        let mut own = table::default_text();
        own = table::set_keys(&own, Section::OnFoot, "crouch", &["C".to_owned()]).unwrap();
        own = table::set_setting(&own, "InvertY", "1").unwrap();
        fs::write(&file, &own).unwrap();
        // Listing saves them as "My layout" the first time.
        let listed = list(&file).unwrap();
        assert_eq!(listed.saved, [FIRST_SAVE]);
        assert_eq!(listed.current.as_deref(), Some("saved:My layout"));
        // Applying a stock layout keeps the mouse settings and doesn't save again (they're saved).
        let (payload, kept) = apply(&file, "stock:gta5").unwrap();
        assert_eq!(kept, None);
        assert_eq!(payload.keys["foot.crouch"], ["Ctrl"]);
        assert_eq!(payload.settings["InvertY"], "1");
        assert_eq!(list(&file).unwrap().current.as_deref(), Some("stock:gta5"));
        // An edit that isn't saved anywhere is kept as "Before switching".
        let edited = table::set_keys(&fs::read_to_string(&file).unwrap(), Section::OnFoot, "jump", &["V".to_owned()]).unwrap();
        fs::write(&file, edited).unwrap();
        let (_, kept) = apply(&file, "saved:My layout").unwrap();
        assert_eq!(kept.as_deref(), Some(BEFORE));
        let back = fs::read_to_string(&file).unwrap();
        assert_eq!(table::parse(&back).keys(Section::OnFoot, "crouch"), ["C"]);
        assert_eq!(table::parse(&back).setting("InvertY"), Some("1"));
        // Saving by name, and removing.
        assert!(save(&file, "Race night").unwrap().saved.contains(&"Race night".to_owned()));
        assert!(save(&file, "../oops").is_err());
        assert!(!delete(&file, "Race night").unwrap().saved.contains(&"Race night".to_owned()));
        fs::remove_dir_all(file.parent().unwrap()).ok();
    }
}
