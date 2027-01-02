#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod advanced;
mod tray;
mod nvheap;
mod discord;
mod atlas_share;
mod bindings;
mod config;
mod bugreport;
mod controls;
mod crashes;
mod displays;
mod layouts;
mod engines;
mod enhance;
mod fastermp;
mod hotwire_update;
mod hardware;
mod modcheck;
mod mods;
mod modstore;
mod next;
mod pcsetup;
mod tuning;
mod saves;
mod picture;
mod process;
mod runtimes;
mod settings;
mod steam;
/// VODKA's own self-updater. Hotwire keeps only its version and clean-up helpers: installing a
/// VODKA release through it would replace hotwire.exe with VODKA's launcher.
#[allow(dead_code)]
mod updater;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Listener, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
    /// Hotwire: why a start from Steam opened the launcher instead of the game.
    steam_notice: Arc<Mutex<Option<String>>>,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    /// Hotwire: whether this build offers atlas sharing (the question and the Tools switch).
    atlas_sharing_active: bool,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
    /// Hotwire: Steam's Big Picture (or a Steam Deck) started this, for the Automatic layout.
    big_picture: bool,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    let notice = notice.or_else(|| state.steam_notice.lock().unwrap().take());
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        atlas_sharing_active: atlas_share::ACTIVE,
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
        big_picture: steam::from_big_picture(),
    }
}

/// Hotwire: opens hotwire-controls.ini (in Notepad or whatever opens .ini files),
/// writing the defaults first if there is none yet.
#[tauri::command]
fn open_controls(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let config = Config::load(&state.base)?;
        let file = controls_path(&config)?;
        controls::ensure_file(&file)?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer).arg(&file).spawn().context("Opening the key file")?;
        Ok(())
    })())
}

/// Hotwire: where the engine's hotwire-controls.ini is for this config.
fn controls_path(config: &Config) -> Result<PathBuf> {
    ensure!(config.uses_hotwire_controls(), "This engine reads its keys from bindings.ini");
    config.hotwire_controls_path().context("Set the game folder first")
}

/// Hotwire: the engine's keys per situation, or the defaults when there is no file yet.
#[tauri::command]
fn load_controls(state: State<'_, Launcher>, config: Config) -> Reply<controls::ControlsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| controls::load(&path)))
}

/// Hotwire: writes changed keys (`section.id` -> keys) and settings into hotwire-controls.ini.
/// Fine while the game runs: the engine reloads the file.
#[tauri::command]
fn save_controls(
    state: State<'_, Launcher>,
    config: Config,
    keys: std::collections::BTreeMap<String, Vec<String>>,
    settings: std::collections::BTreeMap<String, String>,
) -> Reply<controls::ControlsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| controls::save(&path, &keys, &settings)))
}

/// Hotwire: the keys that would interfere with these changes (the Controls editor).
#[tauri::command]
fn check_controls(
    state: State<'_, Launcher>,
    config: Config,
    keys: std::collections::BTreeMap<String, Vec<String>>,
) -> Reply<Vec<controls::IssueInfo>> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| controls::check(&path, &keys)))
}

/// Hotwire: every key back to Hotwire's defaults (mouse settings kept).
#[tauri::command]
fn reset_controls(state: State<'_, Launcher>, config: Config) -> Reply<controls::ControlsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| controls::reset_keys(&path)))
}

/// Hotwire: every single control of the game with its key (the Controls page's Advanced list).
#[tauri::command]
fn load_advanced(state: State<'_, Launcher>, config: Config) -> Reply<advanced::AdvancedPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| advanced::load(&path)))
}

/// Hotwire: writes single controls' keys into hotwire-actions.ini (`null`: the default again).
#[tauri::command]
fn save_advanced(
    state: State<'_, Launcher>,
    config: Config,
    changes: std::collections::BTreeMap<String, Option<Vec<String>>>,
) -> Reply<advanced::AdvancedPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| advanced::save(&path, &changes)))
}

/// Hotwire: the stock key layouts and the player's saved ones (the first time, their own
/// keys are saved as "My layout").
#[tauri::command]
fn list_layouts(state: State<'_, Launcher>, config: Config) -> Reply<layouts::LayoutsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| layouts::list(&path)))
}

