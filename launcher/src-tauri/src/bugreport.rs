//! Hotwire's "Report a bug": a report zip and GitHub's bug form, filled in.
//!
//! The button saves a zip (`crash-reports\bug-reports\<UTC time>.zip`: what this PC is, the end of
//! `launcher.log` and `crashes.log`, `settings.ini`, the key file and the launcher's settings, the
//! Windows user name hidden, as in crash reports). For a crash, its crash report's zip is used
//! instead. Then it shows the zip in Explorer and opens the bug form
//! (`.github/ISSUE_TEMPLATE/bug_report.yml`) with the versions and hardware filled in through the
//! form's URL fields. GitHub takes files only from a signed-in person, so they drag the zip in.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::{
    config::Config,
    crashes::{self, crash_log, redact, tail, user, zip_dir},
};

pub const FORM: &str = "https://github.com/JRBleez/hotwire/issues/new";
const KEEP: usize = 5;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct System {
    pub hotwire: String,
    pub engine: String,
    pub gpu: String,
    pub driver: String,
    pub cpu: String,
    pub ram: String,
    pub os: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BugReport {
    pub zip: String,
    pub url: String,
    /// Whether the browser opened; when not, the page offers the link to paste.
    pub opened: bool,
}

fn reg(key: &str, name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        let out = crate::process::command("reg").args(["query", key, "/v", name]).output().ok()?;
        crate::steam::reg_value(&String::from_utf8_lossy(&out.stdout), name).filter(|v| !v.is_empty())
    }
    #[cfg(not(windows))]
    {
        let _ = (key, name);
        None
    }
}

/// "Windows 11 Pro 24H2 (build 26100)": the registry still says Windows 10 on 11, so the build decides.
pub fn windows_name(product: &str, display: Option<&str>, build: Option<u32>) -> String {
    let product = if build.is_some_and(|b| b >= 22_000) { product.replacen("Windows 10", "Windows 11", 1) } else { product.to_owned() };
    let mut out = product;
    if let Some(d) = display {
        out.push(' ');
        out.push_str(d);
    }
    if let Some(b) = build {
        out.push_str(&format!(" (build {b})"));
    }
    out
}

