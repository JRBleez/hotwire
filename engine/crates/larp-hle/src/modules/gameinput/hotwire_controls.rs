// Hotwire (hotwire-core): new file, not part of VODKA.
//
// Hotwire's own key file, `hotwire-controls.ini`: separate keys for each
// situation (on foot, driving, flying, menus & map, the weapon wheel) plus keys that work
// everywhere. Every action is named for what it does, so "walk forward" and
// "gas" are two binds that can sit on the same key or on different ones.
//
// Plain std only: the Hotwire launcher compiles this same file (`#[path]`), so
// its Controls page always lists exactly the actions the engine reads.
//
// The engine does not get a second input system. `vodka_text` turns one
// situation into a complete VODKA bindings text (VODKA's pad-button names),
// VODKA's own decoder reads it, and `mnk` swaps between the situations' key
// sets as the seat changes (`hotwire_mnk.rs`). VODKA's tested driving,
// flying, sprint and prompt handling stays underneath.

// The engine and the launcher each use part of this file.
#![allow(dead_code)]

use std::collections::BTreeMap;

/// The file's name, beside the game (the launcher points `LARP_MNK_BINDINGS` at it).
pub const FILE_NAME: &str = "hotwire-controls.ini";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    OnFoot,
    Driving,
    Flying,
    Menus,
    Everywhere,
    /// The weapon / item wheel open on foot (after the others so older ids keep their order).
    Wheel,
    /// Shops and the wardrobe (the title's `shop_menu` screen).
    Shops,
    /// In the water (the title reads its dive input).
    Swimming,
    /// Falling and under a parachute (the title reads its parachute inputs).
    Parachute,
    /// A rented scooter and the like: a driver's seat whose face buttons are plain script ones.
    Rental,
}

impl Section {
    /// File and Controls page order.
    pub const ALL: [Section; 10] = [
        Section::OnFoot,
        Section::Wheel,
        Section::Swimming,
        Section::Parachute,
        Section::Driving,
        Section::Rental,
        Section::Flying,
        Section::Menus,
        Section::Shops,
        Section::Everywhere,
    ];

    /// The section whose keys (with its Everywhere keys) work here too; a key set here takes
    /// over. `None`: this section stands on its own.
    pub fn base(self) -> Option<Section> {
        match self {
            Section::Menus | Section::Wheel | Section::Shops | Section::Swimming | Section::Parachute => {
                Some(Section::OnFoot)
            }
            Section::Rental => Some(Section::Driving),
            Section::OnFoot | Section::Driving | Section::Flying | Section::Everywhere => None,
        }
    }

    /// The id the launcher uses.
    pub fn id(self) -> &'static str {
        match self {
            Section::OnFoot => "foot",
            Section::Driving => "driving",
            Section::Flying => "flying",
            Section::Menus => "menus",
            Section::Everywhere => "everywhere",
            Section::Wheel => "wheel",
            Section::Shops => "shops",
            Section::Swimming => "swimming",
            Section::Parachute => "parachute",
            Section::Rental => "rental",
        }
    }

    /// The `[header]` in the file and the tab's name.
    pub fn title(self) -> &'static str {
        match self {
            Section::OnFoot => "On foot",
            Section::Driving => "Driving",
            Section::Flying => "Flying",
            Section::Menus => "Menus & map",
            Section::Everywhere => "Everywhere",
            Section::Wheel => "Weapon wheel",
            Section::Shops => "Shops & wardrobe",
            Section::Swimming => "Swimming",
            Section::Parachute => "Parachute",
            Section::Rental => "Rental rides",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Section::OnFoot => "Walking, running and fighting. Also used in the passenger seat.",
            Section::Driving => "In the driver's seat of cars, bikes and boats.",
            Section::Flying => "In the pilot's seat of planes and helicopters.",
            Section::Menus => "The pause menu, Settings and the map. Your On foot keys work here too (so the game's prompts stay right); a key set here takes over.",
            Section::Everywhere => "These work in every situation. A situation that uses the same key for something else wins.",
            Section::Wheel => "While the weapon wheel is open, on every panel (weapons, outfits, masks...). On foot your On foot keys work here too, in a vehicle your Driving or Flying keys; a key set here takes over.",
            Section::Shops => "Gun stores, clothing stores and your wardrobe. Your On foot keys work here too; a key set here takes over.",
            Section::Swimming => "In the water. Your On foot keys work here too; a key set here takes over. Your jump key still climbs out of the water.",
            Section::Parachute => "Falling and under a parachute. Your On foot keys work here too (except sprint, so running off a roof doesn't open it); a key set here takes over.",
            Section::Rental => "Rented scooters, and any ride where the game shows its own buttons in place of the handbrake. Your Driving keys work here too; a key set here takes over.",
        }
    }

    pub fn from_id(id: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.id().eq_ignore_ascii_case(id))
    }

    /// `[On foot]`, `[onfoot]`, `[Menus & map]`, `[menus]`...: letters and digits only, any case.
    fn from_header(header: &str) -> Option<Section> {
        let squashed: String = header.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        match squashed.as_str() {
            "onfoot" | "foot" => Some(Section::OnFoot),
            "driving" | "drive" | "vehicle" => Some(Section::Driving),
            "flying" | "fly" | "aircraft" => Some(Section::Flying),
            "menusmap" | "menus" | "menu" | "menusandmap" => Some(Section::Menus),
            "everywhere" | "always" | "global" => Some(Section::Everywhere),
            "weaponwheel" | "wheel" | "wheels" | "itemwheel" | "outfitwheel" => Some(Section::Wheel),
            "shopswardrobe" | "shopsandwardrobe" | "shops" | "shop" | "stores" | "wardrobe" => Some(Section::Shops),
            "swimming" | "swim" | "water" => Some(Section::Swimming),
            "parachute" | "skydiving" | "skydive" => Some(Section::Parachute),
            "rentalrides" | "rental" | "rentals" | "rentedrides" => Some(Section::Rental),
            _ => None,
        }
    }
}

/// The controller input an action presses, by VODKA's `bindings.ini` name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Pad(&'static str),
    /// Mouse buttons to the first, keyboard keys to the second (drive-by shooting:
    /// VODKA fires with a mouse RT at the wheel, but a keyboard RT accelerates).
    MouseOr { mouse: &'static str, keys: &'static str },
}

#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub section: Section,
    /// The name in the file.
    pub id: &'static str,
    pub label: &'static str,
    /// For the keyboard picture, at most 14 characters.
    pub short: &'static str,
    pub about: &'static str,
    pub out: Out,
    pub default: &'static str,
    /// Takes one key only (VODKA reads one).
    pub single: bool,
}

const fn act(
    section: Section,
    id: &'static str,
    label: &'static str,
    short: &'static str,
    about: &'static str,
    out: &'static str,
    default: &'static str,
) -> Action {
    Action { section, id, label, short, about, out: Out::Pad(out), default, single: false }
}

const fn one(
    section: Section,
    id: &'static str,
    label: &'static str,
    short: &'static str,
    about: &'static str,
    out: &'static str,
    default: &'static str,
) -> Action {
    Action { section, id, label, short, about, out: Out::Pad(out), default, single: true }
}

use Section::{
    Driving as D, Everywhere as E, Flying as F, Menus as M, OnFoot as O, Parachute as P, Rental as R, Shops as SH,
    Swimming as S, Wheel as W,
};

