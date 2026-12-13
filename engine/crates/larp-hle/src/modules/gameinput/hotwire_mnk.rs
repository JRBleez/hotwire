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

/// The other situations' key sets, kept on the on-foot set.
pub(super) struct Situations {
    driving: Bindings,
    flying: Bindings,
    menus: Bindings,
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
            .map(|(b, _)| b)
            .map_err(|e| format!("{}: {e}", section.title()))
    };
    let mut foot = read(Section::OnFoot)?;
    if live && !foot.enabled {
        return Err("disabling keyboard input requires a restart".to_owned());
    }
    foot.hotwire = Some(Box::new(Situations {
        driving: read(Section::Driving)?,
        flying: read(Section::Flying)?,
        menus: read(Section::Menus)?,
    }));
    Ok(foot)
}

impl Bindings {
    /// The key set for this seat (`menus`: the title's menus or map are up).
    /// A VODKA `bindings.ini` has one set for everything.
    pub(super) fn situation(&self, seat: Seat, menus: bool) -> &Bindings {
        let Some(h) = &self.hotwire else { return self };
        if menus {
            return &h.menus;
        }
        match seat {
            Seat::Driver | Seat::BoatDriver => &h.driving,
            Seat::AircraftPilot => &h.flying,
            Seat::None | Seat::Passenger => self,
        }
    }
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
    let mut cfg = if seat == Seat::AircraftPilot { super::pilot_native_actions(cfg, held) } else { cfg };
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
    use super::super::{lean_key, vk_name, A, LEFT_STICK, RIGHT_SHOULDER, X, Y};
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
        assert_eq!(driving.horn, b'G');
        assert_eq!(foot.horn, 0);
        assert_eq!(driving.handbrake, 0x20);
        assert_eq!(pressing(driving, X), [0x20]);
        assert_eq!(pressing(driving, Y), [b'F']);
        assert_eq!(driving.axes[5], [b'W']);
        assert_eq!(flying.aircraft_yaw_left, b'A');
        assert!(!flying.flight.pitch[0].is_empty(), "nose down and up both set, so W / S work the throttle");
        assert_eq!(pressing(menus, RIGHT_SHOULDER), [b'E']);
        // The game's PC actions read the on-foot set: every set carries them.
        assert_eq!(foot.native_actions.headlights, b'H');
        assert_eq!(foot.native_actions.quick_throw, b'G');
    }

    #[test]
    fn a_typo_drops_one_key_not_the_whole_file() {
        let text = table::set_keys(&table::default_text(), Section::OnFoot, "jump", &["Space".into(), "Spcae".into()]).unwrap();
        let foot = parse(&text, true).expect("still reads");
        assert!(foot.buttons.contains(&(0x20, X)));
    }

    #[test]
    fn a_vodka_bindings_ini_is_still_one_key_set() {
        let (b, _) = decode_bindings(super::super::DEFAULT_BINDINGS_INI).unwrap();
        assert!(b.hotwire.is_none());
        assert!(std::ptr::eq(b.situation(Seat::Driver, false), &b));
        assert!(lean_key(&b, 0x10) && lean_key(&b, 0xA3) && !lean_key(&b, b'W'));
    }
}
