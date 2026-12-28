// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Keyboard and mouse keys of their own for walking, cars, bikes, boats and
//! aircraft, kept as presets.
//!
//! The port reads its keys from one file, `bindings.ini`, and reads it again
//! whenever it changes. So nothing is hooked and no key is faked: when the
//! player gets into a car, the car's keys are written there. What a key did
//! before is gone by itself, and the game's own button prompts follow.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use super::{padmap, runtime::{self, Port}, store};

/// What the player is doing. `Always` holds what works everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    Foot,
    Car,
    Bike,
    Boat,
    Air,
    Always,
}

pub const MODES: [Mode; 6] = [Mode::Foot, Mode::Car, Mode::Bike, Mode::Boat, Mode::Air, Mode::Always];

impl Mode {
    pub fn label(self) -> &'static str {
        ["On foot", "Car", "Bike", "Boat", "Aircraft", "Menus"][self as usize]
    }
    fn section(self) -> &'static str {
        ["foot", "car", "bike", "boat", "aircraft", "always"][self as usize]
    }
}

/// One thing a key can do in a mode. `entry` is the port's name for it, or
/// one of ours that `compile` spells out.
#[derive(Debug, PartialEq)]
pub struct Action {
    pub entry: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub default: &'static [&'static str],
    /// Takes one key only.
    pub single: bool,
    /// Playing without it is a problem: a missing key is warned about.
    pub needed: bool,
    /// The key helper names it.
    pub shown: bool,
}

const fn a(entry: &'static str, label: &'static str, help: &'static str, default: &'static [&'static str]) -> Action {
    Action { entry, label, help, default, single: false, needed: true, shown: false }
}
impl Action {
    const fn one(mut self) -> Action {
        self.single = true;
        self
    }
    const fn spare(mut self) -> Action {
        self.needed = false;
        self
    }
    const fn show(mut self) -> Action {
        self.shown = true;
        self
    }
}

const FOOT: &[Action] = &[
    a("MoveUp", "Walk forward", "", &["W"]),
    a("MoveDown", "Walk back", "", &["S"]),
    a("MoveLeft", "Walk left", "", &["A"]),
    a("MoveRight", "Walk right", "", &["D"]),
    a("A", "Sprint", "Tap or hold to run, swim faster.", &["Shift"]).show(),
    a("X", "Jump", "Also climbs, and hits when unarmed.", &["Space", "X"]).show(),
    a("LS", "Crouch", "", &["Ctrl"]).show(),
    a("RB", "Take cover", "", &["Q", "Mouse5"]).show(),
    a("LT", "Aim", "", &["Mouse2"]),
    a("RT", "Shoot", "", &["Mouse1"]),
    a("B", "Reload", "", &["R"]).show(),
    a("LB", "Weapon wheel", "Hold it to pick a weapon.", &["Tab"]).show(),
    a("Y", "Enter vehicle", "", &["F"]).show(),
    a("DpadRight", "Interact", "Talks, picks up and answers prompts.", &["E"]).show(),
    a("QuickThrow", "Quick throw", "Throws a grenade while aiming, or sets off explosives.", &["G"]).one().spare().show(),
    a("SwitchShoulder", "Swap shoulder", "Moves the camera to the other shoulder while aiming.", &["X"]).one().spare(),
    a("RS", "Look behind", "", &["C", "Mouse3"]).spare().show(),
    a("Focus", "Special ability", "", &["CapsLock", "Mouse4"]).spare().show(),
    a("Dive", "Dive", "Goes under while swimming.", &["Ctrl"]).one().spare(),
    a("Walk", "Slow walk", "Hold it to walk slowly. It has no key unless you give it one.", &[]).one().spare(),
];

const GAS: Action = a("MoveUp", "Accelerate", "", &["W"]).show();
const BRAKE: Action = a("MoveDown", "Brake and reverse", "", &["S"]).show();
const LEFT: Action = a("MoveLeft", "Steer left", "", &["A"]);
const RIGHT: Action = a("MoveRight", "Steer right", "", &["D"]);
const CAR_AIM: Action = a("VehicleAim", "Aim", "Aims out of the window without braking.", &["Mouse2"]).one().show();
/// Ours: the port takes a mouse button and a key for this in two places.
const CAR_SHOOT: Action = a("Shoot", "Shoot", "", &["Mouse1", "Q"]).show();
const HORN: Action = a("Horn", "Horn", "", &["N"]).one().spare().show();
/// The game has both on one button: it is the horn until the gas is held.
const CAR_HORN: Action = a("Horn", "Horn, nitro with gas", "Sounds the horn. In a vehicle with nitrous, hold the gas and this key for a boost.", &["N"]).one().spare().show();
const NITRO: Action = a("LS", "Nitro", "A key of its own for nitrous: hold it together with the gas. Without the gas, or without nitrous, it is the horn.", &[]).spare().show();
const LIGHTS: Action = a("Headlights", "Headlights", "", &["H"]).one().spare().show();
const OUT: Action = a("Y", "Get out", "", &["F"]).show();
const BEHIND: Action = a("RS", "Look behind", "", &["C", "Mouse3"]).spare().show();
const CAR_WHEEL: Action = a("LB", "Weapon wheel", "Hold it to pick a weapon.", &["Tab"]).spare().show();
const CAR_NEXT: Action = a("X", "Change weapon", "Switches the weapon you shoot out of the window with. On a cinematic camera it starts auto drive.", &["X"]).spare().show();
const CAR_ACT: Action = a("DpadRight", "Interact", "Answers prompts.", &["E"]).spare();
const CAR_B: Action = a("B", "Cancel", "What the B or Circle button does.", &["R"]).spare();

const CAR: &[Action] = &[
    GAS, BRAKE, LEFT, RIGHT,
    a("Handbrake", "Handbrake", "", &["Space"]).one().show(),
    CAR_AIM, CAR_SHOOT, CAR_HORN, NITRO, LIGHTS, OUT, BEHIND, CAR_WHEEL, CAR_NEXT, CAR_ACT, CAR_B,
];
const BIKE: &[Action] = &[
    GAS, BRAKE, LEFT, RIGHT,
    a("Handbrake", "Handbrake", "", &["Space"]).one().show(),
    CAR_AIM, CAR_SHOOT, CAR_HORN, NITRO, LIGHTS, a("Y", "Get off", "", &["F"]).show(), BEHIND, CAR_WHEEL, CAR_NEXT, CAR_ACT, CAR_B,
];
const BOAT: &[Action] = &[
    GAS, a("MoveDown", "Reverse", "", &["S"]).show(), LEFT, RIGHT,
    a("X", "Jump", "Hops a jet ski or a light boat over the waves.", &["Space", "X"]).spare().show(),
    CAR_AIM, CAR_SHOOT, HORN, LIGHTS, a("Y", "Leave the boat", "", &["F"]).show(), BEHIND, CAR_WHEEL, CAR_ACT, CAR_B,
];
const AIR: &[Action] = &[
    a("MoveUp", "Throttle up", "", &["W"]).show(),
    a("MoveDown", "Throttle down", "", &["S"]).show(),
    a("MoveLeft", "Roll left", "", &["A"]).show(),
    a("MoveRight", "Roll right", "", &["D"]).show(),
    a("AircraftPitchForward", "Nose down", "", &["Shift"]).one().show(),
    a("AircraftPitchBack", "Nose up", "", &["Ctrl"]).one().show(),
    a("AircraftYawLeft", "Turn left", "", &["Q"]).one().show(),
    a("AircraftYawRight", "Turn right", "", &["E"]).one().show(),
    a("RB", "Fire", "In aircraft that have weapons.", &["Space"]).spare().show(),
    a("AircraftGear", "Landing gear", "", &["G"]).one().spare().show(),
    a("Y", "Get out", "", &["F"]).show(),
    a("RS", "Look behind", "", &["C", "Mouse3"]).spare().show(),
    a("X", "Change weapon", "", &["X"]).spare().show(),
    CAR_WHEEL, CAR_B,
];
const ALWAYS: &[Action] = &[
    a("Menu", "Pause menu", "", &["Esc"]),
    a("View", "Map", "", &["V"]),
    a("Confirm", "Confirm", "The A or Cross button in menus.", &["Enter"]),
    a("Cancel", "Go back", "The B or Circle button in menus.", &["Backspace"]),
    a("DpadUp", "Phone, menu up", "", &["Up"]),
    a("DpadDown", "Quick menu, menu down", "Hold it for quick navigation.", &["Down"]),
    a("PadLeft", "Menu left", "", &["Left"]),
    a("PadRight", "Menu right", "", &["Right"]),
    a("RightStickMouse", "Mouse as right stick", "Hold it in minigames that want you to turn a stick, such as lockpicking.", &["Alt"]).one().spare(),
    a("LookUp", "Right stick up", "For minigames.", &["I"]).spare(),
    a("LookDown", "Right stick down", "For minigames.", &["K"]).spare(),
    a("LookLeft", "Right stick left", "For minigames.", &["J"]).spare(),
    a("LookRight", "Right stick right", "For minigames.", &["L"]).spare(),
];

pub fn actions(mode: Mode) -> &'static [Action] {
    [FOOT, CAR, BIKE, BOAT, AIR, ALWAYS][mode as usize]
}

