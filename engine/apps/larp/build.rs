//! Exports the two data symbols the D3D12 loader reads to pick the Agility
//! SDK's runtime (`src/agility.rs`), and compiles the replacement shaders.
//!
//! The replacement shaders (`shaders/replace/`, its `README.md`) are loaded
//! by the layer from `target/shader-replace/`, compiled. They are compiled
//! here so that no build of the program leaves them out or behind their
//! sources: each `<16 hex>.<stage>.hlsl` into `<16 hex>.<stage>.dxil` when
//! that is missing or older than the source or than any include (`*.hlsli`,
//! `*.h` under `shaders/`); and a `.views` or `.interface` file beside a
//! source is copied beside the output. A file that fails, or is misnamed,
//! fails the build.
//!
//! The compiler is dxc: the one `DXC` names, else on a Windows host the
//! newest of the Windows Kits, else `dxc` on the path. Flags: `-O3` (dxc's
//! default, stated), plus a separate -Od tiled-shadow variant for affected
//! Blackwell drivers. Validation is on and also writes the container's hash
//! (native D3D12 refuses a container without one outside developer mode);
//! `-Qstrip_reflect` drops the reflection part, which no runtime reads.
//!
//! The script runs again when anything under `shaders/` changes, and when
//! the output folder does: a compiled file taken out of it (to see a fault
//! go with a replacement) is put back by the next build. A build that
//! wrote into that folder is therefore followed by one more run of the
//! script, which writes nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[path = "build_support/shader_output.rs"]
mod shader_output;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Set by hand for a training build (Cargo.toml, `pgo-flush`).
    println!("cargo:rustc-check-cfg=cfg(pgo_flush)");
    println!("cargo:rerun-if-changed=build_support/shader_output.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
    }
    replacements();
    hotwire_icon();
    build_id();
}

/// Embeds `VODKA_BUILD_ID` (set by `scripts/build-release.ps1` to the commit
/// and a per-build nonce; `dev` otherwise) as `BUILD_ID` in `main.rs`. The
/// release script looks for that exact text in the executable it packages,
/// so it cannot ship an executable left over from an earlier build.
fn build_id() {
    println!("cargo:rerun-if-env-changed=VODKA_BUILD_ID");
    let id = std::env::var("VODKA_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VODKA_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
}

/// A replacement's stage names and dxc's target profiles.
const STAGES: [(&str, &str); 4] = [("compute", "cs_6_6"), ("pixel", "ps_6_6"), ("vertex", "vs_6_6"), ("mesh", "ms_6_6")];

/// The target profile of a file named `<16 hex>.<stage>` (without its
/// extension); `None` for any other name.
fn profile(name: &str) -> Option<&'static str> {
    let (hash, stage) = name.split_once('.')?;
    if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    STAGES.iter().find(|(s, _)| *s == stage).map(|(_, p)| *p)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The newest include under `dir`, by modification time.
fn newest_include(dir: &Path, newest: &mut Option<SystemTime>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            newest_include(&path, newest);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("hlsli" | "h")) {
            *newest = (*newest).max(modified(&path));
        }
    }
}