/// Hotwire: saves the current keys as a named layout.
#[tauri::command]
fn save_layout(state: State<'_, Launcher>, config: Config, name: String) -> Reply<layouts::LayoutsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| layouts::save(&path, &name)))
}

/// Hotwire: removes a saved layout.
#[tauri::command]
fn delete_layout(state: State<'_, Launcher>, config: Config, name: String) -> Reply<layouts::LayoutsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| layouts::delete(&path, &name)))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Applied {
    controls: controls::ControlsPayload,
    /// What the replaced keys were saved as, when no layout had them.
    kept: Option<String>,
}

/// Hotwire: puts a layout's keys in hotwire-controls.ini (mouse settings kept).
#[tauri::command]
fn apply_layout(state: State<'_, Launcher>, config: Config, which: String) -> Reply<Applied> {
    let _lock = state.settings_io.lock().unwrap();
    reply(
        controls_path(&config)
            .and_then(|path| layouts::apply(&path, &which))
            .map(|(controls, kept)| Applied { controls, kept }),
    )
}

/// Hotwire: opens one of the active engine's folders in Explorer.
#[tauri::command]
fn open_folder(state: State<'_, Launcher>, config: Config, which: String) -> Reply<()> {
    reply((|| {
        let dir = match which.as_str() {
            "game" => config.paths.game_dir.clone(),
            "engine" => config.paths.larp_exe.parent().map(Path::to_owned).unwrap_or_default(),
            "data" => config.paths.data_dir.clone(),
            "saves" => config.paths.data_dir.join(pcsetup::TITLE).join("saves"),
            "cache" => config.paths.cache_dir.clone(),
            "logs" => state.base.join("logs"),
            "crashes" => {
                let dir = crashes::dir(&state.base);
                fs::create_dir_all(&dir).with_context(|| format!("Creating {}", dir.display()))?;
                dir
            }
            // One crash report's folder, by its name.
            report if report.starts_with("crash:") => {
                let id = &report["crash:".len()..];
                ensure!(!id.is_empty() && !id.contains(['/', '\\', '.']), "Unknown crash report");
                crashes::dir(&state.base).join(id)
            }
            "mods" => {
                let dir = mods::Layout::for_config(&config)?.mods_dir;
                fs::create_dir_all(&dir).with_context(|| format!("Creating {}", dir.display()))?;
                dir
            }
            _ => anyhow::bail!("Unknown folder"),
        };
        ensure!(dir.is_dir(), "That folder does not exist yet: {}", dir.display());
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer).arg(&dir).spawn().context("Opening the folder")?;
        Ok(())
    })())
}

/* ---------------------------------------------------------------- Hotwire: bug reports */

/// Saves a bug report zip (or uses a crash report's), shows it in Explorer and opens the filled-in bug form.
#[tauri::command]
async fn report_bug(state: State<'_, Launcher>, config: Config, crash: Option<String>) -> Reply<bugreport::BugReport> {
    let base = state.base.clone();
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || reply(bugreport::report(&base, &config, &root, crash.as_deref())))
        .await
        .map_err(|e| e.to_string())?
}

/* ---------------------------------------------------------------- Hotwire: crashes */

/// The crash history's figure and the kept reports (Tools page).
#[tauri::command]
fn crash_overview(state: State<'_, Launcher>) -> Reply<crashes::Overview> {
    Ok(crashes::overview(&state.base))
}

/// Deletes the crash reports and the history.
#[tauri::command]
fn crash_clear(state: State<'_, Launcher>) -> Reply<crashes::Overview> {
    reply(crashes::clear(&state.base).map(|()| crashes::overview(&state.base)))
}

/* ---------------------------------------------------------------- Hotwire: mods */

/// Runs a mod change: one at a time, and never while the game runs (it has the files open).
fn mod_operation<T>(state: &Launcher, config: &Config, action: impl FnOnce(&mods::Layout) -> Result<T>) -> Result<T> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Another install is already running"))?;
    ensure!(!state.runner.busy(), "Close the game first: it has the mod files open");
    action(&mods::Layout::for_config(config)?)
}