/// One line of a mode's list: an action and the mode its keys belong to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub mode: Mode,
    pub action: &'static Action,
    pub label: &'static str,
}

/// Everything a key does in `mode`: its own actions, then the ones that are
/// the same everywhere, under the name they go by here.
pub fn lines(mode: Mode) -> Vec<Line> {
    let mut out: Vec<Line> = actions(mode).iter().map(|a| Line { mode, action: a, label: a.label }).collect();
    let shared: &[(&str, &str)] = match mode {
        Mode::Always => &[],
        Mode::Foot => &[("DpadUp", "Phone"), ("View", "Map"), ("DpadDown", "Quick menu"), ("PadLeft", "Player menu"), ("Menu", "Pause menu")],
        _ => &[("DpadUp", "Phone"), ("PadLeft", "Radio and vehicle menu"), ("View", "Map"), ("DpadDown", "Quick menu"), ("Menu", "Pause menu")],
    };
    out.extend(shared.iter().filter_map(|(e, label)| Some(Line { mode: Mode::Always, action: ALWAYS.iter().find(|a| a.entry == *e)?, label })));
    out
}

/// The port's own keys, line by line in its order: what every reset leads
/// back to, whatever this file calls things.
pub const VODKA: [(&str, &str); 42] = [
    ("Headlights", "H"), ("QuickThrow", "G"), ("SwitchShoulder", "X"), ("Dive", "Ctrl"), ("VehicleAim", "Mouse2"),
    ("Horn", "N"), ("Handbrake", "Space"), ("AircraftYawLeft", "Q"), ("AircraftYawRight", "E"),
    ("AircraftPitchForward", "Shift"), ("AircraftPitchBack", "Ctrl"), ("AircraftRollLeft", "none"),
    ("AircraftRollRight", "none"), ("AircraftFire", "none"), ("AircraftGear", "G"), ("Focus", "CapsLock, Mouse4"),
    ("RightStickMouse", "Alt"), ("MoveUp", "W"), ("MoveDown", "S"), ("MoveLeft", "A"), ("MoveRight", "D"),
    ("Sprint", "none"), ("RT", "Mouse1"), ("LT", "Mouse2"), ("A", "Shift, Enter"), ("B", "R, Backspace"),
    ("X", "Space, X"), ("Y", "F"), ("LB", "Tab"), ("RB", "Q, Mouse5"), ("LS", "Ctrl"), ("RS", "C, Mouse3"),
    ("Menu", "Esc"), ("View", "V"), ("DpadUp", "Up"), ("DpadDown", "Down"), ("DpadLeft", "Left"),
    ("DpadRight", "E, Right"), ("LookUp", "I"), ("LookDown", "K"), ("LookLeft", "J"), ("LookRight", "L"),
];

/// Every key there is, by the port's own names.
const NAMES: [(u8, &str, &str); 73] = [
    (0x01, "Mouse1", "Left click"), (0x02, "Mouse2", "Right click"), (0x04, "Mouse3", "Middle click"),
    (0x05, "Mouse4", "Mouse 4"), (0x06, "Mouse5", "Mouse 5"), (0x0E, "WheelUp", "Wheel up"), (0x0F, "WheelDown", "Wheel down"),
    (0x08, "Backspace", "Backspace"), (0x09, "Tab", "Tab"), (0x0D, "Enter", "Enter"), (0x10, "Shift", "Shift"),
    (0xA0, "LShift", "Left Shift"), (0xA1, "RShift", "Right Shift"), (0x11, "Ctrl", "Ctrl"), (0xA2, "LCtrl", "Left Ctrl"),
    (0xA3, "RCtrl", "Right Ctrl"), (0x12, "Alt", "Alt"), (0xA4, "LAlt", "Left Alt"), (0xA5, "RAlt", "Right Alt"),
    (0x14, "CapsLock", "Caps"), (0x1B, "Esc", "Esc"), (0x20, "Space", "Space"), (0x21, "PageUp", "Page Up"),
    (0x22, "PageDown", "Page Down"), (0x23, "End", "End"), (0x24, "Home", "Home"), (0x25, "Left", "\u{2190}"),
    (0x26, "Up", "\u{2191}"), (0x27, "Right", "\u{2192}"), (0x28, "Down", "\u{2193}"), (0x2D, "Insert", "Insert"),
    (0x2E, "Delete", "Delete"), (0x60, "Num0", "Num 0"), (0x61, "Num1", "Num 1"), (0x62, "Num2", "Num 2"),
    (0x63, "Num3", "Num 3"), (0x64, "Num4", "Num 4"), (0x65, "Num5", "Num 5"), (0x66, "Num6", "Num 6"),
    (0x67, "Num7", "Num 7"), (0x68, "Num8", "Num 8"), (0x69, "Num9", "Num 9"), (0x6A, "0x6A", "Num *"),
    (0x6B, "0x6B", "Num +"), (0x6D, "0x6D", "Num -"), (0x6E, "0x6E", "Num ."), (0x6F, "0x6F", "Num /"),
    (0x70, "F1", "F1"), (0x71, "F2", "F2"), (0x72, "F3", "F3"), (0x73, "F4", "F4"), (0x74, "F5", "F5"),
    (0x75, "F6", "F6"), (0x76, "F7", "F7"), (0x77, "F8", "F8"), (0x78, "F9", "F9"), (0x79, "F10", "F10"),
    (0x7A, "F11", "F11"), (0x7B, "F12", "F12"), (0xBA, "Semicolon", ";"), (0xBB, "Equals", "="), (0xBC, "Comma", ","),
    (0xBD, "Minus", "-"), (0xBE, "Period", "."), (0xBF, "Slash", "/"), (0xC0, "Grave", "`"), (0xDB, "LBracket", "["),
    (0xDC, "Backslash", "\\"), (0xDD, "RBracket", "]"), (0xDE, "Quote", "'"), (0xE2, "0xE2", "< >"),
    (0x5B, "0x5B", "Windows"), (0x5D, "0x5D", "Menu key"),
];

const DIGITS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The name the port's file uses for `vk`.
pub fn name(vk: u8) -> &'static str {
    if let Some(i) = DIGITS.bytes().position(|b| b == vk) {
        return &DIGITS[i..=i];
    }
    NAMES.iter().find(|k| k.0 == vk).map_or("", |k| k.1)
}

/// How `vk` is shown.
pub fn shown(vk: u8) -> &'static str {
    NAMES.iter().find(|k| k.0 == vk).map_or(name(vk), |k| k.2)
}

/// The port reads some keys under several names; so does this.
fn vk_of(name: &str) -> Option<u8> {
    let up = name.trim().to_ascii_uppercase();
    if up.len() == 1 && DIGITS.contains(&up) {
        return Some(up.as_bytes()[0]);
    }
    if let Some(hex) = up.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16).ok().filter(|v| *v > 0 && *v < 255 && !hex.starts_with('+'));
    }
    let same = match up.as_str() {
        "LMB" | "LEFTMOUSE" => "MOUSE1",
        "RMB" | "RIGHTMOUSE" => "MOUSE2",
        "MMB" => "MOUSE3",
        "MB4" | "XBUTTON1" => "MOUSE4",
        "MB5" | "XBUTTON2" => "MOUSE5",
        "BKSP" | "BACK" => "BACKSPACE",
        "RETURN" => "ENTER",
        "CONTROL" => "CTRL",
        "CAPS" => "CAPSLOCK",
        "ESCAPE" => "ESC",
        "SPACEBAR" => "SPACE",
        "PGUP" => "PAGEUP",
        "PGDN" => "PAGEDOWN",
        "INS" => "INSERT",
        "DEL" => "DELETE",
        "PLUS" => "EQUALS",
        "DOT" => "PERIOD",
        "TILDE" => "GRAVE",
        "APOSTROPHE" => "QUOTE",
        "MENU" => "ALT",
        s => s,
    };
    let same = same.replace("NUMPAD", "NUM");
    NAMES.iter().find(|k| k.1.eq_ignore_ascii_case(&same)).map(|k| k.0)
}

