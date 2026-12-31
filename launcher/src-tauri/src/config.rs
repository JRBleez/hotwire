use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::settings::{self, DEFAULT, SETTINGS};

pub const GAME_EXE: &str = "game_scarlett_master.exe";
pub const THEME_TOKENS: &[&str] = &[
    "bg",
    "bg-elevated",
    "surface",
    "surface-hover",
    "border",
    "border-strong",
    "fg",
    "fg-muted",
    "fg-subtle",
    "accent",
    "accent-fg",
    "ok",
    "warn",
    "danger",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paths {
    pub game_dir: PathBuf,
    pub larp_exe: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub bindings: PathBuf,
    pub shader_replace: PathBuf,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LaunchOptions {
    pub console: String,
    pub resolution: String,
    pub skip_intro: bool,
    pub stream_budget: Option<u64>,
    pub card_budget: Option<u64>,
    pub kept_mips_mb: Option<u64>,
    pub ultimate_edition: bool,
    pub vice_city_pack: bool,
    pub dlss_preset: String,
    pub dlss_int8: String,
    pub rt: String,
    pub mip_bias: Option<f32>,
    pub subrender_workers: u8,
    pub lazy_pipelines: bool,
    pub perf_overlay: bool,
    pub hide_pipeline_banner: bool,
    pub auto_minimize: bool,
    /// Hotwire: while playing, hide to the system tray (true) or minimize to the taskbar.
    pub minimize_to_tray: bool,
    /// Hotwire: Discord shows you playing (Rich Presence).
    pub discord_presence: bool,
    pub game_language: String,
    pub ultrawide: bool,
    pub allow_tearing: bool,
    pub vsync: bool,
    pub async_compute: bool,
    pub weather_fix: bool,
    pub ds_triggers: bool,
    pub ds_trigger_strength: String,
    pub ds_lightbar: String,
    pub ds_haptics: bool,
    pub dstorage_cache_gb: Option<u64>,
    pub use_mfg_unlocker: bool,
    pub mfg_unlocker: PathBuf,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            console: "series-s".into(),
            resolution: DEFAULT.into(),
            skip_intro: true,
            stream_budget: None,
            card_budget: None,
            kept_mips_mb: None,
            ultimate_edition: false,
            vice_city_pack: false,
            dlss_preset: DEFAULT.into(),
            dlss_int8: "off".into(),
            rt: "hardware".into(),
            mip_bias: None,
            subrender_workers: 8,
            lazy_pipelines: false,
            perf_overlay: false,
            hide_pipeline_banner: false,
            auto_minimize: true,
            minimize_to_tray: true,
            discord_presence: true,
            game_language: "auto".into(),
            ultrawide: false,
            allow_tearing: true,
            vsync: false,
            async_compute: true,
            weather_fix: false,
            ds_triggers: true,
            ds_trigger_strength: "strong".into(),
            ds_lightbar: "dynamic".into(),
            ds_haptics: true,
            dstorage_cache_gb: None,
            use_mfg_unlocker: true,
            mfg_unlocker: PathBuf::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Theme {
    pub preset: String,
    pub colors: settings::Values,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            preset: "ember".into(),
            colors: Default::default(),
        }
    }
}

fn default_language() -> String {
    "en".into()
}

pub const SUPPORTED_LANGUAGES: &[&str] = &[
    "en", "zh-CN", "zh-TW", "es", "pt-BR", "fr", "de", "ru", "it", "pl", "tr", "ko",
];

pub const SUPPORTED_GAME_LANGUAGES: &[&str] = &[
    "auto", "en-US", "fr-FR", "de-DE", "it-IT", "es-ES", "es-MX", "pt-BR", "pt-PT", "ru-RU",
    "pl-PL", "ko-KR", "zh-CN", "zh-TW",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Config {
    pub paths: Paths,
    pub launch: LaunchOptions,
    pub theme: Theme,
    #[serde(default = "default_language")]
    pub language: String,
    /// Hotwire: the first-start credits screen was acknowledged.
    #[serde(default, rename = "creditsSeen")]
    pub credits_seen: bool,
    /// Hotwire: the player's answer to sharing atlas data (`None`: not asked yet).
    #[serde(default, rename = "atlasSharing", skip_serializing_if = "Option::is_none")]
    pub atlas_sharing: Option<bool>,
    /// Hotwire: red and blue "wanted" lights around the window border.
    #[serde(default = "default_true", rename = "policeLights")]
    pub police_lights: bool,
    /// Hotwire: the colour of the engine's in-game menus (F10) and panels: the highlight on the chosen row.
    #[serde(default = "default_menu_accent", rename = "menuAccent")]
    pub menu_accent: String,
    /// Hotwire: which engine starts the game: `hotwire` (Hotwire's own, bundled) or `vodka` (backup).
    #[serde(default = "default_engine")]
    pub engine: String,
    /// Hotwire: the paths each engine last used, so switching back and forth keeps
    /// both set up. `paths` always holds the active engine's.
    #[serde(default, rename = "enginePaths")]
    pub engine_paths: std::collections::BTreeMap<String, Paths>,
    /// Hotwire: look for engine updates when Hotwire starts.
    #[serde(default = "default_true", rename = "autoCheckUpdates")]
    pub auto_check_updates: bool,
    /// Hotwire: offer pre-release / test builds of the engines too.
    #[serde(default, rename = "includeTestBuilds")]
    pub include_test_builds: bool,
    /// Hotwire: the graphics card the settings were last tuned for (Recommended for this PC),
    /// so settings copied from another PC are noticed.
    #[serde(default, rename = "tunedFor", skip_serializing_if = "Option::is_none")]
    pub tuned_for: Option<String>,
    /// Hotwire: the graphics card the Enhancements question was answered on, so it's asked once per card.
    #[serde(default, rename = "enhancedFor", skip_serializing_if = "Option::is_none")]
    pub enhanced_for: Option<String>,
    /// Hotwire: Easy mode (fewer pages, plain words) rather than Advanced.
    #[serde(default, rename = "easyMode", skip_serializing_if = "Option::is_none")]
    pub easy_mode: Option<bool>,
    /// Hotwire: the window's layout: `desktop` (also when unset), `couch` (controller and TV) or
    /// `auto` (Couch when Steam's Big Picture starts Hotwire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// Hotwire: the one-time question about the Couch layout was answered.
    #[serde(default, rename = "couchAsked", skip_serializing_if = "Option::is_none")]
    pub couch_asked: Option<bool>,
    /// Hotwire: the version whose "What's new" was shown last.
    #[serde(default, rename = "lastSeenVersion", skip_serializing_if = "Option::is_none")]
    pub last_seen_version: Option<String>,
    /// Hotwire: the NVIDIA shader heap upgrade card was dismissed.
    #[serde(default, rename = "nvHeapDismissed", skip_serializing_if = "Option::is_none")]
    pub nv_heap_dismissed: Option<bool>,
}

/// The engines Hotwire can start the game with.
/// Hotwire: its own engine only (LarpCity left in 0.5, VODKA on 25 Dec 2026; both credited).
pub const ENGINES: &[&str] = &["hotwire"];


fn default_engine() -> String {
    "hotwire".into()
}

/// Hotwire's own engine, shipped in `engine\` beside Hotwire.exe.
pub fn bundled_engine() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?.parent()?.join("engine").join("hotwire-core.exe");
    exe.is_file().then_some(exe)
}

fn default_true() -> bool {
    true
}

/// The in-game menu colours Hotwire offers, by name (the first is the default).
pub const MENU_ACCENTS: &[(&str, &str)] = &[
    ("pink", "#ff4f9a"),
    ("purple", "#a855f7"),
    ("blue", "#3b82f6"),
    ("teal", "#14b8a6"),
    ("green", "#22c55e"),
    ("white", "#e5e7eb"),
    ("orange", "#f97316"),
];

fn default_menu_accent() -> String {
    MENU_ACCENTS[0].0.into()
}

/// The hex colour of the chosen in-game menu colour (pink for an unknown name).
pub fn menu_accent_hex(name: &str) -> &'static str {
    MENU_ACCENTS.iter().find(|(n, _)| *n == name).unwrap_or(&MENU_ACCENTS[0]).1
}

