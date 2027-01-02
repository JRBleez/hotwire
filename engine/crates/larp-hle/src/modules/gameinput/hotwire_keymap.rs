// Hotwire (hotwire-core): new file, not part of VODKA. A child of `hotwire_controls.rs`, plain std
// only, so the launcher's Advanced list and the engine read the same table.
//
// Every control the title has a name for, with the key it gets when the player sets nothing:
// GTA V's PC key where V has the control, else Red Dead Redemption 2's, else the key of the
// control it is closest to. Most controls already get that key through the controller button it
// presses (`hotwire-controls.ini`). A `direct` row's button is another key's, so the engine gives
// the control a key of its own (`native_actions.rs`), only in the row's situation.
//
// A row linked to one of the player's actions follows that action's key. One that isn't stays off
// wherever the player's own keys use its key for something else. A line in `hotwire-actions.ini`
// (`INPUT_VEH_ROOF = K`, or `none`) wins over all of this.

use std::collections::BTreeMap;

use super::{action, canonical_key, eol, is_unbound, same_key, split_keys, strip, Controls, Section, ACTIONS};

/// The file with single controls' keys, beside `hotwire-controls.ini`.
pub const FILE_NAME: &str = "hotwire-actions.ini";

/// Where the player is, as far as a control's own key goes; one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Place {
    Foot = 1,
    Wheel = 2,
    Swimming = 4,
    Parachute = 8,
    Driving = 16,
    Flying = 32,
    Menus = 64,
    Shops = 128,
}

impl Place {
    pub const ALL: [Place; 8] = [
        Place::Foot, Place::Wheel, Place::Swimming, Place::Parachute, Place::Driving, Place::Flying, Place::Menus,
        Place::Shops,
    ];

    /// The sections of `hotwire-controls.ini` whose keys work here, its own first.
    fn sections(self) -> &'static [Section] {
        use Section as S;
        match self {
            Place::Foot => &[S::OnFoot, S::Everywhere],
            Place::Wheel => &[S::Wheel],
            Place::Swimming => &[S::Swimming, S::OnFoot, S::Everywhere],
            Place::Parachute => &[S::Parachute, S::OnFoot, S::Everywhere],
            Place::Driving => &[S::Driving, S::Everywhere],
            Place::Flying => &[S::Flying, S::Everywhere],
            Place::Menus => &[S::Menus, S::OnFoot, S::Everywhere],
            Place::Shops => &[S::Shops, S::OnFoot, S::Everywhere],
        }
    }
}

/// The situation a control belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Foot,
    Talk,
    Camera,
    Minigames,
    Wheel,
    Swimming,
    Parachute,
    Driving,
    Races,
    Submarine,
    Flying,
    Menus,
    Shops,
    Everywhere,
    Unused,
}

impl Group {
    pub const ALL: [Group; 15] = [
        Group::Foot, Group::Talk, Group::Camera, Group::Minigames, Group::Wheel, Group::Swimming, Group::Parachute,
        Group::Driving, Group::Races, Group::Submarine, Group::Flying, Group::Menus, Group::Shops, Group::Everywhere,
        Group::Unused,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Group::Foot => "foot",
            Group::Talk => "talk",
            Group::Camera => "camera",
            Group::Minigames => "minigames",
            Group::Wheel => "wheel",
            Group::Swimming => "swimming",
            Group::Parachute => "parachute",
            Group::Driving => "driving",
            Group::Races => "races",
            Group::Submarine => "submarine",
            Group::Flying => "flying",
            Group::Menus => "menus",
            Group::Shops => "shops",
            Group::Everywhere => "everywhere",
            Group::Unused => "unused",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::Foot => "On foot",
            Group::Talk => "Talking to people",
            Group::Camera => "Camera & phone",
            Group::Minigames => "Minigames",
            Group::Wheel => "Weapon wheel",
            Group::Swimming => "Swimming",
            Group::Parachute => "Parachute",
            Group::Driving => "Driving",
            Group::Races => "Races",
            Group::Submarine => "Submarine",
            Group::Flying => "Flying",
            Group::Menus => "Menus & map",
            Group::Shops => "Shops & wardrobe",
            Group::Everywhere => "Everywhere",
            Group::Unused => "Not used on PC",
        }
    }

    /// The `Place` bits a key of this group works in.
    pub fn places(self) -> u16 {
        use Place as P;
        match self {
            Group::Foot | Group::Talk | Group::Camera | Group::Minigames => P::Foot as u16 | P::Swimming as u16,
            Group::Wheel => P::Wheel as u16,
            Group::Swimming => P::Swimming as u16,
            Group::Parachute => P::Parachute as u16,
            Group::Driving | Group::Races | Group::Submarine => P::Driving as u16,
            Group::Flying => P::Flying as u16,
            Group::Menus => P::Menus as u16,
            Group::Shops => P::Shops as u16,
            Group::Everywhere => {
                P::Foot as u16 | P::Swimming as u16 | P::Parachute as u16 | P::Driving as u16 | P::Flying as u16
            }
            Group::Unused => u16::MAX,
        }
    }
}

/// Where a row's default key comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// GTA V's PC key for the same control.
    GtaV,
    /// Red Dead Redemption 2's.
    Rdr2,
    /// The key of the control it goes with.
    Sibling,
    /// The PC key of V or Red Dead 2, moved because GTA VI uses that key for something else.
    Changed,
    Guess,
    Unused,
}

impl Basis {
    pub fn words(self) -> &'static str {
        match self {
            Basis::GtaV => "GTA V's key",
            Basis::Rdr2 => "Red Dead 2's key",
            Basis::Sibling => "follows a matching control",
            Basis::Changed => "moved from the older games' key",
            Basis::Guess => "a guess",
            Basis::Unused => "",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// The title's name for it, without `INPUT_`.
    pub control: &'static str,
    /// The kind of action it is.
    pub label: &'static str,
    pub basis: Basis,
    pub group: Group,
    /// The default keys, as in `hotwire-controls.ini`. Empty: a stick's, the mouse's, or none.
    pub keys: &'static str,
    /// The player's action whose key it follows (`section.id`), or empty.
    pub link: &'static str,
    /// The engine gives the control a key of its own: the key's button isn't this control's.
    pub direct: bool,
}

const fn row(
    control: &'static str,
    label: &'static str,
    basis: Basis,
    group: Group,
    keys: &'static str,
    link: &'static str,
    direct: bool,
) -> Row {
    Row { control, label, basis, group, keys, link, direct }
}

impl Row {
    fn linked(&self) -> Option<(Section, &'static str)> {
        let (section, id) = self.link.split_once('.')?;
        Some((Section::from_id(section)?, id))
    }

    /// The name in plain words: `HUD_QUICK_SELECT_NEXT_ITEM` as "HUD quick select next item".
    pub fn name(&self) -> String {
        let mut out = String::new();
        for (i, word) in self.control.split('_').filter(|w| !w.is_empty()).enumerate() {
            let word = match word {
                "VEH" => "vehicle".to_owned(),
                "HUD" | "MP" | "PC" | "SP" | "UI" | "LT" | "RT" | "LB" | "RB" | "LS" | "RS" | "L3" | "R3" => word.to_owned(),
                "CAM" => "camera".to_owned(),
                "LR" => "left / right".to_owned(),
                "UD" => "up / down".to_owned(),
                "INTERACT" => "interact".to_owned(),
                _ => word.to_ascii_lowercase(),
            };
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&word);
        }
        let mut chars = out.chars();
        chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
    }
}

/// `INPUT_VEH_ROOF`, `veh_roof`: the name as [`Row::control`] has it.
pub fn control_name(name: &str) -> String {
    let name = name.trim().to_ascii_uppercase();
    name.strip_prefix("INPUT_").map_or(name.clone(), str::to_owned)
}

pub fn row_of(control: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.control == control)
}

/// The player's lines in `hotwire-actions.ini`: a control's keys, none for `none`.
pub type Own = BTreeMap<String, Vec<String>>;

pub fn read_own(text: &str) -> Own {
    let mut own = Own::new();
    for line in text.lines() {
        let line = strip(line);
        if let Some((name, value)) = line.split_once('=')
            && !line.starts_with('[')
            && (is_unbound(value) || !value.trim().is_empty())
        {
            // The first line for a control counts, as the engine always read it.
            own.entry(control_name(name)).or_insert_with(|| split_keys(value));
        }
    }
    own
}

/// `text` with `control` on `keys` (empty: `none`), or its line gone for `None` (the default
/// again). Comments and other lines stay.
pub fn write_own(text: &str, control: &str, keys: Option<&[String]>) -> Result<String, String> {
    let control = control_name(control);
    if row_of(&control).is_none() {
        return Err(format!("The game has no control called {control}"));
    }
    let nl = eol(text);
    let line_out = keys.map(|k| format!("INPUT_{control} = {}", if k.is_empty() { "none".to_owned() } else { k.join(", ") }));
    let mut placed = false;
    let mut lines: Vec<String> = Vec::new();
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let is_it = strip(line).split_once('=').is_some_and(|(n, _)| control_name(n) == control);
        if !is_it {
            lines.push(line.to_owned());
        } else if !placed && let Some(new) = &line_out {
            lines.push(new.clone());
            placed = true;
        }
    }
    if !placed && let Some(new) = line_out {
        if lines.is_empty() {
            lines.push("# Hotwire: keys for single game controls, from the launcher's Advanced list.".to_owned());
        }
        lines.push(new);
    }
    if lines.is_empty() {
        return Ok(String::new());
    }
    Ok(lines.join(nl) + nl)
}

/// How a control gets its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The player's line in `hotwire-actions.ini`.
    Own,
    /// The key of the action it's linked to.
    Linked,
    /// Its default key.
    Default,
    /// Only what its controller button's key does.
    Button,
    /// The mouse or a stick.
    Stick,
}

impl How {
    pub fn id(self) -> &'static str {
        match self {
            How::Own => "own",
            How::Linked => "linked",
            How::Default => "default",
            How::Button => "button",
            How::Stick => "stick",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub keys: Vec<String>,
    pub how: How,
    /// The `Place` bits the engine presses it in (0: no key of its own).
    pub places: u16,
    /// The player's action that has the default key instead, where it does.
    pub taken_by: Option<&'static str>,
}

/// The player's action that uses `key` in `place` where Hotwire's own keys don't.
fn taken(controls: &Controls, place: Place, key: &str) -> Option<&'static str> {
    place.sections().iter().find_map(|&section| {
        ACTIONS
            .iter()
            .filter(|a| a.section == section)
            .find(|a| {
                controls.keys(section, a.id).iter().any(|k| same_key(k, key))
                    && !split_keys(a.default).iter().any(|k| same_key(k, key))
            })
            .map(|a| a.label)
    })
}

/// Whether the mouse flies the aircraft (then its free look key does nothing else there).
fn free_look(controls: &Controls, key: &str) -> bool {
    controls.setting("MouseFlight") == Some("1")
        && controls.keys(Section::Flying, "free_look").iter().any(|k| same_key(k, key))
}

pub fn resolve(row: &Row, controls: &Controls, own: &Own) -> Resolved {
    if let Some(keys) = own.get(row.control) {
        return Resolved { keys: keys.clone(), how: How::Own, places: row.group.places(), taken_by: None };
    }
    if let Some((section, id)) = row.linked() {
        // Its first key: the others are the button's (Interact's arrow is the D-pad).
        let keys: Vec<String> = controls.keys(section, id).first().cloned().into_iter().collect();
        let places = if row.direct && !keys.is_empty() { row.group.places() } else { 0 };
        return Resolved { keys, how: How::Linked, places, taken_by: None };
    }
    let keys = split_keys(row.keys);
    if keys.is_empty() {
        return Resolved { keys, how: How::Stick, places: 0, taken_by: None };
    }
    if !row.direct {
        return Resolved { keys: Vec::new(), how: How::Button, places: 0, taken_by: None };
    }
    let mut places = row.group.places();
    let mut taken_by = None;
    for place in Place::ALL {
        if places & place as u16 == 0 {
            continue;
        }
        let used = keys.iter().find_map(|k| taken(controls, place, k)).or_else(|| {
            (place == Place::Flying && keys.iter().any(|k| free_look(controls, k))).then_some("Look around (hold)")
        });
        if used.is_some() {
            places &= !(place as u16);
            taken_by = taken_by.or(used);
        }
    }
    Resolved { keys: if places == 0 { Vec::new() } else { keys }, how: How::Default, places, taken_by }
}

use Basis::{Changed, GtaV, Guess, Rdr2, Sibling};