fn list(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for vk in text.split(',').filter_map(vk_of) {
        if !out.contains(&vk) {
            out.push(vk);
        }
    }
    out
}

fn spell(keys: &[u8]) -> String {
    let s = keys.iter().map(|k| name(*k)).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
    if s.is_empty() { "none".into() } else { s }
}

/// Left and right Shift are both Shift, and so on.
fn same_key(a: u8, b: u8) -> bool {
    let wide = |k: u8| match k {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        k => k,
    };
    a == b || (wide(a) == wide(b) && (a == wide(a) || b == wide(b)))
}

pub fn is_mouse(vk: u8) -> bool {
    matches!(vk, 1 | 2 | 4..=6)
}

/// A set of keys for every mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    keys: BTreeMap<(Mode, &'static str), Vec<u8>>,
    /// The controller's buttons, for every mode but the menus.
    pub pads: padmap::Maps,
}

/// A mode's section for the controller; older versions pass it by.
const PAD_SECTION: &str = "controller ";

/// The one that is always there and cannot be changed.
pub const STOCK: &str = "Vodka default";

pub fn preset_label(name: &str) -> &str {
    if name != STOCK { return name; }
    match runtime::current() {
        Port::Legacy => name,
        Port::Tequila => "Default",
        _ => "Launcher controls",
    }
}

/// Two actions that may share a key: the port keeps them apart itself.
fn may_share(a: &str, b: &str) -> bool {
    [("LS", "Dive"), ("X", "SwitchShoulder")].iter().any(|p| *p == (a, b) || *p == (b, a))
}

/// What is wrong with a preset, for the player to see.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Missing(Mode, &'static Action),
    Twice(Mode, u8, &'static Action, &'static Action),
}

impl Trouble {
    pub fn mode(&self) -> Mode {
        match self {
            Trouble::Missing(m, _) | Trouble::Twice(m, ..) => *m,
        }
    }
    pub fn say(&self) -> String {
        match self {
            Trouble::Missing(_, a) => format!("{} has no key", a.label),
            Trouble::Twice(_, k, a, b) => format!("{} does both {} and {}", shown(*k), a.label, b.label),
        }
    }
}

impl Preset {
    // The two launchers keep graphics, add-ons and control settings in one
    // TOML document. Import just the bindings for the key helper.
    fn launcher_bindings(&mut self, text: &str) {
        let Ok(doc) = text.parse::<toml::Table>() else { return };
        let Some(bindings) = doc.get("controls").and_then(|t| t.get("bindings")) else { return };
        for (&(mode, entry), keys) in &mut self.keys {
            let name = match (mode, entry) {
                (Mode::Air, "MoveUp") => "flight_throttle_up",
                (Mode::Air, "MoveDown") => "flight_throttle_down",
                (Mode::Air, "RB") => "flight_fire",
                (Mode::Foot, "B") => "reload",
                (Mode::Foot, "LS") => "crouch",
                (Mode::Foot | Mode::Boat, "X") => "jump",
                (_, "MoveUp") => "move_up", (_, "MoveDown") => "move_down",
                (_, "MoveLeft") => "move_left", (_, "MoveRight") => "move_right",
                (_, "A") => "sprint", (_, "RB") => "cover", (_, "RS") => "look_behind",
                (_, "LB") => "weapon_wheel", (_, "Y") => "enter_vehicle",
                (_, "RT" | "Shoot") => "shoot_key", (_, "LT" | "VehicleAim") => "aim_key",
                (_, "AircraftPitchForward") => "flight_pitch_down", (_, "AircraftPitchBack") => "flight_pitch_up",
                (_, "AircraftYawLeft") => "flight_yaw_left", (_, "AircraftYawRight") => "flight_yaw_right",
                (_, "AircraftGear") => "flight_gear", (_, "Headlights") => "headlights",
                (_, "Horn") => "horn", (_, "Handbrake") => "handbrake", (_, "Focus") => "focus",
                (_, "Menu") => "menu", (_, "View") => "view", (_, "RightStickMouse") => "right_stick_mouse",
                (_, "DpadRight") => "interact", (_, "PadRight") => "dpad_right", (_, "PadLeft") => "dpad_left",
                (_, "DpadUp") => "dpad_up", (_, "DpadDown") => "dpad_down",
                (_, "Confirm") => "confirm", (_, "Cancel") => "cancel",
                _ => continue,
            };
            if let Some(value) = bindings.get(name).and_then(toml::Value::as_str) {
                *keys = list(value);
            }
        }
    }

    pub fn stock() -> Preset {
        let mut keys = BTreeMap::new();
        for m in MODES {
            for a in actions(m) {
                keys.insert((m, a.entry), a.default.iter().filter_map(|k| vk_of(k)).collect());
            }
        }
        Preset { name: STOCK.into(), keys, pads: Default::default() }
    }

    pub fn is_stock(&self) -> bool {
        self.name == STOCK
    }

    pub fn keys(&self, mode: Mode, entry: &str) -> &[u8] {
        self.keys.iter().find(|(k, _)| k.0 == mode && k.1 == entry).map_or(&[], |(_, v)| v)
    }

    fn has(mode: Mode, entry: &str) -> bool {
        actions(mode).iter().any(|a| a.entry == entry)
    }

    /// The actions `vk` has in `mode`, with the ones that work everywhere.
    pub fn uses(&self, mode: Mode, vk: u8) -> Vec<(Mode, &'static Action)> {
        let modes: &[Mode] = if mode == Mode::Always { &MODES } else { &[mode, Mode::Always] };
        modes
            .iter()
            .flat_map(|m| actions(*m).iter().map(move |a| (*m, a)))
            .filter(|(m, a)| self.keys(*m, a.entry).iter().any(|k| same_key(*k, vk)))
            .collect()
    }

    /// Whether `vk` may be given to `action`, or why not.
    pub fn refuses(mode: Mode, action: &Action, vk: u8) -> Option<String> {
        let what = shown(vk);
        match vk {
            0x73 | 0x2D => return Some(format!("{what} opens ViceDeck.")),
            0x74..=0x77 | 0x79 | 0xDB | 0xDD => return Some(format!("{what} is reserved by the runtime.")),
            0x78 | 0x7A if super::tequila::current().is_some() => return Some(format!("{what} is reserved by Tequila.")),
            0x5B | 0x5C => return Some("Windows keeps that key for itself.".into()),
            _ if name(vk).is_empty() => return Some("The runtime does not recognize that key.".into()),
            _ => {}
        }
        if vk == 0x1B && action.entry != "Menu" {
            return Some("Esc stays the pause menu, so you can always get there.".into());
        }
        if matches!(vk, 0x0E | 0x0F) && action.single {
            return Some(format!("The mouse wheel does not work for {}.", action.label));
        }
        let wheels = matches!(mode, Mode::Car | Mode::Bike | Mode::Boat);
        if wheels && matches!(vk, 0x10 | 0x11 | 0xA0..=0xA3) && !matches!(action.entry, "Horn" | "Handbrake") {
            return Some("Shift and Ctrl lean you forward and back here. Only the horn and handbrake can use them.".into());
        }
        // The port tells the two kinds apart by what is pressed.
        if wheels && action.entry.starts_with("Move") && is_mouse(vk) {
            return Some(format!("A mouse button cannot do {}.", action.label));
        }
        None
    }

    /// Gives `action` the key `vk` in place `slot`. Whatever had the key
    /// before loses it: those are the answer.
    pub fn give(&mut self, mode: Mode, action: &'static Action, slot: usize, vk: u8) -> Vec<(Mode, &'static Action)> {
        let lost: Vec<_> = self
            .uses(mode, vk)
            .into_iter()
            .filter(|(m, a)| !(*m == mode && a.entry == action.entry) && !(*m == mode && may_share(a.entry, action.entry)))
            .collect();
        for (m, a) in &lost {
            if let Some(k) = self.keys.get_mut(&(*m, a.entry)) {
                k.retain(|k| !same_key(*k, vk));
            }
        }
        let keys = self.keys.entry((mode, action.entry)).or_default();
        let old = keys.get(slot).copied();
        keys.retain(|k| !same_key(*k, vk) && Some(*k) != old);
        if action.single {
            keys.clear();
        }
        keys.insert(slot.min(keys.len()), vk);
        lost
    }