/// Every action, with GTA V's PC keys as the defaults, and Red Dead Redemption 2's where V has no
/// such action (Shift sprints, Ctrl crouches, Tab opens the weapon wheel, E honks).
pub const ACTIONS: &[Action] = &[
    // On foot
    act(O, "walk_forward", "Walk forward", "Forward", "", "MoveUp", "W"),
    act(O, "walk_back", "Walk back", "Back", "", "MoveDown", "S"),
    act(O, "walk_left", "Walk left", "Left", "", "MoveLeft", "A"),
    act(O, "walk_right", "Walk right", "Right", "", "MoveRight", "D"),
    act(O, "sprint", "Sprint", "Sprint", "Hold to run. Also swims faster.", "A", "Shift"),
    act(O, "jump", "Jump / climb", "Jump", "", "X", "Space"),
    act(O, "crouch", "Crouch", "Crouch", "", "LS", "Ctrl"),
    act(O, "reload", "Reload", "Reload", "", "B", "R"),
    act(O, "enter_vehicle", "Enter vehicle", "Enter vehicle", "Get in, or take, the nearest vehicle.", "Y", "F"),
    act(O, "weapon_wheel", "Weapon wheel", "Weapon wheel", "Hold to open the weapon and item wheel.", "LB", "Tab"),
    act(O, "cover", "Take cover / next wheel panel", "Cover", "Takes cover on foot. With the weapon wheel open it moves to the next panel (weapons, outfits and so on).", "RB", "Q"),
    act(O, "aim", "Aim", "Aim", "", "LT", "Mouse2"),
    act(O, "shoot", "Shoot", "Shoot", "", "RT", "Mouse1"),
    act(O, "focus", "Focus / special", "Focus", "Presses both sticks together.", "Focus", "CapsLock"),
    one(O, "quick_throw", "Quick throw / detonate", "Quick throw", "Throws while aiming; sets off placed explosives.", "QuickThrow", "G"),
    one(O, "switch_shoulder", "Swap camera shoulder", "Shoulder", "While aiming, without jumping.", "SwitchShoulder", "X"),
    one(O, "dive", "Dive", "Dive", "Under water while swimming.", "Dive", "Ctrl"),
    act(O, "auto_sprint", "Auto-sprint key", "Auto-sprint", "Optional: sprints for you the way Sprint mode says.", "Sprint", "none"),
    // The mouse is the right stick. These keyboard stand-ins stay available, unbound.
    act(O, "stick_up", "Right stick up (keyboard)", "Stick up", "Optional. The mouse already works the right stick in puzzles.", "LookUp", "none"),
    act(O, "stick_down", "Right stick down (keyboard)", "Stick down", "Optional.", "LookDown", "none"),
    act(O, "stick_left", "Right stick left (keyboard)", "Stick left", "Optional.", "LookLeft", "none"),
    act(O, "stick_right", "Right stick right (keyboard)", "Stick right", "Optional.", "LookRight", "none"),
    // In the water: the left stick steers, LT swims up, RT down, RB dives (the input atlas).
    act(S, "up", "Swim up", "Swim up", "Hold to rise towards the surface.", "LT", "Space"),
    act(S, "down", "Swim down", "Swim down", "Hold to go deeper. Your On foot dive key goes under from the surface.", "RT", "Ctrl"),
    // Falling and under a parachute (the input atlas): A opens it and trails smoke, LT / RT
    // brake, Y cuts it away.
    act(P, "open", "Open parachute / smoke", "Open", "Opens the parachute while falling, then trails smoke if yours has it.", "A", "Space"),
    act(P, "brake_left", "Brake left", "Brake left", "Turns tighter to the left. With Brake right, slows you for the landing.", "LT", "Q"),
    act(P, "brake_right", "Brake right", "Brake right", "Turns tighter to the right. With Brake left, slows you for the landing.", "RT", "E"),
    act(P, "cut_away", "Cut the parachute away", "Cut away", "Lets go of the parachute.", "Y", "F"),
    // Driving
    act(D, "gas", "Gas", "Gas", "", "MoveUp", "W"),
    act(D, "brake", "Brake / reverse", "Brake", "", "MoveDown", "S"),
    act(D, "steer_left", "Steer left", "Steer left", "", "MoveLeft", "A"),
    act(D, "steer_right", "Steer right", "Steer right", "", "MoveRight", "D"),
    one(D, "handbrake", "Handbrake", "Handbrake", "On boats this key jumps instead.", "Handbrake", "Space"),
    act(D, "lean_forward", "Lean forward", "Lean fwd", "Bikes, and flips in the air.", "LeanForward", "Shift, Num8"),
    act(D, "lean_back", "Lean back", "Lean back", "Bikes, and wheelies.", "LeanBack", "Ctrl, Num5"),
    one(D, "horn", "Horn", "Horn", "", "Horn", "E"),
    one(D, "headlights", "Headlights", "Headlights", "", "Headlights", "H"),
    act(D, "exit_vehicle", "Exit vehicle", "Exit", "", "Y", "F"),
    // Hotwire (25 Dec): in the cinematic camera the game asks to hold B for Auto Drive and the
    // prompt shows R (the On foot reload key, B), but no Driving key pressed B.
    act(D, "auto_drive", "Auto Drive (hold, cinematic camera)", "Auto Drive", "Hold in the cinematic camera to turn Auto Drive on or off (the controller's B).", "B", "R"),
    Action {
        section: D,
        id: "shoot",
        label: "Shoot (drive-by)",
        short: "Shoot",
        about: "",
        out: Out::MouseOr { mouse: "RT", keys: "RB" },
        default: "Mouse1",
        single: false,
    },
    one(D, "aim", "Aim (drive-by)", "Aim", "Aims out of the window without braking.", "VehicleAim", "Mouse2"),
    act(D, "wheel", "Weapon / radio wheel", "Wheel", "", "LB", "Tab"),
    act(D, "look_behind", "Look behind (vehicles)", "Look behind", "A key for vehicles only; your Everywhere look behind key works here too. On bikes a key that also leans only leans.", "RS", "none"),
    act(D, "vehicle_menu", "Radio / vehicle menu", "Radio", "Radio, indicators and the vehicle menu.", "DpadLeft", "Q"),
    // Rented scooters: the game's plain script buttons in place of the driving ones.
    act(R, "select", "Select (A)", "Select", "Whatever the ride's prompt with the A button asks.", "A", "E"),
    act(R, "back", "Back (B)", "Back", "The ride's B button action.", "B", "Backspace"),
    act(R, "option_x", "Option (X)", "Option X", "The ride's X button action.", "X", "X"),
    act(R, "option_y", "Option (Y)", "Option Y", "The ride's Y button action.", "Y", "F"),
    act(R, "left", "Left button (LB)", "LB", "The ride's LB action.", "LB", "Tab"),
    act(R, "right", "Right button (RB)", "RB", "The ride's RB action.", "RB", "Q"),
    // Flying
    act(F, "throttle_up", "Throttle up / climb", "Throttle", "", "MoveUp", "W"),
    act(F, "throttle_down", "Throttle down / descend", "Throttle down", "", "MoveDown", "S"),
    // Two keys each: the second is `yaw_also` (`hotwire_mnk.rs`), VODKA reads one.
    act(F, "yaw_left", "Yaw left", "Yaw left", "Rudder. Takes two keys.", "AircraftYawLeft", "A"),
    act(F, "yaw_right", "Yaw right", "Yaw right", "Takes two keys.", "AircraftYawRight", "D"),
    act(F, "pitch_down", "Nose down", "Nose down", "Needs Nose up set too.", "AircraftPitchForward", "Num8, I"),
    act(F, "pitch_up", "Nose up", "Nose up", "Needs Nose down set too.", "AircraftPitchBack", "Num5, K"),
    act(F, "roll_left", "Roll left", "Roll left", "", "MoveLeft", "Num4, J"),
    act(F, "roll_right", "Roll right", "Roll right", "", "MoveRight", "Num6, L"),
    act(F, "fire", "Fire weapons", "Fire", "", "RB", "Mouse1, Space"),
    one(F, "landing_gear", "Landing gear", "Gear", "", "AircraftGear", "G"),
    act(F, "look_behind", "Look behind (aircraft)", "Look behind", "A key for aircraft only; your Everywhere look behind key works here too.", "RS", "none"),
    act(F, "free_look", "Look around (hold)", "Look around", "With Fly with the mouse on: while held, the mouse looks around and the nose and roll level out.", "AircraftFreeLook", "Mouse2"),
    act(F, "exit_aircraft", "Exit aircraft", "Exit", "", "Y", "F"),
    act(F, "wheel", "Weapon / radio wheel", "Wheel", "", "LB", "Tab"),
    // Menus & map
    act(M, "confirm", "Confirm", "Confirm", "", "A", "Enter"),
    act(M, "back", "Back", "Back", "", "B", "Backspace, Esc"),
    act(M, "up", "Up", "Up", "Moves through menus and the map's side list (the D-pad). The mouse moves the map.", "DpadUp", "W, Up"),
    act(M, "down", "Down", "Down", "", "DpadDown", "S, Down"),
    act(M, "left", "Left", "Left", "", "DpadLeft", "A, Left"),
    act(M, "right", "Right", "Right", "", "DpadRight", "D, Right"),
    act(M, "tab_left", "Previous tab", "Prev tab", "Your On foot weapon wheel key (LB) does this too.", "LB", "Q"),
    act(M, "tab_right", "Next tab", "Next tab", "Your On foot cover key (RB) does this too.", "RB", "E"),
    act(M, "option_x", "Option (X)", "Option X", "The menu's X button action.", "X", "X"),
    act(M, "option_y", "Option (Y)", "Option Y", "The menu's Y button action.", "Y", "F"),
    act(M, "zoom_out", "Zoom out / left trigger", "Zoom out", "The mouse wheel also zooms the map.", "LT", "PageDown"),
    act(M, "zoom_in", "Zoom in / right trigger", "Zoom in", "", "RT", "PageUp"),
    // The weapon wheel (on foot). The On foot keys still work; these take over their keys.
    act(W, "select", "Select / apply", "Select", "Equips or applies the highlighted outfit or item (the wheel's A, your sprint key too). In the items wheel the Item to the left key does it too, on something with no others to step through.", "A", "E"),
    act(W, "use_item", "Put on / take off (L3)", "Use item", "The wheel's L3: puts on or takes off a mask or accessory where the prompt shows your crouch key.", "LS", "none"),
    act(W, "next_panel", "Weapons / items", "Weapons/items", "Switches between the weapons and the items wheel (the wheel's RB). Your On foot cover key does it too.", "RB", "Shift"),
    act(W, "button_a", "Wheel A button", "Wheel A", "Whatever the wheel's A button does on this panel (its prompt shows it).", "A", "none"),
    act(W, "button_b", "Wheel B button", "Wheel B", "", "B", "none"),
    act(W, "button_x", "Wheel X button", "Wheel X", "Uses a heal. Your On foot jump key does it too.", "X", "none"),
    act(W, "button_y", "Wheel Y button", "Wheel Y", "Uses adrenaline. Your On foot enter vehicle key does it too.", "Y", "none"),
    act(W, "dpad_up", "Wear style up", "Style up", "The wheel's D-pad up: changes how a mask, hat or other item is worn. The mouse wheel, by default.", "DpadUp", "WheelUp"),
    act(W, "dpad_down", "Wear style down", "Style down", "The wheel's D-pad down: changes how an item is worn the other way. The mouse wheel, by default.", "DpadDown", "WheelDown"),
    act(W, "dpad_left", "Wheel D-pad left", "D-pad left", "", "DpadLeft", "none"),
    act(W, "dpad_right", "Wheel D-pad right", "D-pad right", "", "DpadRight", "none"),
    act(W, "item_left", "Item to the left", "Item left", "Steps left through a slot's items (the wheel's LT). Left click, so it goes the way you click. In the items wheel, on something with no others to step through, like a hat or glasses, it puts it on or takes it off.", "LT", "Mouse1"),
    act(W, "item_right", "Item to the right", "Item right", "Steps right through a slot's items (the wheel's RT). Right click.", "RT", "Mouse2"),
    // Shops and the wardrobe. The On foot keys still work; these take over their keys.
    act(SH, "select", "Select / buy", "Select", "Buys, tries on or picks the highlighted item (the A button).", "A", "E, Enter"),
    act(SH, "back", "Back", "Back", "Esc backs out of a shop or the wardrobe rather than pausing over it. Your On foot reload key (B) does this too.", "B", "Backspace, Esc"),
    act(SH, "tab_left", "Previous tab", "Prev tab", "The tabs along the top: outfits, tops, bottoms... (LB). Tilting the mouse wheel left does this too. While a key is set here, your On foot keys for LB stop switching tabs in shops.", "LB", "Left"),
    act(SH, "tab_right", "Next tab", "Next tab", "(RB). Tilting the mouse wheel right does this too. While a key is set here, your On foot keys for RB stop switching tabs in shops.", "RB", "Right"),
    act(SH, "up", "Up", "Up", "Moves through the items (the D-pad).", "DpadUp", "W, Up"),
    act(SH, "down", "Down", "Down", "", "DpadDown", "S, Down"),
    act(SH, "left", "Left", "Left", "Moves left through the items and colour grids (D-pad left).", "DpadLeft", "A"),
    act(SH, "right", "Right", "Right", "(D-pad right).", "DpadRight", "D"),
    act(SH, "option_x", "Option (X)", "Option X", "The shop's X button action.", "X", "X"),
    act(SH, "option_y", "Option (Y)", "Option Y", "The shop's Y button action (hold to inspect a gun).", "Y", "F"),
    act(SH, "trigger_left", "Left trigger", "LT", "", "LT", "PageDown"),
    act(SH, "trigger_right", "Right trigger", "RT", "", "RT", "PageUp"),
    // Everywhere
    act(E, "pause", "Pause menu", "Pause", "", "Menu", "Esc, P"),
    act(E, "camera", "Map", "Map", "Opens the map (the controller's View button).", "View", "M"),
    act(E, "phone", "Phone", "Phone", "D-pad up.", "DpadUp", "Up"),
    act(E, "quick_nav", "Quick navigation", "Quick nav", "D-pad down. Hold for markers and the camera overlay.", "DpadDown", "Z, Down"),
    act(E, "dpad_left", "D-pad left", "D-pad left", "Radio and context menus.", "DpadLeft", "Left"),
    act(E, "interact", "Interact", "Interact", "D-pad right.", "DpadRight", "E, Right"),
    act(E, "look_behind", "Look behind", "Look behind", "", "RS", "C"),
    act(E, "confirm", "Confirm", "Confirm", "Phone and pop-ups the engine can't see as menus.", "A", "Enter"),
    act(E, "back", "Back / cancel", "Back", "", "B", "Backspace"),
    one(E, "mouse_stick", "Force mouse-as-stick (hold)", "Mouse as stick", "Optional. The engine switches the mouse to stick mode by itself in hotwiring, lockpicking, fishing and wheels; this is only for one it misses.", "RightStickMouse", "none"),
];

