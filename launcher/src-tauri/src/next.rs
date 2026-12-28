//! Hotwire: what was chosen in the game's F10 menu for after it closes.
//!
//! The engine writes a small file the launcher names in `HOTWIRE_NEXT_FILE` (`hotwire_game.rs` in
//! the engine): `after = restart | desktop`, `vsync = on | off`, `tearing = on | off`, each line
//! only when chosen. It is read and removed when the game ends.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::Config;

pub const ENV: &str = "HOTWIRE_NEXT_FILE";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Next {
    /// Play again.
    pub restart: bool,
    /// Close Hotwire too.
    #[serde(skip)]
    pub desktop: bool,
    pub vsync: Option<bool>,
    pub tearing: Option<bool>,
}

/// The file for the game about to start, with nothing left of an earlier run.
pub fn prepare(base: &Path) -> PathBuf {
    let path = base.join("hotwire-next.txt");
    let _ = fs::remove_file(&path);
    path
}

/// Reads and removes the file of the game that ended.
pub fn take(base: &Path) -> Next {
    let path = base.join("hotwire-next.txt");
    let next = fs::read_to_string(&path).map(|text| parse(&text)).unwrap_or_default();
    let _ = fs::remove_file(&path);
    next
}

fn parse(text: &str) -> Next {
    let mut next = Next::default();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let value = value.trim();
        let on = match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        match key.trim() {
            "after" => {
                next.restart = value == "restart";
                next.desktop = value == "desktop";
            }
            "vsync" => next.vsync = on,
            "tearing" => next.tearing = on,
            _ => {}
        }
    }
    next
}

impl Next {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Puts the launch options in `config`; whether any changed.
    pub fn apply(&self, config: &mut Config) -> bool {
        let before = (config.launch.vsync, config.launch.allow_tearing);
        config.launch.vsync = self.vsync.unwrap_or(before.0);
        config.launch.allow_tearing = self.tearing.unwrap_or(before.1);
        before != (config.launch.vsync, config.launch.allow_tearing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_game_left_is_read_once_and_applied() {
        let base = tempfile::tempdir().unwrap();
        fs::write(base.path().join("hotwire-next.txt"), "after = desktop\n").unwrap();
        let path = prepare(base.path());
        assert!(!path.exists(), "an earlier run's choice must not close this one");
        assert!(take(base.path()).is_empty());
        fs::write(&path, "after = restart\nvsync = on\ntearing = off\nnew = thing\n").unwrap();
        let next = take(base.path());
        assert_eq!(next, Next { restart: true, desktop: false, vsync: Some(true), tearing: Some(false) });
        assert!(take(base.path()).is_empty());
        let mut config = Config::default();
        assert!(next.apply(&mut config) && config.launch.vsync && !config.launch.allow_tearing);
        assert!(!next.apply(&mut config));
        assert!(!Next::default().apply(&mut config));
    }
}