impl Default for Config {
    fn default() -> Self {
        Self {
            paths: Paths::default(),
            launch: LaunchOptions::default(),
            theme: Theme::default(),
            language: default_language(),
            credits_seen: false,
            atlas_sharing: None,
            police_lights: true,
            menu_accent: default_menu_accent(),
            engine: default_engine(),
            engine_paths: Default::default(),
            auto_check_updates: true,
            include_test_builds: false,
            tuned_for: None,
            enhanced_for: None,
            nv_heap_dismissed: None,
            last_seen_version: None,
            easy_mode: None,
            layout: None,
            couch_asked: None,
        }
    }
}

impl Config {
    /// Hotwire's engine reads its own `hotwire-controls.ini` (separate keys per situation);
    /// VODKA reads `bindings.ini`.
    pub fn uses_hotwire_controls(&self) -> bool {
        self.engine == "hotwire"
    }

    /// Where Hotwire's engine keeps `hotwire-controls.ini`: the Key file path when it names
    /// one, else beside the game, else in the data folder.
    pub fn hotwire_controls_path(&self) -> Option<PathBuf> {
        let name = crate::controls::FILE_NAME;
        let bindings = &self.paths.bindings;
        if bindings.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(bindings.clone());
        }
        [&self.paths.game_dir, &self.paths.data_dir]
            .into_iter()
            .find(|dir| !dir.as_os_str().is_empty())
            .map(|dir| dir.join(name))
    }

    pub fn initial(base: &Path) -> Self {
        let from_env = |key| {
            env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let cwd = env::current_dir().ok();
        let launcher = env::current_exe().ok();
        let beside = launcher.as_deref().and_then(Path::parent);
        let game_dir = from_env("LARP_GAME_DIR")
            .or_else(|| {
                [cwd.as_deref(), beside, beside.and_then(Path::parent)]
                    .into_iter()
                    .flatten()
                    .find(|dir| dir.join(GAME_EXE).is_file())
                    .map(Path::to_owned)
            })
            .unwrap_or_default();
        // A fresh start uses Hotwire's own engine (bundled beside Hotwire.exe).
        let larp_exe = bundled_engine().unwrap_or_default();
        let bindings = from_env("LARP_MNK_BINDINGS").unwrap_or_else(|| {
            let file = game_dir.join("bindings.ini");
            if file.is_absolute() && file.is_file() {
                file
            } else {
                PathBuf::new()
            }
        });
        let data_dir = from_env("LARP_DATA_DIR").unwrap_or_else(|| base.join("data"));
        Self {
            paths: Paths {
                game_dir,
                larp_exe,
                data_dir,
                bindings,
                cache_dir: from_env("LARP_CACHE_DIR").unwrap_or_else(|| base.join("hotwire-cache")),
                shader_replace: from_env("LARP_SHADER_REPLACE").unwrap_or_default(),
            },
            ..Self::default()
        }
    }

    pub fn load(base: &Path) -> Result<Self> {
        let path = base.join("launcher-config.json");
        match fs::read(&path) {
            Ok(bytes) => {
                let mut config: Self = serde_json::from_slice(&bytes)
                    .with_context(|| format!("Reading {}", path.display()))?;
                let beside = env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(Path::to_owned));
                // Hotwire 0.5: LarpCity is no longer an engine, and since 25 Dec 2026 neither is
                // VODKA. Their users move to Hotwire's own engine (same game folder; saves are
                // imported from the Saves page).
                let mut dirty = false;
                if !ENGINES.contains(&config.engine.as_str()) {
                    let game_dir = config.paths.game_dir.clone();
                    config.engine_paths.remove(&config.engine);
                    config.engine = default_engine();
                    config.paths = config
                        .engine_paths
                        .get("hotwire")
                        .cloned()
                        .unwrap_or_else(|| engine_defaults("hotwire", Path::new(""), base));
                    if config.paths.game_dir.as_os_str().is_empty() {
                        config.paths.game_dir = game_dir;
                    }
                    dirty = true;
                }
                config.engine_paths.retain(|engine, _| ENGINES.contains(&engine.as_str()));
                let clamped = config.launch.subrender_workers.clamp(5, 8);
                if clamped != config.launch.subrender_workers {
                    config.launch.subrender_workers = clamped;
                    dirty = true;
                }
                if config.launch.rt != "hardware" {
                    config.launch.rt = "hardware".into();
                    dirty = true;
                }
                if !SUPPORTED_LANGUAGES.contains(&config.language.as_str()) {
                    config.language = default_language();
                    dirty = true;
                }
                if !SUPPORTED_GAME_LANGUAGES.contains(&config.launch.game_language.as_str()) {
                    config.launch.game_language = "auto".into();
                    dirty = true;
                }
                if dirty {
                    let _ = config.save(base);
                }
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::initial(base)),
            Err(error) => Err(error).with_context(|| format!("Opening {}", path.display())),
        }
    }

    pub fn save(&self, base: &Path) -> Result<()> {
        self.validate()?;
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        settings::atomic_write(&base.join("launcher-config.json"), &bytes)
    }

    pub fn validate(&self) -> Result<()> {
        let options = &self.launch;
        ensure!(
            matches!(options.console.as_str(), "series-x" | "series-s"),
            "Choose a console"
        );
        ensure!(
            options.resolution == DEFAULT
                || SETTINGS.iter().any(|def| {
                    def.key == "resolution"
                        && def
                            .choices
                            .iter()
                            .any(|choice| choice.text == options.resolution)
                }),
            "Choose a supported resolution"
        );
        ensure!(
            matches!(
                options.dlss_preset.as_str(),
                "default" | "M" | "L" | "K" | "J" | "E" | "D" | "C" | "B" | "A"
            ),
            "Choose a supported DLSS preset"
        );
        ensure!(
            matches!(
                options.dlss_int8.as_str(),
                "off"
                    | "auto-precision"
                    | "auto-performance"
                    | "m-int8"
                    | "m-perf"
                    | "l-int8"
                    | "l-perf"
            ),
            "Choose a supported DLSS INT8 mode"
        );
        ensure!(
            matches!(options.rt.as_str(), "hardware" | "off"),
            "Choose a ray tracing mode"
        );
        ensure!(
            SUPPORTED_LANGUAGES.contains(&self.language.as_str()),
            "Choose a supported launcher language"
        );
        ensure!(
            SUPPORTED_GAME_LANGUAGES.contains(&options.game_language.as_str()),
            "Choose a supported game language"
        );
        ensure!(
            options.mip_bias.is_none_or(f32::is_finite),
            "Mip bias must be a finite number"
        );
        ensure!(
            (5..=8).contains(&options.subrender_workers),
            "Subrender workers must be between 5 and 8"
        );
        for (label, value) in [
            ("Stream budget", options.stream_budget),
            ("Card budget", options.card_budget),
        ] {
            ensure!(
                value.is_none_or(|amount| (1..=(u64::MAX >> 20)).contains(&amount)),
                "{label} must be a positive number of MB"
            );
        }
        ensure!(
            options
                .dstorage_cache_gb
                .is_none_or(|amount| amount <= (u64::MAX >> 30)),
            "DirectStorage cache cap is too large"
        );
        ensure!(ENGINES.contains(&self.engine.as_str()), "Unknown engine");
        ensure!(MENU_ACCENTS.iter().any(|(n, _)| *n == self.menu_accent), "Unknown in-game menu colour");
        ensure!(
            matches!(
                self.theme.preset.as_str(),
                "ember" | "obsidian" | "paper" | "zinc" | "chalk"
            ),
            "Unknown theme"
        );
        for (key, value) in &self.theme.colors {
            let digits = value.strip_prefix('#').unwrap_or("");
            ensure!(
                THEME_TOKENS.contains(&key.as_str())
                    && digits.len() == 6
                    && digits.bytes().all(|digit| digit.is_ascii_hexdigit()),
                "Invalid theme color {key}"
            );
        }
        Ok(())
    }
}

