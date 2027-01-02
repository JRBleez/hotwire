use larp_core::pad::PadControl as C;

use super::super::hotwire::{self, table};
use super::super::{PadLayout, UiMode};
use super::{BUTTONS, Bindings, Now, at_start, keys_for, prefer, press, situations, shown};
use crate::native_actions::Special;
use crate::vehicle::Seat;
use table::Section;

fn parsed(text: &str) -> Bindings {
    hotwire::parse(text, false).unwrap()
}

/// The controls the title has a prompt picture for and the keyboard can press.
fn controls() -> impl Iterator<Item = (usize, C)> {
    C::ALL.iter().copied().enumerate().filter(|(_, c)| {
        !matches!(c, C::RightStickUp | C::RightStickDown | C::RightStickLeft | C::RightStickRight)
    })
}

/// Every prompt in every situation names a key that presses its button, and a button that
/// some key presses never goes without one.
fn check(foot: &Bindings, what: &str) {
    for now in situations() {
        let keys = keys_for(foot, &now);
        let names = shown(keys, &now, &prefer(foot, &now));
        for (at, control) in controls() {
            let vk = names.get(control);
            let dive = now.special == Special::Swimming && control == C::RightShoulder && vk == keys.native_actions.dive;
            if vk != 0 {
                assert!(
                    dive || press(keys, &now, vk) & (1 << at) != 0,
                    "{what}: {now:?}: {control:?} says {vk:#04x}, which doesn't press it"
                );
            } else {
                let works = (1..=254u8).find(|&k| larp_game::prompts::has_label(k) && press(keys, &now, k) & (1 << at) != 0);
                assert_eq!(works, None, "{what}: {now:?}: {control:?} says nothing");
            }
        }
    }
}

#[test]
fn every_prompt_names_a_key_that_works_with_hotwires_keys() {
    check(&parsed(&table::default_text()), "default");
}

