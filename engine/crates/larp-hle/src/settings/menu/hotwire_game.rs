//! Hotwire: the Game page (resume, saves, restart, leave) and the two launch options F10 shows
//! on Display (V-Sync, tearing).
//!
//! What the launcher does once the game has closed goes through a small file it names in
//! `HOTWIRE_NEXT_FILE`: `after = restart | desktop`, `vsync = on | off`, `tearing = on | off`,
//! each line only when chosen here. The launcher reads and removes it when the game ends. A game
//! started without the launcher has no such file: Restart starts the engine again by itself, and
//! the rows only the launcher can carry out don't show.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use larp_overlay::settings::Control;

use super::controls::Id;
use super::{Action, Item, State};

/// The page's rows and Display's two, in the order they stand.
pub(super) const ROWS: [Id; 8] = [
    Id::Resume, Id::BackUpSaves, Id::LastBackup, Id::RestartGame, Id::QuitToLauncher, Id::QuitToDesktop, Id::VSync,
    Id::Tearing,
];

/// What the launcher does after the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Restart,
    Desktop,
}

#[derive(Default)]
struct Next {
    after: Option<After>,
    vsync: Option<bool>,
    tearing: Option<bool>,
}

impl Next {
    const fn new() -> Self {
        Self { after: None, vsync: None, tearing: None }
    }

    fn text(&self) -> String {
        let on = |v: bool| if v { "on" } else { "off" };
        let mut out = String::new();
        if let Some(after) = self.after {
            out += if after == After::Restart { "after = restart\n" } else { "after = desktop\n" };
        }
        for (key, value) in [("vsync", self.vsync), ("tearing", self.tearing)] {
            if let Some(v) = value {
                out += &format!("{key} = {}\n", on(v));
            }
        }
        out
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = next_file() else { return Err("Hotwire's launcher did not start this game.".into()) };
        std::fs::write(&path, self.text()).map_err(|e| {
            tracing::warn!(path = %path.display(), %e, "hotwire: could not leave word for the launcher");
            "Could not pass this on to the launcher. Change it there instead.".into()
        })
    }
}

static NEXT: Mutex<Next> = Mutex::new(Next::new());

fn next() -> MutexGuard<'static, Next> {
    NEXT.lock().unwrap_or_else(|e| e.into_inner())
}

fn next_file() -> Option<PathBuf> {
    std::env::var_os("HOTWIRE_NEXT_FILE").filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub(super) fn is(id: Id) -> bool {
    ROWS.contains(&id)
}

pub(super) fn visible(id: Id) -> bool {
    !matches!(id, Id::QuitToDesktop | Id::VSync | Id::Tearing) || next_file().is_some()
}

pub(super) fn words(id: Id) -> (&'static str, &'static str) {
    match id {
        Id::Resume => ("Back to the game", "Closes this menu, as Esc and the menu key do."),
        Id::BackUpSaves => (
            "Back up saves now",
            "Copies every save as it is now. Restore a backup in the launcher: Saves, then Snapshots.",
        ),
        Id::LastBackup => ("Last backup", "The newest copy of your saves, made here or in the launcher."),
        Id::RestartGame => (
            "Restart the game",
            "Closes the game safely and starts it again with your changes. Anything since your last save is lost, so \
             save first. Press twice.",
        ),
        Id::QuitToLauncher => (
            "Quit to the launcher",
            "Closes the game and goes back to Hotwire. Anything since your last save is lost, so save first. Press twice.",
        ),
        Id::QuitToDesktop => (
            "Quit to the desktop",
            "Closes the game and Hotwire. Anything since your last save is lost, so save first. Press twice.",
        ),
        Id::VSync => ("V-Sync", "Stops screen tearing. Adds a little input delay."),
        Id::Tearing => ("Allow tearing", "The lowest input delay on a screen without G-Sync or FreeSync. V-Sync comes first."),
        _ => ("", ""),
    }
}

/// How this run was started.
fn started(id: Id) -> bool {
    let on = |name: &str| {
        std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    };
    if id == Id::VSync { on("LARP_VSYNC") } else { !on("LARP_NO_TEARING") }
}

fn chosen(id: Id) -> bool {
    let next = next();
    (if id == Id::VSync { next.vsync } else { next.tearing }).unwrap_or_else(|| started(id))
}

/// The launcher's own defaults.
const fn default(id: Id) -> bool {
    matches!(id, Id::Tearing)
}

pub(super) fn is_switch(id: Id) -> bool {
    matches!(id, Id::VSync | Id::Tearing)
}

pub(super) fn default_text(id: Id) -> &'static str {
    if default(id) { "On" } else { "Off" }
}