/// The folders an engine keeps beside its program, worked out from where that program is, so
/// picking `vodka.exe` fills in the rest. Only paths that exist are returned; the rest stay empty.
/// Hotwire's own engine (an empty `exe` means the bundled one) keeps saves and settings in
/// Hotwire's data folder and its shader cache in `hotwire-cache`, both under `base`, unless a
/// portable `data` / `shader-cache` folder sits beside it.
pub fn engine_defaults(engine: &str, exe: &Path, base: &Path) -> Paths {
    let exe = if engine == "hotwire" && exe.as_os_str().is_empty() {
        bundled_engine().unwrap_or_default()
    } else {
        exe.to_owned()
    };
    let mut paths = Paths { larp_exe: exe.clone(), ..Default::default() };
    let dir = exe.parent().filter(|d| !d.as_os_str().is_empty());
    let beside = |name: &str| dir.map(|d| d.join(name)).filter(|p| p.is_dir());
    if let Some(data) = beside("data") {
        paths.data_dir = data;
    } else if engine == "hotwire" {
        paths.data_dir = base.join("data");
    }
    if let Some(cache) = beside("shader-cache") {
        paths.cache_dir = cache;
    } else if engine == "hotwire" {
        paths.cache_dir = base.join("hotwire-cache");
    }
    paths
}

