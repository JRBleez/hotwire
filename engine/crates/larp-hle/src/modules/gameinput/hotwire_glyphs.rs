// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mnk`.
//
// Which key each prompt names. The title's prompts show controller buttons; for each button
// the prompt should show a key that really presses it, here and now. Rather than keeping
// rules for that next to the ones that turn keys into a controller (and having the two
// drift apart), this asks the latter: every key is tried, alone, through `eval_pad_at` with
// the situation as it is, and a button's prompt names a key that pressed it. So a player's
// own layout, a new situation or a changed key is right without anything to keep in step.

use std::time::{Duration, Instant};

use larp_core::pad::PadControl as C;
use larp_game::prompts::ShownKeys;

use super::super::menumouse::UiMode;
use super::super::{DOWN, KeyState, PadState};
use super::{
    A, B, Bindings, GameplayControls, GasRamp, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadLayout, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, SprintMode, UP, VIEW, X, Y, bound_keys_of, bound_keys_with, eval_pad_at, key_sides,
};
use crate::native_actions::Special;
use crate::vehicle::Seat;

/// Everything that decides what a key presses, apart from the key itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Now {
    pub(super) seat: Seat,
    pub(super) ui: UiMode,
    /// The Menus keys are in use (also paused with no menu told apart).
    pub(super) menus: bool,
    pub(super) shop: bool,
    pub(super) wheel: bool,
    /// The item wheel, on something the left click puts on or takes off (`ItemClick`).
    pub(super) equip: bool,
    pub(super) quick_nav: bool,
    pub(super) cinematic: bool,
    pub(super) special: Special,
    pub(super) layout: PadLayout,
}

impl Now {
    pub(super) const FOOT: Self = Self {
        seat: Seat::None,
        ui: UiMode::None,
        menus: false,
        shop: false,
        wheel: false,
        equip: false,
        quick_nav: false,
        cinematic: false,
        special: Special::None,
        layout: PadLayout::NONE,
    };
}

impl Now {
    /// The situation in the atlas's words.
    fn describe(&self) -> String {
        let screen = match (self.shop, self.menus, self.ui) {
            (true, ..) => "shop",
            (_, _, UiMode::Map) => "map",
            (_, true, _) => "menu",
            _ => "world",
        };
        let mut out = format!("prompt=no_key screen={screen} seat={:?}", self.seat);
        for (on, name) in [(self.wheel, " wheel=open"), (self.equip, " equip=on"), (self.quick_nav, " quicknav=on"), (self.cinematic, " cinematic=on")] {
            if on {
                out.push_str(name);
            }
        }
        if self.special != Special::None {
            out.push_str(&format!(" doing={:?}", self.special).to_lowercase());
        }
        out
    }
}

/// The buttons a prompt can name, and their bit.
const BUTTONS: [(C, u32); 14] = [
    (C::Menu, MENU),
    (C::View, VIEW),
    (C::A, A),
    (C::B, B),
    (C::X, X),
    (C::Y, Y),
    (C::Up, UP),
    (C::Down, DOWN),
    (C::Left, LEFT),
    (C::Right, RIGHT),
    (C::LeftShoulder, LEFT_SHOULDER),
    (C::RightShoulder, RIGHT_SHOULDER),
    (C::LeftStick, LEFT_STICK),
    (C::RightStick, RIGHT_STICK),
];

/// The controls `pad` has pressed, a bit each in the order of `C::ALL`.
fn pressed(pad: &PadState) -> u32 {
    let bit = |control: C| 1u32 << C::ALL.iter().position(|&c| c == control).unwrap_or(31);
    let mut out = BUTTONS.iter().filter(|(_, b)| pad.buttons & b != 0).fold(0, |all, &(c, _)| all | bit(c));
    for (value, control) in [
        (pad.left_trigger, C::LeftTrigger),
        (pad.right_trigger, C::RightTrigger),
        (pad.left_x, C::LeftStickRight),
        (-pad.left_x, C::LeftStickLeft),
        (pad.left_y, C::LeftStickUp),
        (-pad.left_y, C::LeftStickDown),
        (pad.right_x, C::RightStickRight),
        (-pad.right_x, C::RightStickLeft),
        (pad.right_y, C::RightStickUp),
        (-pad.right_y, C::RightStickDown),
    ] {
        if value > 0.05 {
            out |= bit(control);
        }
    }
    out
}