#[tauri::command]
fn mods_status(config: Config) -> Reply<mods::ModsStatus> {
    reply(mods::Layout::for_config(&config).map(|layout| mods::status(&layout)))
}

#[tauri::command]
async fn kerosene_latest() -> Reply<mods::Release> {
    async_runtime::spawn_blocking(|| reply(mods::latest()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn kerosene_install(app: AppHandle, state: State<'_, Launcher>, config: Config, replace_loader: bool) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || reply(mod_operation(&state, &config, |layout| mods::install_latest(&app, layout, replace_loader))))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn kerosene_uninstall(state: State<'_, Launcher>, config: Config) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(mod_operation(&state, &config, |layout| mods::uninstall(layout).map(|p| p.display().to_string())))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn mods_import(state: State<'_, Launcher>, config: Config, files: Vec<PathBuf>, replace_loader: bool) -> Reply<mods::ImportResult> {
    let state = state.inner().clone();
    let cache = state.base.join("cache");
    async_runtime::spawn_blocking(move || {
        let list = modstore::load_list(&cache, false).ok();
        reply(mod_operation(&state, &config, |layout| mods::import(layout, &files, replace_loader, list.as_ref())))
    })
        .await
        .map_err(|error| error.to_string())?
}

/// Hotwire: whether dropped files fit the engine, before any of them is installed.
#[tauri::command]
async fn mods_check(state: State<'_, Launcher>, config: Config, files: Vec<PathBuf>) -> Reply<Vec<modcheck::Checked>> {
    let cache = state.base.join("cache");
    off_thread(move || {
        let layout = mods::Layout::for_config(&config)?;
        let list = modstore::load_list(&cache, false).ok();
        let cards = list.as_ref().map(|l| modstore::cards(l, &modstore::load_reports(&cache))).unwrap_or_default();
        modcheck::check(&layout, &files, list.as_ref().map(|list| modcheck::Known { list, cards: &cards }).as_ref())
    })
    .await
}

/// Hotwire: the plugins put in the mods folder by hand, with what the list knows about them.
#[tauri::command]
async fn store_addons(state: State<'_, Launcher>, config: Config) -> Reply<Vec<modstore::AddonView>> {
    let cache = state.base.join("cache");
    off_thread(move || {
        let layout = mods::Layout::for_config(&config)?;
        let list = if mods::addons(&layout).is_empty() { None } else { modstore::load_list(&cache, false).ok() };
        Ok(modstore::Store::new(&layout).addons(list.as_ref()))
    })
    .await
}

#[tauri::command]
fn mod_set_enabled(state: State<'_, Launcher>, config: Config, name: String, enabled: bool) -> Reply<()> {
    reply(mod_operation(&state, &config, |layout| mods::set_enabled(layout, &name, enabled)))
}

/// Hotwire: every mod on or off at once (the mod loader is renamed).
#[tauri::command]
fn mods_set_on(state: State<'_, Launcher>, config: Config, on: bool) -> Reply<()> {
    reply(mod_operation(&state, &config, |layout| mods::set_mods_on(layout, on)))
}

#[tauri::command]
fn mod_remove(state: State<'_, Launcher>, config: Config, name: String) -> Reply<()> {
    reply(mod_operation(&state, &config, |layout| mods::remove(layout, &name)))
}

/// Runs `job` off the UI thread and turns its error into text.
async fn off_thread<T: Send + 'static>(job: impl FnOnce() -> Result<T> + Send + 'static) -> Reply<T> {
    async_runtime::spawn_blocking(move || reply(job())).await.map_err(|error| error.to_string())?
}

/// Hotwire: the mod list for the mod browser (signed, kept for an hour).
#[tauri::command]
async fn store_list(state: State<'_, Launcher>, fresh: bool) -> Reply<Vec<modstore::Card>> {
    let cache = state.base.join("cache");
    off_thread(move || {
        if fresh {
            fastermp::forget();
        }
        let list = modstore::load_list(&cache, fresh)?;
        Ok(modstore::cards(&list, &modstore::load_reports(&cache)))
    })
    .await
}

/// Hotwire: what the mod browser installed, with updates when the list can be read.
#[tauri::command]
async fn store_installed(state: State<'_, Launcher>, config: Config) -> Reply<Vec<modstore::InstalledView>> {
    let cache = state.base.join("cache");
    off_thread(move || {
        let layout = mods::Layout::for_config(&config)?;
        let mods = modstore::read_state(&layout.root)?.mods;
        let list = if mods.is_empty() { None } else { modstore::load_list(&cache, false).ok() };
        if mods.contains_key(fastermp::ID) || fastermp::present(&layout) {
            let _ = fastermp::newest();
        }
        modstore::Store::new(&layout).view(list.as_ref(), fastermp::on(&layout, &config.paths.game_dir))
    })
    .await
}

/// Hotwire: what installing these mods takes, before anything is downloaded.
#[tauri::command]
async fn store_plan(state: State<'_, Launcher>, config: Config, ids: Vec<String>) -> Reply<modstore::Plan> {
    let cache = state.base.join("cache");
    off_thread(move || {
        let layout = mods::Layout::for_config(&config)?;
        if ids.iter().any(|id| id == fastermp::ID) {
            let _ = fastermp::newest();
        }
        modstore::Store::new(&layout).plan(&modstore::load_list(&cache, false)?, &ids)
    })
    .await
}

/// Hotwire: installs (or updates) mods with what they need.
#[tauri::command]
async fn store_install(app: AppHandle, state: State<'_, Launcher>, config: Config, ids: Vec<String>) -> Reply<modstore::Outcome> {
    let cache = state.base.join("cache");
    let state = state.inner().clone();
    off_thread(move || {
        mod_operation(&state, &config, |layout| {
            let list = modstore::load_list(&cache, false)?;
            let tell = |message: &str, bytes: u64, total: Option<u64>| mods::progress(&app, message, bytes, total);
            let kerosene = || mods::install_latest(&app, layout, true).map(drop);
            modstore::Store::new(layout).install(&list, &ids, &tell, &kerosene)
        })
    })
    .await
}

#[tauri::command]
async fn store_set_enabled(state: State<'_, Launcher>, config: Config, id: String, enabled: bool) -> Reply<()> {
    let state = state.inner().clone();
    off_thread(move || mod_operation(&state, &config, |layout| modstore::Store::new(layout).set_enabled(&id, enabled))).await
}

#[tauri::command]
async fn store_remove(state: State<'_, Launcher>, config: Config, id: String) -> Reply<()> {
    let state = state.inner().clone();
    off_thread(move || mod_operation(&state, &config, |layout| modstore::Store::new(layout).remove(&id))).await
}

/// Hotwire: the starter packs.
#[tauri::command]
fn store_packs() -> Vec<modstore::Pack> {
    modstore::packs()
}

/// Hotwire: a pack from a code someone shared, and how many of its mods aren't in the list.
#[tauri::command]
fn store_read_code(code: String) -> Reply<(modstore::Pack, usize)> {
    reply(modstore::read_code(&code))
}

#[tauri::command]
fn store_share_code(config: Config, name: String) -> Reply<String> {
    reply(mods::Layout::for_config(&config).and_then(|layout| modstore::Store::new(&layout).share_code(&name)))
}

/// Hotwire: opens a mod's own page. Only pages named in the signed list, by the mod's id.
#[tauri::command]
async fn store_open_page(state: State<'_, Launcher>, id: String) -> Reply<()> {
    let cache = state.base.join("cache");
    off_thread(move || {
        let list = modstore::load_list(&cache, false)?;
        let page = &list.get(&id).context("That mod isn't in the list")?.homepage;
        ensure!(page.starts_with("https://") && !page.contains(['"', ' ', '\'', '<', '>', '&', '%']), "That mod's page has an address Hotwire won't open");
        open_url(page)
    })
    .await
}

/// Hotwire: suggested paths for an engine, from where its program is (an empty path for
/// Hotwire's engine means the one bundled with Hotwire).
#[tauri::command]
fn engine_defaults(state: State<'_, Launcher>, engine: String, exe: PathBuf) -> config::Paths {
    config::engine_defaults(&engine, &exe, &state.base)
}

#[tauri::command]
fn displays() -> Vec<displays::Display> {
    displays::detect()
}

#[tauri::command]
fn hardware_info() -> hardware::Hardware {
    hardware::detect()
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

#[tauri::command]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config.save(&state.base))
}

#[tauri::command]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir)))
}

#[tauri::command]
fn save_settings(state: State<'_, Launcher>, data_dir: PathBuf, changes: Values) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::save(&dir, &changes)))
}

#[tauri::command]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target))
}

