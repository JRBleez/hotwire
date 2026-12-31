// Hotwire (hotwire-core): new file, not part of VODKA.
//
// Keys straight on the title's controls. The keys in `hotwire-controls.ini` press controller
// buttons, and one button is many controls at once (the title picks by situation). A control
// whose PC key is another button's gets an input of its own here, the way the weapon wheel's and
// the headlights' keys already work. Which controls, and their keys: `hotwire_keymap.rs`, from the
// player's own keys. A line in `hotwire-actions.ini`, beside the key file, sets one control by
// its name and wins:
//
//     INPUT_VEH_ROOF = K
//     INPUT_PING = none
//
// The engine never writes that file (the launcher's Advanced list does). It is read once, when the
// game starts; keys that follow `hotwire-controls.ini` change with it while playing.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use crate::hotwire_control_names as names;
use crate::modules::gameinput::mnk::hotwire::{self, table};
use crate::native_actions::joaat;
use table::keymap::{self, Own, Row, FILE_NAME, ROWS};

/// Inputs there are (`native_actions::button_src`); Hotwire's own keys use about 150.
pub(crate) const MAX_SLOTS: usize = 256;

/// What one input's keys come from.
#[derive(Clone, Debug)]
enum Source {
    /// A line in `hotwire-actions.ini`: the keys and the places (`keymap::Place` bits).
    Own(Vec<u8>, u16),
    /// Hotwire's table and the player's keys.
    Row(&'static Row),
}

#[derive(Default)]
struct Plan {
    slots: Vec<Source>,
    /// Control hash to its input.
    index: HashMap<u32, usize>,
    /// Lines left out, and why.
    ignored: Vec<String>,
}

/// `text`: the file. `key`: reads a key's name. `taken`: controls the engine already handles.
/// `table_too`: the controls of Hotwire's table get their keys as well.
fn plan(text: &str, key: impl Fn(&str) -> Option<u8>, taken: impl Fn(u32) -> bool, table_too: bool) -> Plan {
    let mut out = Plan::default();
    let mut said: Vec<u32> = Vec::new();
    let mut own_slots: HashMap<(Vec<u8>, u16), usize> = HashMap::new();
    let rows: HashMap<u32, &'static Row> = ROWS.iter().map(|r| (joaat(&format!("INPUT_{}", r.control)), r)).collect();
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
        let Some(hash) = names::parse(control) else {
            leave_out("no control has this name");
            continue;
        };
        if said.contains(&hash) {
            leave_out("this control already has a line above");
            continue;
        }
        let mut keys: Vec<u8> = Vec::new();
        let mut bad = false;
        for name in table::split_keys(wanted) {
            match key(&name) {
                Some(vk) if !keys.contains(&vk) => keys.push(vk),
                Some(_) => {}
                None => bad = true,
            }
        }
        if bad {
            leave_out("a key the engine doesn't know");
            continue;
        }
        if taken(hash) {
            leave_out("this control's key is in hotwire-controls.ini");
            continue;
        }
        said.push(hash);
        if keys.is_empty() {
            continue;
        }
        keys.sort_unstable();
        let places = rows.get(&hash).map_or(u16::MAX, |r| r.group.places());
        let next = out.slots.len();
        let slot = *own_slots.entry((keys.clone(), places)).or_insert(next);
        if slot == next {
            if next == MAX_SLOTS {
                own_slots.remove(&(keys, places));
                leave_out("too many different keys");
                continue;
            }
            out.slots.push(Source::Own(keys, places));
        }
        out.index.insert(hash, slot);
    }
    if table_too {
        let mut row_slots: HashMap<(&str, u16), usize> = HashMap::new();
        for row in ROWS.iter().filter(|r| r.direct) {
            let hash = joaat(&format!("INPUT_{}", row.control));
            if said.contains(&hash) || taken(hash) {
                continue;
            }
            let next = out.slots.len();
            let from = if row.link.is_empty() { row.keys } else { row.link };
            let slot = *row_slots.entry((from, row.group.places())).or_insert(next);
            if slot == next {
                if next == MAX_SLOTS {
                    break;
                }
                out.slots.push(Source::Row(row));
            }
            out.index.insert(hash, slot);
        }
    }
    out
}

static PLAN: OnceLock<Plan> = OnceLock::new();

/// Works out which controls get an input of their own, with the file in `dir` if there is one.
pub(crate) fn load(dir: &Path, taken: impl Fn(u32) -> bool) {
    let text = match std::fs::read(dir.join(FILE_NAME)) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(error = %e, "hotwire-actions.ini: can't be read; its keys are off");
            }
            String::new()
        }
    };
    let plan = plan(&text, hotwire::key_code, taken, hotwire::with_controls(|_| ()).is_some());
    for line in &plan.ignored {
        tracing::warn!(line = %line, "hotwire-actions.ini: ignoring a line");
    }
    tracing::info!(controls = plan.index.len(), inputs = plan.slots.len(), "hotwire: controls with a key of their own");
    let _ = PLAN.set(plan);
}

/// The input that works this control.
pub(crate) fn index_for(hash: u32) -> Option<usize> {
    PLAN.get()?.index.get(&hash).copied()
}

/// How many inputs are in use.
pub(crate) fn count() -> usize {
    PLAN.get().map_or(0, |p| p.slots.len())
}

/// One input's keys now, and where they work (`keymap::Place` bits).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    pub vks: Vec<u8>,
    pub places: u16,
}