    pub fn clear(&mut self, mode: Mode, entry: &str, slot: usize) {
        if let Some((_, k)) = self.keys.iter_mut().find(|(k, _)| k.0 == mode && k.1 == entry)
            && slot < k.len()
        {
            k.remove(slot);
        }
    }

    /// `mode` as the port has it.
    pub fn reset(&mut self, mode: Mode) {
        for a in actions(mode) {
            self.keys.insert((mode, a.entry), a.default.iter().filter_map(|k| vk_of(k)).collect());
        }
    }

    pub fn troubles(&self) -> Vec<Trouble> {
        let mut out = Vec::new();
        for m in MODES {
            let all = actions(m);
            for a in all.iter().filter(|a| a.needed && self.keys(m, a.entry).is_empty()) {
                out.push(Trouble::Missing(m, a));
            }
            for (i, x) in all.iter().enumerate() {
                for &k in self.keys(m, x.entry) {
                    let rest = all[i + 1..].iter().chain(if m == Mode::Always { &[] } else { ALWAYS });
                    for y in rest.filter(|y| !may_share(x.entry, y.entry)) {
                        if self.keys(m, y.entry).iter().chain(if m == Mode::Always { &[] } else { self.keys(Mode::Always, y.entry) }).any(|v| same_key(*v, k)) {
                            out.push(Trouble::Twice(m, k, x, y));
                        }
                    }
                }
            }
        }
        out
    }

    pub fn write(&self) -> String {
        let mut s = String::from("# ViceDeck keys. One section for each thing you do.\r\n");
        for m in MODES {
            s += &format!("\r\n[{}]\r\n", m.section());
            for a in actions(m) {
                s += &format!("{} = {}\r\n", a.entry, spell(self.keys(m, a.entry)));
            }
        }
        for (m, map) in MODES.iter().zip(&self.pads).filter(|(_, p)| !p.plain()) {
            s += &format!("\r\n[{}{}]\r\n{}", PAD_SECTION, m.section(), map.write());
        }
        s
    }

    /// Reads a preset; what it leaves out or misspells is as in the port.
    pub fn read(name: &str, text: &str) -> Preset {
        let mut p = Preset { name: name.into(), ..Preset::stock() };
        let mut mode = None;
        let mut pad: Option<usize> = None;
        for line in text.trim_start_matches('\u{FEFF}').lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let s = s.trim().to_ascii_lowercase();
                let of = |s: &str| MODES.into_iter().find(|m| m.section() == s.trim());
                pad = s.strip_prefix(PAD_SECTION).and_then(of).map(|m| m as usize).filter(|m| *m < padmap::MODES);
                mode = of(&s);
                continue;
            }
            if let (Some(m), Some((button, press))) = (pad, line.split_once('=')) {
                p.pads[m].read(button, press);
                continue;
            }
            let (Some(m), Some((entry, keys))) = (mode, line.split_once('=')) else { continue };
            let Some(a) = actions(m).iter().find(|a| a.entry.eq_ignore_ascii_case(entry.trim())) else { continue };
            let mut keys = list(keys);
            keys.retain(|k| Preset::refuses(m, a, *k).is_none());
            keys.truncate(if a.single { 1 } else { SLOTS });
            p.keys.insert((m, a.entry), keys);
        }
        p
    }

    /// The keys the port's own file holds, spread over the modes.
    pub fn from_port(name: &str, file: &str) -> Preset {
        let mut p = Preset { name: name.into(), ..Preset::stock() };
        let lines = lines_of(file);
        let of = |entry: &str| -> Option<Vec<u8>> { lines.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(entry)).map(|(_, v)| list(v)) };
        let menu = |k: &u8| matches!(*k, 0x0D | 0x08 | 0x25 | 0x27);
        for m in MODES {
            for a in actions(m) {
                let keys = match a.entry {
                    "Shoot" => of("RT").map(|mut k| {
                        k.extend(of("RB").unwrap_or_default());
                        k
                    }),
                    "Confirm" => of("A").map(|k| k.into_iter().filter(menu).collect()),
                    "Cancel" => of("B").map(|k| k.into_iter().filter(menu).collect()),
                    "PadLeft" => of("DpadLeft"),
                    // Empty is how the file is in the air, not a wish.
                    "RT" | "LT" => of(a.entry).filter(|k| !k.is_empty()),
                    "PadRight" => of("DpadRight").map(|k| k.into_iter().filter(menu).collect()),
                    // In the air the keys that turn are not for firing.
                    "RB" if m == Mode::Air => None,
                    "X" if matches!(m, Mode::Car | Mode::Bike | Mode::Air) => of("X").map(|k| k.into_iter().filter(|k| *k != 0x20).collect()),
                    e => of(e).map(|k| k.into_iter().filter(|k| !(matches!(e, "A" | "B" | "DpadRight") && menu(k))).collect()),
                };
                if let Some(mut keys) = keys {
                    keys.retain(|k| Preset::refuses(m, a, *k).is_none());
                    keys.truncate(if a.single { 1 } else { SLOTS });
                    p.keys.insert((m, a.entry), keys);
                }
            }
        }
        p
    }

    /// The port's own lines for `mode`. A mode left as the port has it is
    /// given the port's lines word for word, but for the mouse in the air: the
    /// port has it work the throttle beside the keys that do, and there it
    /// fires what ViceDeck's own aircraft carry.
    pub fn compile(&self, mode: Mode) -> Vec<(&'static str, String)> {
        let stock = Preset::stock();
        let same = |m: Mode| actions(m).iter().all(|a| self.keys(m, a.entry) == stock.keys(m, a.entry));
        // Without both of these keys the port takes the throttle's own keys
        // for the nose, and only the triggers are the throttle.
        let throttled = mode == Mode::Air && ["MoveUp", "MoveDown", "AircraftPitchForward", "AircraftPitchBack"].iter().all(|e| !self.keys(mode, e).is_empty());
        let trigger = |entry: &str| throttled && matches!(entry, "RT" | "LT");
        if same(mode) && same(Mode::Always) {
            return VODKA.iter().map(|(k, v)| (*k, if trigger(k) { "none" } else { v }.to_owned())).collect();
        }
        let acts = actions(mode);
        let k = |e: &str| self.keys(mode, e).to_vec();
        let every = |e: &str| self.keys(Mode::Always, e).to_vec();
        // Every key that means something here: a line the player does not
        // see keeps the port's keys, but never one of these.
        let taken: Vec<u8> = acts.iter().flat_map(|a| k(a.entry)).chain(ALWAYS.iter().flat_map(|a| every(a.entry))).collect();
        let wheels = matches!(mode, Mode::Car | Mode::Bike | Mode::Boat);
        let mut out = Vec::with_capacity(VODKA.len() + 1);
        for (entry, stock) in VODKA {
            let mut keys = if trigger(entry) {
                Vec::new()
            } else if acts.iter().any(|a| a.entry == entry) {
                k(entry)
            } else if ALWAYS.iter().any(|a| a.entry == entry) {
                every(entry)
            } else if wheels && entry == "RT" {
                // A mouse button on the trigger shoots; a key there would
                // be the gas.
                k("Shoot").into_iter().filter(|v| is_mouse(*v)).collect()
            } else if wheels && entry == "RB" {
                k("Shoot")
            } else if wheels && entry == "LT" {
                k("VehicleAim").into_iter().filter(|v| is_mouse(*v)).collect()
            } else if entry.starts_with("Aircraft") && Preset::has(Mode::Air, entry) {
                // The port listens to these only at the controls of one, so
                // they are in nobody's way and already there on getting in.
                self.keys(Mode::Air, entry).to_vec()
            } else if matches!(entry, "Horn" | "Handbrake" | "Headlights" | "VehicleAim") {
                // The same; and a passenger, who has walking's keys, aims
                // with the last of them.
                self.keys(Mode::Car, entry).to_vec()
            } else {
                list(stock).into_iter().filter(|v| !taken.iter().any(|t| same_key(*t, *v))).collect()
            };
            keys.extend(match entry {
                "A" => every("Confirm"),
                "B" => every("Cancel"),
                "DpadLeft" => every("PadLeft"),
                "DpadRight" => every("PadRight"),
                _ => Vec::new(),
            });
            let mut once = Vec::new();
            for v in keys {
                if !once.contains(&v) {
                    once.push(v);
                }
            }
            out.push((entry, spell(&once)));
        }
        if mode == Mode::Foot && !k("Walk").is_empty() {
            out.push(("Walk", spell(&k("Walk"))));
        }
        out
    }
}