#[tauri::command]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    let controls_ini = Config::load(&state.base).is_ok_and(|c| c.uses_hotwire_controls());
    reply(config::ensure_vodka_bindings_target(controls_ini, &target).and_then(|()| bindings::save(&target, bindings)))
}

#[tauri::command]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    let controls_ini = Config::load(&state.base).is_ok_and(|c| c.uses_hotwire_controls());
    reply(
        config::ensure_vodka_bindings_target(controls_ini, &target)
            .and_then(|()| bindings::save(&target, bindings::Bindings::default())),
    )
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
) -> Reply<()> {
    reply(start(app, &state, config, kind, changes))
}

/// Starts the game or a shader run (the Play button, and Steam's direct start).
fn start(app: AppHandle, state: &Launcher, config: Config, kind: process::Kind, changes: Values) -> Result<()> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Runtime installation is in progress"))?;
    let _settings = state.settings_io.lock().unwrap();
    // Hotwire: Kerosene's clean / Ghost Observer / noclip / first-person hotkeys start unbound.
    if config.engine == "hotwire"
        && let Ok(layout) = mods::Layout::for_config(&config)
        && let Err(error) = mods::kerosene_hotkeys(&layout)
    {
        eprintln!("Kerosene hotkeys: {error:#}");
    }
    state.runner.start(app, &state.base, config, kind, changes)
}

