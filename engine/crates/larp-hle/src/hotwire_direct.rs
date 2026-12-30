// Hotwire (hotwire-core): new file, not part of VODKA.
//
// A key straight on one of the title's controls, by the control's name. The keys in
// `hotwire-controls.ini` press controller buttons, and one button is many controls at once (the
// title picks by situation). A line in `hotwire-actions.ini`, beside that file, gives a key to one
// control and nothing else, the way the weapon wheel's and the headlights' keys already work:
//
//     INPUT_VEH_ROOF = K
//
// Hotwire never makes this file, and without it nothing changes. A key that also has a line in
// `hotwire-controls.ini` does both. Read once, when the game starts.

use std::path::Path;
use std::sync::OnceLock;

use crate::hotwire_control_names as names;

pub(crate) const FILE_NAME: &str = "hotwire-actions.ini";

/// Different keys the file can use: each is an input of its own to the title, and the numbers for
/// those end where its cursor buttons start (`native_actions::button_src`).
pub(crate) const MAX_KEYS: usize = 16;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Direct {
    /// Virtual keys; the index is the key's input.
    pub keys: Vec<u8>,
    /// `(control hash, index in keys)`.
    pub controls: Vec<(u32, usize)>,
    /// Lines left out, and why.
    pub ignored: Vec<String>,
}

/// `key`: reads a key's name. `taken`: controls the engine already gives a key of their own.
pub(crate) fn parse(text: &str, key: impl Fn(&str) -> Option<u8>, taken: impl Fn(u32) -> bool) -> Direct {
    let mut out = Direct::default();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split(['#', ';']).next().unwrap_or_default().trim();
        if line.is_empty() || line.starts_with('[') {
            continue;
        }
        let mut leave_out = |why: &str| out.ignored.push(format!("{line}: {why}"));
        let Some((control, wanted)) = line.split_once('=') else {
            leave_out("not a CONTROL = Key line");
            continue;
        };
        if wanted.trim().is_empty() || wanted.trim().eq_ignore_ascii_case("none") {
            continue;
        }
        let Some(hash) = names::parse(control) else {
            leave_out("no control has this name");
            continue;
        };
        let Some(vk) = key(wanted) else {
            leave_out("not one key the engine can hold");
            continue;
        };
        if taken(hash) {
            leave_out("already has a key in hotwire-controls.ini");
            continue;
        }
        if out.controls.iter().any(|&(h, _)| h == hash) {
            leave_out("this control already has a key above");
            continue;
        }
        let index = match out.keys.iter().position(|&k| k == vk) {
            Some(index) => index,
            None if out.keys.len() < MAX_KEYS => {
                out.keys.push(vk);
                out.keys.len() - 1
            }
            None => {
                leave_out("too many different keys (16 at most)");
                continue;
            }
        };
        out.controls.push((hash, index));
    }
    out
}

static DIRECT: OnceLock<Direct> = OnceLock::new();

/// Reads the file in `dir`, if there is one.
pub(crate) fn load(dir: &Path, key: impl Fn(&str) -> Option<u8>, taken: impl Fn(u32) -> bool) {
    let path = dir.join(FILE_NAME);
    let text = match std::fs::read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            tracing::warn!(error = %e, "hotwire-actions.ini: can't be read; its keys are off");
            return;
        }
    };
    let read = parse(&text, key, taken);
    for line in &read.ignored {
        tracing::warn!(line = %line, "hotwire-actions.ini: ignoring a line");
    }
    tracing::info!(controls = read.controls.len(), keys = read.keys.len(), "hotwire-actions.ini: read");
    let _ = DIRECT.set(read);
}

/// The input (index in [`keys`]) that works this control.
pub(crate) fn index_for(hash: u32) -> Option<usize> {
    DIRECT.get()?.controls.iter().find(|&&(h, _)| h == hash).map(|&(_, index)| index)
}

pub(crate) fn keys() -> &'static [u8] {
    DIRECT.get().map_or(&[], |d| &d.keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_actions::joaat;

    fn key(name: &str) -> Option<u8> {
        let name = name.trim().as_bytes();
        (name.len() == 1).then(|| name[0].to_ascii_uppercase())
    }

    #[test]
    fn controls_get_their_keys_and_share_an_input_when_the_key_is_the_same() {
        let text = "\u{feff}# mine\r\n[Anything]\r\nINPUT_VEH_ROOF = K ; roof\r\nveh_shuffle = l\r\nINPUT_TOGGLE_HOLSTER = K\r\nINPUT_PING = none\r\n";
        let read = parse(text, key, |_| false);
        assert_eq!(read.keys, [b'K', b'L']);
        assert_eq!(
            read.controls,
            [(joaat("INPUT_VEH_ROOF"), 0), (joaat("INPUT_VEH_SHUFFLE"), 1), (joaat("INPUT_TOGGLE_HOLSTER"), 0)]
        );
        assert!(read.ignored.is_empty());
    }

    #[test]
    fn a_bad_line_is_left_out_and_the_rest_still_work() {
        let dive = joaat("INPUT_DIVE");
        let text = "nonsense\nINPUT_NOT_A_CONTROL = K\nINPUT_VEH_ROOF = Banana\nINPUT_DIVE = K\nINPUT_PING = P\nINPUT_PING = O";
        let read = parse(text, key, |h| h == dive);
        assert_eq!(read.controls, [(joaat("INPUT_PING"), 0)]);
        assert_eq!(read.keys, [b'P']);
        assert_eq!(read.ignored.len(), 5, "{:?}", read.ignored);
    }

    #[test]
    fn no_more_keys_than_inputs() {
        let text: String = names::NAMES.iter().take(MAX_KEYS + 1).enumerate()
            .map(|(i, n)| format!("{n} = {}\n", (b'A' + i as u8) as char)).collect();
        let read = parse(&text, key, |_| false);
        assert_eq!((read.keys.len(), read.controls.len(), read.ignored.len()), (MAX_KEYS, MAX_KEYS, 1));
    }

    #[test]
    fn without_a_file_nothing_has_a_key() {
        assert!(names::NAMES.iter().all(|n| index_for(joaat(&format!("INPUT_{n}"))).is_none()));
        assert!(keys().is_empty());
    }
}