/// The settings VODKA reads, with Hotwire's defaults. Read from any section,
/// written under `[Settings]`.
pub const SETTINGS: &[(&str, &str)] = &[
    ("Enabled", "1"),
    ("AimSensitivity", "0.0015"),
    ("NativeAim", "1"),
    ("Sensitivity", "0.135"),
    ("InvertY", "0"),
    ("MenuMouse", "1"),
    ("Prompts", "auto"),
    ("KeyboardDriving", "1"),
    ("VehicleAutoCenter", "auto"),
    ("NativeActions", "1"),
    ("WheelWeaponSwitch", "1"),
    ("SprintMode", "tap"),
    // VODKA 0.7.1: follow the game's on-foot pad layout. Off if your keys already account for it.
    ("AutoPadLayout", "1"),
    // Hotwire's own (`hotwire_mnk.rs`): the mouse moves the nose and the roll in aircraft.
    ("MouseFlight", "0"),
    ("MouseFlightSensitivity", "0.0025"),
    ("MouseFlightInvert", "0"),
];

/// Settings and inputs the engine takes straight from this file; VODKA's text leaves them out.
const HOTWIRE_ONLY: &[&str] = &["MouseFlight", "MouseFlightSensitivity", "MouseFlightInvert", "AircraftFreeLook"];

#[path = "hotwire_keymap.rs"]
pub mod keymap;

/// Every VODKA name `vodka_text` writes, so none falls back to a VODKA default.
const VODKA_NAMES: &[&str] = &[
    "MoveUp", "MoveDown", "MoveLeft", "MoveRight", "Sprint", "RT", "LT", "A", "B", "X", "Y", "LB", "RB", "LS", "RS",
    "Focus", "Menu", "View", "DpadUp", "DpadDown", "DpadLeft", "DpadRight", "LookUp", "LookDown", "LookLeft",
    "LookRight", "Horn", "Handbrake", "LeanForward", "LeanBack", "AircraftYawLeft", "AircraftYawRight",
    "AircraftPitchForward", "AircraftPitchBack", "AircraftGear", "Headlights", "QuickThrow", "SwitchShoulder", "Dive",
    "VehicleAim", "RightStickMouse",
];

/// VODKA reads one key for these.
const VODKA_SINGLE: &[&str] = &[
    "Horn", "Handbrake", "AircraftYawLeft", "AircraftYawRight", "AircraftGear", "Headlights", "QuickThrow",
    "SwitchShoulder", "Dive", "VehicleAim", "RightStickMouse",
];

/// Actions VODKA runs through the game's own PC controls. Their keys are read from
/// the on-foot set in every seat, so each situation's text carries the owner's
/// keys; `mnk::situation_native_actions` then lets each work only in its situation.
const NATIVE: &[&str] = &["Headlights", "QuickThrow", "SwitchShoulder", "Dive", "VehicleAim"];

/// The key names the engine reads, canonical spelling (the launcher writes these).
/// `None` for a name the engine doesn't know.
pub fn canonical_key(token: &str) -> Option<String> {
    let t = token.trim();
    let u = t.to_ascii_uppercase();
    if u.len() == 1 && u.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(u);
    }
    if let Some(hex) = u.strip_prefix("0X") {
        let code = u8::from_str_radix(hex, 16).ok().filter(|v| *v > 0 && *v < 255)?;
        return Some(format!("0x{code:02X}"));
    }
    if let Some(n) = u.strip_prefix('F').and_then(|r| r.parse::<u8>().ok()) {
        return (1..=24).contains(&n).then(|| format!("F{n}"));
    }
    if let Some(d) = u.strip_prefix("NUMPAD").or_else(|| u.strip_prefix("NUM"))
        && d.len() == 1
        && d.as_bytes()[0].is_ascii_digit()
    {
        return Some(format!("Num{d}"));
    }
    let name = match u.as_str() {
        "MOUSE1" | "LMB" | "LEFTMOUSE" => "Mouse1",
        "MOUSE2" | "RMB" | "RIGHTMOUSE" => "Mouse2",
        "MOUSE3" | "MMB" => "Mouse3",
        "MOUSE4" | "XBUTTON1" | "MB4" => "Mouse4",
        "MOUSE5" | "XBUTTON2" | "MB5" => "Mouse5",
        "WHEELUP" => "WheelUp",
        "WHEELDOWN" => "WheelDown",
        "BACKSPACE" | "BACK" | "BKSP" => "Backspace",
        "TAB" => "Tab",
        "ENTER" | "RETURN" => "Enter",
        "SHIFT" => "Shift",
        "LSHIFT" | "LEFTSHIFT" | "LEFT_SHIFT" => "LShift",
        "RSHIFT" | "RIGHTSHIFT" | "RIGHT_SHIFT" => "RShift",
        "CTRL" | "CONTROL" => "Ctrl",
        "LCTRL" | "LCONTROL" | "LEFTCTRL" | "LEFT_CTRL" => "LCtrl",
        "RCTRL" | "RCONTROL" | "RIGHTCTRL" | "RIGHT_CTRL" => "RCtrl",
        "ALT" => "Alt",
        "LALT" | "LEFTALT" | "LEFT_ALT" => "LAlt",
        "RALT" | "RIGHTALT" | "RIGHT_ALT" => "RAlt",
        "CAPSLOCK" | "CAPS" => "CapsLock",
        "ESC" | "ESCAPE" => "Esc",
        "SPACE" | "SPACEBAR" => "Space",
        "PAGEUP" | "PGUP" => "PageUp",
        "PAGEDOWN" | "PGDN" => "PageDown",
        "END" => "End",
        "HOME" => "Home",
        "INSERT" | "INS" => "Insert",
        "DELETE" | "DEL" => "Delete",
        "LEFT" | "ARROW_LEFT" => "Left",
        "UP" | "ARROW_UP" => "Up",
        "RIGHT" | "ARROW_RIGHT" => "Right",
        "DOWN" | "ARROW_DOWN" => "Down",
        "NUMADD" | "NUMPLUS" => "NumAdd",
        "NUMSUBTRACT" | "NUMMINUS" => "NumSubtract",
        "NUMMULTIPLY" => "NumMultiply",
        "NUMDIVIDE" => "NumDivide",
        "NUMDECIMAL" => "NumDecimal",
        "SEMICOLON" => "Semicolon",
        "EQUALS" | "PLUS" => "Equals",
        "COMMA" => "Comma",
        "MINUS" => "Minus",
        "PERIOD" | "DOT" => "Period",
        "SLASH" => "Slash",
        "GRAVE" | "TILDE" => "Grave",
        "LBRACKET" => "LBracket",
        "BACKSLASH" => "Backslash",
        "RBRACKET" => "RBracket",
        "QUOTE" | "APOSTROPHE" => "Quote",
        _ => return None,
    };
    Some(name.to_owned())
}