/// Refuses to write a VODKA-format `bindings.ini` over another engine's key file (a VODKA
/// launcher pointed at LarpCity's controls.ini once overwrote it, Dec 2026).
pub fn ensure_vodka_bindings_target(uses_hotwire_controls: bool, target: &Path) -> Result<()> {
    ensure!(
        !uses_hotwire_controls,
        "Hotwire's engine keeps its keys in {}, not bindings.ini.",
        crate::controls::FILE_NAME
    );
    ensure!(
        !target.file_name().is_some_and(|n| {
            n.eq_ignore_ascii_case("controls.ini") || n.eq_ignore_ascii_case(crate::controls::FILE_NAME)
        }),
        "That is another engine's key file. Choose or clear the Key file path in Tools → Folders."
    );
    Ok(())
}

pub fn absolute(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "Choose an absolute path");
    // Keep the user-facing Windows path syntax for arguments and environment variables.
    Ok(path.to_owned())
}

fn is_in_source_tree(path: &Path) -> bool {
    path.ancestors().any(|dir| dir.join(".larp-root").is_file())
}

pub fn writable_dir(path: &Path) -> Result<PathBuf> {
    let path = absolute(path)?;
    let parent = path
        .ancestors()
        .find(|dir| dir.exists())
        .context("This drive does not exist")?;
    let resolved = parent.canonicalize()?;
    ensure!(resolved.is_dir(), "{} is a file", parent.display());
    ensure!(
        !is_in_source_tree(&resolved),
        "Choose a folder outside the LARP source tree"
    );
    Ok(path)
}