/// Any layout a player could make: keys moved about at random in every section.
#[test]
fn every_prompt_names_a_key_that_works_whatever_the_player_changes() {
    const KEYS: &[&str] = &[
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
        "W", "X", "Y", "Z", "1", "2", "3", "4", "Space", "Enter", "Esc", "Tab", "Backspace", "CapsLock", "Shift", "Ctrl",
        "Alt", "LShift", "RShift", "LCtrl", "RCtrl", "Up", "Down", "Left", "Right", "Home", "End", "PageUp", "PageDown",
        "Num0", "Num1", "Num4", "Num5", "Num6", "Num8", "Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5", "WheelUp",
        "WheelDown", "F1", "F2",
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let rounds = if cfg!(debug_assertions) { 60 } else { 300 };
    for round in 0..rounds {
        let mut text = table::default_text();
        for a in table::ACTIONS {
            // From a few changed keys to nearly all of them.
            if next(100) < 5 + round % 90 {
                let keys: Vec<String> = (0..next(4)).map(|_| KEYS[next(KEYS.len())].to_owned()).collect();
                text = table::set_keys(&text, a.section, a.id, &keys).unwrap();
            }
        }
        check(&parsed(&text), &format!("round {round}\n{text}"));
    }
}

#[test]
fn a_changed_key_is_the_one_its_prompt_names() {
    let of = |text: &str, now: Now, control: C| {
        let foot = parsed(text);
        shown(keys_for(&foot, &now), &now, &prefer(&foot, &now)).get(control)
    };
    let foot = Now::FOOT;
    let default = table::default_text();
    assert_eq!(of(&default, foot, C::B), b'R');
    let changed = table::set_keys(&default, Section::OnFoot, "reload", &["T".into()]).unwrap();
    assert_eq!(of(&changed, foot, C::B), b'T');
    // Only where it was changed.
    let car = Now { seat: Seat::Driver, ..foot };
    let changed = table::set_keys(&default, Section::Driving, "handbrake", &["N".into()]).unwrap();
    assert_eq!((of(&changed, car, C::A), of(&changed, foot, C::X)), (b'N', 0x20));
    // The game moves actions between buttons with its controller layout: the prompt follows.
    let moved = Now { layout: PadLayout::with_routes(&[(6, 10), (10, 5), (5, 7), (7, 6)]), ..foot };
    assert_eq!([C::A, C::X, C::B, C::LeftStick].map(|c| of(&default, moved, c)), [0x20, b'R', 0x11, 0x10]);
}

/// In the item wheel a hat goes on with the click that steps through other things, and the prompt
/// says so. The heal and the adrenaline keep the keys their buttons have on foot.
#[test]
fn the_item_wheel_names_the_click_that_equips() {
    let foot = parsed(&table::default_text());
    let of = |now: Now| {
        let out = shown(keys_for(&foot, &now), &now, &prefer(&foot, &now));
        [C::A, C::X, C::Y, C::LeftTrigger, C::RightTrigger, C::Up, C::Down].map(|c| out.get(c))
    };
    let wheel = Now { wheel: true, ..Now::FOOT };
    let (up, down) = (super::super::WHEEL_UP, super::super::WHEEL_DOWN);
    assert_eq!(of(wheel), [b'E', 0x20, b'F', 0x01, 0x02, up, down]);
    assert_eq!(of(Now { equip: true, ..wheel }), [0x01, 0x20, b'F', 0x01, 0x02, up, down]);
}

#[test]
fn swimming_falling_and_rented_rides_have_their_own_keys() {
    let foot = parsed(&table::default_text());
    let of = |now: Now, control: C| shown(keys_for(&foot, &now), &now, &prefer(&foot, &now)).get(control);
    let swim = Now { special: Special::Swimming, ..Now::FOOT };
    assert_eq!([C::LeftTrigger, C::RightTrigger, C::RightShoulder].map(|c| of(swim, c)), [0x20, 0x11, 0x11]);
    assert_eq!([C::LeftStickUp, C::LeftStickLeft].map(|c| of(swim, c)), [b'W', b'A']);
    // Space still climbs out: the button it jumps with on foot.
    let bit = |c: C| 1u32 << C::ALL.iter().position(|&o| o == c).unwrap();
    assert_ne!(press(keys_for(&foot, &swim), &swim, 0x20) & bit(C::X), 0);
    let fall = Now { special: Special::Parachute, ..Now::FOOT };
    assert_eq!([C::A, C::LeftTrigger, C::RightTrigger, C::Y].map(|c| of(fall, c)), [0x20, b'Q', b'E', b'F']);
    assert_eq!(press(keys_for(&foot, &fall), &fall, 0x10) & bit(C::A), 0, "sprint doesn't open it");
    let ride = Now { special: Special::Rental, seat: Seat::Driver, ..Now::FOOT };
    assert_eq!([C::A, C::B, C::X, C::Y].map(|c| of(ride, c)), [b'E', 0x08, b'X', b'F']);
    assert_eq!([C::LeftTrigger, C::RightTrigger].map(|c| of(ride, c)), [b'S', b'W'], "it still drives");
    // Flying names the aircraft's own keys.
    let fly = Now { seat: Seat::AircraftPilot, ..Now::FOOT };
    assert_eq!([C::RightTrigger, C::LeftTrigger, C::RightShoulder].map(|c| of(fly, c)), [b'W', b'S', 0x01]);
    assert_eq!([C::LeftStickUp, C::LeftStickLeft].map(|c| of(fly, c)), [0x68, 0x64]);
}

/// A key file from before a section existed: its keys work there, and nothing in it changes.
#[test]
fn an_older_key_file_gets_the_new_sections() {
    let text = table::default_text();
    let cut = |title: &str, text: &str| {
        let start = text.find(&format!("[{title}]")).unwrap();
        let end = text[start + 1..].find("\n[").map_or(text.len(), |at| start + 1 + at + 1);
        format!("{}{}", &text[..start], &text[end..])
    };
    let older = ["Swimming", "Parachute", "Rental rides"].iter().fold(text.clone(), |t, title| cut(title, &t));
    assert!(!older.contains("[Swimming]"));
    let (new, old) = (parsed(&text), parsed(&older));
    assert_eq!(at_start(&new), at_start(&old));
    check(&old, "older");
}

#[test]
fn vodkas_own_file_names_working_keys_too() {
    let b = super::super::parse(super::super::DEFAULT_BINDINGS_INI).unwrap();
    for seat in [Seat::None, Seat::Driver, Seat::BoatDriver, Seat::AircraftPilot, Seat::Passenger] {
        for ui in [UiMode::None, UiMode::Menu, UiMode::Map] {
            let now = Now { seat, ui, menus: ui != UiMode::None, ..Now::FOOT };
            let names = shown(&b, &now, &[]);
            for (control, _) in BUTTONS {
                let at = C::ALL.iter().position(|&c| c == control).unwrap();
                let vk = names.get(control);
                assert!(vk == 0 || press(&b, &now, vk) & (1 << at) != 0, "{now:?} {control:?} {vk:#x}");
            }
        }
    }
}
