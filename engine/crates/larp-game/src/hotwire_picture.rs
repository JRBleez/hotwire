//! Hotwire: picture levels, sets of the title's own detail settings, shared by the F10 menu
//! (larp-hle `settings/menu/hotwire_picture.rs`) and the launcher (`picture.rs`, which includes
//! this file), so both offer the same levels.
//!
//! - **Console** leaves every one at the title's own Series X value.
//! - **Sharp** raises only what costs video memory, not GPU time: texture streaming and the
//!   texture limits for people, props, vehicles and weapons, full-size decoration textures and
//!   the hair memory budget, plus anisotropic filtering.
//! - **Pro** is the PS5 Pro set VODKA's launcher carries (adapted there from recompdev/tequila
//!   v0.3.0 and larp-more-better v0.6.3, GPL-3.0): Sharp, plus higher reflections, shadows,
//!   lighting, volumetrics, water and ray tracing, and no variable-rate shading. Costs GPU time.

/// One level: its id, name, description and the settings it sets. Every other picture
/// setting goes back to the title's own (`default`).
pub struct Level {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub sharp: bool,
    pub pro: bool,
}

/// Sharp: video memory for detail, no extra GPU work.
pub const SHARP: &[(&str, &str)] = &[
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
pub const PRO_EXTRA: &[(&str, &str)] = &[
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

pub const LEVELS: &[Level] = &[
    Level { id: "console", label: "Console", about: "The game's own Series X detail.", sharp: false, pro: false },
    Level {
        id: "sharp",
        label: "Sharp",
        about: "Sharper textures on people, cars, props and signs, at the same frame rate. Uses more video memory: for 12 GB cards and up.",
        sharp: true,
        pro: false,
    },
    Level {
        id: "pro",
        label: "Pro",
        about: "Sharp, plus PS5 Pro reflections, shadows, lighting, fog and water. Costs some frame rate: for fast cards with 12 GB or more.",
        sharp: true,
        pro: true,
    },
];

/// Every setting a level can set.
pub fn keys() -> impl Iterator<Item = &'static str> {
    SHARP.iter().chain(PRO_EXTRA).map(|(k, _)| *k)
}

/// The value level `level` gives `key`: its own, or `default` (the title's).
pub fn value(level: &Level, key: &str) -> &'static str {
    let own = |list: &'static [(&'static str, &'static str)]| list.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    (if level.sharp { own(SHARP) } else { None })
        .or(if level.pro { own(PRO_EXTRA) } else { None })
        .unwrap_or("default")
}

/// The level whose values `get` (a setting's current choice, `default` for the title's own)
/// all match, or None for a mix set by hand.
pub fn current<'a>(get: impl Fn(&str) -> &'a str) -> Option<&'static Level> {
    LEVELS.iter().find(|level| keys().all(|key| get(key) == value(level, key)))
}
