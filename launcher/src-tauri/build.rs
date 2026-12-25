use std::{env, fs, path::PathBuf};

fn emit_shipped_shaders() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    // Hotwire: the engine's shader sources live in engine/ (the VODKA subtree); a plain VODKA
    // checkout keeps them at the top. Without them every engine shader would look foreign.
    let shaders_dir = ["../../engine/shaders/replace", "../../shaders/replace"]
        .into_iter()
        .map(|p| manifest_dir.join(p))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| manifest_dir.join("../../engine/shaders/replace"));
    println!("cargo:rerun-if-changed={}", shaders_dir.display());

    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&shaders_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let shipped = match ext.to_ascii_lowercase().as_str() {
                "hlsl" => path.with_extension("dxil"),
                // The engine build ships these next to the compiled shaders (apps/larp/build.rs).
                "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs" => path,
                _ => continue,
            };
            if let Some(name) = shipped.file_name().and_then(|n| n.to_str()) {
                names.push(name.to_ascii_lowercase());
            }
        }
    }
    names.sort();
    names.dedup();

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut code = String::from("pub(crate) const SHIPPED_SHADERS: &[&str] = &[\n");
    for name in &names {
        code.push_str(&format!("    {name:?},\n"));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("shipped_shaders.rs"), code).unwrap();
}

/// Hotwire: this build's version with its test-build number (0.8.3.41), from the release tags:
/// `git describe` gives the last `v` tag and the commits since it. A four-part tag (v0.8.3.41)
/// counts on from its own number. Falls back to the package version without git.
fn emit_edit_version() {
    let pkg = env::var("CARGO_PKG_VERSION").unwrap();
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let git_dir = manifest_dir.join("../../.git");
    println!("cargo:rerun-if-changed={}", git_dir.join("HEAD").display());
    println!("cargo:rerun-if-changed={}", git_dir.join("refs/tags").display());
    let described = std::process::Command::new("git")
        .args(["describe", "--tags", "--match", "v*", "--long"])
        .current_dir(&manifest_dir)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    println!("cargo:rustc-env=HOTWIRE_EDIT_VERSION={}", edit_version(&described).unwrap_or(pkg));
}

fn edit_version(described: &str) -> Option<String> {
    let rest = described.strip_prefix('v')?;
    let (tag, tail) = rest.split_once('-')?;
    let since: u64 = tail.split('-').next()?.parse().ok()?;
    let parts: Vec<&str> = tag.split('.').collect();
    if parts.len() < 3 || parts.len() > 4 || parts.iter().any(|p| p.parse::<u64>().is_err()) {
        return None;
    }
    let edit = parts.get(3).map_or(0, |p| p.parse::<u64>().unwrap_or(0)) + since;
    let base = parts[..3].join(".");
    Some(if edit == 0 { base } else { format!("{base}.{edit}") })
}

fn main() {
    emit_edit_version();
    println!("cargo:rerun-if-changed=icons/icon.ico");
    // Release identity checked by scripts/build-release.ps1 (see apps/larp/build.rs).
    println!("cargo:rerun-if-env-changed=VODKA_BUILD_ID");
    let id = env::var("VODKA_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VODKA_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
    emit_shipped_shaders();
    tauri_build::build();
}
