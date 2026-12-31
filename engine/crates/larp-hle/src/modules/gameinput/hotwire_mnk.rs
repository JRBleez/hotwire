// Hotwire (hotwire-core): new file, not part of VODKA. A child of `mnk`.
//
// Reads Hotwire's own key file (`hotwire-controls.ini`, see `hotwire_controls.rs`):
// each situation becomes its own complete VODKA key set, decoded by VODKA's
// own `decode_bindings`, and `mnk::sample` presses the set for the seat the
// player is in. A VODKA `bindings.ini` keeps working exactly as before.

use super::{decode_bindings, key, load_bindings, Bindings, NativeActionSettings};
use crate::vehicle::Seat;

#[path = "hotwire_controls.rs"]
pub(crate) mod table;

use table::Section;

/// Flying with the mouse (`MouseFlight = 1`): the mouse moves a stick that springs back to the
/// middle, up for nose up and sideways for roll.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MouseFlight {
    /// Held, the mouse looks around instead.
    pub look: Vec<u8>,
    sensitivity: f32,
    invert: bool,
}

impl MouseFlight {
    /// Time for the stick to spring about two thirds of the way back.
    const SPRING_SECONDS: f32 = 0.35;

    /// The stick after `counts` of mouse motion in `elapsed` (X right, Y as the pad's: up is
    /// nose down).
    pub(super) fn step(&self, from: [f32; 2], counts: [i32; 2], elapsed: std::time::Duration) -> [f32; 2] {
        let keep = (-elapsed.as_secs_f32().min(0.25) / Self::SPRING_SECONDS).exp();
        let up = if self.invert { -1.0 } else { 1.0 };
        let x = from[0] * keep + counts[0] as f32 * self.sensitivity;
        let y = from[1] * keep + counts[1] as f32 * self.sensitivity * up;
        let (x, y) = super::normalize_unit_circle(x, y);
        [x, y]
    }

    /// What the pad's stick gets: past the game's own dead zone as soon as the mouse moves it.
    pub(super) fn stick(at: [f32; 2]) -> [f32; 2] {
        const REST: f32 = 0.02;
        const DEAD_ZONE: f32 = 0.2;
        let size = at[0].hypot(at[1]);
        if size < REST {
            return [0.0; 2];
        }
        let scale = (DEAD_ZONE + (1.0 - DEAD_ZONE) * size.min(1.0)) / size;
        [at[0] * scale, at[1] * scale]
    }
}

/// The other situations' key sets, kept on the on-foot set.
#[derive(Clone)]
pub(super) struct Situations {
    driving: Bindings,
    flying: Bindings,
    menus: Bindings,
    /// The map (the Menus keys without the On foot jump key on its marker button).
    map: Bindings,
    /// The weapon wheel open on foot.
    wheel: Bindings,
    /// The weapon wheel open in a driver's seat (its keys over the Driving ones).
    wheel_driving: Bindings,
    /// The weapon wheel open in a pilot's seat (its keys over the Flying ones).
    wheel_flying: Bindings,
    /// Shops and the wardrobe.
    shops: Bindings,
    swimming: Bindings,
    parachute: Bindings,
    rental: Bindings,
    mouse_flight: Option<MouseFlight>,
    /// The file as read, for the controls with a key of their own (`native_actions`).
    controls: table::Controls,
}

pub(super) fn is_hotwire(text: &str) -> bool {
    table::is_hotwire(text)
}

/// The default file for a key file of this name, if it is Hotwire's.
pub(super) fn default_for(path: &std::path::Path) -> Option<String> {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(table::FILE_NAME))
        .then(table::default_text)
}

