//! Hotwire: its engine. `hotwire-core.exe` (Hotwire's own engine, built from VODKA, in `engine\`
//! beside Hotwire.exe) comes with Hotwire and updates with it. Its version is on the first line of
//! the `BUILD.txt` beside it: `hotwire-core 0.1.0 (VODKA 0.7.0) <commit>`.
//!
//! VODKA is no longer offered here (25 Dec 2026): it is its own program, credited in Hotwire.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Result, bail};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Hotwire,
}

impl Engine {
    pub fn parse(id: &str) -> Result<Self> {
        match id {
            "hotwire" => Ok(Self::Hotwire),
            "vodka" => bail!("Hotwire runs on its own engine only. VODKA is its own program now: download it from its own page."),
            _ => bail!("Unknown engine {id}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub found: bool,
    pub dir: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub version: Option<String>,
    /// What `BUILD.txt` says, for display.
    pub build_line: Option<String>,
}

fn first_line(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(200).collect())
}

pub fn installed(engine: Engine, exe: &Path, _gpu: &str) -> Installed {
    if exe.as_os_str().is_empty() || !exe.is_file() {
        return Installed::default();
    }
    match engine {
        Engine::Hotwire => {
            let dir = exe.parent().map(Path::to_owned).unwrap_or_default();
            let line = first_line(&dir.join("BUILD.txt"));
            // `hotwire-core <version> <commit>`: Hotwire's own version, four parts on a test build
            // (0.8.3.84). An older line had the engine's own version and its base in brackets.
            let version = line.as_deref().and_then(|l| l.split_whitespace().nth(1)).and_then(|token| {
                let ok = !token.is_empty() && token.split('.').count() >= 3 && token.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
                ok.then(|| token.to_owned())
            });
            Installed { found: true, dir: Some(dir), exe: Some(exe.to_owned()), version, build_line: line }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotwire_engine_version_from_build_txt() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("hotwire-core.exe");
        fs::write(&exe, "x").unwrap();
        fs::write(dir.path().join("BUILD.txt"), "hotwire-core 0.1.0 (VODKA 0.7.0) 0123456789ab\nmore\n").unwrap();
        let now = installed(Engine::Hotwire, &exe, "");
        assert!(now.found);
        assert_eq!(now.version.as_deref(), Some("0.1.0"));
        fs::write(dir.path().join("BUILD.txt"), "hotwire-core 0.8.3.84 0123456789ab\nmore\n").unwrap();
        assert_eq!(installed(Engine::Hotwire, &exe, "").version.as_deref(), Some("0.8.3.84"));
        assert_eq!(Engine::parse("hotwire").unwrap(), Engine::Hotwire);
        assert!(Engine::parse("vodka").is_err());
        assert!(Engine::parse("larpcity").is_err());
    }
}