pub(super) fn changed(id: Id) -> bool {
    is_switch(id) && chosen(id) != default(id)
}

pub(super) fn waits(id: Id) -> bool {
    is_switch(id) && visible(id) && chosen(id) != started(id)
}

/// `armed`: pressed once, waiting for the second press.
pub(super) fn control(id: Id, armed: bool) -> Control {
    let button = |text: &str, again: &str| Control::Button(if armed { again } else { text }.into());
    match id {
        Id::Resume => Control::Button("Resume".into()),
        Id::BackUpSaves => Control::Button("Back up".into()),
        Id::LastBackup => Control::Fixed(ago(newest_backup(), SystemTime::now())),
        Id::RestartGame => button("Restart", "Press again to restart"),
        Id::QuitToLauncher | Id::QuitToDesktop => button("Quit", "Press again to quit"),
        _ => Control::Switch(chosen(id)),
    }
}

/// Whether a press only arms it.
fn twice(id: Id) -> bool {
    matches!(id, Id::RestartGame | Id::QuitToLauncher | Id::QuitToDesktop)
}

pub(super) fn edit(s: &mut State, id: Id, action: Action) -> bool {
    if is_switch(id) {
        let to = match action {
            Action::Press => !chosen(id),
            Action::Step(d) => d > 0,
            Action::Reset => default(id),
            _ => return false,
        };
        if to == chosen(id) {
            return false;
        }
        let result = {
            let mut next = next();
            // Back to how this run started: nothing to pass on.
            let value = (to != started(id)).then_some(to);
            *(if id == Id::VSync { &mut next.vsync } else { &mut next.tearing }) = value;
            next.save()
        };
        s.menu.report(result, &format!("{}: {} after a restart.", words(id).0, if to { "on" } else { "off" }));
        return true;
    }
    if action != Action::Press {
        return false;
    }
    if twice(id) && !s.menu.armed {
        s.menu.status = None;
        s.menu.armed = true;
        return true;
    }
    s.menu.armed = false;
    match id {
        Id::BackUpSaves => {
            let result = back_up(&saves(), SystemTime::now());
            s.menu.report(result, "Saves backed up.");
        }
        Id::RestartGame => {
            s.menu.report(Ok(()), "Restarting the game...");
            end(Some(After::Restart));
        }
        Id::QuitToLauncher => {
            s.menu.report(Ok(()), "Closing the game...");
            end(None);
        }
        Id::QuitToDesktop => {
            s.menu.report(Ok(()), "Closing the game...");
            end(Some(After::Desktop));
        }
        _ => return false,
    }
    true
}

/// Ends the game as its close button does (its saves drained first), with word for the launcher.
fn end(after: Option<After>) {
    tracing::info!(?after, "hotwire: leaving the game from the F10 menu");
    let told = {
        let mut next = next();
        next.after = after;
        next.save().is_ok()
    };
    let relaunch = after == Some(After::Restart) && !told;
    let then: Box<dyn FnOnce() + Send> = if relaunch {
        Box::new(|| crate::modules::lifecycle::relaunch(std::env::args_os().skip(1).collect()))
    } else {
        Box::new(|| {})
    };
    crate::modules::lifecycle::end_title("the F10 menu", then);
}

/// Where the title's saves are: `<data>/<title>/saves`.
fn saves() -> PathBuf {
    crate::runtime::title().saves()
}