fn is_mouse_button(key: &str) -> bool {
    matches!(canonical_key(key).as_deref(), Some("Mouse1" | "Mouse2" | "Mouse3" | "Mouse4" | "Mouse5"))
}

fn same_key(a: &str, b: &str) -> bool {
    match (canonical_key(a), canonical_key(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a.trim().eq_ignore_ascii_case(b.trim()),
    }
}

fn is_unbound(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "" | "none" | "unbound" | "off")
}

/// One value's keys: comma separated, `none` for no key, duplicates dropped.
pub fn split_keys(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in value.split(',') {
        let k = part.trim();
        if !is_unbound(k) && !out.iter().any(|o| same_key(o, k)) {
            out.push(k.to_owned());
        }
    }
    out
}

pub fn action(section: Section, id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.section == section && a.id.eq_ignore_ascii_case(id))
}

fn setting_name(name: &str) -> Option<&'static str> {
    // The old spellings VODKA also reads.
    let name = match name.trim() {
        n if n.eq_ignore_ascii_case("MouseSensitivity") => "AimSensitivity",
        n if n.eq_ignore_ascii_case("keyboard_driving") => "KeyboardDriving",
        n if n.eq_ignore_ascii_case("vehicle_auto_center") => "VehicleAutoCenter",
        n if n.eq_ignore_ascii_case("native_actions") => "NativeActions",
        n if n.eq_ignore_ascii_case("wheel_weapon_switch") => "WheelWeaponSwitch",
        n if n.eq_ignore_ascii_case("auto_pad_layout") => "AutoPadLayout",
        n => n,
    };
    SETTINGS.iter().map(|(n, _)| *n).find(|n| n.eq_ignore_ascii_case(name))
}

/// A read `hotwire-controls.ini`: every action's keys (defaults for the ones the
/// file leaves out) and the settings it sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    binds: BTreeMap<(Section, &'static str), Vec<String>>,
    settings: BTreeMap<&'static str, String>,
    /// Lines the file has that Hotwire doesn't know (kept, not used).
    pub ignored: Vec<String>,
}

impl Default for Controls {
    fn default() -> Self {
        parse("")
    }
}

/// Whether `text` is a Hotwire controls file (it has a situation header).
pub fn is_hotwire(text: &str) -> bool {
    text.lines().any(|line| {
        let line = strip(line);
        line.starts_with('[') && line.ends_with(']') && Section::from_header(&line[1..line.len() - 1]).is_some()
    })
}

fn strip(line: &str) -> &str {
    let line = line.trim_start_matches('\u{FEFF}');
    let end = line.find(['#', ';']).unwrap_or(line.len());
    line[..end].trim()
}

/// Which part of the file a line is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Top,
    Settings,
    Situation(Section),
    Unknown,
}

fn header(line: &str) -> Option<Part> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    Some(if inner.trim().eq_ignore_ascii_case("settings") {
        Part::Settings
    } else {
        Section::from_header(inner).map_or(Part::Unknown, Part::Situation)
    })
}

