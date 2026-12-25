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

type VersionKey = (u32, u32, u32, u8, u32);

/// `v1.2.6-rc.1`, `v1.2.4-amd`, `v1.2.6-linux-rc.1`, `0.7.0` → version text and sort key.
/// Build-name suffixes (amd, arc, linux...) aren't part of the version.
fn parse_version(text: &str) -> Option<(String, VersionKey)> {
    let t = text.trim();
    let start = t.find(|c: char| c.is_ascii_digit())?;
    let rest = &t[start..];
    let core_end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let core = rest[..core_end].trim_end_matches('.');
    let mut nums = core.split('.').map(|n| n.parse::<u32>());
    let major = nums.next()?.ok()?;
    let minor = nums.next()?.ok()?;
    let patch = nums.next()?.ok()?;
    let tail = rest[core_end..].to_ascii_lowercase();
    let mut rank = 9u8;
    let mut n = 0u32;
    let mut label = String::new();
    for (word, r) in [("alpha", 1u8), ("beta", 2), ("rc", 3), ("pre", 0), ("test", 0)] {
        if let Some(at) = tail.split(['-', '_', ' ']).position(|part| part.starts_with(word)) {
            let part = tail.split(['-', '_', ' ']).nth(at).unwrap_or_default();
            let digits: String = part[word.len()..].trim_start_matches('.').chars().take_while(char::is_ascii_digit).collect();
            rank = r;
            n = digits.parse().unwrap_or(0);
            label = if digits.is_empty() { format!("-{word}") } else { format!("-{word}.{digits}") };
            break;
        }
    }
    Some((format!("{major}.{minor}.{patch}{label}"), (major, minor, patch, rank, n)))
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
            let version = line
                .as_deref()
                .map(|l| l.trim_start_matches(|c: char| !c.is_ascii_whitespace()))
                .and_then(parse_version)
                .map(|(v, _)| v);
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
        assert_eq!(Engine::parse("hotwire").unwrap(), Engine::Hotwire);
        assert!(Engine::parse("vodka").is_err());
        assert!(Engine::parse("larpcity").is_err());
    }
}