/// Every control, by situation.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    row("ACCURATE_AIM", "Scope", Changed, Group::Foot, "Mouse3", "", true),
    row("AIM", "Aim, focus on someone", GtaV, Group::Foot, "Mouse2", "foot.aim", false),
    row("AIM_IN_AIR", "Scope", Changed, Group::Foot, "Mouse3", "", true),
    row("AMBIENT_INFO_INSPECT", "Aim, focus on someone", Sibling, Group::Foot, "Mouse2", "foot.aim", false),
    row("AMBIENT_INFO_INSPECT_ZOOM", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("AMBIENT_INSPECT", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("ANIMAL_PLAY_DEAD", "Jump, climb, block", Rdr2, Group::Foot, "Space", "foot.jump", true),
    row("ARREST", "Interact", GtaV, Group::Foot, "E", "everywhere.interact", true),
    row("ATTACK", "Shoot", GtaV, Group::Foot, "Mouse1", "foot.shoot", false),
    row("CARRIABLE_BREAK_FREE", "Reload, light attack, friendly reply", Rdr2, Group::Foot, "R", "foot.reload", true),
    row("CARRIABLE_SUICIDE", "Reload, light attack, friendly reply", Changed, Group::Foot, "R", "foot.reload", true),
    row("CATCH", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("CATCH_HOLD", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("CONTEXT", "Interact", GtaV, Group::Foot, "E", "everywhere.interact", false),
    row("CONTEXT_A", "Jump, climb, block", Rdr2, Group::Foot, "Space", "foot.jump", false),
    row("CONTEXT_ACTION", "Jump, climb, block", Changed, Group::Foot, "Space", "foot.jump", true),
    row("CONTEXT_ACTION_ALT", "Jump, climb, block", Sibling, Group::Foot, "Space", "foot.jump", false),
    row("CONTEXT_B", "Back", Changed, Group::Foot, "Backspace", "everywhere.back", false),
    row("CONTEXT_LT", "Aim, focus on someone", Rdr2, Group::Foot, "Mouse2", "foot.aim", false),
    row("CONTEXT_RT", "Shoot", Rdr2, Group::Foot, "Mouse1", "foot.shoot", false),
    row("CONTEXT_SECONDARY", "Heavy attack, second choice", GtaV, Group::Foot, "Q", "", true),
    row("CONTEXT_X", "Reload, light attack, friendly reply", Rdr2, Group::Foot, "R", "foot.reload", false),
    row("CONTEXT_Y", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("COVER", "Take cover", GtaV, Group::Foot, "Q", "foot.cover", false),
    row("COVER_AIM", "Take cover", Sibling, Group::Foot, "Q", "foot.cover", false),
    row("COVER_TRANSITION", "Jump, climb, block", Rdr2, Group::Foot, "Space", "foot.jump", false),
    row("DANCE_MOVE_A", "Walk", Sibling, Group::Foot, "W", "foot.walk_forward", true),
    row("DANCE_MOVE_B", "Walk", Sibling, Group::Foot, "A", "foot.walk_left", true),
    row("DANCE_MOVE_C", "Walk", Sibling, Group::Foot, "S", "foot.walk_back", true),
    row("DANCE_MOVE_D", "Walk", Sibling, Group::Foot, "D", "foot.walk_right", true),
    row("DANCE_STRAFE", "Aim, focus on someone", Sibling, Group::Foot, "Mouse2", "foot.aim", true),
    row("DETONATE", "Quick throw", GtaV, Group::Foot, "G", "foot.quick_throw", true),
    row("DIVE", "Crouch and dive", Changed, Group::Foot, "Ctrl", "foot.dive", true),
    row("DRAW_WEAPON", "Holster", Guess, Group::Foot, "B", "", false),
    row("DROP", "Reload, light attack, friendly reply", Rdr2, Group::Foot, "R", "foot.reload", true),
    row("DROP_AMMO", "Drop weapon / ammo", Changed, Group::Foot, "F12", "", true),
    row("DROP_WEAPON", "Drop weapon / ammo", Changed, Group::Foot, "F11", "", true),
    row("DUCK", "Crouch and dive", GtaV, Group::Foot, "Ctrl", "foot.crouch", false),
    row("DYNAMIC_REST_SCENARIO", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("DYNAMIC_SCENARIO", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("ENTER", "Enter vehicle, rude reply", GtaV, Group::Foot, "F", "foot.enter_vehicle", false),
    row("HOGTIE", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("IGNITE", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("INSPECT_LR", "Walk", Rdr2, Group::Foot, "", "", false),
    row("INSPECT_UD", "Walk", Rdr2, Group::Foot, "", "", false),
    row("INSPECT_ZOOM", "Aim, focus on someone", Rdr2, Group::Foot, "Mouse2", "foot.aim", true),
    row("INTERACT_HIT_CARRIABLE", "Reload, light attack, friendly reply", Changed, Group::Foot, "R", "foot.reload", true),
    row("INTERACT_LOCKON", "Aim, focus on someone", Rdr2, Group::Foot, "Mouse2", "foot.aim", false),
    row("IRON_SIGHT", "Scope", Changed, Group::Foot, "Mouse3", "", true),
    row("ITEM_HAND_SWAP", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("ITEM_INSPECT_ZOOM", "Aim, focus on someone", Sibling, Group::Foot, "Mouse2", "foot.aim", true),
    row("JUMP", "Jump, climb, block", GtaV, Group::Foot, "Space", "foot.jump", false),
    row("LOCKPICK_LEFT_LR", "Walk", Sibling, Group::Foot, "", "", false),
    row("LOCKPICK_LEFT_UD", "Walk", Sibling, Group::Foot, "", "", false),
    row("LOCKPICK_SINGLE_STICK_LR", "Walk", Sibling, Group::Foot, "", "", false),
    row("LOCKPICK_SINGLE_STICK_UD", "Walk", Sibling, Group::Foot, "", "", false),
    row("LOOT", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("LOOT2", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("LOOT3", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("LOOT_ALIVE_COMPONENT", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("LOOT_AMMO", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_ATTACK", "Reload, light attack, friendly reply", Changed, Group::Foot, "R", "foot.reload", false),
    row("MELEE_ATTACK_HEAVY", "Heavy attack, second choice", GtaV, Group::Foot, "Q", "", true),
    row("MELEE_ATTACK_HOLD_ON", "Reload, light attack, friendly reply", Sibling, Group::Foot, "R", "foot.reload", false),
    row("MELEE_ATTACK_LIGHT", "Reload, light attack, friendly reply", GtaV, Group::Foot, "R", "foot.reload", false),
    row("MELEE_BLOCK", "Jump, climb, block", GtaV, Group::Foot, "Space", "foot.jump", false),
    row("MELEE_COUNTER", "Jump, climb, block", Sibling, Group::Foot, "Space", "foot.jump", false),
    row("MELEE_FIRE", "Shoot", Sibling, Group::Foot, "Mouse1", "foot.shoot", false),
    row("MELEE_FIRE_HOLD_ON", "Shoot", Sibling, Group::Foot, "Mouse1", "foot.shoot", false),
    row("MELEE_GRAPPLE", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_GRAPPLE_ATTACK", "Reload, light attack, friendly reply", Changed, Group::Foot, "R", "foot.reload", false),
    row("MELEE_GRAPPLE_ATTACK_HEAVY", "Heavy attack, second choice", Sibling, Group::Foot, "Q", "", true),
    row("MELEE_GRAPPLE_ATTACK_HOLD_ON", "Reload, light attack, friendly reply", Sibling, Group::Foot, "R", "foot.reload", false),
    row("MELEE_GRAPPLE_ATTACK_LIGHT", "Reload, light attack, friendly reply", Sibling, Group::Foot, "R", "foot.reload", false),
    row("MELEE_GRAPPLE_AUTO_GRAB", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_GRAPPLE_HOLD_ON", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_GRAPPLE_MOVE_DOWN", "Walk", Sibling, Group::Foot, "S", "foot.walk_back", false),
    row("MELEE_GRAPPLE_MOVE_LEFT", "Walk", Sibling, Group::Foot, "A", "foot.walk_left", false),
    row("MELEE_GRAPPLE_MOVE_RIGHT", "Walk", Sibling, Group::Foot, "D", "foot.walk_right", false),
    row("MELEE_GRAPPLE_MOVE_UP", "Walk", Sibling, Group::Foot, "W", "foot.walk_forward", false),
    row("MELEE_GRAPPLE_RELEASE", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_GRAPPLE_TURN", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("MELEE_STRAFE", "Aim, focus on someone", Sibling, Group::Foot, "Mouse2", "foot.aim", false),
    row("MERCY_KILL", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("MINIGAME_ARCADE_SURVIVOR_SPRINT", "Sprint", Sibling, Group::Foot, "Shift", "foot.sprint", true),
    row("MINIGAME_FISHING_MANUAL_REEL_OUT_MODIFER", "Sprint", Rdr2, Group::Foot, "Shift", "foot.sprint", true),
    row("MINIGAME_FISHING_RIGHT_AXIS_DOWN_ONLY", "Walk", Sibling, Group::Foot, "S", "foot.walk_back", true),
    row("MINIGAME_FISHING_RIGHT_AXIS_X", "Walk", Rdr2, Group::Foot, "", "", false),
    row("MINIGAME_FISHING_RIGHT_AXIS_Y", "Walk", Rdr2, Group::Foot, "", "", false),
    row("MINIGAME_MOVE_LR", "Walk", Sibling, Group::Foot, "", "", false),
    row("MINIGAME_MOVE_UD", "Walk", Sibling, Group::Foot, "", "", false),
    row("MINIGAME_ROTATE_LEFT_STICK_X", "Walk", Sibling, Group::Foot, "", "", false),
    row("MINIGAME_ROTATE_LEFT_STICK_Y", "Walk", Sibling, Group::Foot, "", "", false),
    row("MOVE_DOWN_ONLY", "Walk", GtaV, Group::Foot, "S", "foot.walk_back", false),
    row("MOVE_LEFT_ONLY", "Walk", GtaV, Group::Foot, "A", "foot.walk_left", false),
    row("MOVE_LR", "Walk", GtaV, Group::Foot, "", "", false),
    row("MOVE_RIGHT_ONLY", "Walk", GtaV, Group::Foot, "D", "foot.walk_right", false),
    row("MOVE_UD", "Walk", GtaV, Group::Foot, "", "", false),
    row("MOVE_UP_ONLY", "Walk", GtaV, Group::Foot, "W", "foot.walk_forward", false),
    row("NEXT_WEAPON", "Next or previous weapon", GtaV, Group::Foot, "WheelDown", "", false),
    row("PICKUP", "Interact", GtaV, Group::Foot, "E", "everywhere.interact", true),
    row("PICKUP_CARRIABLE", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("PICKUP_CARRIABLE2", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("PICKUP_CARRIABLE_FROM_PARENT", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("PLACE_CARRIABLE_ONTO_PARENT", "Interact", Changed, Group::Foot, "E", "everywhere.interact", true),
    row("PREV_WEAPON", "Next or previous weapon", GtaV, Group::Foot, "WheelUp", "", false),
    row("QUICK_SWAP_WEAPON", "Swap to last weapon", Guess, Group::Foot, "Y", "", true),
    row("QUICK_THROW", "Quick throw", Sibling, Group::Foot, "G", "foot.quick_throw", true),
    row("QUICK_THROW_AIM", "Quick throw", Sibling, Group::Foot, "G", "foot.quick_throw", true),
    row("QUICK_USE_ITEM", "Quick item", Rdr2, Group::Foot, "I", "", true),
    row("QUICK_USE_ITEM_ALT", "Quick item", Sibling, Group::Foot, "I", "", false),
    row("RELEASE", "Reload, light attack, friendly reply", Sibling, Group::Foot, "R", "foot.reload", true),
    row("RELOAD", "Reload, light attack, friendly reply", GtaV, Group::Foot, "R", "foot.reload", false),
    row("REVIVE", "Interact", Rdr2, Group::Foot, "E", "everywhere.interact", true),
    row("SCOPED_DETONATE", "Quick throw", Sibling, Group::Foot, "G", "foot.quick_throw", true),
    row("SCRIPTED_FLY_LR", "Walk", GtaV, Group::Foot, "", "", false),
    row("SCRIPTED_FLY_UD", "Walk", GtaV, Group::Foot, "", "", false),
    row("SCRIPT_LEFT_AXIS_X", "Walk", GtaV, Group::Foot, "", "", false),
    row("SCRIPT_LEFT_AXIS_Y", "Walk", GtaV, Group::Foot, "", "", false),
    row("SELECT_NEXT_WEAPON", "Next or previous weapon", GtaV, Group::Foot, "WheelDown", "", false),
    row("SELECT_PREV_WEAPON", "Next or previous weapon", GtaV, Group::Foot, "WheelUp", "", false),
    row("SELECT_WEAPON_AUTO_RIFLE", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "8", "", false),
    row("SELECT_WEAPON_HANDGUN", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "6", "", false),
    row("SELECT_WEAPON_HEAVY", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "4", "", false),
    row("SELECT_WEAPON_MELEE", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "2", "", false),
    row("SELECT_WEAPON_SHOTGUN", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "3", "", false),
    row("SELECT_WEAPON_SMG", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "7", "", false),
    row("SELECT_WEAPON_SNIPER", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "9", "", false),
    row("SELECT_WEAPON_SPECIAL", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "5", "", false),
    row("SELECT_WEAPON_UNARMED", "Weapon 1 to 9, emotes 1 to 4", GtaV, Group::Foot, "1", "", false),
    row("SHOVE", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("SNIPER_ZOOM", "Scope and camera zoom", GtaV, Group::Foot, "", "", false),
    row("SNIPER_ZOOM_IN", "Scope and camera zoom", Changed, Group::Foot, "WheelUp", "", true),
    row("SNIPER_ZOOM_IN_ALTERNATE", "Scope and camera zoom", Changed, Group::Foot, "WheelUp", "", true),
    row("SNIPER_ZOOM_IN_ONLY", "Scope and camera zoom", GtaV, Group::Foot, "WheelUp", "", false),
    row("SNIPER_ZOOM_IN_SECONDARY", "Scope and camera zoom", Changed, Group::Foot, "WheelUp", "", true),
    row("SNIPER_ZOOM_OUT", "Scope and camera zoom", Changed, Group::Foot, "WheelDown", "", true),
    row("SNIPER_ZOOM_OUT_ALTERNATE", "Scope and camera zoom", Changed, Group::Foot, "WheelDown", "", true),
    row("SNIPER_ZOOM_OUT_ONLY", "Scope and camera zoom", GtaV, Group::Foot, "WheelDown", "", false),
    row("SNIPER_ZOOM_OUT_SECONDARY", "Scope and camera zoom", Changed, Group::Foot, "WheelDown", "", true),
    row("SPECIAL_ABILITY", "Focus / special", Rdr2, Group::Foot, "CapsLock", "foot.focus", false),
    row("SPECIAL_ABILITY_ACTION", "Heavy attack, second choice", Rdr2, Group::Foot, "Q", "", false),
    row("SPECIAL_ABILITY_EXIT", "Heavy attack, second choice", Sibling, Group::Foot, "Q", "", false),
    row("SPECIAL_ABILITY_PC", "Focus / special", GtaV, Group::Foot, "CapsLock", "foot.focus", true),
    row("SPRINT", "Sprint", GtaV, Group::Foot, "Shift", "foot.sprint", false),
    row("STOP_LEADING_ANIMAL", "Reload, light attack, friendly reply", Changed, Group::Foot, "R", "foot.reload", true),
    row("SWITCH_FIRING_MODE", "Firing mode", Changed, Group::Foot, "V", "", true),
    row("SWITCH_SHOULDER", "Swap shoulder", Rdr2, Group::Foot, "X", "foot.switch_shoulder", true),
    row("TAG_TARGET", "Heavy attack, second choice", Sibling, Group::Foot, "Q", "", true),
    row("TALK", "Interact", GtaV, Group::Foot, "E", "everywhere.interact", false),
    row("THROW_CANCEL", "Reload, light attack, friendly reply", Guess, Group::Foot, "R", "foot.reload", false),
    row("TOGGLE_HAND_HOLD", "Interact", Sibling, Group::Foot, "E", "everywhere.interact", true),
    row("TOGGLE_HOLSTER", "Holster", Changed, Group::Foot, "B", "", true),
    row("TOGGLE_WEAPON_SCOPE", "Scope", Changed, Group::Foot, "Mouse3", "", false),
    row("WEAPON_SPECIAL", "Flashlight or weapon extra", Guess, Group::Foot, "L", "", true),
    row("WEAPON_SPECIAL_THREE", "Flashlight or weapon extra", Guess, Group::Foot, "L", "", false),
    row("WEAPON_SPECIAL_TWO", "Flashlight or weapon extra", Changed, Group::Foot, "L", "", false),
    row("WEAPON_SUB_ACTION", "Shoot", Sibling, Group::Foot, "Mouse1", "foot.shoot", true),
    row("DANCE", "Reload, light attack, friendly reply", Guess, Group::Talk, "R", "foot.reload", true),
    row("DANCE_FLOURISH", "Reload, light attack, friendly reply", Guess, Group::Talk, "R", "foot.reload", false),
    row("EMOTES_FAVORITE", "Emote wheel", Rdr2, Group::Talk, "Mouse1", "", true),
    row("EMOTES_MANAGE", "Emote wheel", Rdr2, Group::Talk, "Mouse3", "", true),
    row("EMOTES_SLOT_NAV_NEXT", "Emote wheel", Rdr2, Group::Talk, "E", "", true),
    row("EMOTE_ACTION", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "Mouse1", "", true),
    row("EMOTE_COMM", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "3", "", true),
    row("EMOTE_DANCE", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "1", "", true),
    row("EMOTE_GREET", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "2", "", true),
    row("EMOTE_GROUP_LINK", "Emote wheel", Changed, Group::Talk, "J", "", true),
    row("EMOTE_GROUP_LINK_HORSE", "Emote wheel", Changed, Group::Talk, "J", "", true),
    row("EMOTE_TAUNT", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "4", "", true),
    row("EMOTE_TWIRL_GUN_HOLD", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "Mouse2", "", true),
    row("EMOTE_TWIRL_GUN_VAR_A", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "2", "", true),
    row("EMOTE_TWIRL_GUN_VAR_B", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "1", "", true),
    row("EMOTE_TWIRL_GUN_VAR_C", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "4", "", true),
    row("EMOTE_TWIRL_GUN_VAR_D", "Weapon 1 to 9, emotes 1 to 4", Rdr2, Group::Talk, "3", "", true),
    row("INTERACT_LOCKON_A", "Jump, climb, block", Rdr2, Group::Talk, "Space", "foot.jump", true),
    row("INTERACT_LOCKON_CONTEXT_TOGGLE", "Heavy attack, second choice", Sibling, Group::Talk, "Q", "", true),
    row("INTERACT_LOCKON_NEG", "Enter vehicle, rude reply", Rdr2, Group::Talk, "F", "foot.enter_vehicle", true),
    row("INTERACT_LOCKON_NEG_ALTERNATE", "Enter vehicle, rude reply", Sibling, Group::Talk, "F", "foot.enter_vehicle", true),
    row("INTERACT_LOCKON_NEXT_TARGET", "Scope and camera zoom", Guess, Group::Talk, "WheelDown", "", false),
    row("INTERACT_LOCKON_POS", "Reload, light attack, friendly reply", Rdr2, Group::Talk, "R", "foot.reload", true),
    row("INTERACT_LOCKON_POS_ALTERNATE", "Reload, light attack, friendly reply", Sibling, Group::Talk, "R", "foot.reload", true),
    row("INTERACT_LOCKON_PREV_TARGET", "Scope and camera zoom", Guess, Group::Talk, "WheelUp", "", false),
    row("INTERACT_LOCKON_ROB", "Interact", Rdr2, Group::Talk, "E", "everywhere.interact", true),
    row("INTERACT_LOCKON_STUDY_BINOCULARS", "Heavy attack, second choice", Rdr2, Group::Talk, "Q", "", false),
    row("INTERACT_LOCKON_STUDY_BINOCULARS_ALT", "Heavy attack, second choice", Sibling, Group::Talk, "Q", "", true),
    row("INTERACT_LOCKON_TARGET_INFO", "Heavy attack, second choice", Rdr2, Group::Talk, "Q", "", false),
    row("INTERACT_LOCKON_TOGGLE", "Heavy attack, second choice", Sibling, Group::Talk, "Q", "", true),
    row("INTERACT_LOCKON_TRACK_ANIMAL", "Interact", Rdr2, Group::Talk, "E", "everywhere.interact", true),
    row("INTERACT_LOCKON_VEH", "Interact", Sibling, Group::Talk, "E", "everywhere.interact", true),
    row("INTERACT_LOCKON_Y", "Interact", Rdr2, Group::Talk, "E", "everywhere.interact", true),
    row("INTERACT_MIDDLE_FINGER", "Enter vehicle, rude reply", Sibling, Group::Talk, "F", "foot.enter_vehicle", true),
    row("INTERACT_NEG", "Enter vehicle, rude reply", Rdr2, Group::Talk, "F", "foot.enter_vehicle", true),
    row("INTERACT_OPTION1", "Extra choices when talking", Changed, Group::Talk, "H", "", true),
    row("INTERACT_OPTION2", "Extra choices when talking", Changed, Group::Talk, "U", "", true),
    row("INTERACT_POS", "Reload, light attack, friendly reply", Rdr2, Group::Talk, "R", "foot.reload", true),
    row("INTERACT_WILD_ANIMAL", "Extra choices when talking", Changed, Group::Talk, "H", "", true),
    row("OPEN_EMOTE_WHEEL", "Emote wheel", Changed, Group::Talk, "J", "", true),
    row("SURRENDER", "Interact", Rdr2, Group::Talk, "E", "everywhere.interact", true),
    row("CELLPHONE_CANCEL", "Back", GtaV, Group::Camera, "Backspace", "everywhere.back", true),
    row("CELLPHONE_ZOOM", "Scope and camera zoom", Guess, Group::Camera, "", "", false),
    row("SCRIPTED_FLY_ZDOWN", "Photo mode, cinematic, focus camera", GtaV, Group::Camera, "PageDown", "", true),
    row("SCRIPTED_FLY_ZUP", "Photo mode, cinematic, focus camera", GtaV, Group::Camera, "PageUp", "", true),
    row("VIEWFINDER_TAKE_PHOTO", "Shoot", Guess, Group::Camera, "Mouse1", "foot.shoot", false),
    row("LOCKPICK_L3", "Focus / special", Guess, Group::Minigames, "CapsLock", "", false),
    row("LOCKPICK_R3", "Focus / special", Guess, Group::Minigames, "C", "", false),
    row("MINIGAME_ACTION", "Main and second action", Sibling, Group::Minigames, "Mouse1", "", true),
    row("MINIGAME_ARCADE_HUNTER_RELOAD", "Minigame buttons and directions", Guess, Group::Minigames, "R", "", true),
    row("MINIGAME_ARCADE_HUNTER_WEAPON_NEXT", "Minigame buttons and directions", Guess, Group::Minigames, "WheelDown", "", true),
    row("MINIGAME_ARCADE_HUNTER_WEAPON_PREV", "Minigame buttons and directions", Guess, Group::Minigames, "WheelUp", "", true),
    row("MINIGAME_ARCADE_SURVIVOR_MEDKIT", "Minigame buttons and directions", Guess, Group::Minigames, "E", "", true),
    row("MINIGAME_ARCADE_TWINSHOOTER_POWER", "Minigame buttons and directions", Guess, Group::Minigames, "E", "", true),
    row("MINIGAME_ARCADE_TWINSHOOTER_RELOAD", "Minigame buttons and directions", Guess, Group::Minigames, "R", "", true),
    row("MINIGAME_ARCADE_TWINSHOOTER_WEAPON_NEXT", "Minigame buttons and directions", Guess, Group::Minigames, "WheelDown", "", true),
    row("MINIGAME_FISHING_HOOK", "Main and second action", Rdr2, Group::Minigames, "Mouse1", "", true),
    row("MINIGAME_FISHING_KEEP_FISH", "Fishing", Rdr2, Group::Minigames, "E", "", true),
    row("MINIGAME_FISHING_LEAN_LEFT", "Fishing", Rdr2, Group::Minigames, "Q", "", true),
    row("MINIGAME_FISHING_LEAN_RIGHT", "Fishing", Rdr2, Group::Minigames, "E", "", true),
    row("MINIGAME_FISHING_MANUAL_REEL_IN", "Fishing", Rdr2, Group::Minigames, "Space", "", true),
    row("MINIGAME_FISHING_QUICK_EQUIP", "Fishing", Rdr2, Group::Minigames, "E", "", true),
    row("MINIGAME_FISHING_REEL_SPEED_AXIS", "Fishing", Rdr2, Group::Minigames, "", "", false),
    row("MINIGAME_FISHING_REEL_SPEED_DOWN", "Fishing", Rdr2, Group::Minigames, "WheelDown, F", "", true),
    row("MINIGAME_FISHING_REEL_SPEED_UP", "Fishing", Rdr2, Group::Minigames, "WheelUp, R", "", true),
    row("MINIGAME_FISHING_RELEASE_FISH", "Fishing", Rdr2, Group::Minigames, "F", "", true),
    row("MINIGAME_FISHING_RESET_CAST", "Fishing", Rdr2, Group::Minigames, "E", "", true),
    row("MINIGAME_LEFT_ACTION", "Main and second action", Guess, Group::Minigames, "Mouse2", "", true),
    row("MINIGAME_QUIT", "Back", Rdr2, Group::Minigames, "Backspace", "", true),
    row("MINIGAME_RETRY", "Minigame buttons and directions", Guess, Group::Minigames, "R", "", true),
    row("MINIGAME_RIGHT_ACTION", "Main and second action", Sibling, Group::Minigames, "Mouse1", "", true),
    row("SCRIPT_LB", "Minigame buttons and directions", Guess, Group::Minigames, "Q", "", true),
    row("SCRIPT_LS", "Focus / special", Guess, Group::Minigames, "CapsLock", "", false),
    row("SCRIPT_LT", "Main and second action", Guess, Group::Minigames, "Mouse2", "", false),
    row("SCRIPT_PAD_DOWN", "Minigame buttons and directions", GtaV, Group::Minigames, "S, Down", "", false),
    row("SCRIPT_PAD_LEFT", "Minigame buttons and directions", GtaV, Group::Minigames, "A, Left", "", false),
    row("SCRIPT_PAD_RIGHT", "Minigame buttons and directions", GtaV, Group::Minigames, "D, Right", "", false),
    row("SCRIPT_PAD_UP", "Minigame buttons and directions", GtaV, Group::Minigames, "W, Up", "", false),
    row("SCRIPT_RB", "Minigame buttons and directions", Guess, Group::Minigames, "Tab", "", true),
    row("SCRIPT_RDOWN", "Main and second action", GtaV, Group::Minigames, "Mouse1", "", true),
    row("SCRIPT_RLEFT", "Minigame buttons and directions", Changed, Group::Minigames, "R", "", false),
    row("SCRIPT_RRIGHT", "Back", Changed, Group::Minigames, "Backspace", "", true),
    row("SCRIPT_RS", "Focus / special", Guess, Group::Minigames, "C", "", false),
    row("SCRIPT_RT", "Main and second action", GtaV, Group::Minigames, "Mouse1", "", false),
    row("SCRIPT_RUP", "Minigame buttons and directions", Changed, Group::Minigames, "E", "", true),
    row("SCRIPT_SELECT", "Focus / special", GtaV, Group::Minigames, "V", "", true),
    row("HUD_QUICK_SELECT_AUDIO_DOWN", "Use, drop, parts and music", Guess, Group::Wheel, "Down", "", false),
    row("HUD_QUICK_SELECT_AUDIO_PLAY_PAUSE", "Use, drop, parts and music", Guess, Group::Wheel, "Enter", "", false),
    row("HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT", "Use, drop, parts and music", Guess, Group::Wheel, "Right", "", false),
    row("HUD_QUICK_SELECT_AUDIO_SELECTION_PREV", "Use, drop, parts and music", Guess, Group::Wheel, "Left", "", false),
    row("HUD_QUICK_SELECT_AUDIO_TRACK_REVERSE", "Use, drop, parts and music", Guess, Group::Wheel, "Left", "", false),
    row("HUD_QUICK_SELECT_AUDIO_TRACK_SKIP", "Use, drop, parts and music", Guess, Group::Wheel, "Right", "", false),
    row("HUD_QUICK_SELECT_AUDIO_UP", "Use, drop, parts and music", Guess, Group::Wheel, "Up", "", false),
    row("HUD_QUICK_SELECT_AUDIO_VOLUME_CYCLE", "Use, drop, parts and music", Guess, Group::Wheel, "Up", "", false),
    row("HUD_QUICK_SELECT_AUDIO_VOLUME_DECREASE", "Use, drop, parts and music", Guess, Group::Wheel, "Minus", "", false),
    row("HUD_QUICK_SELECT_AUDIO_VOLUME_INCREASE", "Use, drop, parts and music", Guess, Group::Wheel, "Equals", "", false),
    row("HUD_QUICK_SELECT_CHANGE_AMMO", "Next or previous item", Guess, Group::Wheel, "", "", false),
    row("HUD_QUICK_SELECT_DROP_TARGET", "Use, drop, parts and music", Guess, Group::Wheel, "R", "", false),
    row("HUD_QUICK_SELECT_DROP_TARGET_LOOT", "Use, drop, parts and music", Guess, Group::Wheel, "R", "", false),
    row("HUD_QUICK_SELECT_ENTER_MODIFY_MODE", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_EXIT_MODIFY_MODE", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_NEXT_ITEM", "Next or previous item", Guess, Group::Wheel, "Mouse2", "wheel.item_right", false),
    row("HUD_QUICK_SELECT_NEXT_WHEEL", "Next panel", Guess, Group::Wheel, "Shift", "wheel.next_panel", false),
    row("HUD_QUICK_SELECT_PREV_ITEM", "Next or previous item", Guess, Group::Wheel, "Mouse1", "wheel.item_left", false),
    row("HUD_QUICK_SELECT_QUICK_USE_PRIMARY", "Use, drop, parts and music", Guess, Group::Wheel, "Space", "foot.jump", false),
    row("HUD_QUICK_SELECT_QUICK_USE_RDOWN", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("HUD_QUICK_SELECT_QUICK_USE_RRIGHT", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("HUD_QUICK_SELECT_QUICK_USE_SECONDARY", "Use, drop, parts and music", Guess, Group::Wheel, "F", "foot.enter_vehicle", false),
    row("HUD_QUICK_SELECT_STOW_TARGET", "Use, drop, parts and music", Guess, Group::Wheel, "R", "", false),
    row("HUD_QUICK_SELECT_TOGGLE_FLASHLIGHT", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_TOGGLE_STATS", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_TOGGLE_STATS_ALT", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_TOGGLE_SUPPRESSOR", "Use, drop, parts and music", Sibling, Group::Wheel, "F", "", false),
    row("HUD_QUICK_SELECT_TRAY_LEFT", "Next panel", Guess, Group::Wheel, "Shift", "wheel.next_panel", false),
    row("HUD_QUICK_SELECT_TRAY_RIGHT", "Next panel", Guess, Group::Wheel, "Shift", "wheel.next_panel", false),
    row("MAINTAIN_WHEEL_MENU", "Open the wheel", Sibling, Group::Wheel, "Tab", "foot.weapon_wheel", true),
    row("OPEN_WHEEL_MENU", "Open the wheel", Rdr2, Group::Wheel, "Tab", "foot.weapon_wheel", true),
    row("QUICK_EQUIP_ITEM", "Open the wheel", Rdr2, Group::Wheel, "Tab", "foot.weapon_wheel", true),
    row("QUICK_SELECT_INSPECT", "Use, drop, parts and music", Rdr2, Group::Wheel, "F", "", false),
    row("QUICK_SELECT_PUT_AWAY_ROD", "Use, drop, parts and music", Changed, Group::Wheel, "R", "", false),
    row("QUICK_SELECT_SECONDARY_NAV_NEXT", "Next or previous item", Changed, Group::Wheel, "WheelDown", "", false),
    row("QUICK_SELECT_SECONDARY_NAV_PREV", "Next or previous item", Changed, Group::Wheel, "WheelUp", "", false),
    row("QUICK_SELECT_SET_FOR_SWAP", "Use, drop, parts and music", Changed, Group::Wheel, "E", "wheel.select", false),
    row("QUICK_SELECT_TOGGLE_SHORTCUT_ITEM", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("QUICK_SHORTCUT_ABILITIES_MENU", "Use, drop, parts and music", Changed, Group::Wheel, "E", "wheel.select", false),
    row("RADIAL_MENU_SHORTCUT_RDOWN", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("RADIAL_MENU_SHORTCUT_RLEFT", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("RADIAL_MENU_SHORTCUT_RRIGHT", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("RADIAL_MENU_SHORTCUT_RUP", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("RADIAL_MENU_SLOT_NAV_NEXT", "Next or previous item", Changed, Group::Wheel, "WheelDown", "", false),
    row("RADIAL_MENU_SLOT_NAV_NEXT_ALTERNATE", "Next or previous item", Changed, Group::Wheel, "WheelDown", "", false),
    row("RADIAL_MENU_SLOT_NAV_PREV", "Next or previous item", Changed, Group::Wheel, "WheelUp", "", false),
    row("RADIAL_MENU_SLOT_NAV_PREV_ALTERNATE", "Next or previous item", Changed, Group::Wheel, "WheelUp", "", false),
    row("RADIAL_MENU_SPECIAL", "Use, drop, parts and music", Guess, Group::Wheel, "E", "wheel.select", false),
    row("SELECT_ITEM_WHEEL", "Next panel", Changed, Group::Wheel, "Shift", "wheel.next_panel", false),
    row("SELECT_NEXT_WHEEL", "Next panel", Changed, Group::Wheel, "Shift", "wheel.next_panel", false),
    row("DIVE_ASCEND", "Jump, climb, block", Guess, Group::Swimming, "Space", "swimming.up", true),
    row("PARACHUTE_ATTACK", "Shoot", Guess, Group::Parachute, "Mouse1", "foot.shoot", true),
    row("PARACHUTE_BRAKE_LEFT", "Take cover", GtaV, Group::Parachute, "Q", "parachute.brake_left", true),
    row("PARACHUTE_BRAKE_RIGHT", "Take cover", GtaV, Group::Parachute, "E", "parachute.brake_right", true),
    row("PARACHUTE_DEPLOY", "Jump, climb, block", Changed, Group::Parachute, "Space", "parachute.open", false),
    row("PARACHUTE_DETACH", "Enter vehicle, rude reply", GtaV, Group::Parachute, "F", "parachute.cut_away", true),
    row("PARACHUTE_PITCH_DOWN_ONLY", "Follows Walk", GtaV, Group::Parachute, "S", "", true),
    row("PARACHUTE_PITCH_UD", "Follows Walk", GtaV, Group::Parachute, "", "", false),
    row("PARACHUTE_PITCH_UP_ONLY", "Follows Walk", GtaV, Group::Parachute, "W", "", true),
    row("PARACHUTE_PRECISION_LANDING", "Sprint", GtaV, Group::Parachute, "Shift", "", true),
    row("PARACHUTE_SMOKE", "Swap shoulder", GtaV, Group::Parachute, "X", "", true),
    row("PARACHUTE_TOGGLE_HOLSTER", "Holster", Guess, Group::Parachute, "B", "", true),
    row("PARACHUTE_TURN_LEFT_ONLY", "Follows Walk", GtaV, Group::Parachute, "A", "", true),
    row("PARACHUTE_TURN_LR", "Follows Walk", GtaV, Group::Parachute, "", "", false),
    row("PARACHUTE_TURN_RIGHT_ONLY", "Follows Walk", GtaV, Group::Parachute, "D", "", true),
    row("ENABLE_CAMERA_SWITCH", "Change camera", Sibling, Group::Driving, "V", "", true),
    row("NEXT_CAMERA", "Change camera", GtaV, Group::Driving, "V", "", true),
    row("NEXT_CAMERA_ALT", "Change camera", Sibling, Group::Driving, "V", "", true),
    row("ON_FOOT_NEXT_RADIO", "Radio station and track", Guess, Group::Driving, "Equals", "", true),
    row("ON_FOOT_RADIO_ON_OFF", "Radio station and track", Guess, Group::Driving, "Backslash", "", true),
    row("OPEN_VEHICLE_TRUNK_MENU", "Open the wheel", Guess, Group::Driving, "Tab", "driving.wheel", false),
    row("PREV_CAMERA", "Change camera", Sibling, Group::Driving, "V", "", false),
    row("SWITCH_CAMERA", "Change camera", Sibling, Group::Driving, "V", "", false),
    row("VEHICLE_MELEE", "Duck, smash window, detach", Guess, Group::Driving, "X", "", true),
    row("VEHICLE_MENU_RDOWN", "Vehicle menu, bicycle front brake", Guess, Group::Driving, "Q", "driving.vehicle_menu", false),
    row("VEHICLE_MENU_RLEFT", "Vehicle menu, bicycle front brake", Guess, Group::Driving, "Q", "driving.vehicle_menu", false),
    row("VEHICLE_MENU_RRIGHT", "Vehicle menu, bicycle front brake", Guess, Group::Driving, "Q", "driving.vehicle_menu", false),
    row("VEHICLE_MENU_RUP", "Vehicle menu, bicycle front brake", Guess, Group::Driving, "Q", "driving.vehicle_menu", false),
    row("VEH_ACCELERATE", "Gas", GtaV, Group::Driving, "W", "driving.gas", false),
    row("VEH_AIM", "Shoot and aim", GtaV, Group::Driving, "Mouse2", "driving.aim", true),
    row("VEH_ATTACK", "Shoot and aim", GtaV, Group::Driving, "Mouse1", "driving.shoot", false),
    row("VEH_AUTODRIVE_TOGGLE", "Reload, Auto Drive", Guess, Group::Driving, "R", "driving.auto_drive", false),
    row("VEH_BOAT_ACCELERATE", "Gas", Changed, Group::Driving, "W", "driving.gas", false),
    row("VEH_BOAT_AIM", "Shoot and aim", Rdr2, Group::Driving, "Mouse2", "driving.aim", true),
    row("VEH_BOAT_ATTACK", "Shoot and aim", Rdr2, Group::Driving, "Mouse1", "driving.shoot", false),
    row("VEH_BOAT_BRAKE", "Brake / reverse", Changed, Group::Driving, "S", "driving.brake", false),
    row("VEH_BOAT_STRAFE", "Steer", Guess, Group::Driving, "", "", false),
    row("VEH_BOAT_STRAFE_LEFT", "Steer", Guess, Group::Driving, "J", "", true),
    row("VEH_BOAT_STRAFE_RIGHT", "Steer", Guess, Group::Driving, "L", "", true),
    row("VEH_BOAT_TURN_LEFT_ONLY", "Steer", Rdr2, Group::Driving, "A", "driving.steer_left", false),
    row("VEH_BOAT_TURN_LR", "Steer", Rdr2, Group::Driving, "", "", false),
    row("VEH_BOAT_TURN_RIGHT_ONLY", "Steer", Rdr2, Group::Driving, "D", "driving.steer_right", false),
    row("VEH_BRAKE", "Brake / reverse", GtaV, Group::Driving, "S", "driving.brake", false),
    row("VEH_CAR_ACCELERATE", "Gas", Changed, Group::Driving, "W", "driving.gas", false),
    row("VEH_CAR_AIM", "Shoot and aim", Rdr2, Group::Driving, "Mouse2", "driving.aim", true),
    row("VEH_CAR_ATTACK", "Shoot and aim", Rdr2, Group::Driving, "Mouse1", "driving.shoot", false),
    row("VEH_CAR_BOOST", "Focus / special", Guess, Group::Driving, "CapsLock", "", true),
    row("VEH_CAR_BRAKE", "Brake / reverse", Changed, Group::Driving, "S", "driving.brake", false),
    row("VEH_CAR_TURN_LEFT_ONLY", "Steer", Rdr2, Group::Driving, "A", "driving.steer_left", false),
    row("VEH_CAR_TURN_LR", "Steer", Rdr2, Group::Driving, "", "", false),
    row("VEH_CAR_TURN_RIGHT_ONLY", "Steer", Rdr2, Group::Driving, "D", "driving.steer_right", false),
    row("VEH_DETACH", "Horn, tow hook", Guess, Group::Driving, "X", "", true),
    row("VEH_DRAFT_ACCELERATE", "Gas", Changed, Group::Driving, "W", "driving.gas", true),
    row("VEH_DRAFT_AIM", "Shoot and aim", Rdr2, Group::Driving, "Mouse2", "driving.aim", true),
    row("VEH_DRAFT_ATTACK", "Shoot and aim", Rdr2, Group::Driving, "Mouse1", "driving.shoot", true),
    row("VEH_DRAFT_BRAKE", "Brake / reverse", Changed, Group::Driving, "S", "driving.brake", true),
    row("VEH_DRAFT_MOVE_DOWN_ONLY", "Lean forward / back", Rdr2, Group::Driving, "S", "", true),
    row("VEH_DRAFT_MOVE_UD", "Lean forward / back", Rdr2, Group::Driving, "", "", false),
    row("VEH_DRAFT_MOVE_UP_ONLY", "Lean forward / back", Rdr2, Group::Driving, "W", "", true),
    row("VEH_DRAFT_SWITCH_DRIVERS", "Change seat", Changed, Group::Driving, "Y", "", true),
    row("VEH_DRAFT_TURN_LEFT_ONLY", "Steer", Rdr2, Group::Driving, "A", "driving.steer_left", true),
    row("VEH_DRAFT_TURN_LR", "Steer", Rdr2, Group::Driving, "", "", false),
    row("VEH_DRAFT_TURN_RIGHT_ONLY", "Steer", Rdr2, Group::Driving, "D", "driving.steer_right", true),
    row("VEH_DROP_PROJECTILE", "Duck, smash window, detach", GtaV, Group::Driving, "X", "", false),
    row("VEH_DUCK", "Duck, smash window, detach", GtaV, Group::Driving, "X", "", true),
    row("VEH_EXIT", "Exit vehicle", GtaV, Group::Driving, "F", "driving.exit_vehicle", false),
    row("VEH_FLY_SELECT_NEXT_WEAPON", "Vehicle weapon, slow motion", GtaV, Group::Driving, "WheelUp", "", true),
    row("VEH_FLY_SELECT_PREV_WEAPON", "Vehicle weapon, slow motion", Changed, Group::Driving, "WheelDown", "", true),
    row("VEH_GRAPPLING_HOOK", "Horn, tow hook", GtaV, Group::Driving, "E", "driving.horn", true),
    row("VEH_HANDBRAKE", "Handbrake, bicycle hop", GtaV, Group::Driving, "Space", "driving.handbrake", false),
    row("VEH_HANDBRAKE_ALT", "Handbrake, bicycle hop", Sibling, Group::Driving, "Space", "driving.handbrake", true),
    row("VEH_HANDCART_ACCELERATE", "Gas", Changed, Group::Driving, "W", "driving.gas", true),
    row("VEH_HANDCART_BRAKE", "Brake / reverse", Changed, Group::Driving, "S", "driving.brake", true),
    row("VEH_HEADLIGHT", "Headlights", GtaV, Group::Driving, "H", "driving.headlights", true),
    row("VEH_HEADLIGHT_NEXT", "Headlights", Sibling, Group::Driving, "H", "driving.headlights", true),
    row("VEH_HORN", "Horn, tow hook", GtaV, Group::Driving, "E", "driving.horn", false),
    row("VEH_INDICATOR_LEFT", "Left / right indicator", Guess, Group::Driving, "Comma", "", true),
    row("VEH_INDICATOR_RIGHT", "Left / right indicator", Guess, Group::Driving, "Period", "", true),
    row("VEH_JUMP", "Handbrake, bicycle hop", GtaV, Group::Driving, "Space", "driving.handbrake", false),
    row("VEH_MOVE_DOWN_ONLY", "Lean forward / back", GtaV, Group::Driving, "Ctrl", "driving.lean_back", false),
    row("VEH_MOVE_LEFT_ONLY", "Steer", GtaV, Group::Driving, "A", "driving.steer_left", false),
    row("VEH_MOVE_LR", "Steer", GtaV, Group::Driving, "", "", false),
    row("VEH_MOVE_RIGHT_ONLY", "Steer", GtaV, Group::Driving, "D", "driving.steer_right", false),
    row("VEH_MOVE_UD", "Lean forward / back", GtaV, Group::Driving, "", "", false),
    row("VEH_MOVE_UP_ONLY", "Lean forward / back", GtaV, Group::Driving, "Shift", "driving.lean_forward", false),
    row("VEH_NEXT_RADIO", "Radio station and track", Changed, Group::Driving, "Equals", "", true),
    row("VEH_NEXT_RADIO_TRACK", "Radio station and track", Changed, Group::Driving, "RBracket", "", true),
    row("VEH_OAR_DRIVEN_BOAT_ACCELERATE", "Gas", Sibling, Group::Driving, "W", "driving.gas", false),
    row("VEH_OAR_DRIVEN_BOAT_SPRINT", "Focus / special", Sibling, Group::Driving, "CapsLock", "", true),
    row("VEH_PASSENGER_AIM", "Shoot and aim", GtaV, Group::Driving, "Mouse2", "driving.aim", true),
    row("VEH_PASSENGER_ATTACK", "Shoot and aim", GtaV, Group::Driving, "Mouse1", "driving.shoot", true),
    row("VEH_PREV_RADIO", "Radio station and track", Changed, Group::Driving, "Minus", "", true),
    row("VEH_PREV_RADIO_TRACK", "Radio station and track", Changed, Group::Driving, "LBracket", "", true),
    row("VEH_PUSHBIKE_BELL", "Horn, tow hook", Sibling, Group::Driving, "E", "driving.horn", false),
    row("VEH_PUSHBIKE_FRONT_BRAKE", "Vehicle menu, bicycle front brake", GtaV, Group::Driving, "Q", "driving.vehicle_menu", true),
    row("VEH_PUSHBIKE_JUMP", "Handbrake, bicycle hop", Sibling, Group::Driving, "Space", "driving.handbrake", true),
    row("VEH_PUSHBIKE_PEDAL", "Gas", GtaV, Group::Driving, "W", "driving.gas", true),
    row("VEH_PUSHBIKE_PEDAL_ALT", "Gas", Sibling, Group::Driving, "W", "driving.gas", false),
    row("VEH_PUSHBIKE_REAR_BRAKE", "Brake / reverse", GtaV, Group::Driving, "S", "driving.brake", true),
    row("VEH_PUSHBIKE_SPRINT", "Focus / special", GtaV, Group::Driving, "CapsLock", "", true),
    row("VEH_PUSHBIKE_SPRINT_ALT", "Focus / special", Sibling, Group::Driving, "CapsLock", "", true),
    row("VEH_QUICK_ABILITY_HOLD", "Focus / special", Guess, Group::Driving, "CapsLock", "", false),
    row("VEH_QUICK_ABILITY_HOLD_TRIGGER", "Focus / special", Guess, Group::Driving, "CapsLock", "", false),
    row("VEH_QUICK_ABILITY_TAP", "Focus / special", Guess, Group::Driving, "CapsLock", "", false),
    row("VEH_RADIO_ON_OFF", "Radio station and track", Guess, Group::Driving, "Backslash", "", true),
    row("VEH_RELOAD", "Reload, Auto Drive", Guess, Group::Driving, "R", "driving.auto_drive", true),
    row("VEH_ROOF", "Roof", Changed, Group::Driving, "N", "", true),
    row("VEH_SELECT_NEXT_WEAPON", "Vehicle weapon, slow motion", GtaV, Group::Driving, "WheelUp", "", true),
    row("VEH_SELECT_PREV_WEAPON", "Vehicle weapon, slow motion", Changed, Group::Driving, "WheelDown", "", true),
    row("VEH_SHUFFLE", "Change seat", Changed, Group::Driving, "Y", "", true),
    row("VEH_SLOWMO_DOWN_ONLY", "Vehicle weapon, slow motion", GtaV, Group::Driving, "WheelDown", "", false),
    row("VEH_SLOWMO_UD", "Vehicle weapon, slow motion", GtaV, Group::Driving, "", "", false),
    row("VEH_SLOWMO_UP_ONLY", "Vehicle weapon, slow motion", GtaV, Group::Driving, "WheelUp", "", false),
    row("VEH_SMASH_WINDOW", "Duck, smash window, detach", Guess, Group::Driving, "X", "", true),
    row("VEH_TOGGLE_HOLSTER", "Holster", Guess, Group::Driving, "B", "", true),
    row("VEH_TRANSITION", "Change seat", Guess, Group::Driving, "Y", "", false),
    row("VEH_TRAVERSAL", "Handbrake, bicycle hop", Rdr2, Group::Driving, "Space", "driving.handbrake", false),
    row("MULTIPLAYER_RACE_QUIT", "Race restart / quit", Guess, Group::Races, "Backspace", "", true),
    row("MULTIPLAYER_RACE_RESPAWN", "Race restart / quit", Changed, Group::Races, "Home", "", true),
    row("RACE_QUIT", "Race restart / quit", Guess, Group::Races, "Backspace", "", true),
    row("RACE_RESPAWN", "Race restart / quit", Guess, Group::Races, "Home", "", true),
    row("STUNT_JUMP_AUTO_START", "Race restart / quit", Guess, Group::Races, "Home", "", false),
    row("STUNT_JUMP_CANCEL_CINEMATIC_CAMERA", "Race restart / quit", Guess, Group::Races, "Backspace", "", false),
    row("STUNT_JUMP_RETRY", "Race restart / quit", Guess, Group::Races, "Home", "", true),
    row("VEHICLE_RESET", "Race restart / quit", Guess, Group::Races, "Home", "", true),
    row("VEH_SUB_ASCEND", "Submarine", GtaV, Group::Submarine, "Shift", "", true),
    row("VEH_SUB_DESCEND", "Submarine", GtaV, Group::Submarine, "Ctrl", "", true),
    row("VEH_SUB_PITCH_DOWN_ONLY", "Submarine", GtaV, Group::Submarine, "Num5", "", true),
    row("VEH_SUB_PITCH_UD", "Submarine", GtaV, Group::Submarine, "", "", false),
    row("VEH_SUB_PITCH_UP_ONLY", "Submarine", GtaV, Group::Submarine, "Num8", "", true),
    row("VEH_SUB_THROTTLE_DOWN", "Submarine", GtaV, Group::Submarine, "S", "", true),
    row("VEH_SUB_THROTTLE_UP", "Submarine", GtaV, Group::Submarine, "W", "", true),
    row("VEH_SUB_TURN_HARD_LEFT", "Submarine", GtaV, Group::Submarine, "A", "", true),
    row("VEH_SUB_TURN_HARD_RIGHT", "Submarine", GtaV, Group::Submarine, "D", "", true),
    row("VEH_SUB_TURN_LEFT_ONLY", "Submarine", GtaV, Group::Submarine, "Num4", "", true),
    row("VEH_SUB_TURN_LR", "Submarine", GtaV, Group::Submarine, "", "", false),
    row("VEH_SUB_TURN_RIGHT_ONLY", "Submarine", GtaV, Group::Submarine, "Num6", "", true),
    row("VEH_FLY_ATTACK", "Fire and aim", Changed, Group::Flying, "Mouse1", "flying.fire", false),
    row("VEH_FLY_ATTACK_CAMERA", "Everything else in the air", GtaV, Group::Flying, "Insert", "", true),
    row("VEH_FLY_PITCH_DOWN_ONLY", "Nose and roll", GtaV, Group::Flying, "Num5", "flying.pitch_up", false),
    row("VEH_FLY_PITCH_UD", "Nose and roll", GtaV, Group::Flying, "", "", false),
    row("VEH_FLY_PITCH_UP_ONLY", "Nose and roll", GtaV, Group::Flying, "Num8", "flying.pitch_down", false),
    row("VEH_FLY_ROLL_LEFT_ONLY", "Nose and roll", GtaV, Group::Flying, "Num4", "flying.roll_left", false),
    row("VEH_FLY_ROLL_LR", "Nose and roll", GtaV, Group::Flying, "", "", false),
    row("VEH_FLY_ROLL_RIGHT_ONLY", "Nose and roll", GtaV, Group::Flying, "Num6", "flying.roll_right", false),
    row("VEH_FLY_SELECT_TARGET_LEFT", "Everything else in the air", GtaV, Group::Flying, "Num7", "", true),
    row("VEH_FLY_SELECT_TARGET_RIGHT", "Everything else in the air", GtaV, Group::Flying, "Num9", "", true),
    row("VEH_FLY_THROTTLE_DOWN", "Throttle and rudder", GtaV, Group::Flying, "S", "flying.throttle_down", false),
    row("VEH_FLY_THROTTLE_UP", "Throttle and rudder", GtaV, Group::Flying, "W", "flying.throttle_up", false),
    row("VEH_FLY_VERTICAL_FLIGHT_MODE", "Everything else in the air", GtaV, Group::Flying, "E", "", false),
    row("VEH_FLY_YAW_LEFT", "Throttle and rudder", GtaV, Group::Flying, "A", "flying.yaw_left", true),
    row("VEH_FLY_YAW_RIGHT", "Throttle and rudder", GtaV, Group::Flying, "D", "flying.yaw_right", true),
    row("VEH_HELI_AIM", "Fire and aim", Guess, Group::Flying, "Mouse2", "", true),
    row("VEH_HELI_STRAFE", "Everything else in the air", Guess, Group::Flying, "Space", "", false),
    row("VEH_PLANE_AIM", "Fire and aim", Guess, Group::Flying, "Mouse2", "", true),
    row("VEH_PLANE_ATTACK", "Fire and aim", Guess, Group::Flying, "Mouse1", "flying.fire", false),
    row("VEH_PLANE_PITCH_DOWN_ONLY", "Nose and roll", Sibling, Group::Flying, "Num5", "flying.pitch_up", false),
    row("VEH_PLANE_PITCH_UD", "Nose and roll", Sibling, Group::Flying, "", "", false),
    row("VEH_PLANE_PITCH_UP_ONLY", "Nose and roll", Sibling, Group::Flying, "Num8", "flying.pitch_down", false),
    row("VEH_PLANE_ROLL_LEFT_ONLY", "Nose and roll", Sibling, Group::Flying, "Num4", "flying.roll_left", false),
    row("VEH_PLANE_ROLL_LR", "Nose and roll", Sibling, Group::Flying, "", "", false),
    row("VEH_PLANE_ROLL_RIGHT_ONLY", "Nose and roll", Sibling, Group::Flying, "Num6", "flying.roll_right", false),
    row("VEH_PLANE_THROTTLE_DOWN", "Throttle and rudder", Sibling, Group::Flying, "S", "flying.throttle_down", false),
    row("VEH_PLANE_THROTTLE_UP", "Throttle and rudder", Sibling, Group::Flying, "W", "flying.throttle_up", false),
    row("VEH_PLANE_YAW_LEFT", "Throttle and rudder", Sibling, Group::Flying, "A", "flying.yaw_left", true),
    row("VEH_PLANE_YAW_RIGHT", "Throttle and rudder", Sibling, Group::Flying, "D", "flying.yaw_right", true),
    row("VEH_RAPPEL", "Everything else in the air", Guess, Group::Flying, "X", "", true),
    row("CURSOR_ACCEPT", "Mouse buttons", GtaV, Group::Menus, "Mouse1", "", false),
    row("CURSOR_ACCEPT_DOUBLE_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse1", "", false),
    row("CURSOR_ACCEPT_HOLD", "Mouse buttons", Rdr2, Group::Menus, "Mouse1", "", false),
    row("CURSOR_BACKWARD_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse4", "", false),
    row("CURSOR_BACKWARD_DOUBLE_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse4", "", false),
    row("CURSOR_BACKWARD_HOLD", "Mouse buttons", Rdr2, Group::Menus, "Mouse4", "", false),
    row("CURSOR_CANCEL", "Mouse buttons", GtaV, Group::Menus, "Mouse2", "", false),
    row("CURSOR_CANCEL_DOUBLE_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse2", "", false),
    row("CURSOR_CANCEL_HOLD", "Mouse buttons", Rdr2, Group::Menus, "Mouse2", "", false),
    row("CURSOR_FORWARD_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse5", "", false),
    row("CURSOR_FORWARD_DOUBLE_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse5", "", false),
    row("CURSOR_FORWARD_HOLD", "Mouse buttons", Rdr2, Group::Menus, "Mouse5", "", false),
    row("CURSOR_SCROLL_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse3", "", false),
    row("CURSOR_SCROLL_DOUBLE_CLICK", "Mouse buttons", Rdr2, Group::Menus, "Mouse3", "", false),
    row("CURSOR_SCROLL_DOWN", "Mouse buttons", GtaV, Group::Menus, "WheelDown", "", false),
    row("CURSOR_SCROLL_HOLD", "Mouse buttons", Rdr2, Group::Menus, "Mouse3", "", false),
    row("CURSOR_SCROLL_UP", "Mouse buttons", GtaV, Group::Menus, "WheelUp", "", false),
    row("DOCUMENT_PAGE_NEXT", "Move", Rdr2, Group::Menus, "Right", "", true),
    row("DOCUMENT_PAGE_PREV", "Move", Rdr2, Group::Menus, "Left", "", true),
    row("DOCUMENT_SCROLL", "Zoom and scroll", Rdr2, Group::Menus, "", "", false),
    row("DOCUMENT_SCROLL_DOWN_ONLY", "Zoom and scroll", Rdr2, Group::Menus, "WheelDown", "", false),
    row("DOCUMENT_SCROLL_UP_ONLY", "Zoom and scroll", Rdr2, Group::Menus, "WheelUp", "", false),
    row("FRONTEND_ACCEPT", "Confirm, buy", GtaV, Group::Menus, "Enter", "menus.confirm", false),
    row("FRONTEND_AXIS_X", "Move", GtaV, Group::Menus, "", "", false),
    row("FRONTEND_AXIS_Y", "Move", GtaV, Group::Menus, "", "", false),
    row("FRONTEND_CANCEL", "Back", GtaV, Group::Menus, "Backspace", "menus.back", false),
    row("FRONTEND_DELETE", "Option X", GtaV, Group::Menus, "Delete", "", true),
    row("FRONTEND_DOWN", "Move", GtaV, Group::Menus, "S", "menus.down", false),
    row("FRONTEND_ENDSCREEN_ACCEPT", "Confirm, buy", GtaV, Group::Menus, "Enter", "menus.confirm", true),
    row("FRONTEND_ENDSCREEN_EXPAND", "Option X", Changed, Group::Menus, "X", "menus.option_x", true),
    row("FRONTEND_KEYMAPPING_CANCEL", "Back", Rdr2, Group::Menus, "Backspace", "menus.back", true),
    row("FRONTEND_LB", "Previous / next tab", GtaV, Group::Menus, "Q", "menus.tab_left", false),
    row("FRONTEND_LEADERBOARD", "Zoom and scroll", GtaV, Group::Menus, "Tab", "", true),
    row("FRONTEND_LEFT", "Move", GtaV, Group::Menus, "A", "menus.left", false),
    row("FRONTEND_LS", "Zoom and scroll", GtaV, Group::Menus, "Z", "", true),
    row("FRONTEND_LT", "Zoom and scroll", GtaV, Group::Menus, "PageDown", "menus.zoom_out", false),
    row("FRONTEND_MAP_MOVE_LR", "Move", Sibling, Group::Menus, "", "", false),
    row("FRONTEND_MAP_MOVE_UD", "Move", Sibling, Group::Menus, "", "", false),
    row("FRONTEND_MAP_NAV_DOWN", "Move", Rdr2, Group::Menus, "S", "menus.down", false),
    row("FRONTEND_MAP_NAV_LEFT", "Move", Rdr2, Group::Menus, "A", "menus.left", false),
    row("FRONTEND_MAP_NAV_RIGHT", "Move", Rdr2, Group::Menus, "D", "menus.right", false),
    row("FRONTEND_MAP_NAV_UP", "Move", Rdr2, Group::Menus, "W", "menus.up", false),
    row("FRONTEND_MAP_ZOOM", "Zoom and scroll", Guess, Group::Menus, "", "", false),
    row("FRONTEND_NAV_DOWN", "Move", Rdr2, Group::Menus, "S", "menus.down", false),
    row("FRONTEND_NAV_LEFT", "Move", Rdr2, Group::Menus, "A", "menus.left", false),
    row("FRONTEND_NAV_RIGHT", "Move", Rdr2, Group::Menus, "D", "menus.right", false),
    row("FRONTEND_NAV_UP", "Move", Rdr2, Group::Menus, "W", "menus.up", false),
    row("FRONTEND_RB", "Previous / next tab", GtaV, Group::Menus, "E", "menus.tab_right", false),
    row("FRONTEND_RDOWN", "Confirm, buy", GtaV, Group::Menus, "Enter", "menus.confirm", false),
    row("FRONTEND_RIGHT", "Move", GtaV, Group::Menus, "D", "menus.right", false),
    row("FRONTEND_RIGHT_AXIS_X", "Move", Changed, Group::Menus, "", "", false),
    row("FRONTEND_RIGHT_AXIS_Y", "Zoom and scroll", GtaV, Group::Menus, "", "", false),
    row("FRONTEND_RLEFT", "Option X", Changed, Group::Menus, "X", "menus.option_x", false),
    row("FRONTEND_RRIGHT", "Back", GtaV, Group::Menus, "Backspace", "menus.back", false),
    row("FRONTEND_RS", "Zoom and scroll", Changed, Group::Menus, "C", "", false),
    row("FRONTEND_RT", "Zoom and scroll", GtaV, Group::Menus, "PageUp", "menus.zoom_in", false),
    row("FRONTEND_RUP", "Option Y", Changed, Group::Menus, "F", "menus.option_y", false),
    row("FRONTEND_SCROLL_AXIS_X", "Move", Rdr2, Group::Menus, "", "", false),
    row("FRONTEND_SCROLL_AXIS_Y", "Move", Rdr2, Group::Menus, "", "", false),
    row("FRONTEND_SELECT", "Zoom and scroll", GtaV, Group::Menus, "Tab", "", true),
    row("FRONTEND_SOCIAL_CLUB", "Zoom and scroll", GtaV, Group::Menus, "Home", "", true),
    row("FRONTEND_SOCIAL_CLUB_SECONDARY", "Zoom and scroll", GtaV, Group::Menus, "Home", "", true),
    row("FRONTEND_UP", "Move", GtaV, Group::Menus, "W", "menus.up", false),
    row("FRONTEND_X", "Option X", Changed, Group::Menus, "X", "menus.option_x", false),
    row("FRONTEND_Y", "Option Y", Changed, Group::Menus, "F", "menus.option_y", false),
    row("GAME_MENU_ACCEPT", "Confirm, buy", Rdr2, Group::Menus, "Enter", "menus.confirm", false),
    row("GAME_MENU_CANCEL", "Back", Rdr2, Group::Menus, "Backspace", "menus.back", false),
    row("GAME_MENU_DECREASE_AMOUNT", "Move", Sibling, Group::Menus, "Left", "", false),
    row("GAME_MENU_DECREASE_SLIDER", "Move", Sibling, Group::Menus, "Left", "", false),
    row("GAME_MENU_DOWN", "Move", Rdr2, Group::Menus, "S", "menus.down", false),
    row("GAME_MENU_DOWN_ALT", "Move", Sibling, Group::Menus, "S", "menus.down", false),
    row("GAME_MENU_EXTRA_OPTION", "Option Y", Rdr2, Group::Menus, "F", "menus.option_y", false),
    row("GAME_MENU_INCREASE_AMOUNT", "Move", Sibling, Group::Menus, "Right", "", false),
    row("GAME_MENU_INCREASE_SLIDER", "Move", Sibling, Group::Menus, "Right", "", false),
    row("GAME_MENU_LEFT", "Move", Rdr2, Group::Menus, "A", "menus.left", false),
    row("GAME_MENU_LEFT_ALT", "Move", Sibling, Group::Menus, "A", "menus.left", false),
    row("GAME_MENU_LEFT_AXIS_X", "Move", Rdr2, Group::Menus, "", "", false),
    row("GAME_MENU_LEFT_AXIS_Y", "Move", Rdr2, Group::Menus, "", "", false),
    row("GAME_MENU_LS", "Zoom and scroll", Changed, Group::Menus, "Z", "", true),
    row("GAME_MENU_OPTION", "Option X", Changed, Group::Menus, "X", "menus.option_x", false),
    row("GAME_MENU_RIGHT", "Move", Rdr2, Group::Menus, "D", "menus.right", false),
    row("GAME_MENU_RIGHT_ALT", "Move", Sibling, Group::Menus, "D", "menus.right", false),
    row("GAME_MENU_RIGHT_AXIS_X", "Move", Rdr2, Group::Menus, "", "", false),
    row("GAME_MENU_RIGHT_AXIS_Y", "Move", Rdr2, Group::Menus, "", "", false),
    row("GAME_MENU_RIGHT_STICK_DOWN", "Move", Rdr2, Group::Menus, "Num5", "", true),
    row("GAME_MENU_RIGHT_STICK_LEFT", "Move", Rdr2, Group::Menus, "Num4", "", true),
    row("GAME_MENU_RIGHT_STICK_RIGHT", "Move", Rdr2, Group::Menus, "Num6", "", true),
    row("GAME_MENU_RIGHT_STICK_UP", "Move", Rdr2, Group::Menus, "Num8", "", true),
    row("GAME_MENU_RS", "Zoom and scroll", Changed, Group::Menus, "C", "", false),
    row("GAME_MENU_SCROLL_BACKWARD", "Zoom and scroll", Rdr2, Group::Menus, "WheelDown", "", false),
    row("GAME_MENU_SCROLL_FORWARD", "Zoom and scroll", Rdr2, Group::Menus, "WheelUp", "", false),
    row("GAME_MENU_SELECT", "Zoom and scroll", Sibling, Group::Menus, "Tab", "", true),
    row("GAME_MENU_STICK_DOWN", "Move", Sibling, Group::Menus, "S", "menus.down", false),
    row("GAME_MENU_STICK_LEFT", "Move", Sibling, Group::Menus, "A", "menus.left", false),
    row("GAME_MENU_STICK_RIGHT", "Move", Sibling, Group::Menus, "D", "menus.right", false),
    row("GAME_MENU_STICK_UP", "Move", Sibling, Group::Menus, "W", "menus.up", false),
    row("GAME_MENU_TAB_LEFT", "Previous / next tab", Rdr2, Group::Menus, "Q", "menus.tab_left", false),
    row("GAME_MENU_TAB_LEFT_ALT", "Previous / next tab", Sibling, Group::Menus, "Q", "menus.tab_left", false),
    row("GAME_MENU_TAB_LEFT_SECONDARY", "Zoom and scroll", Changed, Group::Menus, "PageDown", "menus.zoom_out", false),
    row("GAME_MENU_TAB_RIGHT", "Previous / next tab", Rdr2, Group::Menus, "E", "menus.tab_right", false),
    row("GAME_MENU_TAB_RIGHT_ALT", "Previous / next tab", Sibling, Group::Menus, "E", "menus.tab_right", false),
    row("GAME_MENU_TAB_RIGHT_SECONDARY", "Zoom and scroll", Changed, Group::Menus, "PageUp", "menus.zoom_in", false),
    row("GAME_MENU_UP", "Move", Rdr2, Group::Menus, "W", "menus.up", false),
    row("GAME_MENU_UP_ALT", "Move", Sibling, Group::Menus, "W", "menus.up", false),
    row("MAP_MENU_ACCEPT", "Confirm, buy", Sibling, Group::Menus, "Enter", "menus.confirm", false),
    row("MAP_MENU_CANCEL", "Back", Sibling, Group::Menus, "Backspace", "menus.back", false),
    row("MAP_MENU_EXTRA_OPTION", "Option Y", Sibling, Group::Menus, "F", "menus.option_y", false),
    row("MAP_MENU_LEFT", "Move", Sibling, Group::Menus, "A", "menus.left", false),
    row("MAP_MENU_LS", "Zoom and scroll", Sibling, Group::Menus, "Z", "", true),
    row("MAP_MENU_OPTION", "Option X", Guess, Group::Menus, "X", "menus.option_x", false),
    row("MAP_MENU_RIGHT", "Move", Sibling, Group::Menus, "D", "menus.right", false),
    row("MAP_MENU_RS", "Zoom and scroll", Guess, Group::Menus, "C", "", false),
    row("MAP_MENU_SELECT", "Zoom and scroll", Sibling, Group::Menus, "Tab", "", true),
    row("MAP_POI", "Zoom and scroll", GtaV, Group::Menus, "Mouse3", "", false),
    row("MULTIPLAYER_LEADERBOARD_SCROLL_UD", "Zoom and scroll", Rdr2, Group::Menus, "", "", false),
    row("POI_CYCLE_NEXT", "Zoom and scroll", Sibling, Group::Menus, "Mouse3", "", false),
    row("POI_CYCLE_PREV", "Zoom and scroll", Sibling, Group::Menus, "Mouse3", "", false),
    row("PROMPT_PAGE_NEXT", "Previous / next tab", Rdr2, Group::Menus, "Q", "", true),
    row("QUIT", "Back", Rdr2, Group::Menus, "Backspace", "menus.back", false),
    row("SHOP_BOUNTY", "Option Y", Rdr2, Group::Shops, "B", "", true),
    row("SHOP_BUY", "Confirm, buy", Rdr2, Group::Shops, "E", "shops.select", true),
    row("SHOP_CHANGE_CURRENCY", "Option Y", Rdr2, Group::Shops, "Shift", "", true),
    row("SHOP_INSPECT", "Confirm, buy", Rdr2, Group::Shops, "E", "shops.select", true),
    row("SHOP_MENU_LEFT", "Previous / next tab", Guess, Group::Shops, "Left", "shops.tab_left", true),
    row("SHOP_MENU_RIGHT", "Previous / next tab", Guess, Group::Shops, "Right", "shops.tab_right", true),
    row("SHOP_MENU_STICK_LEFT", "Move", Guess, Group::Shops, "A", "shops.left", false),
    row("SHOP_MENU_STICK_RIGHT", "Move", Guess, Group::Shops, "D", "shops.right", false),
    row("SHOP_SELL", "Option Y", Rdr2, Group::Shops, "R", "", true),
    row("SHOP_SPECIAL", "Option Y", Rdr2, Group::Shops, "F", "shops.option_y", true),
    row("CHARACTER_WHEEL", "Switch character", GtaV, Group::Everywhere, "Alt", "", true),
    row("CINEMATIC_CAM", "Photo mode, cinematic, focus camera", Changed, Group::Everywhere, "O", "", true),
    row("CINEMATIC_CAM_CHANGE_SHOT", "Photo mode, cinematic, focus camera", Rdr2, Group::Everywhere, "C", "", false),
    row("CINEMATIC_CAM_DOWN_ONLY", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("CINEMATIC_CAM_EXIT", "Photo mode, cinematic, focus camera", Guess, Group::Everywhere, "O", "", false),
    row("CINEMATIC_CAM_HOLD", "Photo mode, cinematic, focus camera", Guess, Group::Everywhere, "O", "", false),
    row("CINEMATIC_CAM_LR", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("CINEMATIC_CAM_UD", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("CINEMATIC_CAM_UP_ONLY", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("CINEMATIC_SLOWMO", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("CURSOR_X", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("CURSOR_Y", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("ENTER_CHEAT_CODE", "Fixed key", GtaV, Group::Everywhere, "Grave", "", false),
    row("EXPAND_RADAR", "Map", Changed, Group::Everywhere, "M", "everywhere.camera", true),
    row("FEED_INTERACT", "Notifications", Rdr2, Group::Everywhere, "F1", "", true),
    row("FEED_MESSAGE_ACCEPT", "Notifications", Sibling, Group::Everywhere, "F1", "", true),
    row("FEED_MESSAGE_BACK", "Notifications", Sibling, Group::Everywhere, "F1", "", false),
    row("FEED_MESSAGE_START", "Notifications", Sibling, Group::Everywhere, "F1", "", false),
    row("FEED_MESSAGE_X", "Notifications", Sibling, Group::Everywhere, "F1", "", false),
    row("FEED_MESSAGE_Y", "Notifications", Sibling, Group::Everywhere, "F1", "", false),
    row("FOCUS_CAM", "Photo mode, cinematic, focus camera", Changed, Group::Everywhere, "K", "", true),
    row("FOCUS_CAM_HOLD", "Photo mode, cinematic, focus camera", Guess, Group::Everywhere, "K", "", true),
    row("FRONTEND_MAP_ROTATE_LR", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("FRONTEND_MAP_ROTATE_UD", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("FRONTEND_PAUSE", "Pause", GtaV, Group::Everywhere, "Esc", "everywhere.pause", false),
    row("FRONTEND_PAUSE_ALTERNATE", "Pause", GtaV, Group::Everywhere, "Esc", "everywhere.pause", false),
    row("FRONTEND_PHOTO_MODE", "Photo mode, cinematic, focus camera", Changed, Group::Everywhere, "F2", "", false),
    row("HUD_QUICK_SELECT_RIGHT_AXIS_X", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_QUICK_SELECT_RIGHT_AXIS_Y", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_QUICK_SELECT_STICK_DOWN", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_QUICK_SELECT_STICK_LEFT", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_QUICK_SELECT_STICK_RIGHT", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_QUICK_SELECT_STICK_UP", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("HUD_SHOW_CONTROLS", "HUD and radar size", Sibling, Group::Everywhere, "Z", "everywhere.quick_nav", true),
    row("HUD_SPECIAL", "HUD and radar size", GtaV, Group::Everywhere, "Z", "everywhere.quick_nav", true),
    row("LOCKPICK_RIGHT_LR", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("LOCKPICK_RIGHT_UD", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("LOOK_BEHIND", "Look behind", GtaV, Group::Everywhere, "C", "everywhere.look_behind", false),
    row("LOOK_DOWN_ONLY", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("LOOK_LEFT_ONLY", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("LOOK_LR", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("LOOK_RIGHT_ONLY", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("LOOK_UD", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("LOOK_UP_ONLY", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("MAINTAIN_RADAR_MODE", "HUD and radar size", Sibling, Group::Everywhere, "Z", "everywhere.quick_nav", false),
    row("MAP", "Map", Rdr2, Group::Everywhere, "M", "everywhere.camera", false),
    row("MINIGAME_ARCADE_PAUSE", "Pause", Sibling, Group::Everywhere, "Esc", "everywhere.pause", true),
    row("MINIGAME_FISHING_LEFT_AXIS_X", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("MINIGAME_FISHING_LEFT_AXIS_Y", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("MINIGAME_POOL_ADJUST_AIM_LR", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("MINIGAME_ROTATE_RIGHT_STICK_X", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("MINIGAME_ROTATE_RIGHT_STICK_Y", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("MP_TEXT_CHAT_ALL", "Online chat", GtaV, Group::Everywhere, "T", "", false),
    row("MP_TEXT_CHAT_CREW", "Online chat", Guess, Group::Everywhere, "", "", false),
    row("MP_TEXT_CHAT_FRIENDS", "Online chat", Guess, Group::Everywhere, "", "", false),
    row("MP_TEXT_CHAT_TEAM", "Online chat", GtaV, Group::Everywhere, "Y", "", false),
    row("MULTIPLAYER_DEAD_RESPAWN", "Shoot", Rdr2, Group::Everywhere, "Mouse1", "", false),
    row("MULTIPLAYER_DEAD_SWITCH_RESPAWN", "Shoot", Rdr2, Group::Everywhere, "Ctrl", "", false),
    row("MULTIPLAYER_INFO", "HUD and radar size", GtaV, Group::Everywhere, "Z", "everywhere.quick_nav", true),
    row("MULTIPLAYER_INFO_PLAYERS", "HUD and radar size", Sibling, Group::Everywhere, "Z", "everywhere.quick_nav", true),
    row("OPEN_PHOTO_MODE", "Photo mode, cinematic, focus camera", Guess, Group::Everywhere, "F2", "", true),
    row("PC_FREE_LOOK", "Switch character", Rdr2, Group::Everywhere, "Alt", "", false),
    row("PHONE", "Phone", GtaV, Group::Everywhere, "Up", "everywhere.phone", false),
    row("PHONE_CAMERA", "Phone", Sibling, Group::Everywhere, "Up", "everywhere.phone", false),
    row("PHONE_CAMERA_TAP", "Phone", Sibling, Group::Everywhere, "Up", "everywhere.phone", false),
    row("PHONE_NOTIFICATION_ACCEPT", "Phone", Sibling, Group::Everywhere, "Up", "everywhere.phone", true),
    row("PING", "Mark a place", Guess, Group::Everywhere, "T", "", true),
    row("PING_SP", "Mark a place", Guess, Group::Everywhere, "T", "", true),
    row("PLAYER_MENU", "Player menu", Changed, Group::Everywhere, "Left", "everywhere.dpad_left", false),
    row("PUSH_TO_TALK", "Online chat", GtaV, Group::Everywhere, "N", "", false),
    row("RADIAL_MENU_NAV_LR", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("RADIAL_MENU_NAV_UD", "Mouse look", Rdr2, Group::Everywhere, "", "", false),
    row("REGULAR_RADAR", "Map", Changed, Group::Everywhere, "M", "everywhere.camera", false),
    row("REVEAL_HUD", "HUD and radar size", Changed, Group::Everywhere, "Z", "everywhere.quick_nav", false),
    row("SCRIPT_PAUSE", "Pause", Sibling, Group::Everywhere, "Esc", "everywhere.pause", false),
    row("SCRIPT_RIGHT_AXIS_X", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("SCRIPT_RIGHT_AXIS_Y", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("SELECT_RADAR_MODE", "HUD and radar size", Changed, Group::Everywhere, "Z", "everywhere.quick_nav", false),
    row("SHOW_SWITCH_CHARACTER", "Switch character", Sibling, Group::Everywhere, "Alt", "", true),
    row("SIMPLE_RADAR", "Map", Changed, Group::Everywhere, "M", "everywhere.camera", true),
    row("SKIP_CUTSCENE", "Confirm, buy", GtaV, Group::Everywhere, "Enter", "everywhere.confirm", false),
    row("SKIP_SEQUENCE", "Confirm, buy", Sibling, Group::Everywhere, "Enter", "everywhere.confirm", false),
    row("SWITCH_CHARACTER", "Switch character", Sibling, Group::Everywhere, "Alt", "", false),
    row("SWITCH_CHARACTER_ALT", "Switch character", Sibling, Group::Everywhere, "Alt", "", true),
    row("VEH_GUN_LR", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("VEH_GUN_UD", "Mouse look", GtaV, Group::Everywhere, "", "", false),
    row("VEH_STUNT_UD", "Mouse look", Sibling, Group::Everywhere, "", "", false),
    row("VIEWFINDER_ENTER", "Photo mode, cinematic, focus camera", Guess, Group::Everywhere, "F2", "", true),
    row("COUNT", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("DANCE_LOCK_STATE", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("DEPRECATED_ABOVE", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_DOUBLE_TAP_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_DOUBLE_TAP_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_DRAG_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_DRAG_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_HOLD_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_HOLD_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_DOWN_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_DOWN_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_LEFT_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_LEFT_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_RIGHT_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_RIGHT_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_UP_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_SWIPE_UP_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_TAP_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_TAP_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_ZOOM_FACTOR", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_ZOOM_X", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("FRONTEND_TOUCH_ZOOM_Y", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("MINIGAME_TOUCH_SWIPE_DOWN", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("MINIGAME_TOUCH_SWIPE_UP", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("REPLAY_ACTION_REPLAY_CANCEL", "Replay editor", Guess, Group::Unused, "", "", false),
    row("REPLAY_ACTION_REPLAY_START", "Replay editor", Guess, Group::Unused, "", "", false),
    row("REPLAY_ADVANCE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_BACK", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CAMERADOWN", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CAMERAUP", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CLIP_DELETE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CTRL", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CYCLEMARKERLEFT", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_CYCLEMARKERRIGHT", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_ENDPOINT", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_FFWD", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_FOVDECREASE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_FOVINCREASE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_HIDEHUD", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_MARKER_DELETE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_NEWMARKER", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_PAUSE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_PREVIEW", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_PREVIEW_AUDIO", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_RECORD", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_RECORDING_START", "Replay editor", Guess, Group::Unused, "", "", false),
    row("REPLAY_RECORDING_STOP", "Replay editor", Guess, Group::Unused, "", "", false),
    row("REPLAY_RESTART", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_REWIND", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_SAVE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_SAVE_SNAPSHOT", "Replay editor", Guess, Group::Unused, "", "", false),
    row("REPLAY_SCREENSHOT", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_SHOWHOTKEY", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_STARTPOINT", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_START_STOP_RECORDING", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_START_STOP_RECORDING_SECONDARY", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TIMELINE_DUPLICATE_CLIP", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TIMELINE_PICKUP_CLIP", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TIMELINE_PLACE_CLIP", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TIMELINE_SAVE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TOGGLETIME", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TOGGLETIPS", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TOGGLE_TIMELINE", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("REPLAY_TOOLS", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("SAVE_REPLAY_CLIP", "Replay editor", GtaV, Group::Unused, "", "", false),
    row("VEH_DRIVE_LOOK", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("VEH_DRIVE_LOOK2", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("VEH_FLY_MOUSE_CONTROL_OVERRIDE", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("VEH_MOUSE_CONTROL_OVERRIDE", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
    row("VEH_SUB_MOUSE_CONTROL_OVERRIDE", "Not used on PC", Basis::Unused, Group::Unused, "", "", false),
];

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{default_text, parse, set_keys, set_setting};

    fn at(control: &str, controls: &Controls, own: &Own) -> Resolved {
        resolve(row_of(control).unwrap_or_else(|| panic!("{control} missing")), controls, own)
    }

    #[test]
    fn every_row_reads() {
        for (i, row) in ROWS.iter().enumerate() {
            assert!(ROWS[..i].iter().all(|r| r.control != row.control), "{} twice", row.control);
            for k in split_keys(row.keys) {
                assert_eq!(canonical_key(&k).as_deref(), Some(k.as_str()), "{}", row.control);
            }
            assert!(!row.direct || !row.keys.is_empty(), "{}", row.control);
            if !row.link.is_empty() {
                let (section, id) = row.linked().unwrap_or_else(|| panic!("{}: {}", row.control, row.link));
                let linked = action(section, id).unwrap_or_else(|| panic!("{}: no {}", row.control, row.link));
                let defaults = split_keys(linked.default);
                assert!(same_key(&defaults[0], row.keys), "{}: {} starts with {}, not {}", row.control, row.link, defaults[0], row.keys);
            }
        }
    }

    #[test]
    fn a_linked_control_follows_the_players_key_and_a_line_of_its_own_wins() {
        let text = set_keys(&default_text(), Section::OnFoot, "switch_shoulder", &["Q".into()]).unwrap();
        let mine = parse(&text);
        let mut own = Own::new();
        assert_eq!(at("SWITCH_SHOULDER", &mine, &own).keys, ["Q"]);
        // Q is swap shoulder for this player, so the heavy attack doesn't sit on it.
        let heavy = at("MELEE_ATTACK_HEAVY", &mine, &own);
        assert_eq!((heavy.places, heavy.taken_by), (0, Some("Swap camera shoulder")));
        assert_eq!(at("MELEE_ATTACK_HEAVY", &Controls::default(), &own).keys, ["Q"]);
        own.insert("MELEE_ATTACK_HEAVY".into(), vec!["X".into()]);
        let heavy = at("MELEE_ATTACK_HEAVY", &mine, &own);
        assert_eq!((heavy.keys, heavy.places & 1, heavy.how), (vec!["X".to_owned()], 1, How::Own));
        own.insert("VEH_ROOF".into(), Vec::new());
        assert!(at("VEH_ROOF", &mine, &own).keys.is_empty());
    }

    #[test]
    fn an_everywhere_control_is_off_only_where_its_key_is_taken() {
        let text = set_keys(&default_text(), Section::Flying, "pitch_up", &["O".into()]).unwrap();
        let cam = at("CINEMATIC_CAM", &parse(&text), &Own::new());
        assert_eq!(cam.keys, ["O"]);
        assert_eq!(cam.places & Place::Flying as u16, 0);
        assert_ne!(cam.places & Place::Driving as u16, 0);
    }

    #[test]
    fn free_look_takes_the_right_click_from_aiming_only_with_mouse_flying_on() {
        let aim = |text: &str| at("VEH_HELI_AIM", &parse(text), &Own::new()).places;
        assert_ne!(aim(&default_text()), 0);
        assert_eq!(aim(&set_setting(&default_text(), "MouseFlight", "1").unwrap()), 0);
    }

    #[test]
    fn single_controls_are_written_and_taken_out_line_by_line() {
        let text = write_own("", "veh_roof", Some(&["K".into()])).unwrap();
        assert!(text.ends_with("INPUT_VEH_ROOF = K\n"));
        let text = write_own(&format!("{text}# mine\n"), "INPUT_VEH_SHUFFLE", Some(&[])).unwrap();
        assert_eq!(read_own(&text), Own::from([("VEH_ROOF".into(), vec!["K".into()]), ("VEH_SHUFFLE".into(), vec![])]));
        let text = write_own(&text, "VEH_ROOF", None).unwrap();
        assert!(text.contains("# mine\n") && !text.contains("VEH_ROOF"));
        assert!(write_own(&text, "NOT_A_CONTROL", None).is_err());
    }

    /// LB and RB, which the wheel's tilt and the tab keys press, work these. With an input on the
    /// keyboard as well the title seems to take them from there alone: the tilt changed no station.
    #[test]
    fn what_the_tilt_works_through_the_bumpers_has_no_input_of_its_own() {
        for control in [
            "HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT", "HUD_QUICK_SELECT_AUDIO_SELECTION_PREV",
            "HUD_QUICK_SELECT_AUDIO_VOLUME_INCREASE", "HUD_QUICK_SELECT_AUDIO_VOLUME_DECREASE",
            "FRONTEND_LB", "FRONTEND_RB", "GAME_MENU_TAB_LEFT", "GAME_MENU_TAB_RIGHT", "OPEN_VEHICLE_TRUNK_MENU",
        ] {
            assert!(!row_of(control).unwrap().direct, "{control}");
        }
    }

    /// The open wheel's controls share a few pad buttons, which its keys press. With inputs of their
    /// own, one key did two things there: E equipped an item and used the heal as well.
    #[test]
    fn the_open_wheels_controls_are_worked_through_the_pad_alone() {
        let direct: Vec<_> = ROWS.iter().filter(|r| r.direct && r.group == Group::Wheel).map(|r| r.control).collect();
        assert_eq!(direct, ["MAINTAIN_WHEEL_MENU", "OPEN_WHEEL_MENU", "QUICK_EQUIP_ITEM"]);
    }

    #[test]
    fn names_read_as_words() {
        assert_eq!(row_of("HUD_QUICK_SELECT_NEXT_ITEM").unwrap().name(), "HUD quick select next item");
        assert_eq!(row_of("VEH_ROOF").unwrap().name(), "Vehicle roof");
    }
}