/// The on-foot set, carrying the others. Unknown lines and keys the engine
/// can't read are left out (logged), so one typo never turns the keys off.
pub(super) fn parse(file: &str, live: bool) -> Result<Bindings, String> {
    let mut controls = table::parse(file);
    for line in &controls.ignored {
        tracing::warn!(line = %line, "hotwire-controls.ini: ignoring a line Hotwire doesn't know");
    }
    for k in controls.retain_keys(|k| key(k).is_some()) {
        tracing::warn!(key = %k, "hotwire-controls.ini: ignoring a key name the engine doesn't know");
    }
    let read = |section: Section| {
        decode_bindings(&controls.vodka_text(section))
            .map(|(b, ..)| b)
            .map_err(|e| format!("{}: {e}", section.title()))
    };
    let mut foot = read(Section::OnFoot)?;
    if live && !foot.enabled {
        return Err("disabling keyboard input requires a restart".to_owned());
    }
    // VODKA reads one key for each yaw direction; the second is Hotwire's.
    let also = ["yaw_left", "yaw_right"]
        .map(|id| controls.keys(Section::Flying, id).get(1).and_then(|k| key(k)).unwrap_or(0));
    let with_yaw = |mut b: Bindings| {
        b.aircraft_yaw_also = also;
        b.resolve_flight();
        b
    };
    let number = |name: &str| controls.setting(name).and_then(|v| v.trim().parse::<f32>().ok());
    let on = |name: &str| controls.setting(name).and_then(super::flag).unwrap_or(false);
    let mouse_flight = on("MouseFlight").then(|| MouseFlight {
        look: controls.keys(Section::Flying, "free_look").iter().filter_map(|k| key(k)).collect(),
        sensitivity: number("MouseFlightSensitivity").filter(|n| n.is_finite() && *n > 0.0).unwrap_or(0.0025).min(0.1),
        invert: on("MouseFlightInvert"),
    });
    foot.hotwire = Some(Box::new(Situations {
        driving: read(Section::Driving)?,
        flying: with_yaw(read(Section::Flying)?),
        menus: read(Section::Menus)?,
        map: decode_bindings(&controls.map_text()).map(|(b, ..)| b).map_err(|e| format!("Map: {e}"))?,
        wheel: read(Section::Wheel)?,
        wheel_driving: decode_bindings(&controls.wheel_over_text(Section::Driving))
            .map(|(b, ..)| b)
            .map_err(|e| format!("Weapon wheel in a vehicle: {e}"))?,
        wheel_flying: decode_bindings(&controls.wheel_over_text(Section::Flying))
            .map(|(b, ..)| with_yaw(b))
            .map_err(|e| format!("Weapon wheel in an aircraft: {e}"))?,
        shops: read(Section::Shops)?,
        swimming: read(Section::Swimming)?,
        parachute: read(Section::Parachute)?,
        rental: read(Section::Rental)?,
        mouse_flight,
        controls,
    }));
    Ok(foot)
}

impl Bindings {
    /// Set when the mouse flies aircraft.
    pub(super) fn mouse_flight(&self) -> Option<&MouseFlight> {
        self.hotwire.as_ref()?.mouse_flight.as_ref()
    }

    /// The key set for this seat (`menus`: the title's menus or map are up).
    /// A VODKA `bindings.ini` has one set for everything.
    pub(super) fn situation(&self, seat: Seat, menus: bool) -> &Bindings {
        let Some(h) = &self.hotwire else { return self };
        if menus {
            return self.menu_keys(crate::mouselook::ui_mode());
        }
        match seat {
            Seat::Driver | Seat::BoatDriver => &h.driving,
            Seat::AircraftPilot => &h.flying,
            // A drone keeps VODKA's drone keys (the On foot set carries them).
            Seat::None | Seat::Passenger | Seat::DronePilot => self,
        }
    }

    /// The menus' key set; the map has its own (no jump key on its marker button).
    pub(super) fn menu_keys(&self, ui: super::UiMode) -> &Bindings {
        self.hotwire.as_ref().map_or(self, |h| if ui == super::UiMode::Map { &h.map } else { &h.menus })
    }