/// The inputs' keys for the player's keys as they are now, and the On foot aim keys.
#[derive(Debug, Default)]
pub(crate) struct Live {
    pub slots: Vec<Keys>,
    pub aim: Vec<u8>,
}

fn resolve(plan: &Plan, controls: Option<&table::Controls>, key: impl Fn(&str) -> Option<u8>) -> Live {
    let none = Own::new();
    let codes = |names: &[String]| names.iter().filter_map(|k| key(k)).collect::<Vec<u8>>();
    let slots = plan
        .slots
        .iter()
        .map(|source| match (source, controls) {
            (Source::Own(vks, places), _) => Keys { vks: vks.clone(), places: *places },
            (Source::Row(row), Some(controls)) => {
                let now = keymap::resolve(row, controls, &none);
                Keys { vks: codes(&now.keys), places: now.places }
            }
            (Source::Row(_), None) => Keys::default(),
        })
        .collect();
    Live { slots, aim: controls.map(|c| codes(c.keys(table::Section::OnFoot, "aim"))).unwrap_or_default() }
}

/// [`Live`], worked out again when the key file changes.
pub(crate) fn live() -> Arc<Live> {
    static NOW: Mutex<Option<(u64, Arc<Live>)>> = Mutex::new(None);
    let Some(plan) = PLAN.get() else { return Arc::default() };
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    let revision = hotwire::revision();
    if let Some((of, live)) = &*now
        && *of == revision
    {
        return Arc::clone(live);
    }
    let live = Arc::new(
        hotwire::with_controls(|c| resolve(plan, Some(c), hotwire::key_code))
            .unwrap_or_else(|| resolve(plan, None, hotwire::key_code)),
    );
    *now = Some((revision, Arc::clone(&live)));
    live
}

#[cfg(test)]
mod tests {
    use super::*;
    use keymap::Place;

    fn slot<'a>(live: &'a Live, plan: &Plan, control: &str) -> &'a Keys {
        &live.slots[plan.index[&joaat(control)]]
    }

    #[test]
    fn a_line_sets_one_control_in_its_own_situation_and_controls_on_one_key_share_an_input() {
        let text = "\u{feff}# mine\r\n[Anything]\r\nINPUT_VEH_ROOF = K ; roof\r\nveh_shuffle = l, K\r\nINPUT_VEH_TOGGLE_HOLSTER = K\r\nINPUT_PING = none\r\n";
        let read = plan(text, hotwire::key_code, |_| false, false);
        assert!(read.ignored.is_empty(), "{:?}", read.ignored);
        assert_eq!(read.index[&joaat("INPUT_VEH_ROOF")], read.index[&joaat("INPUT_VEH_TOGGLE_HOLSTER")]);
        assert!(!read.index.contains_key(&joaat("INPUT_PING")));
        let live = resolve(&read, None, hotwire::key_code);
        assert_eq!(*slot(&live, &read, "INPUT_VEH_ROOF"), Keys { vks: vec![b'K'], places: Place::Driving as u16 });
        assert_eq!(slot(&live, &read, "INPUT_VEH_SHUFFLE").vks, [b'K', b'L']);
    }

    #[test]
    fn a_bad_line_is_left_out_and_the_rest_still_work() {
        let dive = joaat("INPUT_DIVE");
        let text = "nonsense\nINPUT_NOT_A_CONTROL = K\nINPUT_VEH_ROOF = Banana\nINPUT_DIVE = K\nINPUT_PING = P\nINPUT_PING = O";
        let read = plan(text, hotwire::key_code, |h| h == dive, false);
        assert_eq!(read.index.len(), 1);
        assert_eq!(read.ignored.len(), 5, "{:?}", read.ignored);
    }

    #[test]
    fn hotwires_table_fits_and_a_line_of_the_players_wins_over_it() {
        let read = plan("INPUT_VEH_ROOF = K\nINPUT_VEH_SHUFFLE = none", hotwire::key_code, |_| false, true);
        assert!(read.slots.len() < MAX_SLOTS, "{}", read.slots.len());
        let live = resolve(&read, Some(&table::Controls::default()), hotwire::key_code);
        assert_eq!(slot(&live, &read, "INPUT_VEH_ROOF").vks, [b'K']);
        assert!(!read.index.contains_key(&joaat("INPUT_VEH_SHUFFLE")));
        assert_eq!(slot(&live, &read, "INPUT_VEH_INDICATOR_LEFT").vks, [0xBC]);
        assert_eq!(slot(&live, &read, "INPUT_LOOT").vks, [b'E']);
        assert_eq!(live.aim, [2]);
        // Every default key reads.
        for (keys, source) in live.slots.iter().zip(&read.slots) {
            assert!(keys.places == 0 || !keys.vks.is_empty(), "{source:?}");
        }
    }

    #[test]
    fn a_table_key_follows_the_players_file() {
        let read = plan("", hotwire::key_code, |_| false, true);
        let text = table::set_keys(&table::default_text(), table::Section::Everywhere, "interact", &["N".into()]).unwrap();
        let live = resolve(&read, Some(&table::parse(&text)), hotwire::key_code);
        assert_eq!(slot(&live, &read, "INPUT_LOOT").vks, [b'N']);
        // N works Interact here, so the roof (N by default) waits for a key.
        assert_eq!(slot(&live, &read, "INPUT_VEH_ROOF").places, 0);
    }
}