/* ------------------------------------------------------------ Hotwire updates */

/// The newest Hotwire release (launcher and engine together); with `test`, test builds too.
#[tauri::command]
async fn hotwire_update_check(test: Option<bool>) -> Reply<hotwire_update::HotwireUpdate> {
    let test = test.unwrap_or(false);
    async_runtime::spawn_blocking(move || reply(hotwire_update::check_with(test))).await.map_err(|e| e.to_string())?
}

/// Hotwire: this version's release notes, for the "What's new" window after an update.
#[tauri::command]
async fn hotwire_release_notes(version: String) -> Reply<Option<hotwire_update::ReleaseNotes>> {
    async_runtime::spawn_blocking(move || reply(hotwire_update::release_notes(&version))).await.map_err(|e| e.to_string())?
}

/// Hotwire: the older Hotwire releases (Updates → Go back to an older version).
#[tauri::command]
async fn hotwire_versions() -> Reply<Vec<hotwire_update::HotwireUpdate>> {
    async_runtime::spawn_blocking(|| reply(hotwire_update::versions())).await.map_err(|e| e.to_string())?
}

/// Hotwire: installs an older Hotwire release over this copy and starts it again.
#[tauri::command]
async fn hotwire_install_version(app: AppHandle, state: State<'_, Launcher>, version: String) -> Reply<()> {
    if state.runner.busy() {
        return Err("Close the game first.".to_owned());
    }
    let operations = state.operations.clone();
    async_runtime::spawn_blocking(move || {
        let _operation = operations.try_lock().map_err(|_| "Another install is running".to_owned())?;
        reply(hotwire_update::install_version(&app, &version))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installs the newest Hotwire over this copy and starts it again (not while the game runs).
#[tauri::command]
async fn hotwire_update_install(app: AppHandle, state: State<'_, Launcher>, test: Option<bool>) -> Reply<()> {
    if state.runner.busy() {
        return Err("Close the game first, then update.".to_owned());
    }
    let operations = state.operations.clone();
    async_runtime::spawn_blocking(move || {
        let _operation = operations.try_lock().map_err(|_| "Another install is running".to_owned())?;
        reply(hotwire_update::install(&app, test.unwrap_or(false)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ------------------------------------------------------------------ Steam */

#[tauri::command]
async fn steam_status(state: State<'_, Launcher>) -> Reply<steam::SteamStatus> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || steam::status(&base)).await.map_err(|e| e.to_string())
}

/// Adds Hotwire to Steam (closing Steam for a moment when it's open).
#[tauri::command]
async fn steam_add(state: State<'_, Launcher>, start: steam::StartMode) -> Reply<steam::SteamStatus> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(steam::add(&base, start))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn steam_remove(state: State<'_, Launcher>) -> Reply<steam::SteamStatus> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(steam::remove(&base))).await.map_err(|e| e.to_string())?
}

/// What Steam's Hotwire does: open the launcher or start the game. No Steam restart needed.
#[tauri::command]
fn steam_set_start(state: State<'_, Launcher>, start: steam::StartMode) -> Reply<()> {
    reply(steam::set_start_mode(&state.base, start))
}

/// Steam started Hotwire to play: start the game with the saved settings, keep the launcher hidden,
/// and close when the game ends. If the game can't start or ends on an error, show the launcher.
fn steam_play(app: &AppHandle) {
    let state = app.state::<Launcher>().inner().clone();
    let show = |app: &AppHandle| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    };
    let handle = app.clone();
    app.listen_any("process-status", move |event| {
        let Ok(status) = serde_json::from_str::<serde_json::Value>(event.payload()) else { return };
        if status["kind"] != "play" || status["active"] != false {
            return;
        }
        if status["failed"] == true {
            show(&handle);
        } else {
            handle.exit(0);
        }
    });
    let result = Config::load(&state.base)
        .context("The launcher's settings couldn't be read")
        .and_then(|config| start(app.clone(), &state, config, process::Kind::Play, Values::default()));
    if let Err(error) = result {
        *state.steam_notice.lock().unwrap() = Some(format!("Steam asked Hotwire to start the game, but it couldn't: {error:#}"));
        show(app);
    }
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("An installation is already in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Close the game first, then try again"
    );
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::install(&app, root, id.as_deref())
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Hotwire: the Enhancements page: each file set, what it's for on this PC and whether it's in use.
#[tauri::command]
async fn enhancements(config: Config, values: settings::Values) -> Reply<enhance::Enhancements> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&config.paths.larp_exe).ok();
        enhance::list(root.as_deref(), &tuning::machine(), &values, &config.launch)
    })
    .await
    .map_err(|error| error.to_string())
}

/// Hotwire: takes an enhancement's files away.
#[tauri::command]
async fn remove_runtime(state: State<'_, Launcher>, larp_exe: PathBuf, id: String) -> Reply<()> {
    let state = state.inner().clone();
    off_thread(move || runtime_operation(&state, &larp_exe, |root| runtimes::remove(root, &id)).map(drop)).await
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::import(&app, root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

/* ------------------------------------------------------- Hotwire: engine updates */


#[tauri::command]
fn engine_installed(engine: String, exe: PathBuf, gpu: String) -> Reply<engines::Installed> {
    reply(engines::Engine::parse(&engine).map(|e| engines::installed(e, &exe, &gpu)))
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("fluxer", "https://fluxer.gg/KWtkSeP9"),
    ("kofi", "https://ko-fi.com/skuza"),
    ("vodka-releases", "https://github.com/skuza-oss/vodka/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
    // Hotwire credits (src/credits.ts)
    ("credit-larpcity", "https://github.com/larpcity/larp"),
    ("credit-vodka", "https://github.com/skuza-oss/vodka"),
    ("credit-victory", "https://github.com/Marvisak/VIctory"),
    ("credit-cnf", "https://github.com/roystonfernz21/CNF-larp-GTA-6"),
    ("credit-darner", "https://git.gtahub.st/TrustNo1/Darner"),
    ("credit-darner-gh", "https://github.com/tyr0nsur/Darner"),
    ("credit-xcl", "https://github.com/ivall/xcl"),
    ("credit-cel", "https://github.com/gamingwithhomie/larp"),
    ("credit-oceandrive", "https://oceanport.site/SpaYco/OceanDrive"),
    ("credit-ultrawide", "https://github.com/outcome/VI-Ultrawide"),
    ("credit-mfg", "https://github.com/dashdogy/MFG-Unlocker"),
    ("credit-tequila", "https://github.com/recompdev/tequila"),
    ("credit-kerosene", "https://kerosene.gg/"),
    ("credit-portwatch", "https://portwatch-vi.xyz/mods/"),
    ("credit-aviary", "https://github.com/CrumbleCode/aVIary-registry"),
    ("credit-fastermp", "https://fastermp.app"),
    ("credit-vise", "https://github.com/letilav0/VISE"),
];

/// The folder `vodka.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when vodka.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.larp_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

/// Hotwire: the picture levels (Console, Sharp, Pro) and the settings each sets.
#[tauri::command]
fn picture_levels() -> Vec<picture::Level> {
    picture::levels()
}

/// Hotwire: the recommended settings for this PC (Tools → Recommended for this PC).
#[tauri::command]
async fn pc_tuning(config: Config, values: settings::Values) -> Reply<tuning::Tuning> {
    async_runtime::spawn_blocking(move || tuning::for_this_pc(&values, &config.launch))
        .await
        .map_err(|error| error.to_string())
}

/// Hotwire: the NVIDIA shader heap upgrade card's status.
#[tauri::command]
async fn nv_heap(state: State<'_, Launcher>, config: Config) -> Reply<nvheap::NvHeap> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || nvheap::status(&config.paths.larp_exe, &root, pcsetup::facts().vram_gb))
        .await
        .map_err(|error| error.to_string())
}

/// Hotwire: applies the NVIDIA shader heap upgrade (one Admin prompt) and reads it back.
#[tauri::command]
async fn nv_heap_apply(state: State<'_, Launcher>, config: Config) -> Reply<nvheap::NvHeap> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || nvheap::apply(&config.paths.larp_exe, &root, pcsetup::facts().vram_gb))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[tauri::command]
fn import_saves(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(pcsetup::import_saves(&source, &data_dir))
}

/// Hotwire: the story slots in a data folder (yours, another launcher's or a snapshot's).
#[tauri::command]
fn save_slots(data_dir: PathBuf) -> Vec<saves::Slot> {
    saves::slots(&data_dir)
}

#[tauri::command]
fn snapshot_list(data_dir: PathBuf) -> Vec<saves::Snapshot> {
    saves::list(&data_dir)
}

#[tauri::command]
fn snapshot_take(state: State<'_, Launcher>, data_dir: PathBuf, label: String) -> Reply<saves::Snapshot> {
    let _settings = state.settings_io.lock().unwrap();
    reply(saves::take(&data_dir, &label))
}

#[tauri::command]
fn snapshot_restore(state: State<'_, Launcher>, data_dir: PathBuf, id: String) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(saves::restore(&data_dir, &id))
}

#[tauri::command]
fn snapshot_delete(state: State<'_, Launcher>, data_dir: PathBuf, id: String) -> Reply<()> {
    let _settings = state.settings_io.lock().unwrap();
    reply(saves::delete(&data_dir, &id))
}

/// Hotwire: opens a release page: VODKA's or Hotwire's own, nothing else.
#[tauri::command]
fn open_release_page(url: String) -> Reply<()> {
    reply((|| {
        const ALLOWED: &[&str] = &[
            "https://github.com/skuza-oss/vodka/releases/",
            "https://git.gtahub.st/skuza/vodka/releases/",
            "https://github.com/JRBleez/hotwire/releases/",
        ];
        ensure!(
            ALLOWED.iter().any(|p| url.starts_with(p)) && !url.contains(['"', ' ', '\n', '\r']),
            "Not a release page Hotwire opens"
        );
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer).arg(&url).spawn().context("Opening the page in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        open_url(url)
    })())
}

fn open_url(url: &str) -> Result<()> {
    let explorer = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .context("The Windows folder could not be located")?
        .join("explorer.exe");
    process::command(explorer).arg(url).spawn().context("Opening the link in your browser")?;
    Ok(())
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let logs = state.base.join("logs");
        fs::create_dir_all(&logs).context("Creating the logs folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(logs)
            .spawn()
            .context("Opening the logs folder")?;
        Ok(())
    })())
}

/// Hotwire: puts the PC to sleep (the Couch layout's menu).
#[tauri::command]
fn pc_sleep() -> Reply<()> {
    #[cfg(windows)]
    std::thread::spawn(|| unsafe {
        // Returns when the PC wakes, so it stays off the command's thread.
        let _ = windows::Win32::System::Power::SetSuspendState(false, false, false);
    });
    Ok(())
}

/// The build's identity (`build.rs`), kept in the executable as
/// `VODKA-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("VODKA-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

fn main() {
    std::hint::black_box(BUILD_ID);
    // Hotwire: Steam starts `Hotwire.exe --steam`. An older copy hands off to the newest one.
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let from_steam = args.iter().any(|a| a == steam::STEAM_ARG);
    if from_steam && let Some(code) = steam::hand_off(&args) {
        std::process::exit(code);
    }
    steam::note_this_copy();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            updater::cleanup_old_launcher();
            let user_data = Path::new("F:/UserData");
            let portable = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| dir.join("launcher-config.json").is_file());
            let base = if let Some(dir) = portable {
                dir
            } else if user_data.is_dir() {
                user_data.join("larp-launcher")
            } else {
                app.path().app_config_dir()?
            };
            // Hotwire: atlas data that still waits to be sent (atlas_share.rs).
            let base_for_atlas = base.clone();
            std::thread::spawn(move || atlas_share::retry(&base_for_atlas));
            let webview_data = base.join("webview");
            let base_for_steam = base.clone();
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
                steam_notice: Arc::default(),
            });
            let play_now = from_steam && steam::start_mode(&base_for_steam) == steam::StartMode::Game;
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .visible(!play_now)
                .build()?;
            if play_now {
                steam_play(app.handle());
            }
            // If Steam's entry points at a Hotwire.exe that's gone, point it here (while Steam is closed).
            std::thread::spawn(move || steam::repair_quietly(&base_for_steam));
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let _ = window.state::<Launcher>().runner.stop();
            }
            // Hotwire: while the game runs with Hotwire in the system tray, minimizing the
            // launcher (opened from the tray to check something) sends it back to the tray.
            if matches!(event, WindowEvent::Resized(_)) && window.is_minimized().unwrap_or(false) {
                tray::minimized(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            engine_defaults,
            open_controls,
            load_controls,
            save_controls,
            check_controls,
            reset_controls,
            load_advanced,
            save_advanced,
            list_layouts,
            save_layout,
            delete_layout,
            apply_layout,
            open_folder,
            hardware_info,
            displays,
            check_path,
            save_config,
            load_settings,
            save_settings,
            pc_tuning,
            nv_heap,
            nv_heap_apply,
            picture_levels,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            install_runtimes,
            import_runtime,
            enhancements,
            remove_runtime,
            engine_installed,
            open_release_page,
            open_logs,
            pc_sleep,
            open_link,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
            save_slots,
            snapshot_list,
            snapshot_take,
            snapshot_restore,
            snapshot_delete,
            mods_status,
            kerosene_latest,
            kerosene_install,
            kerosene_uninstall,
            mods_import,
            mods_check,
            mod_set_enabled,
            mods_set_on,
            mod_remove,
            store_list,
            store_installed,
            store_addons,
            store_plan,
            store_install,
            store_set_enabled,
            store_remove,
            store_packs,
            store_read_code,
            store_share_code,
            store_open_page,
            hotwire_update_check,
            hotwire_update_install,
            hotwire_versions,
            hotwire_release_notes,
            hotwire_install_version,
            report_bug,
            crash_overview,
            crash_clear,
            steam_status,
            steam_add,
            steam_remove,
            steam_set_start,
        ])
        .run(tauri::generate_context!())
        .expect("Hotwire failed to start");
}