fn dxc() -> PathBuf {
    if let Some(named) = std::env::var_os("DXC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "dxc".into()
}

/// Replacement compute shaders that also build an NVAPI op98 variant. The
/// program holds these itself (`src/op98.rs`, in this order): launchers up to
/// 1.1.3 refuse an update whose shader folder has files they do not know.
const NVAPI_OP98_SHADERS: [&str; 6] = [
    "08e50a381bf0a55d.compute",
    "0fa0a1fcb90a8d21.compute",
    "381ef16494cc782d.compute",
    "41d9434155880e8a.compute",
    "6d7fe7745ab9c6d8.compute",
    "8e5d070d8d4793ea.compute",
];

/// Fast Lighting (`shaders/fast-lighting`): the programs whose rays end early, and after
/// how many metres. The program holds them itself, as it does the op98 forms.
const FAST_RAYS: [(&str, &str); 23] = [
    // Indirect light: the irradiance cache, its rays to the sun, the first gather, the screen's probes.
    ("a74a0746279f960d", "20.0f"),
    ("b58eb3ca6ee46427", "20.0f"),
    ("5f13c9550dc4ab39", "20.0f"),
    ("f607780aa8e502d0", "20.0f"),
    ("aeb93e0888250bd3", "20.0f"),
    ("3592426e3e9142d8", "20.0f"),
    ("0f9382de73901605", "20.0f"),
    ("ca91c1392fd098a4", "20.0f"),
    ("f76abe011ea678b3", "20.0f"),
    ("d5f6125b52723fc9", "20.0f"),
    ("9ac4b1d124bf5473", "20.0f"),
    ("f22a76fcb967ee59", "20.0f"),
    ("3adb6fc86da11a5b", "20.0f"),
    ("306e8053bb5c7b83", "20.0f"),
    // Reflections.
    ("be59cd593738e557", "40.0f"),
    ("08e50a381bf0a55d", "40.0f"),
    ("0fa0a1fcb90a8d21", "40.0f"),
    ("381ef16494cc782d", "40.0f"),
    ("41d9434155880e8a", "40.0f"),
    ("6d7fe7745ab9c6d8", "40.0f"),
    ("8e5d070d8d4793ea", "40.0f"),
    // Light on transparent things.
    ("3d121c93c7f9a057", "14.0f"),
    ("36f04a4ed0ad1d9b", "14.0f"),
];

/// Writes one source per program of [`FAST_RAYS`] that includes the program after
/// `capped.hlsli`, and gives them with what each compiles to.
fn fast_rays(target: &Path, failed: &mut Vec<String>) -> Vec<(PathBuf, PathBuf, bool)> {
    let dir = target.join("fast-rays");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rustc-env=HOTWIRE_FAST_RAYS_DIR={}", dir.display());
    let mut sources = Vec::new();
    for (name, cap) in FAST_RAYS {
        // From `target/fast-rays`.
        let text = format!(
            "#define FAST_RAYS_CAP {cap}\n#include \"../../shaders/fast-lighting/capped.hlsli\"\n\
             #include \"../../shaders/replace/{name}.compute.hlsl\"\n"
        );
        let source = dir.join(format!("{name}.hlsl"));
        if std::fs::read_to_string(&source).ok().as_deref() != Some(&text)
            && let Err(e) = std::fs::write(&source, text)
        {
            failed.push(format!("{}: {e}", source.display()));
        }
        sources.push((source.clone(), dir.join(format!("{name}.dxil")), false));
        if NVAPI_OP98_SHADERS.iter().any(|s| s.starts_with(name)) {
            sources.push((source, dir.join(format!("{name}.op98.dxil")), true));
        }
    }
    sources
}

/// One file compiled; written beside the output and renamed, so a reader
/// never sees half a file, and on failure the old output stays.
fn compile(dxc: &Path, from: &Path, to: &Path, profile: &str, flags: &[&str]) -> Result<(), String> {
    let part = to.with_extension("dxil.part");
    let run = Command::new(dxc)
        .args(["-nologo", "-T", profile, "-E", "main", "-HV", "2021"])
        .args(flags)
        .arg("-Qstrip_reflect")
        .arg(from)
        .arg("-Fo")
        .arg(&part)
        .output()
        .map_err(|e| format!("dxc ({}) did not start: {e}; name the compiler in DXC", dxc.display()))?;
    if !run.status.success() {
        return Err(format!("{}:\n{}", from.display(), String::from_utf8_lossy(&run.stderr)));
    }
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))
}

/// The loader checks beside the executable and two directories above it.
/// Only the usual `target/<triple>/<profile>` layout reaches the packager's
/// shader folder that way. Stage the same files beside other Cargo builds.
fn stage_replacements(out: &Path, built: &[PathBuf]) {
    let cargo_out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    // <profile>/build/larp-<hash>/out
    let Some(bin) = cargo_out.ancestors().nth(2)
        .filter(|p| p.ends_with("build")).and_then(Path::parent) else {
        println!("cargo:warning=Cannot locate the profile folder from {}", cargo_out.display());
        return;
    };
    if bin.ancestors().nth(2) == out.parent() {
        return;
    }
    let dir = bin.join("shader-replace");
    println!("cargo:rerun-if-changed={}", dir.display());
    let stage = |dir: &Path, files: &[PathBuf]| {
        if !shader_output::stage(dir, files).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            println!("cargo:warning=Leaving custom shader folder intact: {}", dir.display());
            return false;
        }
        true
    };
    if stage(&dir, built) {
        let sidecar = out.join("nvidia-od").join("191ecaed66eea3b1.compute.dxil");
        if sidecar.is_file() {
            stage(&dir.join("nvidia-od"), &[sidecar]);
        }
    }
}

// The output directory is locked across builds. Within a build every job
// owns a distinct destination (and staging file). Limit parallel DXC memory
// use even on large machines, and keep cargo -j1 serial.
fn compile_pending(jobs: Vec<(&Path, PathBuf, &str, &[&str])>, failed: &mut Vec<String>) {
    if jobs.is_empty() {
        return;
    }
    let compiler = dxc();
    let workers = std::env::var("NUM_JOBS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 4)
        .min(jobs.len());
    let queue = std::sync::Mutex::new(jobs.into_iter());
    let worker = || {
        std::iter::from_fn(|| queue.lock().unwrap().next())
            .filter_map(|(from, to, profile, flags)| compile(&compiler, from, &to, profile, flags).err())
            .collect::<Vec<_>>()
    };
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..workers).map(|_| scope.spawn(worker)).collect();
        failed.extend(worker());
        for handle in others {
            failed.extend(handle.join().unwrap());
        }
    });
    failed.sort_unstable();
}