pub fn data_dir(path: &Path) -> Result<PathBuf> {
    let dir = writable_dir(path)?;
    writable_dir(&dir.join("7952987A"))?;
    Ok(dir)
}

pub fn is_launcher_exe(path: &Path) -> bool {
    let by_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| {
            n.eq_ignore_ascii_case("vodka-launcher.exe")
                || n.eq_ignore_ascii_case("larp-launcher.exe")
                || n.eq_ignore_ascii_case("hotwire.exe")
        });
    if by_name {
        return true;
    }
    if let (Ok(given), Ok(current)) = (path.canonicalize(), std::env::current_exe().and_then(|p| p.canonicalize())) {
        return given == current;
    }
    false
}

pub fn validate_path(key: &str, path: &Path) -> Result<()> {
    match key {
        "gameDir" => {
            ensure!(
                absolute(path)?.join(GAME_EXE).is_file(),
                "Select the folder containing {GAME_EXE}"
            );
        }
        "larpExe" => {
            ensure!(
                absolute(path)?.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
                "Select the engine program: hotwire-core.exe (in Hotwire's engine folder)"
            );
            ensure!(
                !is_launcher_exe(path),
                "That is a launcher, not the engine. Select hotwire-core.exe in Hotwire's engine folder."
            );
            ensure!(
                !path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vodka.exe")),
                "Hotwire runs on its own engine only. Select hotwire-core.exe in Hotwire's engine folder."
            );
        }
        "dataDir" => {
            data_dir(path)?;
        }
        "cacheDir" => {
            writable_dir(path)?;
        }
        "shaderReplace" => {
            ensure!(
                path.as_os_str().is_empty() || absolute(path)?.is_dir(),
                "Select a shader replacement folder"
            );
        }
        "bindings" | "mfgUnlocker" => {
            let ext = if key == "bindings" { "ini" } else { "dll" };
            ensure!(
                path.as_os_str().is_empty()
                    || (absolute(path)?.is_file()
                        && path
                            .extension()
                            .is_some_and(|given| given.eq_ignore_ascii_case(ext))),
                "Select an existing .{ext} file"
            );
        }
        _ => anyhow::bail!("Unknown path field"),
    }
    Ok(())
}