/// Keys an action can have.
pub const SLOTS: usize = 2;

fn lines_of(file: &str) -> Vec<(String, String)> {
    file.trim_start_matches('\u{FEFF}')
        .lines()
        .filter_map(|l| l.split('#').next()?.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect()
}

/// Whether `file` has the port's own keys.
fn plain(file: &str) -> bool {
    let lines = lines_of(file);
    VODKA.iter().all(|(k, v)| lines.iter().rev().find(|l| l.0.eq_ignore_ascii_case(k)).is_none_or(|l| list(&l.1) == list(v)))
        && !lines.iter().any(|l| l.0.eq_ignore_ascii_case("Walk") && !list(&l.1).is_empty())
}

/// `file` with these keys: every other line of it stays as it is.
pub fn put(file: &str, keys: &[(&str, String)]) -> String {
    let eol = if file.contains("\r\n") { "\r\n" } else { "\n" };
    let mut left: Vec<_> = keys.iter().collect();
    let mut out = Vec::new();
    let mut layout = false;
    for line in file.trim_start_matches('\u{FEFF}').lines() {
        let entry = line.split('#').next().unwrap_or("").split_once('=').map(|l| l.0.trim().to_owned());
        let Some(entry) = entry else {
            out.push(line.to_owned());
            continue;
        };
        layout |= entry.eq_ignore_ascii_case("AutoPadLayout") || entry.eq_ignore_ascii_case("auto_pad_layout");
        if keys.iter().any(|k| k.0.eq_ignore_ascii_case(&entry)) {
            // Its first line is the one that is kept; a second is dropped.
            if let Some(i) = left.iter().position(|k| k.0.eq_ignore_ascii_case(&entry)) {
                let (k, v) = left.remove(i);
                out.push(format!("{k} = {v}"));
            }
        } else if !entry.eq_ignore_ascii_case("Walk") {
            out.push(line.to_owned());
        }
    }
    out.extend(left.into_iter().map(|(k, v)| format!("{k} = {v}")));
    if !layout {
        // Left out, the port guesses it from the keys, which now change.
        out.push(format!("AutoPadLayout = {}", u8::from(plain(file))));
    }
    out.join(eol) + eol
}

// ---- What is in use, and the files. ----

struct Live {
    presets: Vec<Preset>,
    active: String,
    /// What was last written for the port, to notice someone else's change.
    wrote: Option<String>,
    /// The port's file could not be used, and why.
    trouble: Option<String>,
    /// The game can read keys at all: `Enabled` in the port's file.
    off: bool,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);
/// `Mode` as a number; 255 not known yet.
static NOW: AtomicU8 = AtomicU8::new(255);

fn lock() -> MutexGuard<'static, Option<Live>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn folder() -> PathBuf {
    crate::settings::dir().join("keys").join(runtime::current().subdir())
}

fn key_dir(own: &Path, tequila: bool) -> PathBuf {
    let dir = own.join("keys");
    if tequila { dir.join("tequila") } else { dir }
}

/// The port's file as it was before ViceDeck first touched it.
const KEPT: &str = "vodka-original.txt";
/// Where it goes back to when ViceDeck is removed.
const WHERE: &str = "vodka-path.txt";

/// The port looks in these places, in this order.
fn port_file() -> Option<PathBuf> {
    if runtime::current().launcher_keys() {
        return None;
    }
    if let Some(p) = std::env::var_os("LARP_MNK_BINDINGS").filter(|p| !p.is_empty()).map(PathBuf::from) {
        return p.is_file().then_some(p);
    }
    if let Some(t) = super::tequila::current() {
        return t.bindings.is_file().then(|| t.bindings.clone());
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let mut places = Vec::new();
    if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
        places.extend(dir.parent().map(|p| p.join("bindings.ini")));
    }
    places.push(dir.join("bindings.ini"));
    let data = std::env::var_os("LARP_DATA_DIR").or_else(|| std::env::var_os("LOCALAPPDATA"));
    places.extend(data.map(|d| PathBuf::from(d).join("larp").join("bindings.ini")));
    places.into_iter().find(|p| p.is_file())
}

fn swap_in(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("vicedeck-new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path).inspect_err(|_| _ = std::fs::remove_file(&new))
}

/// A name that is also a file's: letters, numbers and a few signs.
pub fn tidy(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric() || " -_()".contains(*c)).take(28).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let bad = ["CON", "PRN", "AUX", "NUL"].iter().any(|b| s.eq_ignore_ascii_case(b))
        || s.len() == 4 && ["COM", "LPT"].iter().any(|b| s.to_ascii_uppercase().starts_with(b));
    if s.is_empty() || bad { "My keys".into() } else { s }
}