pub fn system(config: &Config) -> System {
    let hw = crate::pcsetup::hardware();
    let nt = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let os = reg(nt, "ProductName")
        .map(|p| {
            let display = reg(nt, "DisplayVersion");
            let build = reg(nt, "CurrentBuild").and_then(|b| b.parse().ok());
            windows_name(&p, display.as_deref(), build)
        })
        .unwrap_or_default();
    let engine = crate::engines::Engine::parse(&config.engine)
        .ok()
        .map(|e| crate::engines::installed(e, &config.paths.larp_exe, ""))
        .and_then(|found| found.build_line.or(found.version))
        .unwrap_or_else(|| config.engine.clone());
    System {
        hotwire: crate::updater::CURRENT_VERSION.to_owned(),
        engine,
        gpu: if hw.gpu.is_empty() { String::new() } else { format!("{} ({:.0} GB)", hw.gpu, hw.vram_gb) },
        driver: hw.nvidia_driver.unwrap_or_default(),
        cpu: reg(r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
            .map(|c| c.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default(),
        ram: if hw.ram_gb > 0.0 { format!("{:.0} GB", hw.ram_gb) } else { String::new() },
        os,
    }
}

/// Percent-encodes a URL query value (RFC 3986 unreserved characters stay).
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The bug form with these fields filled in (each field's `id` in bug_report.yml).
pub fn form_url(system: &System, what: Option<&str>) -> String {
    let mut url = format!("{FORM}?template=bug_report.yml&title={}", encode("[Bug]: "));
    let fields = [
        ("hotwire", system.hotwire.as_str()),
        ("engine", system.engine.as_str()),
        ("gpu", system.gpu.as_str()),
        ("driver", system.driver.as_str()),
        ("cpu", system.cpu.as_str()),
        ("ram", system.ram.as_str()),
        ("os", system.os.as_str()),
        ("what", what.unwrap_or("")),
    ];
    for (id, value) in fields {
        if !value.is_empty() {
            url.push_str(&format!("&{id}={}", encode(value)));
        }
    }
    url
}

fn system_text(s: &System) -> String {
    format!(
        "Hotwire bug report\n\nHotwire: {}\nEngine: {}\nGraphics card: {}\nNVIDIA driver: {}\nCPU: {}\nRAM: {}\nWindows: {}\nSaved: {} UTC\n",
        s.hotwire,
        s.engine,
        s.gpu,
        if s.driver.is_empty() { "-" } else { &s.driver },
        s.cpu,
        s.ram,
        s.os,
        crashes::human(crashes::now()),
    )
}

fn bug_dir(base: &Path) -> PathBuf {
    crashes::dir(base).join("bug-reports")
}

fn prune(base: &Path) {
    let mut zips: Vec<PathBuf> = fs::read_dir(bug_dir(base))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .collect();
    zips.sort();
    let extra = zips.len().saturating_sub(KEEP);
    for old in zips.into_iter().take(extra) {
        let _ = fs::remove_file(old);
    }
}

/// Writes a bug report's files and zips them; returns the zip.
pub fn bundle(base: &Path, config: &Config, root: &Path, system: &System) -> Result<PathBuf> {
    let folder = bug_dir(base).join(crashes::stamp(crashes::now()));
    fs::create_dir_all(&folder).with_context(|| format!("Creating {}", folder.display()))?;
    let user = user();
    let user = user.as_deref();
    let write = |name: &str, text: &str| fs::write(folder.join(name), redact(text, user));
    write("system.txt", &system_text(system))?;
    if let Ok(text) = fs::read_to_string(base.join("logs").join("launcher.log")) {
        write("launcher.log", &tail(&text, 500))?;
    }
    if let Some(log) = crash_log(config, root)
        && let Ok(text) = fs::read_to_string(log)
    {
        write("crashes.log", &tail(&text, 200))?;
    }
    if let Ok(text) = fs::read_to_string(crate::settings::path(&config.paths.data_dir)) {
        write("settings.ini", &text)?;
    }
    if let Some(keys) = config.hotwire_controls_path()
        && let Ok(text) = fs::read_to_string(keys)
    {
        write("hotwire-controls.ini", &text)?;
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        write("launcher-config.json", &json)?;
    }
    let zip = zip_dir(&folder)?;
    let _ = fs::remove_dir_all(&folder);
    prune(base);
    Ok(zip)
}

/// The crash report's zip and its "What happened" line, by the report's name.
fn crash_zip(base: &Path, id: &str) -> Result<(PathBuf, Option<String>)> {
    anyhow::ensure!(!id.is_empty() && !id.contains(['/', '\\', '.']), "Unknown crash report");
    let dir = crashes::dir(base).join(id);
    let zip = dir.with_extension("zip");
    let zip = if zip.is_file() { zip } else { zip_dir(&dir)? };
    let what = fs::read_to_string(dir.join("summary.txt")).ok().and_then(|t| {
        let played = t.lines().find_map(|l| l.strip_prefix("Played: ")).unwrap_or("");
        let happened = t.lines().find_map(|l| l.strip_prefix("What happened: "))?;
        Some(format!("The game crashed ({played}).\n{happened}\n\nWhat I was doing: "))
    });
    Ok((zip, what))
}

/// Makes the report, shows its zip in Explorer and opens the filled-in bug form.
pub fn report(base: &Path, config: &Config, root: &Path, crash: Option<&str>) -> Result<BugReport> {
    let system = system(config);
    let (zip, what) = match crash {
        Some(id) => crash_zip(base, id)?,
        None => (bundle(base, config, root, &system)?, None),
    };
    let url = form_url(&system, what.as_deref());
    #[allow(unused_mut)]
    let mut opened = false;
    #[cfg(windows)]
    {
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        // The form first, so Explorer with the zip lands on top for dragging.
        // If it fails, the page copies the form link for the user instead.
        opened = crate::process::open_url(&url).is_ok();
        let _ = crate::process::command(&explorer).arg(format!("/select,{}", zip.display())).spawn();
    }
    Ok(BugReport { zip: zip.display().to_string(), url, opened })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_url_carries_each_field_encoded() {
        let s = System {
            hotwire: "0.8.2".into(),
            engine: "hotwire-core 0.7.2 (VODKA 0.7.5)".into(),
            gpu: "NVIDIA GeForce RTX 4070 Ti SUPER (16 GB)".into(),
            driver: String::new(),
            cpu: "12th Gen Intel(R) Core(TM) i7-12700K".into(),
            ram: "32 GB".into(),
            os: "Windows 11 Pro 24H2 (build 26100)".into(),
        };
        let url = form_url(&s, Some("Crashed & froze"));
        assert!(url.starts_with("https://github.com/JRBleez/hotwire/issues/new?template=bug_report.yml&title=%5BBug%5D%3A%20"));
        assert!(url.contains("&hotwire=0.8.2&engine=hotwire-core%200.7.2%20%28VODKA%200.7.5%29"));
        assert!(url.contains("&cpu=12th%20Gen%20Intel%28R%29%20Core%28TM%29%20i7-12700K"));
        assert!(url.contains("&what=Crashed%20%26%20froze"));
        assert!(!url.contains("&driver="), "empty fields are left out");
        assert!(url.len() < 2000);
    }

    #[test]
    fn windows_11_is_named_by_its_build() {
        assert_eq!(windows_name("Windows 10 Pro", Some("24H2"), Some(26100)), "Windows 11 Pro 24H2 (build 26100)");
        assert_eq!(windows_name("Windows 10 Home", Some("22H2"), Some(19045)), "Windows 10 Home 22H2 (build 19045)");
    }

    #[test]
    fn a_bundle_is_a_zip_with_the_logs_and_no_user_name() {
        let base = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        fs::create_dir_all(base.path().join("logs")).unwrap();
        let name = std::env::var("USERNAME").unwrap_or_else(|_| "Someone".into());
        unsafe { std::env::set_var("USERNAME", &name) };
        fs::write(base.path().join("logs").join("launcher.log"), format!("[launcher] C:\\Users\\{name}\\x\n")).unwrap();
        let mut config = Config::initial(base.path());
        config.paths.data_dir = data.path().to_owned();
        let zip = bundle(base.path(), &config, data.path(), &System::default()).unwrap();
        assert!(zip.is_file() && zip.extension().unwrap() == "zip");
        let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
        let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
        assert!(names.iter().any(|n| n.ends_with("/system.txt")) && names.iter().any(|n| n.ends_with("/launcher.log")));
        let log = names.iter().find(|n| n.ends_with("/launcher.log")).unwrap().clone();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut archive.by_name(&log).unwrap(), &mut text).unwrap();
        if name.len() > 1 {
            assert!(text.contains(r"C:\Users\<you>\x"), "{text}");
        }
        assert!(crashes::overview(base.path()).reports.is_empty(), "bug reports aren't crash reports");
    }
}