pub fn migrate_core_exe(paths: &mut Paths, beside: Option<&Path>) -> bool {
    let is_legacy_name = paths
        .larp_exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("larp.exe"));
    if is_legacy_name
        && let Some(parent) = paths.larp_exe.parent()
    {
        let sibling = parent.join("vodka.exe");
        if sibling.is_file() {
            paths.larp_exe = sibling;
            return true;
        }
    }
    if (paths.larp_exe.as_os_str().is_empty() || !paths.larp_exe.is_file())
        && let Some(dir) = beside
    {
        let beside_vodka = dir.join("vodka.exe");
        if beside_vodka.is_file() {
            paths.larp_exe = beside_vodka;
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotwire_defaults_use_hotwire_folders() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("gg.hotwire.launcher");
        let engine = temp.path().join("Hotwire").join("engine");
        fs::create_dir_all(&engine).unwrap();
        let exe = engine.join("hotwire-core.exe");
        let paths = engine_defaults("hotwire", &exe, &base);
        assert_eq!(paths.larp_exe, exe);
        assert_eq!(paths.data_dir, base.join("data"));
        assert_eq!(paths.cache_dir, base.join("hotwire-cache"));
        // A portable folder beside the engine wins.
        fs::create_dir_all(engine.join("data")).unwrap();
        assert_eq!(engine_defaults("hotwire", &exe, &base).data_dir, engine.join("data"));
        // VODKA only gets what exists beside vodka.exe.
        let vodka = temp.path().join("Vodka").join("vodka.exe");
        let paths = engine_defaults("vodka", &vodka, &base);
        assert!(paths.data_dir.as_os_str().is_empty());
    }

    #[test]
    fn vodka_bindings_never_overwrite_controls_ini() {
        let controls = Path::new("C:/Larp/controls.ini");
        let hotwire = Path::new("C:/Game/hotwire-controls.ini");
        let bindings = Path::new("C:/Game/bindings.ini");
        assert!(ensure_vodka_bindings_target(true, bindings).is_err());
        assert!(ensure_vodka_bindings_target(false, controls).is_err());
        assert!(ensure_vodka_bindings_target(false, hotwire).is_err());
        assert!(ensure_vodka_bindings_target(false, bindings).is_ok());
    }

    #[test]
    fn hotwire_keys_live_beside_the_game_unless_the_key_file_names_one() {
        let mut config: Config = serde_json::from_str("{}").unwrap();
        assert!(config.uses_hotwire_controls());
        config.paths.game_dir = PathBuf::from("C:/Games/VI");
        config.paths.data_dir = PathBuf::from("C:/Hotwire/data");
        config.paths.bindings = PathBuf::from("C:/Games/VI/bindings.ini");
        assert_eq!(config.hotwire_controls_path(), Some(PathBuf::from("C:/Games/VI/hotwire-controls.ini")));
        config.paths.bindings = PathBuf::from("D:/Keys/hotwire-controls.ini");
        assert_eq!(config.hotwire_controls_path(), Some(PathBuf::from("D:/Keys/hotwire-controls.ini")));
        config.paths = Paths { data_dir: PathBuf::from("C:/Hotwire/data"), ..Default::default() };
        assert_eq!(config.hotwire_controls_path(), Some(PathBuf::from("C:/Hotwire/data/hotwire-controls.ini")));
        config.engine = "vodka".into();
        assert!(!config.uses_hotwire_controls());
    }

    #[test]
    fn engine_defaults_to_hotwire_and_larpcity_configs_move_to_it() {
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.engine, "hotwire");
        assert!(old.police_lights);
        assert!(old.uses_hotwire_controls());
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"engine": "larpcity", "paths": {"gameDir": "C:/Games/VI", "larpExe": "C:/Larp/bin/larp.exe"},
                "enginePaths": {"larpcity": {"larpExe": "C:/Larp/bin/larp.exe"}, "vodka": {"larpExe": "C:/Vodka/vodka.exe"}}}"#,
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.engine, "hotwire");
        assert_eq!(loaded.paths.game_dir, PathBuf::from("C:/Games/VI"));
        assert_eq!(loaded.paths.data_dir, dir.path().join("data"));
        assert!(!loaded.engine_paths.contains_key("larpcity"));
        assert!(!loaded.engine_paths.contains_key("vodka"));
    }

    #[test]
    fn a_setup_on_vodka_moves_to_hotwires_engine() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"engine": "vodka", "paths": {"gameDir": "C:/Games/VI", "larpExe": "C:/Vodka/vodka.exe"}}"#,
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.engine, "hotwire");
        assert_eq!(loaded.paths.game_dir, PathBuf::from("C:/Games/VI"));
        assert!(loaded.engine_paths.is_empty());
        assert!(validate_path("larpExe", Path::new("C:/Vodka/vodka.exe")).is_err());
    }

    #[test]
    fn dlss_int8_defaults_to_off_and_validates_modes() {
        let mut config: Config =
            serde_json::from_str(r#"{"launch": {"dlssPreset": "K"}}"#).unwrap();
        assert_eq!(config.launch.dlss_int8, "off");
        for mode in [
            "off",
            "auto-precision",
            "auto-performance",
            "m-int8",
            "m-perf",
            "l-int8",
            "l-perf",
        ] {
            config.launch.dlss_int8 = mode.into();
            config.validate().unwrap();
        }
        config.launch.dlss_int8 = "unsupported".into();
        assert_eq!(
            config.validate().unwrap_err().to_string(),
            "Choose a supported DLSS INT8 mode"
        );
    }

    #[test]
    fn migrates_legacy_rt_off_to_hardware() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"launch": {"rt": "off"}}"#,
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.launch.rt, "hardware");
    }

    #[test]
    fn migrates_legacy_larp_exe_to_vodka_exe() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("larp.exe");
        let vodka = dir.path().join("vodka.exe");
        fs::write(&legacy, b"old").unwrap();
        fs::write(&vodka, b"new").unwrap();
        let mut paths = Paths {
            larp_exe: legacy,
            ..Paths::default()
        };
        assert!(migrate_core_exe(&mut paths, None));
        assert_eq!(paths.larp_exe, vodka);
    }

    #[test]
    fn config_round_trips_paths_launch_and_palette() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::initial(dir.path());
        config.launch.resolution = "2560x1440".into();
        config.launch.card_budget = Some(6144);
        config.theme.preset = "paper".into();
        config
            .theme
            .colors
            .insert("accent".into(), "#333333".into());
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), config);
        config
            .theme
            .colors
            .insert("accent".into(), "#xyzxyz".into());
        assert!(config.save(dir.path()).is_err());
        assert_eq!(
            Config::load(dir.path()).unwrap().theme.colors["accent"],
            "#333333"
        );
    }
}
