//! Hotwire: picture levels, sets of the game's own detail settings (settings.ini).
//!
//! - **Console** leaves every one at the game's own Series X value.
//! - **Sharp** raises only what costs video memory, not GPU time: texture streaming and the
//!   texture limits for people, props, vehicles and weapons, full-size decoration textures and
//!   the hair memory budget, plus anisotropic filtering. Sharper textures at the same frame rate.
//! - **Pro** is the PS5 Pro set VODKA's launcher carries (adapted there from recompdev/tequila
//!   v0.3.0 and larp-more-better v0.6.3, GPL-3.0): Sharp's textures and higher reflections,
//!   shadows, lighting, volumetrics, water and ray tracing, and no variable-rate shading.
//!   It costs GPU time.
//!
//! The settings apply in the running game, so a level can be compared in place.

use serde::Serialize;

use crate::settings::Values;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// The settings it sets; every other picture setting goes back to the game's own.
    pub settings: Vec<(&'static str, &'static str)>,
}

/// Sharp: video memory for detail, no extra GPU work.
const SHARP: &[(&str, &str)] = &[
    ("texture_streaming_quality", "high"),
    ("texture_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("vehicle_max_texture_quality", "ultra"),
    ("weapon_max_texture_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("hair_gpu_memory_budget", "high"),
    ("anisotropic_filtering", "on"),
];

/// Pro: the rest of the PS5 Pro set (VODKA's launcher, graphics-presets.ts `proDetail`).
const PRO_EXTRA: &[(&str, &str)] = &[
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "ultra"),
    ("full_reflections", "on"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("volumetrics_quality", "high"),
    ("water_quality", "high"),
    ("async_compute_enabled", "on"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_simulation_quality", "high"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
];

pub fn levels() -> Vec<Level> {
    vec![
        Level {
            id: "console",
            label: "Console",
            about: "The game's own Series X detail.",
            settings: Vec::new(),
        },
        Level {
            id: "sharp",
            label: "Sharp",
            about: "Sharper textures on people, cars, props and signs, at the same frame rate. Uses more video memory: for 12 GB cards and up.",
            settings: SHARP.to_vec(),
        },
        Level {
            id: "pro",
            label: "Pro",
            about: "Sharp, plus PS5 Pro reflections, shadows, lighting, fog and water. Costs some frame rate: for fast cards with 12 GB or more.",
            settings: SHARP.iter().chain(PRO_EXTRA).copied().collect(),
        },
    ]
}

/// Every setting a level can set.
pub fn keys() -> Vec<&'static str> {
    SHARP.iter().chain(PRO_EXTRA).map(|(k, _)| *k).collect()
}

fn value<'a>(values: &'a Values, key: &str) -> &'a str {
    values.get(key).map_or("default", String::as_str)
}

/// The level the settings are at, or None when they're a mix (set by hand).
pub fn current(values: &Values) -> Option<&'static str> {
    let all = keys();
    levels().into_iter().find(|level| {
        all.iter().all(|key| {
            let want = level.settings.iter().find(|(k, _)| k == key).map_or("default", |(_, v)| *v);
            let have = value(values, key);
            have == want || (want == "default" && have.is_empty())
        })
    })
    .map(|level| level.id)
}

/// The settings.ini changes that put `id` in place: its values, and the game's own for the rest.
pub fn changes(id: &str) -> Option<Values> {
    let level = levels().into_iter().find(|l| l.id == id)?;
    Some(
        keys()
            .into_iter()
            .map(|key| {
                let v = level.settings.iter().find(|(k, _)| *k == key).map_or("default", |(_, v)| *v);
                (key.to_owned(), v.to_owned())
            })
            .collect(),
    )
}

pub fn label(id: &str) -> &'static str {
    levels().into_iter().find(|l| l.id == id).map_or("Custom", |l| l.label)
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