/// What the controls come out as with just this key held (0: none), in `now`.
fn press(b: &Bindings, now: &Now, vk: u8) -> u32 {
    // The key as the keyboard has it: one side of Shift, Ctrl or Alt.
    let nav = now.quick_nav.then(|| b.buttons.iter().find(|&&(k, bit)| bit == DOWN && k != 0).map(|&(k, _)| k)).flatten();
    let down: Vec<u8> = [Some(vk), nav].into_iter().flatten().filter(|&k| k != 0).map(|k| key_sides(k)[0]).collect();
    let keys: Vec<KeyState> = down.iter().map(|&k| KeyState { virtual_key: k, ..Default::default() }).collect();
    let held = |k: u8| k != 0 && key_sides(k).iter().any(|side| down.contains(side));
    // Sprint modes that tap A press it apart from the bindings.
    let taps_a = matches!(b.sprint_mode, SprintMode::TapA | SprintMode::HoldA);
    let on_foot = now.ui == UiMode::None && now.seat == Seat::None && !now.wheel;
    let sprint = if on_foot && taps_a && b.sprint.iter().copied().any(held) { A } else { 0 };
    let controls = GameplayControls { layout: now.layout, ..Default::default() };
    let mut ramp = GasRamp::default();
    let start = Instant::now();
    // Twice: gas and other ramps start from nothing.
    let mut at = |time| {
        eval_pad_at(
            b, held, &keys, now.seat, now.cinematic, now.wheel, now.ui, PadState::default(), sprint, [0.0; 2], controls,
            &mut ramp, time,
        )
    };
    let first = at(start);
    pressed(&first) | pressed(&at(start + Duration::from_millis(500)))
}

/// The pad buttons and triggers in the order `PadLayout` numbers them.
pub(super) const SOURCES: [C; 14] = [
    C::Up, C::Right, C::Down, C::Left, C::Y, C::B, C::A, C::X, C::LeftShoulder, C::LeftTrigger, C::LeftStick,
    C::RightShoulder, C::RightTrigger, C::RightStick,
];

/// The keys of the actions a seat has of its own, which its prompts are about: the handbrake,
/// horn, gas and brake at the wheel, the flight controls in an aircraft.
fn seats_own(b: &Bindings, now: &Now) -> Vec<u8> {
    if now.menus || now.wheel || now.special == Special::Rental {
        return Vec::new();
    }
    let mut keys = Vec::new();
    match now.seat {
        Seat::Driver | Seat::BoatDriver => {
            keys.extend([b.handbrake, b.horn]);
            keys.extend(b.axes[5].iter().chain(&b.axes[4]));
        }
        Seat::AircraftPilot | Seat::DronePilot => {
            let flight = b.flight_for(now.seat, false);
            keys.extend(flight.yaw);
            keys.extend([flight.fire, flight.fire_fallback, flight.gear]);
            keys.extend(b.axes[5].iter().chain(&b.axes[4]));
            keys.extend(flight.pitch.iter().chain(&flight.roll).flatten());
        }
        Seat::None | Seat::Passenger => {}
    }
    keys.retain(|&k| k != 0);
    keys
}

/// The key each control's prompt names in `now`, `b` being the keys of that situation: of the
/// keys that press it, the seat's own action first (Space for the handbrake), then the action
/// the game's controller layout moved there, then the player's keys for that button in the
/// order they gave them; `prefer` before those (on foot: a key that works in menus too).
pub(super) fn shown(b: &Bindings, now: &Now, prefer: &[(C, Vec<u8>)]) -> ShownKeys {
    let rest = press(b, now, 0);
    let works: Vec<(u8, u32)> = (1..=254u8)
        .filter(|&vk| larp_game::prompts::has_label(vk))
        .map(|vk| (vk, press(b, now, vk) & !rest))
        .filter(|&(_, controls)| controls != 0)
        .collect();
    let own = if now.wheel { bound_keys_with(b, true) } else { bound_keys_of(b) };
    let list = |of: &[(C, Vec<u8>)], control: C| -> Vec<u8> {
        of.iter().find(|(c, _)| *c == control).map(|(_, keys)| keys.clone()).unwrap_or_default()
    };
    let of = |control: C| list(prefer, control).into_iter().chain(list(&own, control)).collect::<Vec<u8>>();
    let seat = seats_own(b, now);
    // How far down its own control's list a key is: a player's first key over a spare.
    let rank = |vk: u8| own.iter().filter_map(|(_, keys)| keys.iter().position(|&k| k == vk)).min().unwrap_or(usize::MAX);
    let mut out = ShownKeys::NONE;
    for (at, &control) in C::ALL.iter().enumerate() {
        let bit = 1u32 << at;
        let presses = |vk: u8| works.iter().any(|&(k, controls)| k == vk && controls & bit != 0);
        let source = SOURCES.iter().position(|&c| c == control);
        let moved = (0..SOURCES.len())
            .filter(|&from| source.is_some_and(|to| from != to && usize::from(now.layout.source(from as u8)) == to))
            .flat_map(|from| of(SOURCES[from]));
        let mine = seat.iter().copied().chain(moved).chain(of(control)).find(|&vk| presses(vk));
        // Else whichever key does it: one that does nothing else first, a key before a click.
        let any = || {
            works
                .iter()
                .filter(|&&(_, controls)| controls & bit != 0)
                .min_by_key(|&&(vk, controls)| (side_only(vk), rank(vk), controls.count_ones(), matches!(vk, 1..=6 | 0x0E | 0x0F)))
                .map(|&(vk, _)| vk)
        };
        let held_open = || (rest & bit != 0).then(|| list(&own, control).first().copied()).flatten();
        if let Some(vk) = mine.or_else(any).or_else(held_open) {
            out.set(control, vk);
        }
    }
    // The click that steps through items presses this one's A.
    if now.equip && out.get(C::LeftTrigger) != 0 {
        out.set(C::A, out.get(C::LeftTrigger));
    }
    // The game's own dive (the keyboard's dive input, not a controller button) is what RB
    // does in the water; its key is the one to name.
    let dive = b.native_actions.dive;
    if now.special == Special::Swimming && b.native_actions.enabled && larp_game::prompts::has_label(dive) {
        out.set(C::RightShoulder, dive);
    }
    out
}

