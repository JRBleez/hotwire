// Hotwire (hotwire-core): new file, not part of VODKA. A child of `settings`.
//
// Changes the Hotwire launcher saves to settings.ini while the game runs apply at
// once, the way F10 applies them (`menu::change`): the file is checked a few times a
// second, and every option whose value changed is given to the title right away,
// at its next frame reset, or at the next start, as that option allows. The
// engine's own F10 saves change nothing here (their values already match).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use super::{Pick, QUEUED, State, When, file, ours, parse, read_ini as read_settings, state};

/// How often the file is looked at.
const EVERY: Duration = Duration::from_millis(400);

/// Watches `path` from now on (once per run).
pub(super) fn start(path: PathBuf) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name("hotwire-settings-watch".into()).spawn(move || {
        let mut last = stamp(&path);
        loop {
            std::thread::sleep(EVERY);
            // With the settings locked: a look at the file as F10 replaces it can make that fail.
            let now = {
                let _saving = state();
                stamp(&path)
            };
            if now == last {
                continue;
            }
            last = now;
            apply_file(&path);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(%e, "settings: launcher changes will apply at the next start (no watcher)");
    }
}

fn stamp(path: &Path) -> Option<(Option<SystemTime>, u64)> {
    std::fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()))
}

/// Gives the title every option whose value in the file differs from the running one's.
/// The file is read with the settings locked, as F10 saves it: read before, a choice
/// F10 saves meanwhile would be put back to what the file said earlier.
fn apply_file(path: &Path) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let text = match read_settings(path) {
        Ok(Some(text)) => text,
        Ok(None) => return,
        Err(e) => {
            tracing::debug!(path = %path.display(), %e, "settings: changed file not readable yet");
            return;
        }
    };
    let parsed = file::File::parse(&text);
    let mut changed = 0;
    for o in 0..s.opts.len() {
        let def = s.opts[o].def;
        // Launch options and ones a variable fixes don't come from this file.
        if def.at_launch() || s.opts[o].env.is_some() {
            continue;
        }
        let to = match parsed.entries().find(|e| e.key == def.key) {
            None => None,
            Some(e) => match parse(def, e.value) {
                Some(pick) => pick,
                None => continue,
            },
        };
        if s.opts[o].wanted != to {
            apply(s, o, to);
            changed += 1;
        }
    }
    // F10's later saves merge onto the newest file.
    s.file = parsed;
    if changed > 0 {
        tracing::info!(changed, "settings: launcher changes applied while running");
    }
}

/// One option's new value, as F10 applies it (without saving: the file has it).
fn apply(s: &mut State, o: usize, to: Pick) {
    let live = s.live;
    let opt = &mut s.opts[o];
    let def = opt.def;
    let was = opt.text(opt.wanted);
    opt.wanted = to;
    let when = match opt.when(live) {
        When::Now | When::Reset if !def.target.in_block() => {
            opt.running = to;
            ours(def, to.map(|i| def.choices[i].value));
            "at once"
        }
        When::Now | When::Reset => {
            opt.queued = Some(to);
            QUEUED.store(true, Ordering::Release);
            "at once"
        }
        When::Start(_) => "at the next start",
    };
    println!("settings       launcher: {} {} -> {}, {when}", def.key, was, opt.text(to));
}
