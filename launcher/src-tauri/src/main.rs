#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bindings;
mod config;
mod controls;
mod engines;
mod hardware;
mod mods;
mod pcsetup;
mod process;
mod runtimes;
mod settings;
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
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
    /// Hotwire's engine reads controls.ini (LarpCity's format) instead of bindings.ini.
    hotwire_controls_ini: bool,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
        hotwire_controls_ini: config::HOTWIRE_USES_CONTROLS_INI,
    }
}

/// Hotwire: opens the engine's controls.ini (in Notepad or whatever opens .ini files).
#[tauri::command]
fn open_controls(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let config = Config::load(&state.base)?;
        let file = controls_path(&config)?;
        ensure!(file.is_file(), "No controls.ini yet: start the game once, or open F10 -> Controls in game");
        ensure!(
            file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")),
            "The controls path is not an .ini file"
        );
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer).arg(&file).spawn().context("Opening controls.ini")?;
        Ok(())
    })())
}

/// Hotwire: where the engine's controls.ini (LarpCity's format) is for the active config: the
/// Bindings path when set, else beside the engine program.
fn controls_path(config: &Config) -> Result<PathBuf> {
    ensure!(config.uses_controls_ini(), "This engine reads its keys from bindings.ini");
    if !config.paths.bindings.as_os_str().is_empty() {
        return Ok(config.paths.bindings.clone());
    }
    config
        .paths
        .larp_exe
        .parent()
        .map(|root| root.join("controls.ini"))
        .context("Set up the engine first")
}

/// Hotwire: the engine's keys (controls.ini), or the Classic PC layout when there is no file yet.
#[tauri::command]
fn load_controls(state: State<'_, Launcher>, config: Config) -> Reply<controls::ControlsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply(controls_path(&config).and_then(|path| controls::load(&path)))
}

/// Hotwire: writes changed keys into controls.ini (refused while the game runs:
/// its F10 menu writes the same file).
#[tauri::command]
fn save_controls(
    state: State<'_, Launcher>,
    config: Config,
    changes: std::collections::BTreeMap<String, String>,
) -> Reply<controls::ControlsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        ensure!(!state.runner.busy(), "Close the game first: its F10 menu writes controls.ini while it runs");
        controls::save(&controls_path(&config)?, &changes)
    })())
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
async fn mods_import(state: State<'_, Launcher>, config: Config, files: Vec<PathBuf>, replace_loader: bool) -> Reply<Vec<String>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || reply(mod_operation(&state, &config, |layout| mods::import(layout, &files, replace_loader))))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn mod_set_enabled(state: State<'_, Launcher>, config: Config, name: String, enabled: bool) -> Reply<()> {
    reply(mod_operation(&state, &config, |layout| mods::set_enabled(layout, &name, enabled)))
}

#[tauri::command]
fn mod_remove(state: State<'_, Launcher>, config: Config, name: String) -> Reply<()> {
    reply(mod_operation(&state, &config, |layout| mods::remove(layout, &name)))
}

/// Hotwire: suggested paths for an engine, from where its program is (an empty path for
/// Hotwire's engine means the one bundled with Hotwire).
#[tauri::command]
fn engine_defaults(state: State<'_, Launcher>, engine: String, exe: PathBuf) -> config::Paths {
    config::engine_defaults(&engine, &exe, &state.base)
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
    let controls_ini = Config::load(&state.base).is_ok_and(|c| c.uses_controls_ini());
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
    let controls_ini = Config::load(&state.base).is_ok_and(|c| c.uses_controls_ini());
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
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Runtime installation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    // Hotwire's engine: Kerosene doesn't recognise hotwire-core.exe by name yet, so give it VODKA's hotkeys.
    if config.engine == "hotwire"
        && let Ok(layout) = mods::Layout::for_config(&config)
        && let Err(error) = mods::kerosene_vodka_keys(&layout)
    {
        eprintln!("Kerosene hotkeys: {error:#}");
    }
    reply(state.runner.start(app, &state.base, config, kind, changes))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
async fn runtime_status(larp_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&larp_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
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
        "Close the game first, then install"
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

/// One install or update at a time, and never while the game runs.
fn engine_operation<T>(state: &Launcher, action: impl FnOnce() -> Result<T>) -> Result<T> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Another install or update is already running"))?;
    ensure!(!state.runner.busy(), "Close the game first, then update");
    action()
}

#[tauri::command]
fn engine_installed(engine: String, exe: PathBuf, gpu: String) -> Reply<engines::Installed> {
    reply(engines::Engine::parse(&engine).map(|e| engines::installed(e, &exe, &gpu)))
}

#[tauri::command]
async fn engine_latest(engine: String, gpu: String, include_test: bool) -> Reply<engines::Release> {
    async_runtime::spawn_blocking(move || reply(engines::Engine::parse(&engine).and_then(|e| engines::latest(e, &gpu, include_test))))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn engine_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    engine: String,
    exe: PathBuf,
    gpu: String,
    include_test: bool,
) -> Reply<engines::Installed> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(engine_operation(&state, || engines::update(&app, engines::Engine::parse(&engine)?, &exe, &gpu, include_test)))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn engine_download(
    app: AppHandle,
    state: State<'_, Launcher>,
    engine: String,
    parent: PathBuf,
    gpu: String,
    include_test: bool,
) -> Reply<PathBuf> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(engine_operation(&state, || engines::download_fresh(&app, engines::Engine::parse(&engine)?, &parent, &gpu, include_test)))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn engine_rollback(state: State<'_, Launcher>, engine: String, exe: PathBuf, gpu: String) -> Reply<engines::Installed> {
    reply(engine_operation(&state, || engines::roll_back(engines::Engine::parse(&engine)?, &exe, &gpu)))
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
    ("credit-kerosene", "https://kerosene.gg/"),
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

/// Hotwire: opens an engine's release page. Only the engines' own release pages are allowed.
#[tauri::command]
fn open_release_page(url: String) -> Reply<()> {
    reply((|| {
        const ALLOWED: &[&str] = &[
            "https://github.com/skuza-oss/vodka/releases/",
            "https://git.gtahub.st/skuza/vodka/releases/",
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
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the link in your browser")?;
        Ok(())
    })())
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

/// The build's identity (`build.rs`), kept in the executable as
/// `VODKA-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("VODKA-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

fn main() {
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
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
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
            });
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let _ = window.state::<Launcher>().runner.stop();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            engine_defaults,
            open_controls,
            load_controls,
            save_controls,
            open_folder,
            hardware_info,
            check_path,
            save_config,
            load_settings,
            save_settings,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            runtime_status,
            install_runtimes,
            import_runtime,
            engine_installed,
            engine_latest,
            engine_update,
            engine_download,
            engine_rollback,
            open_release_page,
            open_logs,
            open_link,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
            mods_status,
            kerosene_latest,
            kerosene_install,
            kerosene_uninstall,
            mods_import,
            mod_set_enabled,
            mod_remove,
        ])
        .run(tauri::generate_context!())
        .expect("Hotwire failed to start");
}