fn replacements() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let shaders = repo.join("shaders");
    let sources = shaders.join("replace");
    let out = repo.join("target").join("shader-replace");
    println!("cargo:rerun-if-changed={}", shaders.display());
    println!("cargo:rerun-if-changed={}", out.display());
    println!("cargo:rerun-if-env-changed=DXC");
    let Ok(entries) = std::fs::read_dir(&sources) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    std::fs::create_dir_all(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    // Debug, release and cross-target builds share this output, even with
    // separate Cargo target directories. Serialize the freshness check and
    // publication so another build cannot rename the same DXC staging file.
    let guard = std::fs::File::options().create(true).truncate(false).read(true).write(true)
        .open(repo.join("target").join("shader-replace.lock"))
        .expect("open shader replacement build lock");
    guard.lock().expect("lock shader replacement outputs");
    let mut include = None;
    newest_include(&shaders, &mut include);
    let mut jobs = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut built = Vec::new();
    for path in &files {
        let (Some(name), Some(kind)) =
            (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|e| e.to_str()))
        else {
            continue;
        };
        if !matches!(kind, "hlsl" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs") {
            continue;
        }
        let Some(profile) = profile(name) else {
            failed.push(format!("{}: not named <16 hex digits>.<compute|pixel|vertex|mesh>.{kind}", path.display()));
            continue;
        };
        let from = modified(path);
        let extension = if kind == "hlsl" { "dxil" } else { kind };
        let to = out.join(format!("{name}.{extension}"));
        built.push(to.clone());
        if kind != "hlsl" {
            if modified(&to) < from
                && let Err(e) = std::fs::copy(path, &to)
            {
                failed.push(format!("{}: {e}", to.display()));
            }
            continue;
        }
        let fresh = |to: &Path| modified(to).is_some_and(|made| Some(made) >= from && Some(made) >= include);
        if !fresh(&to) {
            jobs.push((path.as_path(), to, profile, &["-O3"][..]));
        }
        if name == "191ecaed66eea3b1.compute" {
            let dir = out.join("nvidia-od");
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            println!("cargo:rerun-if-changed={}", dir.display());
            let od = dir.join(format!("{name}.dxil"));
            if !fresh(&od) {
                jobs.push((path.as_path(), od, profile, &["-Od"][..]));
            }
        }
        if NVAPI_OP98_SHADERS.contains(&name) {
            let dir = out.with_file_name("nvidia-op98");
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            println!("cargo:rerun-if-changed={}", dir.display());
            let op98 = dir.join(format!("{name}.dxil"));
            if !fresh(&op98) {
                jobs.push((path.as_path(), op98, profile, &["-O3", "-D", "LARP_NVAPI_OP98=1"][..]));
            }
        }
    }
    let fast = fast_rays(&repo.join("target"), &mut failed);
    for (source, to, op98) in &fast {
        let program = sources.join(format!("{}.compute.hlsl", source.file_stem().unwrap().to_string_lossy()));
        let from = modified(source).max(modified(&program)).max(include);
        if modified(to).is_none_or(|made| Some(made) < from) {
            let flags: &[&str] = if *op98 { &["-O3", "-D", "LARP_NVAPI_OP98=1"] } else { &["-O3"] };
            jobs.push((source.as_path(), to.clone(), "cs_6_6", flags));
        }
    }
    compile_pending(jobs, &mut failed);
    assert!(failed.is_empty(), "replacement shaders:\n{}", failed.join("\n"));
    println!("cargo:rustc-env=VODKA_OP98_DIR={}", out.with_file_name("nvidia-op98").display());
    stage_replacements(&out, &built);
}

/// Hotwire: embeds Hotwire's icon (the launcher's `icon.ico`) in hotwire-core.exe as icon
/// resource 1, for Explorer, the taskbar and the game window (`larp-hle` `lifecycle.rs`).
/// Needs the Windows SDK's rc.exe (MSVC builds on Windows); without it the exe has no icon.
fn hotwire_icon() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest.join("../../../launcher/src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let Ok(icon) = icon.canonicalize() else {
        println!("cargo:warning=Hotwire icon not found; hotwire-core.exe gets no icon");
        return;
    };
    let rc = rc_exe();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let script = out.join("hotwire-icon.rc");
    let res = out.join("hotwire-icon.res");
    let path = icon.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    if std::fs::write(&script, format!("1 ICON \"{path}\"\n")).is_err() {
        return;
    }
    let made = Command::new(&rc).arg("/nologo").arg("/fo").arg(&res).arg(&script).status();
    match made {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        other => println!("cargo:warning=rc.exe ({}) did not make the icon resource: {other:?}", rc.display()),
    }
}

/// The Windows SDK's resource compiler: `RC` if named, else the newest Windows Kit's, else
/// `rc` on the path.
fn rc_exe() -> PathBuf {
    println!("cargo:rerun-if-env-changed=RC");
    if let Some(named) = std::env::var_os("RC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("rc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "rc".into()
}