fn load() -> Live {
    let mut presets = vec![Preset::stock()];
    if let Ok(dir) = std::fs::read_dir(folder()) {
        let mut found: Vec<_> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
            .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 1 << 16))
            .filter_map(|p| {
                let name = tidy(p.file_stem()?.to_str()?);
                Some(Preset::read(&name, &std::fs::read_to_string(&p).ok()?))
            })
            .filter(|p| !p.is_stock())
            .collect();
        found.sort_by_key(|p| p.name.to_lowercase());
        presets.append(&mut found);
    }
    let prefs = store::get().keys;
    let mut active = match runtime::current() {
        Port::Legacy => prefs.preset,
        Port::Tequila => prefs.tequila_preset,
        Port::Suspect => prefs.suspect_preset,
        Port::Lmb => prefs.lmb_preset,
    };
    if !active.is_empty() && !presets.iter().any(|p| p.name == active) {
        active.clear();
    }
    let mut live = Live { presets, active, wrote: None, trouble: None, off: false };
    if runtime::current().launcher_keys() {
        if live.active.is_empty() { live.active = STOCK.into(); }
        if let Some(text) = runtime::controls_file().and_then(|f| std::fs::read_to_string(f).ok()) {
            for preset in &mut live.presets {
                preset.launcher_bindings(&text);
            }
        }
        live.trouble = Some(LAUNCHER_KEYS.into());
        return live;
    }
    let file = port_file().and_then(|p| std::fs::read_to_string(p).ok());
    match &file {
        None => live.trouble = Some("Cannot find bindings.ini. Check the launcher's key settings.".into()),
        Some(f) => {
            live.off = lines_of(f).iter().rev().find(|l| l.0.eq_ignore_ascii_case("Enabled")).is_some_and(|l| matches!(l.1.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
            // Keys changed in vodka before: they are a preset of their own.
            if live.active.is_empty() {
                if plain(f) {
                    live.active = STOCK.into();
                } else {
                    let name = if super::tequila::current().is_some() { "My Tequila keys" } else { "My vodka keys" };
                    let p = Preset::from_port(name, f);
                    live.active = p.name.clone();
                    if !live.presets.iter().any(|q| q.name == p.name) {
                        live.presets.push(p);
                    }
                }
            }
        }
    }
    if live.active.is_empty() {
        live.active = STOCK.into();
    }
    live
}

fn with<R>(f: impl FnOnce(&mut Live) -> R) -> R {
    let mut lock = lock();
    let live = lock.get_or_insert_with(load);
    let out = f(live);
    // Whatever was done: the pad's door has the buttons of the one in use.
    let plain = Default::default();
    padmap::publish(live.presets.iter().find(|p| p.name == live.active).map_or(&plain, |p| &p.pads));
    out
}

pub fn active() -> Preset {
    with(|l| l.presets.iter().find(|p| p.name == l.active).cloned().unwrap_or_else(Preset::stock))
}

/// The menu was closed: what needs a key and lost it meanwhile is said, before
/// it is missed in the street.
pub fn closed() {
    static KNOWN: Mutex<Option<Vec<String>>> = Mutex::new(None);
    let now: Vec<String> = active()
        .troubles()
        .iter()
        .filter(|t| matches!(t, Trouble::Missing(..)))
        .map(|t| format!("{}: {}", t.mode().label(), t.say()))
        .collect();
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(new) = now.iter().find(|t| !known.as_ref().is_some_and(|k| k.contains(t))) {
        crate::knobs::show_notice(format!("{new}. You can give it one under Keys."));
    }
    *known = Some(now);
}

pub fn names() -> Vec<String> {
    with(|l| l.presets.iter().map(|p| p.name.clone()).collect())
}

/// Why nothing can be changed, or that it would do nothing.
pub const LAUNCHER_KEYS: &str = "Change keyboard bindings in the launcher. Controller presets are editable here.";

pub fn trouble() -> Option<String> {
    with(|l| {
        l.trouble.clone().or_else(|| {
            l.off.then(|| "Keyboard and mouse are switched off. Keys set here work once they are on again.".into())
        })
    })
}

fn free_name(l: &Live, want: &str) -> String {
    let want = tidy(want);
    let used = |n: &str| l.presets.iter().any(|p| p.name.eq_ignore_ascii_case(n));
    if !used(&want) {
        return want;
    }
    (2..).map(|i| format!("{want} {i}")).find(|n| !used(n)).unwrap_or(want)
}

fn save(p: &Preset) -> Result<(), String> {
    let dir = folder();
    std::fs::create_dir_all(&dir)
        .and_then(|()| swap_in(&dir.join(format!("{}.ini", p.name)), &p.write()))
        .map_err(|e| format!("The preset could not be saved: {e}"))
}

fn choose(l: &mut Live, name: &str) {
    l.active = name.to_owned();
    store::change(|p| {
        let selected = match runtime::current() {
            Port::Legacy => &mut p.keys.preset,
            Port::Tequila => &mut p.keys.tequila_preset,
            Port::Suspect => &mut p.keys.suspect_preset,
            Port::Lmb => &mut p.keys.lmb_preset,
        };
        *selected = name.to_owned();
    });
    // Whatever the file holds now, it is written anew.
    l.wrote = None;
}

/// Puts `p` in use. The port's own is never changed: a changed one of that
/// name becomes the player's.
pub fn keep(mut p: Preset) -> Result<Preset, String> {
    with(|l| {
        if p.is_stock() && p != Preset::stock() {
            p.name = free_name(l, "My keys");
        }
        if !p.is_stock() {
            save(&p)?;
            match l.presets.iter_mut().find(|q| q.name == p.name) {
                Some(q) => *q = p.clone(),
                None => l.presets.push(p.clone()),
            }
        }
        choose(l, &p.name);
        Ok(p)
    })
}

pub fn switch(name: &str) {
    with(|l| {
        if l.presets.iter().any(|p| p.name == name) {
            choose(l, name);
        }
    });
}

/// A copy of the one in use, under a free name.
pub fn copy() -> Result<Preset, String> {
    let mut p = active();
    p.name = with(|l| free_name(l, if p.is_stock() { "My keys" } else { &p.name }));
    keep(p)
}

pub fn rename(from: &str, to: &str) -> Result<(), String> {
    let to = tidy(to);
    if from == STOCK || from == to {
        return Ok(());
    }
    with(|l| {
        if l.presets.iter().any(|p| p.name != from && p.name.eq_ignore_ascii_case(&to)) {
            return Err(format!("There is already a preset called {to}."));
        }
        let Some(i) = l.presets.iter().position(|p| p.name == from) else { return Ok(()) };
        let mut p = l.presets[i].clone();
        p.name = to.clone();
        // The old file goes first: only the case may differ.
        let old = folder().join(format!("{from}.ini"));
        let text = std::fs::read(&old).ok();
        let _ = std::fs::remove_file(&old);
        if let Err(e) = save(&p) {
            if let Some(t) = text {
                let _ = std::fs::write(&old, t);
            }
            return Err(e);
        }
        l.presets[i] = p;
        if l.active == from {
            choose(l, &to);
        }
        Ok(())
    })
}

pub fn delete(name: &str) {
    if name == STOCK {
        return;
    }
    with(|l| {
        l.presets.retain(|p| p.name != name);
        let _ = std::fs::remove_file(folder().join(format!("{name}.ini")));
        if l.active == name {
            choose(l, STOCK);
        }
    });
}

pub fn now() -> Option<Mode> {
    MODES.get(usize::from(NOW.load(Ordering::Relaxed))).copied()
}

/// Writes what `mode` needs, when it is not there already. Whether it did.
fn apply(l: &mut Live, mode: Mode, path: &Path, dir: &Path) -> Result<bool, String> {
    let Some(p) = l.presets.iter().find(|p| p.name == l.active) else { return Ok(false) };
    let kept = dir.join(KEPT);
    // Tequila may be using a custom bindings.ini from another installation.
    // Reading that file for the first time isn't a request to rewrite it.
    let tequila = super::tequila::current().is_some();
    if !kept.exists() && (p.is_stock() || (tequila && store::get().keys.tequila_preset.is_empty())) {
        return Ok(false);
    }
    let file = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !file.contains('=') {
        // Caught while somebody else writes it.
        return Ok(false);
    }
    let mut bindings = p.compile(mode);
    if tequila {
        // Tequila ignores these Vodka extensions. Preserve any existing lines.
        bindings.retain(|(k, _)| !matches!(*k, "AircraftRollLeft" | "AircraftRollRight" | "AircraftFire"));
    }
    let new = put(&file, &bindings);
    if new == file {
        l.wrote = Some(file);
        return Ok(false);
    }
    // Changed by somebody else since: with F10 or the launcher. That is
    // taken over, not fought.
    if let Some(was) = &l.wrote
        && lines_of(was) != lines_of(&file)
        && VODKA.iter().any(|(k, _)| line(was, k) != line(&file, k))
    {
        let mut q = p.clone();
        if q.is_stock() {
            q.name = free_name(l, "My custom keys");
        }
        let theirs = Preset::from_port("", &file);
        let before = Preset::from_port("", was);
        for m in MODES {
            for a in actions(m) {
                let (t, b) = (theirs.keys(m, a.entry), before.keys(m, a.entry));
                if t != b {
                    q.keys.insert((m, a.entry), t.to_vec());
                }
            }
        }
        save(&q)?;
        match l.presets.iter_mut().find(|x| x.name == q.name) {
            Some(x) => *x = q.clone(),
            None => l.presets.push(q.clone()),
        }
        choose(l, &q.name);
        l.wrote = Some(file);
        return Ok(true);
    }
    if !kept.exists() {
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(dir.join(WHERE), path.to_string_lossy().as_bytes()))
            .and_then(|()| std::fs::write(&kept, &file))
            .map_err(|e| format!("Key backup failed. Bindings were left alone. {e}"))?;
    }
    swap_in(path, &new).map_err(|e| format!("Could not write the key file. {e}"))?;
    l.wrote = Some(new);
    Ok(true)
}

/// ViceDeck goes: the port gets its keys back as they were before the first
/// change. `own` is ViceDeck's folder. Its other settings stay as they are now.
pub fn give_back(own: &Path) -> Result<(), String> {
    restore_keys(own, false)
}

pub fn restore_keys(own: &Path, tequila: bool) -> Result<(), String> {
    let dir = key_dir(own, tequila);
    let (kept, place) = (dir.join(KEPT), dir.join(WHERE));
    let Ok(was) = std::fs::read_to_string(&kept) else { return Ok(()) };
    let path = std::fs::read_to_string(&place).map(|p| PathBuf::from(p.trim())).unwrap_or_default();
    let ini = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini"));
    if ini && path.is_absolute() && path.is_file() {
        let now = std::fs::read_to_string(&path).map_err(|e| format!("Could not read the key file. {e}"))?;
        let lines = lines_of(&was);
        let keys: Vec<(&str, String)> = VODKA
            .iter()
            .map(|(k, _)| *k)
            .chain(["Walk"])
            .filter_map(|k| Some((k, lines.iter().rev().find(|l| l.0.eq_ignore_ascii_case(k))?.1.clone())))
            .collect();
        swap_in(&path, &put(&now, &keys)).map_err(|e| format!("Could not restore the original keys. {e}"))?;
    }
    let _ = std::fs::remove_file(kept);
    let _ = std::fs::remove_file(place);
    Ok(())
}

fn line(file: &str, key: &str) -> Vec<u8> {
    lines_of(file).iter().rev().find(|l| l.0.eq_ignore_ascii_case(key)).map(|l| list(&l.1)).unwrap_or_default()
}