/// Reads a controls file. Never fails: an unknown line is listed in `ignored`
/// and a missing action keeps its default key.
pub fn parse(text: &str) -> Controls {
    let mut c = Controls { binds: BTreeMap::new(), settings: BTreeMap::new(), ignored: Vec::new() };
    for a in ACTIONS {
        c.binds.insert((a.section, a.id), split_keys(a.default));
    }
    let mut part = Part::Top;
    let mut seen: Vec<(Section, &'static str)> = Vec::new();
    for raw in text.lines() {
        let line = strip(raw);
        if line.is_empty() {
            continue;
        }
        if let Some(p) = header(line) {
            part = p;
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            c.ignored.push(raw.trim().to_owned());
            continue;
        };
        if let Some(setting) = setting_name(name) {
            c.settings.insert(setting, value.trim().to_owned());
            continue;
        }
        match part {
            Part::Situation(section) => match action(section, name.trim()) {
                Some(a) => {
                    let mut keys = split_keys(value);
                    if a.single {
                        keys.truncate(1);
                    }
                    c.binds.insert((a.section, a.id), keys);
                    seen.push((a.section, a.id));
                }
                None => c.ignored.push(raw.trim().to_owned()),
            },
            _ => c.ignored.push(raw.trim().to_owned()),
        }
    }
    // An action the file doesn't name yet (one added in a later Hotwire) gets its default
    // keys only where they are free: never a key the player already uses in that situation
    // or everywhere. The file itself is never rewritten for it.
    if !seen.is_empty() {
        // A section that takes over the On foot and Everywhere keys only minds its own.
        let taken = |section: Section, key: &str| {
            seen.iter()
                .filter(|(s, _)| {
                    *s == section || (section.base().is_none() && (*s == Section::Everywhere || section == Section::Everywhere))
                })
                .any(|id| c.binds[id].iter().any(|k| same_key(k, key)))
        };
        let fills: Vec<((Section, &'static str), Vec<String>)> = ACTIONS
            .iter()
            .filter(|a| !seen.contains(&(a.section, a.id)))
            .map(|a| ((a.section, a.id), split_keys(a.default).into_iter().filter(|k| !taken(a.section, k)).collect()))
            .collect();
        c.binds.extend(fills);
    }
    c
}

impl Controls {
    pub fn keys(&self, section: Section, id: &str) -> &[String] {
        action(section, id).and_then(|a| self.binds.get(&(a.section, a.id))).map_or(&[], Vec::as_slice)
    }

    /// The setting's value, or Hotwire's default.
    pub fn setting(&self, name: &str) -> Option<&str> {
        let name = setting_name(name)?;
        Some(self.settings.get(name).map(String::as_str).unwrap_or_else(|| {
            SETTINGS.iter().find(|(n, _)| *n == name).map_or("", |(_, v)| v)
        }))
    }

    /// Drops every key `keep` refuses (one the engine can't read), returning them.
    pub fn retain_keys(&mut self, keep: impl Fn(&str) -> bool) -> Vec<String> {
        let mut dropped = Vec::new();
        for keys in self.binds.values_mut() {
            keys.retain(|k| keep(k) || {
                dropped.push(k.clone());
                false
            });
        }
        dropped
    }

    /// The keys of `section`'s actions that press `name` (in action order).
    fn pressing(&self, section: Section, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        for a in ACTIONS.iter().filter(|a| a.section == section) {
            let keys = &self.binds[&(a.section, a.id)];
            match a.out {
                Out::Pad(n) if n == name => out.extend(keys.iter().cloned()),
                Out::MouseOr { mouse, keys: other } => {
                    if mouse == name {
                        out.extend(keys.iter().filter(|k| is_mouse_button(k)).cloned());
                    }
                    if other == name {
                        out.extend(keys.iter().filter(|k| !is_mouse_button(k)).cloned());
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn used_in(&self, section: Section) -> Vec<&String> {
        ACTIONS.iter().filter(|a| a.section == section).flat_map(|a| &self.binds[&(a.section, a.id)]).collect()
    }

    /// `situation` (not `Everywhere`) as a complete VODKA bindings text: its own
    /// actions, then the Everywhere actions whose keys it doesn't use.
    /// The map's keys: the Menus keys, without the On foot jump key on X (the map's X adds
    /// a marker, and Space set one by accident) unless a Menus key is that key too.
    pub fn map_text(&self) -> String {
        let used = self.used_in(Section::Menus);
        let jump: Vec<String> = self
            .keys(Section::OnFoot, "jump")
            .iter()
            .filter(|k| !used.iter().any(|u| same_key(u, k)))
            .cloned()
            .collect();
        self.vodka_text(Section::Menus)
            .lines()
            .map(|line| match line.split_once(" = ") {
                Some(("X", keys)) => {
                    let kept: Vec<&str> = keys
                        .split(',')
                        .map(str::trim)
                        .filter(|k| !k.is_empty() && *k != "none" && !jump.iter().any(|j| same_key(j, k)))
                        .collect();
                    format!("X = {}", if kept.is_empty() { "none".to_owned() } else { kept.join(", ") })
                }
                _ => line.to_owned(),
            })
            .map(|l| l + "\n")
            .collect()
    }

    pub fn vodka_text(&self, situation: Section) -> String {
        let used = self.used_in(situation);
        let mut out = String::from("# Made by Hotwire from hotwire-controls.ini\n");
        for (name, default) in SETTINGS.iter().filter(|(n, _)| !HOTWIRE_ONLY.contains(n)) {
            let value = self.settings.get(name).map_or(*default, String::as_str);
            out.push_str(&format!("{name} = {value}\n"));
        }
        for &name in VODKA_NAMES {
            let mut keys: Vec<String> = Vec::new();
            let add = |k: String, keys: &mut Vec<String>| {
                if !keys.iter().any(|o| same_key(o, &k)) {
                    keys.push(k);
                }
            };
            if NATIVE.contains(&name) {
                // Read from this set in every seat: the owner's key.
                for a in ACTIONS.iter().filter(|a| a.out == Out::Pad(name)) {
                    for k in &self.binds[&(a.section, a.id)] {
                        add(k.clone(), &mut keys);
                    }
                }
            } else {
                for k in self.pressing(situation, name) {
                    add(k, &mut keys);
                }
                // (Menus and the wheel take their Everywhere keys through the On foot keys below.)
                if situation != Section::Everywhere && situation.base().is_none() {
                    for k in self.pressing(Section::Everywhere, name) {
                        if !used.iter().any(|u| same_key(u, &k)) {
                            add(k, &mut keys);
                        }
                    }
                }
                // Menus and the map: the On foot keys work too, as on foot (with its
                // Everywhere keys), unless a Menus key takes the same key. The game's
                // prompts can show one key per button for both, so it must work in both.
                // Shops: tab keys set here replace the On foot LB / RB keys (Tab, the cover
                // key), so the tabs only move on the keys asked for.
                let own_tabs = situation == Section::Shops
                    && matches!(name, "LB" | "RB")
                    && !self.pressing(Section::Shops, name).is_empty();
                if let Some(base) = situation.base().filter(|_| !own_tabs) {
                    let base_used = self.used_in(base);
                    let below = self.pressing(base, name).into_iter().chain(
                        self.pressing(Section::Everywhere, name)
                            .into_iter()
                            .filter(|k| !base_used.iter().any(|u| same_key(u, k))),
                    );
                    // The jump key climbs out of the water whatever else it does there (the game
                    // reads jump as the button it has on foot), and sprinting off a roof doesn't
                    // open the parachute.
                    let jump = self.keys(Section::OnFoot, "jump");
                    let sprint = self.keys(Section::OnFoot, "sprint");
                    for k in below.collect::<Vec<_>>() {
                        let climbs = situation == Section::Swimming && name == "X" && jump.iter().any(|j| same_key(j, &k));
                        let runs = situation == Section::Parachute && name == "A" && sprint.iter().any(|j| same_key(j, &k));
                        if !runs && (climbs || !used.iter().any(|u| same_key(u, &k))) {
                            add(k, &mut keys);
                        }
                    }
                }
                // VODKA's boats and cinematic camera turn the handbrake key into X
                // (boat jump, Auto Drive) when it presses X too.
                if matches!(situation, Section::Driving | Section::Rental) && name == "X" {
                    for k in self.keys(Section::Driving, "handbrake").to_vec() {
                        if situation == Section::Driving || !used.iter().any(|u| same_key(u, &k)) {
                            add(k, &mut keys);
                        }
                    }
                }
            }
            if VODKA_SINGLE.contains(&name) {
                keys.truncate(1);
            }
            let value = if keys.is_empty() { "none".to_owned() } else { keys.join(", ") };
            out.push_str(&format!("{name} = {value}\n"));
        }
        out
    }

    /// The weapon wheel open in a vehicle (`base`: Driving or Flying) as a complete VODKA
    /// bindings text: the wheel's own keys first, then the vehicle's (with its Everywhere
    /// keys) where the wheel doesn't use the key. So Shift switches weapons / items there too
    /// instead of leaning, the clicks step through items, and W / S / A / D still drive.
    pub fn wheel_over_text(&self, base: Section) -> String {
        let wheel_used = self.used_in(Section::Wheel);
        let base_used = self.used_in(base);
        let mut out = String::from("# Made by Hotwire from hotwire-controls.ini (weapon wheel in a vehicle)\n");
        for (name, default) in SETTINGS.iter().filter(|(n, _)| !HOTWIRE_ONLY.contains(n)) {
            let value = self.settings.get(name).map_or(*default, String::as_str);
            out.push_str(&format!("{name} = {value}\n"));
        }
        for &name in VODKA_NAMES {
            let mut keys: Vec<String> = Vec::new();
            let add = |k: String, keys: &mut Vec<String>| {
                if !keys.iter().any(|o| same_key(o, &k)) {
                    keys.push(k);
                }
            };
            if NATIVE.contains(&name) {
                for a in ACTIONS.iter().filter(|a| a.out == Out::Pad(name)) {
                    for k in &self.binds[&(a.section, a.id)] {
                        add(k.clone(), &mut keys);
                    }
                }
            } else {
                for k in self.pressing(Section::Wheel, name) {
                    add(k, &mut keys);
                }
                let everywhere = self.pressing(Section::Everywhere, name)
                    .into_iter()
                    .filter(|k| !base_used.iter().any(|u| same_key(u, k)));
                // Hotwire: gas and brake (W / S) are the triggers in a vehicle, and the open wheel
                // steps items with the triggers: a held W blocked the right click and stepped
                // items itself. With the wheel open they press nothing (the game doesn't drive
                // on them there either).
                let mut vehicle: Vec<String> = if matches!(name, "MoveUp" | "MoveDown") {
                    Vec::new()
                } else {
                    self.pressing(base, name).into_iter().chain(everywhere).collect()
                };
                if base == Section::Driving && name == "X" {
                    vehicle.extend(self.keys(Section::Driving, "handbrake").to_vec());
                }
                for k in vehicle {
                    if !wheel_used.iter().any(|u| same_key(u, &k)) {
                        add(k, &mut keys);
                    }
                }
            }
            if VODKA_SINGLE.contains(&name) {
                keys.truncate(1);
            }
            let value = if keys.is_empty() { "none".to_owned() } else { keys.join(", ") };
            out.push_str(&format!("{name} = {value}\n"));
        }
        out
    }

    /// Keys used twice inside one situation (Everywhere keys included where they
    /// still apply): `(section, key, action ids)`.
    pub fn clashes(&self) -> Vec<(Section, String, Vec<&'static str>)> {
        let mut out = Vec::new();
        for section in Section::ALL {
            let mut by_key: Vec<(String, Vec<&'static str>)> = Vec::new();
            for a in ACTIONS.iter().filter(|a| a.section == section) {
                for k in &self.binds[&(a.section, a.id)] {
                    let k = canonical_key(k).unwrap_or_else(|| k.clone());
                    match by_key.iter_mut().find(|(o, _)| *o == k) {
                        Some((_, ids)) => ids.push(a.id),
                        None => by_key.push((k, vec![a.id])),
                    }
                }
            }
            for (k, ids) in by_key {
                if ids.len() > 1 {
                    out.push((section, k, ids));
                }
            }
        }
        out
    }
}

/// What kind of interference a key causes (the Controls editor's warnings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueKind {
    /// One key for two actions of the same situation: only one of them works.
    Clash,
    /// A key that takes over another situation's key while it is up: the weapon wheel
    /// over On foot / Driving / Flying, a situation over an Everywhere key.
    Shadowed,
    /// One of the engine's own hotkeys (F5-F10).
    Reserved,
}

impl IssueKind {
    pub fn id(self) -> &'static str {
        match self {
            IssueKind::Clash => "clash",
            IssueKind::Shadowed => "shadowed",
            IssueKind::Reserved => "reserved",
        }
    }
}

/// One interfering key: the situation it happens in, the key, the actions involved
/// (the one that wins first) and a sentence for the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub kind: IssueKind,
    pub section: Section,
    pub key: String,
    pub actions: Vec<(Section, &'static str)>,
    pub note: String,
}

/// Actions that never happen at the same moment, so sharing a key is fine.
/// Look behind and lean back: a bike leans, everything else looks behind.
const SHARE_FINE: [&[(Section, &str)]; 2] = [
    &[(Section::OnFoot, "crouch"), (Section::OnFoot, "dive")],
    &[(Section::Driving, "lean_forward"), (Section::Driving, "lean_back"), (Section::Driving, "look_behind")],
];

/// Overlaps a stock layout makes on purpose (the GTA V / FiveM layout): GTA V's horn on E,
/// which takes over Interact (E on foot) while driving, as in V; and with the wheel open in a
/// vehicle, E selects (the wheel's own key) rather than honking.
const INTENDED: [(&str, [(Section, &str); 2]); 2] = [
    ("E", [(Section::Driving, "horn"), (Section::Everywhere, "interact")]),
    ("E", [(Section::Wheel, "select"), (Section::Driving, "horn")]),
];

/// The engine's own hotkeys, which no action can have.
pub const RESERVED_KEYS: [&str; 6] = ["F5", "F6", "F7", "F8", "F9", "F10"];

fn label_of(section: Section, id: &str) -> &'static str {
    action(section, id).map_or("?", |a| a.label)
}

impl Controls {
    /// Every key that interferes, Hotwire's own designed overlaps left out (an overlap
    /// that Hotwire's default keys have too is on purpose: Ctrl crouches and dives, Shift
    /// switches weapons on the open wheel instead of sprinting...).
    pub fn interference(&self) -> Vec<Issue> {
        let designed = parse(&default_text()).raw_interference();
        let same = |a: &Issue, b: &Issue| {
            a.kind == b.kind && a.section == b.section && same_key(&a.key, &b.key) && a.actions == b.actions
        };
        let mut out: Vec<Issue> = self
            .raw_interference()
            .into_iter()
            .filter(|i| !designed.iter().any(|d| same(i, d)))
            .filter(|i| !(i.kind == IssueKind::Shadowed && INTENDED.iter().any(|(k, pair)| same_key(&i.key, k) && i.actions == pair[..])))
            .collect();
        out.sort_by(|a, b| (a.kind, Section::ALL.iter().position(|s| *s == a.section)).cmp(&(b.kind, Section::ALL.iter().position(|s| *s == b.section))));
        out
    }

    fn raw_interference(&self) -> Vec<Issue> {
        let canon = |k: &String| canonical_key(k).unwrap_or_else(|| k.clone());
        let mut out = Vec::new();
        // Clashes: one key twice in one situation (actions that never meet, like Crouch on
        // land and Dive under water, may share a key).
        for (section, key, ids) in self.clashes() {
            if SHARE_FINE.iter().any(|fine| ids.iter().all(|id| fine.contains(&(section, *id)))) {
                continue;
            }
            let names: Vec<&str> = ids.iter().map(|id| label_of(section, id)).collect();
            out.push(Issue {
                kind: IssueKind::Clash,
                section,
                actions: ids.iter().map(|id| (section, *id)).collect(),
                note: format!("{key} is set for {} in {}: only one of them works.", names.join(" and "), section.title()),
                key,
            });
        }
        // A key used by two sections where `over` takes over `under` while it is up.
        // The `over` actions on one key are one issue per `under` action ("C does Crouch /
        // Dive instead of Look behind").
        let mut shadow = |over: Section, under: Section, when: &str| {
            let mut found: Vec<(String, &'static Action, Vec<&'static Action>)> = Vec::new();
            for a in ACTIONS.iter().filter(|a| a.section == over) {
                for k in &self.binds[&(a.section, a.id)] {
                    for b in ACTIONS.iter().filter(|b| b.section == under) {
                        if self.binds[&(b.section, b.id)].iter().any(|o| same_key(o, k)) {
                            let k = canon(k);
                            match found.iter_mut().find(|(fk, fb, _)| *fk == k && std::ptr::eq(*fb, b)) {
                                Some((_, _, overs)) => overs.push(a),
                                None => found.push((k, b, vec![a])),
                            }
                        }
                    }
                }
            }
            for (k, b, overs) in found {
                let names: Vec<&str> = overs.iter().map(|a| a.label).collect();
                let mut actions: Vec<(Section, &'static str)> = overs.iter().map(|a| (a.section, a.id)).collect();
                actions.push((b.section, b.id));
                out.push(Issue {
                    kind: IssueKind::Shadowed,
                    section: over,
                    note: format!("{when}, {k} does {} instead of {}.", names.join(" / "), b.label),
                    key: k,
                    actions,
                });
            }
        };
        shadow(Section::Wheel, Section::OnFoot, "With the weapon wheel open on foot");
        shadow(Section::Wheel, Section::Driving, "With the weapon wheel open while driving");
        shadow(Section::Wheel, Section::Flying, "With the weapon wheel open while flying");
        for s in [Section::OnFoot, Section::Driving, Section::Flying, Section::Menus, Section::Shops, Section::Wheel] {
            let when = format!("In {}", s.title());
            shadow(s, Section::Everywhere, &when);
        }
        // The engine's own hotkeys.
        for a in ACTIONS {
            for k in &self.binds[&(a.section, a.id)] {
                if RESERVED_KEYS.iter().any(|r| same_key(r, k)) {
                    out.push(Issue {
                        kind: IssueKind::Reserved,
                        section: a.section,
                        key: canon(k),
                        actions: vec![(a.section, a.id)],
                        note: format!("{} is one of the engine's own hotkeys, so {} won't get it.", canon(k), a.label),
                    });
                }
            }
        }
        out
    }
}

/// Hotwire's default file.
pub fn default_text() -> String {
    let mut out = String::from(
        "# Hotwire controls: separate keys for each situation.\n\
         # The Hotwire launcher's Controls page edits this file. Save it while playing and\n\
         # the game picks it up.\n\
         # Keys: A-Z, 0-9, F1-F24, Space, Enter, Esc, Tab, Backspace, CapsLock, Shift, Ctrl,\n\
         # Alt (LShift, RCtrl... for one side), Up, Down, Left, Right, Insert, Delete, Home,\n\
         # End, PageUp, PageDown, Num0-Num9, NumAdd, NumSubtract, Comma, Period, Slash...\n\
         # Mouse1 left, Mouse2 right, Mouse3 middle, Mouse4 back, Mouse5 forward, WheelUp,\n\
         # WheelDown. Several keys: separate with commas. none = no key.\n\
         # F5-F10 are the engine's own hotkeys.\n\n[Settings]\n",
    );
    for (name, value) in SETTINGS {
        out.push_str(&format!("{name} = {value}\n"));
    }
    for section in Section::ALL {
        out.push_str(&format!("\n[{}]\n", section.title()));
        for a in ACTIONS.iter().filter(|a| a.section == section) {
            out.push_str(&format!("{} = {}\n", a.id, a.default));
        }
    }
    out
}

fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// `text` with `name = value` in the part `target` picks (replacing the line
/// already there, else at the end of that part, adding the part if missing).
/// Comments and unknown lines stay.
fn upsert(text: &str, target: Part, title: &str, matches: impl Fn(Part, &str) -> bool, line_out: String) -> String {
    let nl = eol(text);
    let mut lines: Vec<String> = text.trim_start_matches('\u{FEFF}').lines().map(str::to_owned).collect();
    let mut part = Part::Top;
    let mut replaced = false;
    let mut last_in_target: Option<usize> = None;
    let mut i = 0;
    while i < lines.len() {
        let code = strip(&lines[i]).to_owned();
        if let Some(p) = header(&code) {
            part = p;
            if part == target {
                last_in_target = Some(i);
            }
            i += 1;
            continue;
        }
        if part == target && !code.is_empty() {
            last_in_target = Some(i);
        }
        if let Some((name, _)) = code.split_once('=')
            && matches(part, name.trim())
        {
            if replaced {
                lines.remove(i);
                continue;
            }
            lines[i] = line_out.clone();
            replaced = true;
        }
        i += 1;
    }
    if !replaced {
        match last_in_target {
            Some(at) => lines.insert(at + 1, line_out),
            None => {
                while lines.last().is_some_and(|l| l.trim().is_empty()) {
                    lines.pop();
                }
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(format!("[{title}]"));
                lines.push(line_out);
            }
        }
    }
    let mut joined = lines.join(nl);
    joined.push_str(nl);
    joined
}

/// `text` with action `id` of `section` bound to `keys` (none for no key).
pub fn set_keys(text: &str, section: Section, id: &str, keys: &[String]) -> Result<String, String> {
    let a = action(section, id).ok_or_else(|| format!("{} has no action called {id}", section.title()))?;
    let mut keys: Vec<String> = keys.iter().map(|k| k.trim().to_owned()).filter(|k| !is_unbound(k)).collect();
    if a.single {
        keys.truncate(1);
    }
    let value = if keys.is_empty() { "none".to_owned() } else { keys.join(", ") };
    Ok(upsert(
        text,
        Part::Situation(section),
        section.title(),
        |part, name| part == Part::Situation(section) && name.eq_ignore_ascii_case(a.id),
        format!("{} = {value}", a.id),
    ))
}

/// `text` with setting `name` set to `value` (any old line for it replaced).
pub fn set_setting(text: &str, name: &str, value: &str) -> Result<String, String> {
    let name = setting_name(name).ok_or_else(|| format!("unknown setting {name}"))?;
    Ok(upsert(
        text,
        Part::Settings,
        "Settings",
        |_, n| setting_name(n) == Some(name),
        format!("{name} = {}", value.trim()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_on_foot_layout_switch_is_a_setting_and_leaves_every_key_alone() {
        let old = "[On foot]\njump = Space\ncover = Mouse5, Ctrl\n";
        assert_eq!(parse(old).setting("AutoPadLayout"), Some("1"), "a file that never set it keeps VODKA's default");
        let new = set_setting(old, "auto_pad_layout", "0").unwrap();
        let (a, b) = (parse(old), parse(&new));
        assert_eq!(b.setting("AutoPadLayout"), Some("0"));
        for act in ACTIONS {
            assert_eq!(a.keys(act.section, act.id), b.keys(act.section, act.id), "{}", act.id);
        }
        assert!(new.contains("cover = Mouse5, Ctrl"));
        assert!(b.vodka_text(Section::OnFoot).contains("AutoPadLayout = 0"));
    }

    fn line<'a>(text: &'a str, name: &str) -> &'a str {
        text.lines()
            .find_map(|l| l.split_once(" = ").filter(|(n, _)| *n == name).map(|(_, v)| v))
            .unwrap_or_else(|| panic!("{name} missing from\n{text}"))
    }

    #[test]
    fn every_action_has_a_unique_id_a_short_name_and_readable_defaults() {
        for a in ACTIONS {
            assert!(a.short.len() <= 14, "{} short name too long", a.id);
            assert_eq!(ACTIONS.iter().filter(|b| b.section == a.section && b.id == a.id).count(), 1, "{} twice", a.id);
            for k in split_keys(a.default) {
                assert!(canonical_key(&k).is_some(), "{}: default key {k} unknown", a.id);
            }
            if a.single {
                assert!(split_keys(a.default).len() <= 1, "{} is one key only", a.id);
            }
            let names: Vec<&str> = match a.out {
                Out::Pad(n) => vec![n],
                Out::MouseOr { mouse, keys } => vec![mouse, keys],
            };
            for n in names {
                assert!(VODKA_NAMES.contains(&n) || HOTWIRE_ONLY.contains(&n), "{}: {n} is not written", a.id);
            }
        }
    }

    #[test]
    fn the_default_file_reads_back_as_the_defaults() {
        let text = default_text();
        assert!(is_hotwire(&text));
        let c = parse(&text);
        assert_eq!(c.binds, Controls::default().binds);
        assert!(c.ignored.is_empty(), "{:?}", c.ignored);
        for (name, value) in SETTINGS {
            assert_eq!(c.setting(name), Some(*value));
        }
        assert_eq!(c.keys(Section::OnFoot, "sprint"), ["Shift"]);
        assert_eq!(c.keys(Section::Driving, "gas"), ["W"]);
        assert_eq!(c.setting("AimSensitivity"), Some("0.0015"));
    }

    #[test]
    fn walk_forward_and_gas_are_separate_binds() {
        let text = set_keys(&default_text(), Section::Driving, "gas", &["Up".into(), "Mouse1".into()]).unwrap();
        let c = parse(&text);
        assert_eq!(c.keys(Section::OnFoot, "walk_forward"), ["W"]);
        assert_eq!(c.keys(Section::Driving, "gas"), ["Up", "Mouse1"]);
        assert_eq!(line(&c.vodka_text(Section::OnFoot), "MoveUp"), "W");
        // Up is the phone everywhere, but driving uses it for gas, so there it's gas only.
        let driving = c.vodka_text(Section::Driving);
        assert_eq!(line(&driving, "MoveUp"), "Up, Mouse1");
        assert_eq!(line(&driving, "DpadUp"), "none");
        assert_eq!(line(&c.vodka_text(Section::OnFoot), "DpadUp"), "Up");
    }

    #[test]
    fn on_foot_keys_do_not_leak_into_driving() {
        let c = Controls::default();
        let foot = c.vodka_text(Section::OnFoot);
        let driving = c.vodka_text(Section::Driving);
        assert_eq!(line(&foot, "A"), "Shift, Enter");
        assert_eq!(line(&driving, "A"), "Enter");
        assert_eq!(line(&foot, "LS"), "Ctrl");
        assert_eq!(line(&driving, "LS"), "none");
        assert_eq!(line(&driving, "Horn"), "E");
        assert_eq!(line(&foot, "Horn"), "none");
        assert_eq!(line(&driving, "LeanForward"), "Shift, Num8");
        assert_eq!(line(&driving, "Y"), "F");
        // Drive-by: the mouse fires through RT (VODKA turns it into RB at the wheel).
        assert_eq!(line(&driving, "RT"), "Mouse1");
        // Space presses X too: boats jump and the cinematic camera Auto Drives.
        assert_eq!(line(&driving, "X"), "Space");
        assert_eq!(line(&driving, "Handbrake"), "Space");
    }

    #[test]
    fn in_menus_a_key_does_what_it_does_on_foot_not_two_things() {
        // JRadBleez's file: C crouches on foot, and look behind is C, Mouse3 everywhere.
        let text = set_keys(&default_text(), Section::OnFoot, "crouch", &["C".into()]).unwrap();
        let text = set_keys(&text, Section::Everywhere, "look_behind", &["C".into(), "Mouse3".into()]).unwrap();
        let c = parse(&text);
        let foot = c.vodka_text(Section::OnFoot);
        let menus = c.vodka_text(Section::Menus);
        assert_eq!(line(&foot, "LS"), "C");
        assert_eq!(line(&foot, "RS"), "Mouse3");
        assert_eq!(line(&menus, "LS"), "C");
        assert_eq!(line(&menus, "RS"), "Mouse3", "C is crouch's button here too, not both");
    }

    #[test]
    fn a_keyboard_key_for_drive_by_shooting_fires_instead_of_accelerating() {
        let text = set_keys(&default_text(), Section::Driving, "shoot", &["Mouse1".into(), "Z".into()]).unwrap();
        let driving = parse(&text).vodka_text(Section::Driving);
        assert_eq!(line(&driving, "RT"), "Mouse1");
        assert_eq!(line(&driving, "RB"), "Z");
    }

    #[test]
    fn native_actions_carry_their_owners_keys_in_every_set() {
        let c = Controls::default();
        for s in [Section::OnFoot, Section::Driving, Section::Flying, Section::Menus] {
            let t = c.vodka_text(s);
            assert_eq!(line(&t, "Headlights"), "H");
            assert_eq!(line(&t, "QuickThrow"), "G");
            assert_eq!(line(&t, "VehicleAim"), "Mouse2");
            assert_eq!(line(&t, "RightStickMouse"), "none");
        }
    }

    #[test]
    fn flying_uses_larpcity_flight_keys_and_menus_take_the_on_foot_keys_too() {
        let c = Controls::default();
        let flying = c.vodka_text(Section::Flying);
        assert_eq!(line(&flying, "AircraftYawLeft"), "A");
        assert_eq!(line(&flying, "AircraftPitchForward"), "Num8, I");
        assert_eq!(line(&flying, "MoveLeft"), "Num4, J");
        assert_eq!(line(&flying, "RB"), "Mouse1, Space");
        assert_eq!(line(&flying, "DpadRight"), "E, Right");
        let menus = c.vodka_text(Section::Menus);
        // Menus take the On foot keys too: Shift (sprint, A) confirms, R (reload, B) goes back.
        // Q / E are the tabs, as in GTA V, so E isn't Interact (D-pad right) in menus.
        assert_eq!(line(&menus, "A"), "Enter, Shift");
        // Esc goes back too (in the pause menu's map, back to the pause menu; at its top, out).
        assert_eq!(line(&menus, "B"), "Backspace, Esc, R");
        assert!(!line(&menus, "Menu").contains("Esc"), "Esc isn't Pause in menus");
        assert_eq!(line(&menus, "LB"), "Q, Tab");
        assert_eq!(line(&menus, "RB"), "E");
        assert_eq!(line(&menus, "X"), "X, Space");
        assert_eq!(line(&menus, "DpadRight"), "D, Right");
        // W/A/S/D work the menus and the side list (the D-pad), never slide the map.
        assert_eq!(line(&menus, "DpadUp"), "W, Up");
        assert_eq!(line(&menus, "MoveUp"), "none");
        // A key set in Menus takes over from the On foot one.
        let text = set_keys(&default_text(), Section::Menus, "tab_right", &["G".into()]).unwrap();
        let menus = parse(&text).vodka_text(Section::Menus);
        assert_eq!(line(&menus, "RB"), "G");
        assert!(!line(&menus, "X").contains('G') && line(&menus, "X") != "", "G is the tab key here, not quick throw");
    }

    #[test]
    fn edits_keep_comments_and_unknown_lines_and_settings_land_under_settings() {
        let text = "# mine\n[On foot]\nsprint = Shift # run\nwhatever = 1\n";
        let text = set_keys(text, Section::OnFoot, "jump", &["Space".into()]).unwrap();
        let text = set_keys(&text, Section::OnFoot, "sprint", &["LShift".into()]).unwrap();
        let text = set_setting(&text, "InvertY", "1").unwrap();
        let text = set_keys(&text, Section::Driving, "horn", &["N".into(), "B".into()]).unwrap();
        assert!(text.starts_with("# mine\n[On foot]\nsprint = LShift\nwhatever = 1\njump = Space\n"), "{text}");
        assert!(text.contains("\n[Settings]\nInvertY = 1\n"), "{text}");
        assert!(text.contains("\n[Driving]\nhorn = N\n"), "{text}");
        let c = parse(&text);
        assert_eq!(c.ignored, ["whatever = 1"]);
        assert_eq!(c.setting("InvertY"), Some("1"));
        // F10 writes VODKA settings anywhere; they still count.
        let c = parse(&format!("{text}AimSensitivity = 0.002\n"));
        assert_eq!(c.setting("AimSensitivity"), Some("0.002"));
    }

    #[test]
    fn unknown_keys_can_be_dropped_before_the_engine_reads_them() {
        let text = set_keys(&default_text(), Section::OnFoot, "jump", &["Space".into(), "Banana".into()]).unwrap();
        let mut c = parse(&text);
        assert_eq!(c.retain_keys(|k| canonical_key(k).is_some()), ["Banana"]);
        assert_eq!(c.keys(Section::OnFoot, "jump"), ["Space"]);
    }

    #[test]
    fn default_keys_have_no_interference() {
        assert_eq!(parse(&default_text()).interference(), Vec::new());
    }

    #[test]
    fn a_wheel_key_over_the_horn_is_shadowed() {
        let k = &"N".to_owned();
        let text = set_keys(&default_text(), Section::Driving, "horn", &[k.clone()]).unwrap();
        let wheel = ACTIONS.iter().find(|a| a.section == Section::Wheel).unwrap();
        let text = set_keys(&text, Section::Wheel, wheel.id, &[k.clone()]).unwrap();
        let issues = parse(&text).interference();
        assert!(
            issues.iter().any(|i| i.kind == IssueKind::Shadowed
                && i.actions == vec![(Section::Wheel, wheel.id), (Section::Driving, "horn")]),
            "{issues:?}"
        );
    }

    #[test]
    fn gta_v_s_horn_on_e_over_interact_is_intended() {
        let text = set_keys(&default_text(), Section::Driving, "horn", &["E".to_owned()]).unwrap();
        let issues = parse(&text).interference();
        assert!(!issues.iter().any(|i| i.actions.contains(&(Section::Driving, "horn"))), "{issues:?}");
    }

    #[test]
    fn a_new_clash_shows_and_a_hotkey_is_reserved() {
        let text = set_keys(&default_text(), Section::OnFoot, "jump", &["C".into(), "F6".into()]).unwrap();
        let text = set_keys(&text, Section::OnFoot, "crouch", &["C".into()]).unwrap();
        let issues = parse(&text).interference();
        assert!(issues.iter().any(|i| i.kind == IssueKind::Clash && i.section == Section::OnFoot && i.key == "C"), "{issues:?}");
        assert!(issues.iter().any(|i| i.kind == IssueKind::Reserved && i.key == "F6"), "{issues:?}");
    }

    #[test]
    fn clashes_are_per_situation() {
        let c = Controls::default();
        // Ctrl crouches and dives on foot (one swims, one walks): VODKA's own default.
        assert_eq!(c.clashes(), vec![(Section::OnFoot, "Ctrl".to_owned(), vec!["crouch", "dive"])]);
    }

    /// Players' files name these. Renaming or removing one would silently drop their key,
    /// so this list only ever grows.
    #[test]
    fn action_names_are_never_renamed_or_removed() {
        const KEPT: &[(&str, &[&str])] = &[
            ("foot", &["walk_forward", "walk_back", "walk_left", "walk_right", "sprint", "jump", "crouch", "reload",
                "enter_vehicle", "weapon_wheel", "cover", "aim", "shoot", "focus", "quick_throw", "switch_shoulder",
                "dive", "auto_sprint", "stick_up", "stick_down", "stick_left", "stick_right"]),
            ("driving", &["gas", "brake", "steer_left", "steer_right", "handbrake", "lean_forward", "lean_back", "horn",
                "headlights", "exit_vehicle", "shoot", "aim", "wheel", "vehicle_menu"]),
            ("flying", &["throttle_up", "throttle_down", "yaw_left", "yaw_right", "pitch_down", "pitch_up", "roll_left",
                "roll_right", "fire", "landing_gear", "exit_aircraft", "wheel"]),
            ("menus", &["confirm", "back", "up", "down", "left", "right", "tab_left", "tab_right", "option_x", "option_y",
                "zoom_out", "zoom_in"]),
            ("everywhere", &["pause", "camera", "phone", "quick_nav", "dpad_left", "interact", "look_behind", "confirm",
                "back", "mouse_stick"]),
            ("wheel", &["select", "use_item", "next_panel", "button_a", "button_b", "button_x", "button_y", "dpad_up", "dpad_down",
                "dpad_left", "dpad_right", "item_left", "item_right"]),
            ("shops", &["select", "back", "tab_left", "tab_right", "up", "down", "left", "right", "option_x", "option_y",
                "trigger_left", "trigger_right"]),
        ];
        for (section, ids) in KEPT {
            let section = Section::from_id(section).unwrap();
            for id in *ids {
                assert!(action(section, id).is_some(), "{} / {id} was renamed or removed", section.title());
            }
        }
        let headers: Vec<_> = Section::ALL.iter().map(|s| Section::from_header(s.title())).collect();
        assert_eq!(headers, Section::ALL.map(Some), "section headers still read");
    }

    #[test]
    fn the_map_leaves_the_jump_key_off_its_marker_button() {
        let c = Controls::default();
        let line = |text: &str, name: &str| {
            text.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap().to_owned()
        };
        assert_eq!(line(&c.vodka_text(Section::Menus), "X"), "X = X, Space");
        assert_eq!(line(&c.map_text(), "X"), "X = X");
        // Everything else is the menus' (R still goes back).
        assert_eq!(line(&c.map_text(), "B"), line(&c.vodka_text(Section::Menus), "B"));
        // A Menus key that is the jump key stays.
        let mine = parse("[On foot]\njump = Space\n[Menus & map]\noption_x = Space\n");
        assert_eq!(line(&mine.map_text(), "X"), "X = Space");
    }

    #[test]
    fn the_weapon_wheel_takes_e_for_select_and_keeps_the_on_foot_keys() {
        let c = Controls::default();
        let text = c.vodka_text(Section::Wheel);
        let line = |name: &str| text.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap().to_owned();
        // Shift switches between the weapons and items wheels (RB), so it isn't A here.
        assert_eq!(line("A"), "A = E, Enter");
        assert_eq!(line("LS"), "LS = Ctrl");
        assert!(line("RB").starts_with("RB = Shift"), "{}", line("RB"));
        // Left click steps left (LT), right click right (RT), the other way round from on foot.
        assert_eq!(line("LT"), "LT = Mouse1");
        assert_eq!(line("RT"), "RT = Mouse2");
        assert_eq!(line("LB"), "LB = Tab");
        assert_eq!(line("DpadRight"), "DpadRight = Right", "E is the wheel's here");
        assert_eq!(line("MoveUp"), "MoveUp = W");
        // A file from before the wheel: the new section's E arrives though Everywhere uses E,
        // and the file is never rewritten for it.
        let mine = "[On foot]\nsprint = Shift\n[Everywhere]\ninteract = E, Right\n";
        let c = parse(mine);
        assert_eq!(c.keys(Section::Wheel, "select"), ["E"]);
        assert_eq!(c.keys(Section::Everywhere, "interact"), ["E", "Right"]);
    }

    #[test]
    fn shops_take_e_to_select_arrows_for_the_tabs_a_d_to_move_and_keep_r_for_back() {
        let c = Controls::default();
        let text = c.vodka_text(Section::Shops);
        let line = |name: &str| text.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap().to_owned();
        assert!(line("A").starts_with("A = E"), "{}", line("A"));
        assert_eq!(line("LB"), "LB = Left", "the On foot LB keys (Tab) stop switching tabs");
        assert_eq!(line("RB"), "RB = Right", "the On foot RB key (cover) stops switching tabs");
        assert!(line("DpadLeft").starts_with("DpadLeft = A"), "{}", line("DpadLeft"));
        assert!(line("DpadRight").starts_with("DpadRight = D"), "{}", line("DpadRight"));
        assert!(!line("DpadLeft").contains("Left,") && !line("DpadLeft").ends_with("Left"), "{}", line("DpadLeft"));
        assert!(line("DpadUp").starts_with("DpadUp = W"), "{}", line("DpadUp"));
        assert!(line("DpadDown").starts_with("DpadDown = S"), "{}", line("DpadDown"));
        assert!(line("B").contains('R'), "the On foot reload key still backs out: {}", line("B"));
        assert!(line("B").contains("Esc"), "Esc backs out of a shop rather than pausing: {}", line("B"));
        assert!(!line("DpadRight").contains('E'), "E selects here: {}", line("DpadRight"));
        for stick in ["MoveUp", "MoveDown", "MoveLeft", "MoveRight"] {
            let l = line(stick);
            assert!(!l.contains(" W") && !l.contains(" A") && !l.contains(" S") && !l.contains(" D"), "{l}");
        }
        // A file from before the section: its keys arrive, minding only its own section,
        // and the file is never rewritten for it.
        let mine = "[On foot]\nsprint = Shift\nreload = R\n[Menus & map]\nconfirm = Enter\n[Everywhere]\ninteract = E, Right\n";
        let c = parse(mine);
        assert_eq!(c.keys(Section::Shops, "select"), ["E", "Enter"]);
        assert_eq!(c.keys(Section::Shops, "tab_left"), ["Left"]);
        assert_eq!(c.keys(Section::Menus, "confirm"), ["Enter"], "your Menus keys stay yours");
        assert_eq!(Section::from_header("Shops & wardrobe"), Some(Section::Shops));
        // With no shop tab keys, the On foot LB / RB keys switch tabs again.
        let c = parse("[Shops & wardrobe]\ntab_left = none\ntab_right = none\n");
        let text = c.vodka_text(Section::Shops);
        let lb = text.lines().find(|l| l.starts_with("LB = ")).unwrap();
        assert!(lb != "LB = none", "{lb}");
    }

    #[test]
    fn a_menus_key_on_e_selects_instead_of_interacting() {
        let c = parse(&set_keys(&default_text(), Section::Menus, "confirm", &["Enter".into(), "E".into()]).unwrap());
        let text = c.vodka_text(Section::Menus);
        let line = |name: &str| text.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap().to_owned();
        assert!(line("A").contains('E'), "{}", line("A"));
        assert!(!line("DpadRight").contains('E'), "E selects in menus, not Interact: {}", line("DpadRight"));
    }

    #[test]
    fn your_keys_survive_and_a_new_action_never_takes_a_key_you_use() {
        // A file from before `horn` existed, with G given to the headlights.
        let mine = "[Driving]\nheadlights = E\ngas = Up\n[On foot]\nsprint = Mouse4\n";
        let c = parse(mine);
        assert_eq!(c.keys(Section::Driving, "gas"), ["Up"]);
        assert_eq!(c.keys(Section::OnFoot, "sprint"), ["Mouse4"]);
        assert!(c.keys(Section::Driving, "horn").is_empty(), "E is yours, so the new horn waits for a key");
        // Defaults that are still free arrive as usual.
        assert_eq!(c.keys(Section::Driving, "handbrake"), ["Space"]);
        // An Everywhere key in use blocks it in every situation, and the other way round.
        let c = parse("[Everywhere]\npause = H\n");
        assert!(c.keys(Section::Driving, "headlights").is_empty());
        // Editing one row rewrites only that row.
        let edited = set_keys(mine, Section::Driving, "gas", &["W".into()]).unwrap();
        assert_eq!(edited, "[Driving]\nheadlights = E\ngas = W\n[On foot]\nsprint = Mouse4\n");
    }

    #[test]
    fn look_behind_may_share_lean_backs_key_and_mouse_flying_stays_out_of_vodkas_text() {
        let text = set_keys(&default_text(), Section::Driving, "look_behind", &["Ctrl".into()]).unwrap();
        let text = set_setting(&text, "mouseflight", "1").unwrap();
        let c = parse(&text);
        assert_eq!(c.interference(), Vec::new());
        assert_eq!(c.setting("MouseFlight"), Some("1"));
        assert_eq!(line(&c.vodka_text(Section::Driving), "RS"), "Ctrl, C");
        for t in [c.vodka_text(Section::Flying), c.wheel_over_text(Section::Flying)] {
            assert!(!t.contains("MouseFlight") && !t.contains("FreeLook"));
        }
    }

    #[test]
    fn a_vodka_bindings_file_is_not_a_hotwire_file() {
        assert!(!is_hotwire("A = Shift\n[Something]\n"));
        assert!(is_hotwire("[menus & map]\n"));
    }
}