/// One side of a modifier: named only when the player bound that side.
fn side_only(vk: u8) -> bool {
    matches!(vk, 0xA0..=0xA5)
}

/// The keys of `now` in the player's file.
pub(super) fn keys_for<'a>(foot: &'a Bindings, now: &Now) -> &'a Bindings {
    if now.wheel {
        foot.wheel_keys(now.seat)
    } else if now.shop {
        foot.shop_set()
    } else if now.menus {
        foot.menu_keys(now.ui)
    } else {
        foot.special_keys(now.special).unwrap_or_else(|| foot.situation(now.seat, false))
    }
}

fn prefer(foot: &Bindings, now: &Now) -> Vec<(C, Vec<u8>)> {
    let plain_foot = !now.menus
        && !now.wheel
        && now.special == Special::None
        && matches!(now.seat, Seat::None | Seat::Passenger);
    if plain_foot && foot.hotwire.is_some() {
        super::hotwire::prompt_keys(bound_keys_of(foot), &bound_keys_of(foot.menu_keys(UiMode::Menu)))
    } else {
        Vec::new()
    }
}

/// Has the prompts name the keys of `now`; worked out again only when something changed.
pub(super) fn show(foot: &Bindings, now: Now) {
    use std::sync::Mutex;
    /// The keys in use: their place in memory and the number of changes so far.
    type Keys = (usize, u64);
    static KNOWN: Mutex<(Keys, Option<Now>, Vec<(Now, ShownKeys)>)> = Mutex::new(((0, 0), None, Vec::new()));
    let keys: Keys = (std::ptr::from_ref(foot).addr(), super::CONFIG_REV.load(std::sync::atomic::Ordering::Acquire));
    let mut guard = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let (of, last, known) = &mut *guard;
    report(last.as_ref().unwrap_or(&now));
    if *of == keys && *last == Some(now) {
        return;
    }
    if *of != keys || known.len() > 64 {
        known.clear();
        *of = keys;
    }
    let found = known.iter().find(|(n, _)| *n == now).map(|(_, shown)| *shown);
    let names = found.unwrap_or_else(|| {
        let names = shown(keys_for(foot, &now), &now, &prefer(foot, &now));
        tracing::debug!(?now, ?names, "hotwire: glyphs");
        known.push((now, names));
        names
    });
    names.show();
    *last = Some(now);
}

/// Says where a prompt on screen had no key to name, once a session for each: nothing works
/// that button there (worth a key of its own, so it goes with the atlas if the player shares
/// it: the button and the situation, never the player's keys), or its picture needs a restart
/// (several keys in one, changed while playing).
fn report(now: &Now) {
    use std::sync::Mutex;
    static SAID: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    for missed in larp_game::prompts::take_unnamed() {
        let place = now.describe();
        let buttons: Vec<String> = missed.controls.iter().map(|c| format!("{c:?}")).collect();
        let what = (place.clone(), buttons.join("+"));
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if said.len() >= 200 || said.contains(&what) {
            continue;
        }
        let no_key = missed.keys.iter().all(|&k| k == 0);
        tracing::warn!(place = %what.0, buttons = %what.1, no_key, "hotwire: glyphs: a prompt on screen has no key to name");
        said.push(what);
        drop(said);
        if no_key {
            crate::native_actions::atlas_share_glyph(&place, &buttons);
        }
    }
}

/// Every situation there is, for the several-key pictures drawn as the game starts.
pub(super) fn situations() -> Vec<Now> {
    let foot = Now::FOOT;
    let seats = [Seat::Driver, Seat::BoatDriver, Seat::AircraftPilot, Seat::Passenger];
    let mut all = vec![
        foot,
        Now { special: Special::Swimming, ..foot },
        Now { special: Special::Parachute, ..foot },
        Now { special: Special::Rental, seat: Seat::Driver, ..foot },
        Now { ui: UiMode::Menu, menus: true, ..foot },
        Now { ui: UiMode::Map, menus: true, ..foot },
        Now { ui: UiMode::Menu, menus: true, shop: true, ..foot },
        Now { wheel: true, ..foot },
        Now { cinematic: true, seat: Seat::Driver, ..foot },
    ];
    for seat in seats {
        all.push(Now { seat, ..foot });
        all.push(Now { seat, wheel: true, ..foot });
    }
    all
}

pub(super) fn at_start(foot: &Bindings) -> Vec<ShownKeys> {
    situations().iter().map(|now| shown(keys_for(foot, now), now, &prefer(foot, now))).collect()
}

#[cfg(test)]
#[path = "hotwire_glyphs_tests.rs"]
mod tests;