    /// The key set of a situation with a section of its own (`None`: the seat's keys).
    pub(super) fn special_keys(&self, special: crate::native_actions::Special) -> Option<&Bindings> {
        use crate::native_actions::Special as S;
        let h = self.hotwire.as_ref()?;
        match special {
            S::None => None,
            S::Swimming => Some(&h.swimming),
            S::Parachute => Some(&h.parachute),
            S::Rental => Some(&h.rental),
        }
    }

    /// The key set in shops and the wardrobe (a VODKA `bindings.ini`: its one set).
    pub(super) fn shops(&self) -> &Bindings {
        note_shops(true);
        self.shop_set()
    }

    /// The same, without noting that it's in use (for the prompts' key caps).
    pub(super) fn shop_set(&self) -> &Bindings {
        self.hotwire.as_ref().map_or(self, |h| &h.shops)
    }

    /// The key set while the weapon wheel is open in this seat (a VODKA `bindings.ini`: its one
    /// set). On foot and as a passenger the wheel's keys over the On foot ones; in a driver's or
    /// pilot's seat over the Driving or Flying ones.
    pub(super) fn wheel(&self, seat: Seat) -> &Bindings {
        note_wheel(true);
        self.wheel_keys(seat)
    }

    /// The same, without noting that it's in use (for the prompts).
    pub(super) fn wheel_keys(&self, seat: Seat) -> &Bindings {
        let Some(h) = &self.hotwire else { return self };
        match seat {
            Seat::Driver | Seat::BoatDriver => &h.wheel_driving,
            Seat::AircraftPilot => &h.wheel_flying,
            Seat::None | Seat::Passenger | Seat::DronePilot => &h.wheel,
        }
    }
}

/// Logs when the shop keys take over and hand back (`on` each poll they are used).
pub(super) fn note_shops(on: bool) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(on, Relaxed) != on {
        tracing::info!(on, "hotwire: shop keys");
    }
}

/// Logs when the weapon wheel's keys take over and hand back (`on` each poll they are used).
pub(super) fn note_wheel(on: bool) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static ON: AtomicBool = AtomicBool::new(false);
    if !on {
        WHEEL_BUTTONS.store(0, Relaxed);
    }
    if ON.swap(on, Relaxed) != on {
        tracing::info!(on, "hotwire: weapon wheel keys");
    }
}

/// Logs, once each time the weapon wheel opens or its seat changes, the seat the game reports,
/// the one the keys follow and whether the wheel's own keys are in use (`None`: closed).
pub(super) fn note_wheel_seat(open: Option<(Seat, Seat, bool)>) {
    use std::sync::Mutex;
    static LAST: Mutex<Option<(Seat, Seat, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != open {
        *last = open;
        if let Some((actual, keys, own)) = open {
            tracing::info!(
                ?actual,
                ?keys,
                wheel_keys = own,
                "hotwire: weapon wheel open (wheel_keys=true: the wheel's own keys; false: VODKA's, no Hotwire key file)"
            );
        }
    }
}

/// Logs the controller buttons sent while the weapon wheel is open, each time they change
/// (diagnostics: which button a wheel key reaches the title as). 200 lines a session.
static WHEEL_BUTTONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The controller buttons the open weapon wheel gets now (0 with it closed).
pub(super) fn wheel_buttons() -> u32 {
    WHEEL_BUTTONS.load(std::sync::atomic::Ordering::Relaxed)
}

pub(super) fn note_wheel_buttons(buttons: u32, lt: f32, rt: f32, mouse: u32) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static LINES: AtomicU32 = AtomicU32::new(0);
    static LAST: AtomicU32 = AtomicU32::new(0);
    WHEEL_BUTTONS.store(buttons, Relaxed);
    // Hotwire: the triggers (item left / right) and the mouse buttons held too, so a click
    // that reaches nothing shows up (the right click in a car, Dec 25).
    let state = (buttons & 0xffff) | u32::from(lt > 0.5) << 16 | u32::from(rt > 0.5) << 17 | (mouse & 0x7e) << 18;
    if LAST.swap(state, Relaxed) != state && LINES.fetch_add(1, Relaxed) < 600 {
        tracing::info!(
            buttons = %format!("{buttons:#06x}"),
            lt = format!("{lt:.2}"),
            rt = format!("{rt:.2}"),
            mouse = %format!("{mouse:#04x}"),
            "hotwire: weapon wheel sends"
        );
    }
}