/// The thread that keeps the port's file with what the player does.
pub fn watch() {
    let mut last = None;
    let mut fails = 0;
    loop {
        if crate::app::quit_requested() {
            // The trainer goes: walking is the best the port can be left with.
            if let Some(p) = port_file() {
                let _ = with(|l| apply(l, Mode::Foot, &p, &folder()));
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(120));
        let mode = crate::game::doing();
        NOW.store(mode.map_or(255, |m| m as u8), Ordering::Relaxed);
        let plays = padmap::any() && crate::game::plays_on();
        if padmap::playing(plays) != plays {
            // Seldom enough to read, often enough to see whether it is right.
            static SAID: AtomicU8 = AtomicU8::new(0);
            let said = SAID.load(Ordering::Relaxed);
            if said < 60 {
                SAID.store(said + 1, Ordering::Relaxed);
                crate::app::diag(&format!("controller: own buttons {} ({mode:?})", if plays { "on" } else { "off" }));
            }
        }
        // A passenger, and somebody not in the world yet, has walking's keys.
        let mode = mode.filter(|m| *m != Mode::Always).unwrap_or(Mode::Foot);
        let ask = (mode, with(|l| (l.active.clone(), l.wrote.is_none())));
        let changed = last.as_ref() != Some(&ask);
        // Somebody else may have changed the file: looked at now and then.
        static TICKS: AtomicU8 = AtomicU8::new(0);
        let look = TICKS.fetch_add(1, Ordering::Relaxed).is_multiple_of(16);
        if !changed && !look {
            continue;
        }
        let Some(path) = port_file() else { continue };
        match with(|l| apply(l, mode, &path, &folder())) {
            Ok(_) => {
                fails = 0;
                last = Some((mode, with(|l| (l.active.clone(), l.wrote.is_none()))));
                with(|l| l.trouble = None);
            }
            Err(e) => {
                // Virus scanners hold a fresh file for a moment.
                fails += 1;
                if fails == 25 {
                    crate::app::diag(&format!("keys: {e}"));
                    with(|l| l.trouble = Some(e));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(m: Mode, e: &str) -> &'static Action {
        actions(m).iter().find(|a| a.entry == e).unwrap()
    }
    fn get<'a>(c: &'a [(&str, String)], e: &str) -> &'a str {
        &c.iter().find(|c| c.0 == e).unwrap().1
    }
    fn stock_file() -> String {
        let mut s = String::from("# hello\r\nSensitivity = 0.135\r\nAutoPadLayout = 1\r\nSprintMode = tap\r\n");
        for (k, v) in VODKA {
            s += &format!("{k} = {v}\r\n");
        }
        s
    }

    #[test]
    fn every_key_has_one_name_that_reads_back() {
        for vk in 1..=254u8 {
            let n = name(vk);
            if !n.is_empty() {
                assert_eq!(vk_of(n), Some(vk), "{n}");
                assert!(!shown(vk).is_empty());
            }
        }
        for (_, v) in VODKA {
            assert_eq!(spell(&list(v)), v);
        }
    }

    #[test]
    fn untouched_is_the_ports_own_word_for_word() {
        let p = Preset::stock();
        assert!(p.troubles().is_empty(), "{:?}", p.troubles());
        let f = stock_file();
        // In the air the mouse is not the throttle as well.
        let air = f.replace("RT = Mouse1", "RT = none").replace("LT = Mouse2", "LT = none");
        for m in MODES {
            assert_eq!(put(&f, &p.compile(m)), if m == Mode::Air { air.clone() } else { f.clone() }, "{m:?}");
        }
        // Down on the ground again it is as it was, also out of such a file.
        assert_eq!(put(&air, &p.compile(Mode::Foot)), f);
        assert_eq!(Preset::from_port("x", &air).keys(Mode::Foot, "RT"), [1]);
        assert!(plain(&f));
        let back = Preset::from_port(STOCK, &f);
        for m in MODES {
            for a in actions(m) {
                let (x, y) = (back.keys(m, a.entry), p.keys(m, a.entry));
                assert!(x == y, "{m:?} {}: {x:?} {y:?}", a.entry);
            }
        }
    }

    #[test]
    fn nitro_can_have_a_key_of_its_own() {
        let mut p = Preset::stock();
        p.name = "x".into();
        assert!(p.keys(Mode::Car, "LS").is_empty());
        p.give(Mode::Car, act(Mode::Car, "LS"), 0, b'J');
        let c = p.compile(Mode::Car);
        // The port passes a stick's click on as it is, beside the horn's key.
        assert_eq!((get(&c, "LS"), get(&c, "Horn")), ("J", "N"));
        assert_eq!((get(&p.compile(Mode::Foot), "LS"), get(&p.compile(Mode::Bike), "Horn")), ("Ctrl", "N"));
        assert_eq!(Preset::read("x", &p.write()), p);
    }

    #[test]
    fn the_mouse_is_free_in_the_air_while_keys_do_the_throttle() {
        let mut p = Preset::stock();
        p.name = "x".into();
        // Any change at all: the lines are put together, not copied.
        p.give(Mode::Air, act(Mode::Air, "AircraftGear"), 0, b'J');
        let c = p.compile(Mode::Air);
        assert_eq!((get(&c, "RT"), get(&c, "LT"), get(&c, "MoveUp"), get(&c, "RB")), ("none", "none", "W", "Space"));
        // Without one of the nose's keys W and S are the nose: the mouse is
        // then the only throttle there is.
        p.clear(Mode::Air, "AircraftPitchBack", 0);
        let c = p.compile(Mode::Air);
        assert_eq!((get(&c, "RT"), get(&c, "LT")), ("Mouse1", "Mouse2"));
        assert_eq!(get(&p.compile(Mode::Foot), "RT"), "Mouse1");
    }

    #[test]
    fn a_key_moves_in_its_own_mode_only_and_the_old_use_is_gone() {
        let mut p = Preset::stock();
        p.name = "x".into();
        // E is the handbrake in cars now; it answered prompts there.
        let lost = p.give(Mode::Car, act(Mode::Car, "Handbrake"), 0, b'E');
        assert_eq!(lost.iter().map(|l| l.1.entry).collect::<Vec<_>>(), ["DpadRight"]);
        let car = p.compile(Mode::Car);
        assert_eq!(get(&car, "Handbrake"), "E");
        assert_eq!(get(&car, "DpadRight"), "Right");
        // Nothing hidden keeps it either.
        for (k, v) in &car {
            assert!(*k == "Handbrake" || k.starts_with("Aircraft") || !list(v).contains(&b'E'), "{k} = {v}");
        }
        // A changed way of walking leaves what a passenger and a driver need.
        p.give(Mode::Foot, act(Mode::Foot, "B"), 0, b'T');
        let foot = p.compile(Mode::Foot);
        assert_eq!((get(&foot, "VehicleAim"), get(&foot, "AircraftGear"), get(&foot, "Handbrake")), ("Mouse2", "G", "E"));
        p.reset(Mode::Foot);
        assert_eq!(get(&p.compile(Mode::Foot), "DpadRight"), "E, Right");
        assert_eq!(get(&p.compile(Mode::Foot), "Handbrake"), "Space");
    }

    #[test]
    fn shooting_from_a_car_works_with_a_key_and_with_the_mouse() {
        let mut p = Preset::stock();
        p.give(Mode::Car, act(Mode::Car, "Shoot"), 0, b'T');
        let c = p.compile(Mode::Car);
        assert_eq!(get(&c, "RB"), "T, Q");
        assert_eq!(get(&c, "RT"), "none", "a key there would be the gas");
        p.give(Mode::Car, act(Mode::Car, "Shoot"), 0, 5);
        assert_eq!(get(&p.compile(Mode::Car), "RT"), "Mouse4");
    }

    #[test]
    fn missing_and_double_keys_are_told() {
        let mut p = Preset::stock();
        p.clear(Mode::Foot, "B", 0);
        assert_eq!(p.troubles(), [Trouble::Missing(Mode::Foot, act(Mode::Foot, "B"))]);
        assert_eq!(p.troubles()[0].say(), "Reload has no key");
        p.keys.insert((Mode::Boat, "Horn"), vec![b'F']);
        assert!(p.troubles().iter().any(|t| matches!(t, Trouble::Twice(Mode::Boat, b'F', ..))));
        // A key of the menus is told in every mode that also has it.
        p.keys.insert((Mode::Air, "X"), vec![b'V']);
        assert!(p.troubles().iter().any(|t| t.mode() == Mode::Air));
    }

    #[test]
    fn giving_keys_keeps_the_slots_in_order() {
        let mut p = Preset::stock();
        let rs = act(Mode::Foot, "RS");
        p.give(Mode::Foot, rs, 1, b'B');
        assert_eq!(p.keys(Mode::Foot, "RS"), [b'C', b'B']);
        p.give(Mode::Foot, rs, 0, b'B');
        assert_eq!(p.keys(Mode::Foot, "RS"), [b'B']);
        p.give(Mode::Foot, act(Mode::Foot, "Dive"), 0, b'B');
        assert_eq!(p.keys(Mode::Foot, "Dive"), [b'B']);
        assert!(p.keys(Mode::Foot, "RS").is_empty());
        // Crouch and dive share Ctrl in the port: giving it back takes nothing.
        assert!(p.give(Mode::Foot, act(Mode::Foot, "Dive"), 0, 0x11).is_empty());
    }

    #[test]
    fn keys_that_cannot_work_are_refused() {
        let no = |m, e, vk| Preset::refuses(m, act(m, e), vk).is_some();
        assert!(no(Mode::Foot, "X", 0x73) && no(Mode::Foot, "X", 0x74) && no(Mode::Foot, "X", 0x1B));
        assert!(!no(Mode::Always, "Menu", 0x1B));
        assert!(no(Mode::Car, "Y", 0x10) && !no(Mode::Car, "Horn", 0x10) && !no(Mode::Foot, "Y", 0x10));
        assert!(no(Mode::Foot, "Dive", 0x0E) && !no(Mode::Foot, "X", 0x0E));
        assert!(no(Mode::Car, "MoveUp", 5));
        for m in MODES {
            for a in actions(m) {
                for k in a.default {
                    assert!(Preset::refuses(m, a, vk_of(k).unwrap()).is_none(), "{m:?} {} {k}", a.entry);
                }
            }
        }
    }

    #[test]
    fn a_preset_keeps_the_controller_too() {
        use padmap::{A, B, RB, RT};
        let mut p = Preset { name: "Mine".into(), ..Preset::stock() };
        p.pads[Mode::Car as usize].give(RB, RT);
        p.pads[Mode::Foot as usize].give(A, B);
        let text = p.write();
        assert_eq!(text.matches("[controller ").count(), 2, "only what is changed is written");
        let q = Preset::read("Mine", &text);
        assert_eq!(q, p);
        assert_eq!((q.pads[Mode::Car as usize].at(RB), q.pads[Mode::Bike as usize].at(RB)), (RT, RB));
        // Such a preset leaves the port's keys as they are.
        assert_eq!(p.compile(Mode::Car), Preset::stock().compile(Mode::Car));
        // One from before knows nothing of it, and one with nonsense is read.
        assert!(Preset::read("Old", &Preset::stock().write()).pads.iter().all(padmap::Map::plain));
        let odd = Preset::read("Odd", "[controller menus]\nA = B\n[controller car]\nA = \nRB = RT\n[car]\nY = G\n");
        assert_eq!((odd.pads[1].at(RB), odd.keys(Mode::Car, "Y")), (RT, &[b'G'][..]));
        assert!(odd.pads[0].plain());
    }

    #[test]
    fn presets_are_saved_and_read_back() {
        let mut p = Preset::stock();
        p.name = "Mine".into();
        p.give(Mode::Air, act(Mode::Air, "RB"), 0, 1);
        p.clear(Mode::Always, "LookUp", 0);
        assert_eq!(Preset::read("Mine", &p.write()), p);
        // Rubbish does no harm.
        let q = Preset::read("q", "[foot]\nA = Banana, T\nNope = X\n[moon]\nA = Q\n=\n[car]\nY = F5\n");
        assert_eq!(q.keys(Mode::Foot, "A"), [b'T']);
        assert!(q.keys(Mode::Car, "Y").is_empty());
        assert_eq!(tidy("../..\\evil:name"), "evilname");
        assert_eq!(tidy("  con "), "My keys");
    }

    #[test]
    fn other_lines_of_the_ports_file_stay() {
        let f = "Sensitivity = 0.2 # mine\nA = Shift\nwalk = LAlt\n[x]\nA = Q\nUnknown = 7\n";
        let out = put(f, &Preset::stock().compile(Mode::Foot));
        assert!(out.starts_with("Sensitivity = 0.2 # mine\nA = Shift, Enter\n[x]\nUnknown = 7\n"), "{out}");
        assert_eq!(out.matches("\nA = ").count(), 1);
        assert!(out.contains("AutoPadLayout = 0") && !out.contains("walk"));
        assert_eq!(put(&out, &Preset::stock().compile(Mode::Foot)), out, "twice is once");
    }

    #[test]
    fn launcher_controls_keep_different_actions_on_foot_and_in_flight() {
        let mut p = Preset::stock();
        p.launcher_bindings("[controls.bindings]\nsprint = 'Space, X'\nflight_fire = 'G'\ncover = 'Q'\nreload = 'Ctrl'");
        assert_eq!(p.keys(Mode::Foot, "A"), &[0x20, b'X']);
        assert_eq!(p.keys(Mode::Foot, "B"), &[0x11]);
        assert_eq!(p.keys(Mode::Foot, "RB"), &[b'Q']);
        assert_eq!(p.keys(Mode::Air, "RB"), &[b'G']);
    }

    #[test]
    fn restoring_tequila_does_not_consume_the_vodka_backup() {
        let own = std::env::temp_dir().join(format!("vicedeck-restore-{}", std::process::id()));
        for tequila in [true, false] {
            let dir = key_dir(&own, tequila);
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("bindings.ini");
            std::fs::write(&file, "Horn = B\n").unwrap();
            std::fs::write(dir.join(WHERE), file.to_str().unwrap()).unwrap();
            std::fs::write(dir.join(KEPT), "Horn = N\n").unwrap();
        }
        restore_keys(&own, true).unwrap();
        let read = |t| std::fs::read_to_string(key_dir(&own, t).join("bindings.ini")).unwrap();
        assert_eq!(line(&read(true), "Horn"), [b'N']);
        assert_eq!(line(&read(false), "Horn"), [b'B']);
        assert!(key_dir(&own, false).join(KEPT).exists());
        std::fs::remove_dir_all(&own).unwrap();
    }

    #[test]
    fn the_file_is_backed_up_followed_and_somebody_elses_change_kept() {
        let dir = std::env::temp_dir().join(format!("vicedeck-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, own) = (dir.join("bindings.ini"), dir.join("own"));
        std::fs::write(&path, stock_file()).unwrap();
        let read = || std::fs::read_to_string(&path).unwrap();
        let mut l = Live { presets: vec![Preset::stock()], active: STOCK.into(), wrote: None, trouble: None, off: false };
        // The port's own is in use and always was: hands off.
        assert_eq!(apply(&mut l, Mode::Car, &path, &own), Ok(false));
        assert!(!own.exists() && read() == stock_file());

        let mut p = Preset { name: "Mine".into(), ..Preset::stock() };
        p.give(Mode::Car, act(Mode::Car, "Horn"), 0, b'B');
        l.presets.push(p);
        l.active = "Mine".into();
        assert_eq!(apply(&mut l, Mode::Car, &path, &own), Ok(true));
        assert_eq!(line(&read(), "Horn"), [b'B']);
        assert_eq!(std::fs::read_to_string(own.join(KEPT)).unwrap(), stock_file());
        assert_eq!(apply(&mut l, Mode::Car, &path, &own), Ok(false), "nothing to do twice");
        apply(&mut l, Mode::Foot, &path, &own).unwrap();
        assert_eq!(read(), stock_file());
        // Back to the port's own.
        apply(&mut l, Mode::Car, &path, &own).unwrap();
        l.active = STOCK.into();
        apply(&mut l, Mode::Car, &path, &own).unwrap();
        assert_eq!(read(), stock_file());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no litter");

        // Changed with F10 while in the car: taken over, for every mode that
        // has it, and still there after the next change of mode.
        l.active = "Mine".into();
        l.wrote = None;
        apply(&mut l, Mode::Car, &path, &own).unwrap();
        std::fs::write(&path, read().replace("Headlights = H", "Headlights = U").replace("0.135", "0.2")).unwrap();
        assert_eq!(apply(&mut l, Mode::Car, &path, &own), Ok(true));
        apply(&mut l, Mode::Foot, &path, &own).unwrap();
        apply(&mut l, Mode::Car, &path, &own).unwrap();
        assert_eq!((line(&read(), "Headlights"), line(&read(), "Horn")), (vec![b'U'], vec![b'B']));

        // Removed: the first keys are back, the mouse speed chosen since stays.
        std::fs::create_dir_all(own.join("keys")).unwrap();
        for f in [KEPT, WHERE] {
            std::fs::rename(own.join(f), own.join("keys").join(f)).unwrap();
        }
        give_back(&own).unwrap();
        assert_eq!(read(), stock_file().replace("0.135", "0.2"));
        assert_eq!(give_back(&own), Ok(()), "once is enough");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