/// The launcher's snapshots, beside the title's folder: `<data>/hotwire-snapshots/<seconds> <label>/<title>/saves`.
fn snapshots(saves: &Path) -> Option<PathBuf> {
    Some(saves.parent()?.parent()?.join("hotwire-snapshots"))
}

fn newest_backup() -> Option<u64> {
    let entries = std::fs::read_dir(snapshots(&saves())?).ok()?;
    entries.flatten().filter_map(|e| e.file_name().to_str()?.split(' ').next()?.parse().ok()).max()
}

fn ago(at: Option<u64>, now: SystemTime) -> String {
    let Some(at) = at else { return "None yet".into() };
    let past = now.duration_since(UNIX_EPOCH + Duration::from_secs(at)).unwrap_or_default().as_secs();
    let count = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match past {
        0..60 => "Just now".into(),
        60..3600 => count(past / 60, "minute"),
        3600..86400 => count(past / 3600, "hour"),
        _ => count(past / 86400, "day"),
    }
}

const LABEL: &str = "From the F10 menu";

/// Copies the saves as the launcher's `saves::take` does, so its Saves page lists the copy.
fn back_up(saves: &Path, now: SystemTime) -> Result<(), String> {
    let failed = |e: std::io::Error| {
        tracing::warn!(%e, saves = %saves.display(), "hotwire: saves not backed up");
        "Could not back up the saves. Check the disk's free space and try again.".to_owned()
    };
    if !saves.is_dir() {
        return Err("There are no saves yet.".into());
    }
    let title = saves.parent().and_then(Path::file_name).ok_or("There are no saves yet.")?;
    let root = snapshots(saves).ok_or("There are no saves yet.")?;
    let taken = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let mut dir = root.join(format!("{taken} {LABEL}"));
    let mut n = 2;
    while dir.exists() {
        dir = root.join(format!("{taken} {LABEL} {n}"));
        n += 1;
    }
    // Under another name until it is whole: a copy cut short is never listed.
    let part = root.join(format!(".{taken}.{n}.part"));
    let result = copy_tree(saves, &part.join(title).join("saves"))
        .and_then(|()| std::fs::write(part.join("label.txt"), LABEL))
        .and_then(|()| std::fs::rename(&part, &dir));
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    } else {
        tracing::info!(to = %dir.display(), "hotwire: saves backed up from the F10 menu");
    }
    result.map_err(failed)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The row Restart now in the footer goes to.
pub(super) const RESTART: Item = Item::Control(Id::RestartGame);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_is_laid_out_as_the_launchers_snapshots() {
        let root = std::env::temp_dir().join(format!("hotwire-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let saves = root.join("7952987A").join("saves");
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert!(back_up(&saves, now).is_err());
        let slot = saves.join("SARC0008").join("v3");
        std::fs::create_dir_all(&slot).unwrap();
        std::fs::write(slot.join("0"), b"ASAV").unwrap();
        // Two in one second are two copies.
        for name in ["1800000000 From the F10 menu", "1800000000 From the F10 menu 2"] {
            back_up(&saves, now).unwrap();
            let copy = root.join("hotwire-snapshots").join(name);
            assert_eq!(std::fs::read(copy.join("7952987A/saves/SARC0008/v3/0")).unwrap(), b"ASAV");
            assert_eq!(std::fs::read_to_string(copy.join("label.txt")).unwrap(), LABEL);
        }
        assert_eq!(std::fs::read_dir(root.join("hotwire-snapshots")).unwrap().count(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn times_and_the_launchers_file_read_plainly() {
        let at = |past: u64| ago(Some(1_000_000), UNIX_EPOCH + Duration::from_secs(1_000_000 + past));
        assert_eq!(ago(None, SystemTime::now()), "None yet");
        assert_eq!([at(5), at(60), at(7300), at(86400 * 3)], ["Just now", "1 minute ago", "2 hours ago", "3 days ago"]);
        let mut next = Next::default();
        assert_eq!(next.text(), "");
        next.vsync = Some(true);
        next.tearing = Some(false);
        next.after = Some(After::Restart);
        assert_eq!(next.text(), "after = restart\nvsync = on\ntearing = off\n");
    }
}