/// The keys the game's prompts name, one per controller button for every situation
/// that uses the title's own pictures (on foot and menus / the map): first the On foot
/// keys that do the same in menus, then the other On foot keys (gameplay wins), then
/// keys only menus have. In menus and on the map the mouse is `menumouse`'s: left click
/// A, right click B, the side buttons the shoulders (the bindings' mouse keys do nothing
/// there).
pub(super) fn prompt_keys(
    foot: Vec<(larp_core::pad::PadControl, Vec<u8>)>,
    menus: &[(larp_core::pad::PadControl, Vec<u8>)],
) -> Vec<(larp_core::pad::PadControl, Vec<u8>)> {
    use larp_core::pad::PadControl as C;
    let mouse_in_menus = |vk: u8| match vk {
        1 => Some(C::A),
        2 => Some(C::B),
        5 => Some(C::LeftShoulder),
        6 => Some(C::RightShoulder),
        _ => None,
    };
    let is_mouse = |vk: u8| matches!(vk, 1 | 2 | 4 | 5 | 6);
    foot.into_iter()
        .map(|(control, keys)| {
            let in_menus: &[u8] = menus.iter().find(|(c, _)| *c == control).map_or(&[], |(_, k)| k.as_slice());
            let works_in_menus = |vk: u8| if is_mouse(vk) { mouse_in_menus(vk) == Some(control) } else { in_menus.contains(&vk) };
            let mut out: Vec<u8> = keys.iter().copied().filter(|&k| works_in_menus(k)).collect();
            out.extend(keys.iter().copied().filter(|&k| !works_in_menus(k)));
            out.extend(in_menus.iter().copied().filter(|k| !is_mouse(*k) && !keys.contains(k)));
            (control, out)
        })
        .collect()
}

/// Counts the key file's reloads, for what is worked out from it once ([`with_controls`]).
pub(crate) fn revision() -> u64 {
    super::CONFIG_REV.load(std::sync::atomic::Ordering::Acquire)
}

/// Runs `f` on the player's keys, if they come from `hotwire-controls.ini`.
pub(crate) fn with_controls<T>(f: impl FnOnce(&table::Controls) -> T) -> Option<T> {
    Some(f(&load_bindings()?.hotwire.as_ref()?.controls))
}

/// A key by its name, as the bindings read it (the mouse wheel's notches too).
pub(crate) fn key_code(name: &str) -> Option<u8> {
    key(name)
}

/// Keys come from `hotwire-controls.ini`.
pub(super) fn active() -> bool {
    load_bindings().is_some_and(|b| b.hotwire.is_some())
}

