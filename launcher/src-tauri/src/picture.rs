//! Hotwire: picture levels (Console, Sharp, Pro): the engine's own list
//! (engine/crates/larp-game/src/hotwire_picture.rs), so the launcher and F10 offer the same.

use serde::Serialize;

use crate::settings::Values;

#[allow(dead_code)]
#[path = "../../../engine/crates/larp-game/src/hotwire_picture.rs"]
mod shared;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// The settings it sets; every other picture setting goes back to the game's own.
    pub settings: Vec<(&'static str, &'static str)>,
}

pub fn levels() -> Vec<Level> {
    shared::LEVELS
        .iter()
        .map(|l| Level {
            id: l.id,
            label: l.label,
            about: l.about,
            settings: shared::keys().map(|k| (k, shared::value(l, k))).filter(|(_, v)| *v != "default").collect(),
        })
        .collect()
}

/// Every setting a level can set.
pub fn keys() -> Vec<&'static str> {
    shared::keys().collect()
}

/// The level the settings are at, or None when they're a mix (set by hand).
pub fn current(values: &Values) -> Option<&'static str> {
    shared::current(|key| values.get(key).map(String::as_str).filter(|v| !v.is_empty()).unwrap_or("default")).map(|l| l.id)
}

/// The settings.ini changes that put `id` in place: its values, and the game's own for the rest.
pub fn changes(id: &str) -> Option<Values> {
    let level = shared::LEVELS.iter().find(|l| l.id == id)?;
    Some(shared::keys().map(|k| (k.to_owned(), shared::value(level, k).to_owned())).collect())
}

pub fn label(id: &str) -> &'static str {
    shared::LEVELS.iter().find(|l| l.id == id).map_or("Custom", |l| l.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_found_from_their_settings_and_a_mix_is_custom() {
        assert_eq!(current(&Values::new()), Some("console"));
        let sharp = changes("sharp").unwrap();
        assert_eq!(current(&sharp), Some("sharp"));
        assert_eq!(current(&changes("pro").unwrap()), Some("pro"));
        let mut mixed = sharp.clone();
        mixed.insert("vrs_enabled".into(), "off".into());
        assert_eq!(current(&mixed), None);
        assert_eq!(changes("console").unwrap().values().filter(|v| *v != "default").count(), 0);
    }

    #[test]
    fn every_level_setting_is_one_the_engine_knows() {
        let known: std::collections::HashSet<_> = crate::settings::SETTINGS.iter().map(|d| d.key).collect();
        for key in keys() {
            assert!(known.contains(key), "{key} is not an engine setting");
        }
        for level in levels() {
            for (key, v) in &level.settings {
                let def = crate::settings::SETTINGS.iter().find(|d| d.key == *key).unwrap();
                assert!(def.choices.iter().any(|c| c.text == *v), "{key} has no choice {v}");
            }
        }
    }

    #[test]
    fn sharp_keeps_away_from_gpu_heavy_settings() {
        let sharp = changes("sharp").unwrap();
        for key in ["vrs_enabled", "reflection_quality", "directional_shadow_quality", "global_illumination_quality", "decal_quality", "pom_quality"] {
            assert_eq!(sharp[key], "default", "{key}");
        }
    }
}