/// The game's own PC actions for this seat. With Hotwire's file each works only
/// in its own situation, so on foot H is free and at the wheel G is the horn
/// rather than a quick throw.
pub(crate) fn situation_native_actions(
    cfg: NativeActionSettings,
    seat: Seat,
    held: impl Fn(u8) -> bool,
) -> NativeActionSettings {
    let mut cfg = if seat.is_aircraft() { super::pilot_native_actions(cfg, seat, held) } else { cfg };
    if active() {
        let on_foot = matches!(seat, Seat::None | Seat::Passenger);
        if on_foot {
            cfg.headlights = 0;
        } else {
            cfg.quick_throw = 0;
            cfg.switch_shoulder = 0;
        }
        if seat != Seat::None {
            cfg.dive = 0;
        }
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::super::{lean_key, vk_name, A, RIGHT, LEFT_SHOULDER, LEFT_STICK, RIGHT_SHOULDER, UP, X, Y};
    use super::*;

    #[test]
    fn every_key_name_hotwire_writes_is_one_the_engine_reads() {
        let mut names: Vec<String> = [
            "Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5", "WheelUp", "WheelDown", "Backspace", "Tab", "Enter",
            "Shift", "LShift", "RShift", "Ctrl", "LCtrl", "RCtrl", "Alt", "LAlt", "RAlt", "CapsLock", "Esc", "Space",
            "PageUp", "PageDown", "End", "Home", "Insert", "Delete", "Left", "Up", "Right", "Down", "NumAdd",
            "NumSubtract", "NumMultiply", "NumDivide", "NumDecimal", "Semicolon", "Equals", "Comma", "Minus",
            "Period", "Slash", "Grave", "LBracket", "Backslash", "RBracket", "Quote", "0x92",
        ]
        .map(str::to_owned)
        .to_vec();
        names.extend((1..=24).map(|n| format!("F{n}")));
        names.extend((0..=9).map(|n| format!("Num{n}")));
        names.extend(('A'..='Z').chain('0'..='9').map(String::from));
        for name in names {
            let canonical = table::canonical_key(&name).unwrap_or_else(|| panic!("{name} not canonical"));
            assert_eq!(canonical, name);
            let vk = key(&name).unwrap_or_else(|| panic!("engine can't read {name}"));
            // And the engine names it back the same way (F10 and the logs).
            assert_eq!(table::canonical_key(&vk_name(vk)).as_deref(), Some(name.as_str()), "{name}");
        }
    }

    #[test]
    fn the_default_file_gives_four_key_sets_and_driving_has_its_own_keys() {
        let foot = parse(&table::default_text(), false).expect("default file reads");
        let driving = foot.situation(Seat::Driver, false);
        let flying = foot.situation(Seat::AircraftPilot, false);
        let menus = foot.situation(Seat::None, true);
        assert!(std::ptr::eq(foot.situation(Seat::Passenger, false), &foot));
        let pressing = |b: &Bindings, bit: u32| -> Vec<u8> {
            b.buttons.iter().filter(|&&(_, x)| x == bit).map(|&(vk, _)| vk).collect()
        };
        // Shift sprints on foot; at the wheel it leans and presses no button.
        assert_eq!(pressing(&foot, A), [0x10, 0x0D]);
        assert_eq!(pressing(driving, A), [0x0D]);
        assert!(lean_key(driving, 0x10) && lean_key(driving, 0xA1));
        assert_eq!(pressing(&foot, LEFT_STICK), [0x11]);
        assert!(pressing(driving, LEFT_STICK).is_empty());
        assert_eq!(driving.horn, b'E');
        assert_eq!(foot.horn, 0);
        assert_eq!(driving.handbrake, 0x20);
        assert_eq!(pressing(driving, X), [0x20]);
        assert_eq!(pressing(driving, Y), [b'F']);
        assert_eq!(driving.axes[5], [b'W']);
        assert_eq!(flying.aircraft_yaw_left, b'A');
        assert!(!flying.flight.pitch[0].is_empty(), "nose down and up both set, so W / S work the throttle");
        // Q / E are the menus' tabs, so the cover key (Q, RB) isn't "next tab" there.
        assert_eq!(pressing(menus, RIGHT_SHOULDER), [b'E']);
        // The game's PC actions read the on-foot set: every set carries them.
        assert_eq!(foot.native_actions.headlights, b'H');
        assert_eq!(foot.native_actions.quick_throw, b'G');
    }

    #[test]
    fn prompts_name_a_key_that_works_on_foot_and_in_menus() {
        use larp_core::pad::PadControl as C;
        let foot = parse(&table::default_text(), false).unwrap();
        let menus = foot.situation(Seat::None, true);
        let keys = prompt_keys(super::super::bound_keys_of(&foot), &super::super::bound_keys_of(menus));
        let first = |c: C| keys.iter().find(|(k, _)| *k == c).and_then(|(_, v)| v.first().copied());
        assert_eq!(first(C::A), Some(0x10), "Shift: sprints on foot, confirms on the map");
        assert_eq!(first(C::B), Some(b'R'), "R: reloads on foot, backs out of the map");
        assert_eq!(first(C::Y), Some(b'F'));
        assert_eq!(first(C::LeftShoulder), Some(0x09), "Tab");
        // Right click is B in menus, so aim's prompt keeps the right click from gameplay.
        assert_eq!(first(C::LeftTrigger), Some(0x02));
        // A Menus key that takes an On foot key: that On foot key no longer leads.
        let text = table::set_keys(&table::default_text(), Section::Menus, "confirm", &["Enter".into(), "Shift".into()]).unwrap();
        let text = table::set_keys(&text, Section::Menus, "back", &["Backspace".into(), "Space".into()]).unwrap();
        let foot = parse(&text, false).unwrap();
        let keys = prompt_keys(super::super::bound_keys_of(&foot), &super::super::bound_keys_of(foot.situation(Seat::None, true)));
        let first = |c: C| keys.iter().find(|(k, _)| *k == c).and_then(|(_, v)| v.first().copied());
        assert_eq!(first(C::A), Some(0x10), "Shift still confirms in menus");
        assert_eq!(first(C::X), Some(0x20), "Space jumps; in menus it's Back now, gameplay wins");
    }

    #[test]
    fn the_weapon_wheel_has_its_own_keys_on_top_of_the_on_foot_ones() {
        let foot = parse(&table::default_text(), false).unwrap();
        let wheel = foot.wheel(Seat::None);
        let pressing = |b: &Bindings, bit: u32| -> Vec<u8> {
            b.buttons.iter().filter(|&&(_, x)| x == bit).map(|&(vk, _)| vk).collect()
        };
        // E applies the highlighted outfit or item (A); Shift switches between the weapons and
        // items wheels (RB), so it isn't A here.
        assert_eq!(pressing(wheel, A), [b'E', 0x0D]);
        assert_eq!(pressing(wheel, LEFT_STICK), [0x11], "Ctrl still puts a mask on and off");
        assert!(pressing(wheel, RIGHT_SHOULDER).contains(&0x10), "Shift switches weapons / items");
        // Tab keeps holding the wheel open, Q still moves to the next panel.
        assert_eq!(pressing(wheel, LEFT_SHOULDER), [0x09]);
        assert!(pressing(wheel, RIGHT_SHOULDER).contains(&b'Q'));
        // E is the wheel's now, so it no longer presses D-pad right there (the Right arrow does).
        assert_eq!(pressing(wheel, RIGHT), [0x27]);
        assert!(pressing(&foot, RIGHT).contains(&b'E'), "on foot E still interacts");
        // A file from before the wheel's section gets E there, even though Everywhere uses E.
        let mut old = String::new();
        let mut in_wheel = false;
        for line in table::default_text().lines() {
            if line.starts_with('[') {
                in_wheel = line.trim() == "[Weapon wheel]";
            }
            if !in_wheel {
                old.push_str(line);
                old.push('\n');
            }
        }
        assert!(!old.contains("[Weapon wheel]") && !old.contains("use_item"));
        let foot = parse(&old, false).unwrap();
        assert_eq!(pressing(foot.wheel(Seat::None), A), [b'E', 0x0D]);
        assert!(pressing(foot.wheel(Seat::None), RIGHT_SHOULDER).contains(&0x10), "the wheel's defaults: Shift switches");
    }

    #[test]
    fn the_weapon_wheel_in_a_car_takes_its_own_keys_over_the_driving_ones() {
        let foot = parse(&table::default_text(), false).unwrap();
        let pressing = |b: &Bindings, bit: u32| -> Vec<u8> {
            b.buttons.iter().filter(|&&(_, x)| x == bit).map(|&(vk, _)| vk).collect()
        };
        for seat in [Seat::Driver, Seat::BoatDriver] {
            let wheel = foot.wheel(seat);
            // Shift switches weapons / items (RB) and no longer leans.
            assert!(pressing(wheel, RIGHT_SHOULDER).contains(&0x10), "Shift switches weapons / items");
            assert!(!wheel.lean.iter().flatten().any(|&k| k == 0x10), "Shift doesn't lean with the wheel open");
            // Left click steps to the item on the left (LT), right click to the right (RT).
            assert!(wheel.axes[0].contains(&0x01) && !wheel.axes[0].contains(&0x02));
            assert!(wheel.axes[1].contains(&0x02) && !wheel.axes[1].contains(&0x01));
            // E selects, the mouse wheel changes the wear style, A / D still steer; W / S
            // (the triggers in a car) press nothing, so a held W doesn't block the right click.
            assert!(pressing(wheel, A).contains(&b'E'));
            assert!(pressing(wheel, UP).contains(&super::super::WHEEL_UP));
            assert!(!wheel.axes[5].contains(&b'W') && !wheel.axes[4].contains(&b'S'));
            assert!(wheel.axes[2].contains(&b'A') || wheel.axes[3].contains(&b'A') || wheel.axes.iter().flatten().any(|&k| k == b'A'));
        }
        // Out of the wheel the Driving keys are as they were: Shift leans.
        assert!(foot.situation(Seat::Driver, false).lean.iter().flatten().any(|&k| k == 0x10));
    }

    #[test]
    fn a_typo_drops_one_key_not_the_whole_file() {
        let text = table::set_keys(&table::default_text(), Section::OnFoot, "jump", &["Space".into(), "Spcae".into()]).unwrap();
        let foot = parse(&text, true).expect("still reads");
        assert!(foot.buttons.contains(&(0x20, X)));
    }

    #[test]
    fn the_mouse_flies_only_when_switched_on_and_springs_back() {
        use std::time::Duration;
        assert!(parse(&table::default_text(), false).unwrap().mouse_flight().is_none());
        let text = table::set_setting(&table::default_text(), "MouseFlight", "1").unwrap();
        let foot = parse(&text, false).unwrap();
        let f = foot.mouse_flight().unwrap();
        assert_eq!(f.look, [2]);
        let poll = Duration::from_millis(8);
        // Mouse up (negative) is nose up, which is the stick back (negative); right rolls right.
        let at = f.step([0.0; 2], [40, -80], poll);
        assert!(at[0] > 0.0 && at[1] < 0.0, "{at:?}");
        let pad = MouseFlight::stick(at);
        assert!(pad[0].hypot(pad[1]) > 0.2 && pad[0].hypot(pad[1]) <= 1.0, "{pad:?}");
        let far = f.step(at, [30000, 0], poll);
        assert!(far[0] <= 1.0);
        let rest = (0..250).fold(far, |at, _| f.step(at, [0, 0], poll));
        assert_eq!(MouseFlight::stick(rest), [0.0; 2], "two seconds later it is back in the middle");
        let text = table::set_setting(&text, "MouseFlightInvert", "1").unwrap();
        let foot = parse(&text, false).unwrap();
        assert!(foot.mouse_flight().unwrap().step([0.0; 2], [0, -80], poll)[1] > 0.0);
    }

    #[test]
    fn a_vodka_bindings_ini_is_still_one_key_set() {
        let (b, ..) = decode_bindings(super::super::DEFAULT_BINDINGS_INI).unwrap();
        assert!(b.hotwire.is_none());
        assert!(std::ptr::eq(b.situation(Seat::Driver, false), &b));
        assert!(lean_key(&b, 0x10) && lean_key(&b, 0xA3) && !lean_key(&b, b'W'));
    }
}
