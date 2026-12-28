// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The key helper: what the buttons do right now, written onto the game's
//! lower right corner. It comes when the player starts doing something else,
//! goes after a moment, and comes back at a press.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::keys::{self, Mode};
use super::padmap;
use super::onscreen::{INK, SOFT, write};
use super::pad::Style;
use super::{gun, missile, store};
use super::tokens::{PAD_SONY, PAD_XBOX, Rgba, alpha};
use crate::input::{PAD_BACK, PAD_RB};
use crate::overlay::Cmd;

type Measure<'a> = &'a dyn Fn(&str, f32) -> f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub on: bool,
    /// Seconds it stays.
    pub stay: f64,
    /// Percent.
    pub size: f64,
    pub hotkey: usize,
    /// How far from the right edge, on a picture 1080 high.
    pub aside: f64,
    /// How far above the lower edge: the game shows its messages and what
    /// can be done here and now below, down in the corner.
    pub lift: f64,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { on: true, stay: 8.0, size: 100.0, hotkey: 0, aside: 34.0, lift: 280.0 }
    }
}

pub const HOTKEYS: [&str; 6] = ["F9", "F11", "F3", "Home", "End", "None"];
const HOTKEY_VKS: [u8; 6] = [0x78, 0x7A, 0x72, 0x24, 0x23, 0];

const IN: f32 = 0.25;
const OUT: f32 = 0.7;

struct State {
    mode: Option<Mode>,
    /// The newest mode and since when: a door opened and shut is no change.
    next: (Option<Mode>, Instant),
    /// Shown from, until.
    show: Option<(Instant, Instant)>,
    key: bool,
    chord: bool,
    pad: bool,
    keys_at: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

impl State {
    fn new(now: Instant) -> State {
        State { mode: None, next: (None, now), show: None, key: true, chord: true, pad: super::pad::in_hand().is_some(), keys_at: None }
    }

    fn fade(&self, now: Instant) -> f32 {
        let Some((from, until)) = self.show else { return 0.0 };
        let come = now.saturating_duration_since(from).as_secs_f32() / IN;
        let go = until.saturating_duration_since(now).as_secs_f32() / OUT;
        come.min(go).clamp(0.0, 1.0)
    }

    /// Shown from now on for `stay`; without coming in again if it is there.
    fn call(&mut self, now: Instant, stay: f32) {
        let from = match self.show {
            Some((from, until)) if until > now + Duration::from_secs_f32(OUT) => from,
            _ => now,
        };
        self.show = Some((from, now + Duration::from_secs_f32(stay)));
    }

    fn step(&mut self, now: Instant, p: &Prefs, mode: Option<Mode>, key: bool, chord: bool) {
        if mode != self.next.0 {
            self.next = (mode, now);
        }
        if self.next.0 != self.mode && now.duration_since(self.next.1) > Duration::from_millis(350) {
            self.mode = self.next.0;
            match self.mode {
                Some(_) if p.on => self.call(now, p.stay as f32),
                _ => self.show = None,
            }
        }
        let press = key && !self.key || chord && !self.chord;
        (self.key, self.chord) = (key, chord);
        if press && p.on && self.mode.is_some() {
            if self.fade(now) > 0.5 {
                // Away at once: only the going is left.
                let from = self.show.map_or(now, |s| s.0);
                self.show = Some((from, now + Duration::from_secs_f32(OUT)));
            } else {
                self.call(now, p.stay as f32);
            }
        }
        if self.show.is_some_and(|s| s.1 <= now) {
            self.show = None;
        }
    }
}

/// Once a beat, with the menu's own reading of the pad.
pub fn tick(focused: bool, busy: bool, buttons: u16) {
    let p = store::get().help;
    let now = Instant::now();
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = st.get_or_insert_with(|| State::new(now));
    if focused && crate::poll::any_key() {
        st.keys_at = Some(now);
        st.pad = false;
    } else if st.keys_at.is_none_or(|t| now.duration_since(t) > Duration::from_millis(400)) && super::pad::sample().active() {
        st.pad = true;
    }
    let vk = HOTKEY_VKS[p.hotkey.min(5)];
    let free = focused && !busy;
    let key = vk != 0 && free && crate::poll::down(vk);
    st.step(now, &p, keys::now(), key, free && chord(buttons) != 0);
}

/// The key that calls it, while it is on.
pub fn hotkey() -> Option<u8> {
    let p = store::get().help;
    Some(HOTKEY_VKS[p.hotkey.min(5)]).filter(|k| *k != 0 && p.on)
}

/// R1 with Create, RB with View: ours while the helper is on, so the game
/// does not open its map as well.
pub fn chord(buttons: u16) -> u16 {
    const BOTH: u16 = PAD_RB | PAD_BACK;
    if buttons & BOTH == BOTH && store::get().help.on { BOTH } else { 0 }
}

/// The controller in hand, if it was the last thing used.
pub fn in_use() -> Option<Style> {
    let pad = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.pad);
    super::pad::in_hand().filter(|_| pad)
}

/// Whether there is anything to draw.
pub fn showing() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.show.is_some())
}

/// Shows it now, for the settings' sake.
pub fn show() {
    if let Some(s) = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let now = Instant::now();
        s.call(now, 4.0);
    }
}

/// A pad's button as the game's prompts show it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    /// South, east, west, north.
    Face(usize),
    /// PlayStation's name, Xbox's name.
    Cap(&'static str, &'static str),
    /// The d-pad: up, right, down, left.
    Way(usize),
}
use Mark::{Cap, Face, Way};

/// The game's numbers for the buttons, as its table has them.
const MARKS: [Mark; 16] = [
    Way(0), Way(1), Way(2), Way(3), Face(3), Face(1), Face(0), Face(2), Cap("L1", "LB"), Cap("L2", "LT"), Cap("L3", "LS"),
    Cap("R1", "RB"), Cap("R2", "RT"), Cap("R3", "RS"), Cap("Create", "View"), Cap("Options", "Menu"),
];
const STICK: usize = 99;

/// What it says, the game's names for it, the button it usually is, and
/// whether that is shown even when the game's table does not have it now.
type Row = (&'static str, &'static [&'static str], usize, bool);

const PHONE: Row = ("Phone", &["PHONE"], 0, true);
const MAP: Row = ("Map", &["MAP"], 14, true);
const RADIO: Row = ("Radio and vehicle menu", &["PLAYER_MENU"], 3, true);
const BEHIND: Row = ("Look behind", &["LOOK_BEHIND"], 13, false);
const LEAVE: Row = ("Get out", &["VEH_EXIT"], 4, false);
const HORN: Row = ("Horn", &["VEH_HORN"], 10, false);
const CAR_HORN: Row = ("Horn, nitro with gas", &["VEH_HORN", "VEH_CAR_BOOST"], 10, false);

fn wanted(mode: Mode) -> &'static [Row] {
    match mode {
        Mode::Foot => &[
            ("Sprint", &["SPRINT"], 10, false), ("Jump", &["JUMP"], 6, false), ("Crouch", &["DUCK"], 5, false),
            ("Reload", &["RELOAD"], 7, false), ("Enter vehicle", &["ENTER"], 4, false), ("Take cover", &["COVER"], 11, false),
            ("Weapon wheel", &["OPEN_WHEEL_MENU"], 8, false), ("Aim", &["AIM"], 9, false), ("Shoot", &["ATTACK"], 12, false),
            BEHIND, ("Interact", &["CONTEXT"], 1, false), PHONE, MAP,
        ],
        Mode::Car | Mode::Bike => &[
            ("Accelerate", &["VEH_CAR_ACCELERATE", "VEH_ACCELERATE", "VEH_PUSHBIKE_PEDAL"], 12, false),
            ("Brake", &["VEH_CAR_BRAKE", "VEH_BRAKE", "VEH_PUSHBIKE_FRONT_BRAKE"], 9, false),
            ("Handbrake", &["VEH_HANDBRAKE", "VEH_PUSHBIKE_REAR_BRAKE"], 6, false),
            ("Aim", &["VEH_CAR_AIM", "VEH_AIM"], 9, false), ("Shoot", &["VEH_CAR_ATTACK", "VEH_ATTACK"], 11, false),
            ("Change weapon", &["VEH_SELECT_NEXT_WEAPON"], 7, false), CAR_HORN,
            ("Headlights", &["VEH_HEADLIGHT_NEXT", "VEH_HEADLIGHT"], 5, false), BEHIND, LEAVE, RADIO, PHONE, MAP,
        ],
        Mode::Boat => &[
            ("Accelerate", &["VEH_BOAT_ACCELERATE", "VEH_ACCELERATE"], 12, false), ("Reverse", &["VEH_BOAT_BRAKE", "VEH_BRAKE"], 9, false),
            ("Aim", &["VEH_BOAT_AIM", "VEH_AIM"], 9, false), ("Shoot", &["VEH_BOAT_ATTACK", "VEH_ATTACK"], 11, false),
            ("Jump", &["VEH_JUMP"], 7, false), HORN, BEHIND, LEAVE, RADIO, PHONE, MAP,
        ],
        Mode::Air => &[
            ("Throttle up", &["VEH_FLY_THROTTLE_UP", "VEH_PLANE_THROTTLE_UP"], 12, false),
            ("Throttle down", &["VEH_FLY_THROTTLE_DOWN", "VEH_PLANE_THROTTLE_DOWN"], 9, false),
            ("Pitch and roll", &[], STICK, true),
            ("Turn left", &["VEH_FLY_YAW_LEFT", "VEH_PLANE_YAW_LEFT"], 7, false), ("Turn right", &["VEH_FLY_YAW_RIGHT", "VEH_PLANE_YAW_RIGHT"], 5, false),
            ("Fire", &["VEH_FLY_ATTACK", "VEH_PLANE_ATTACK"], 11, false), LEAVE,
            ("Landing gear", &[], 10, true), ("Weapon wheel", &[], 8, true), ("Look behind", &[], 13, true), RADIO, PHONE, MAP,
        ],
        Mode::Always => &[],
    }
}

/// The rows for a pad. `now` is the game's own table: what is not in it does
/// nothing at the moment and is left out. Without it, the usual buttons.
fn pad_rows(mode: Mode, now: Option<&HashMap<u32, u16>>, map: &padmap::Map, arms: Arms) -> Vec<(String, Mark)> {
    let mut rows = placed(mode, now, false);
    rows.retain(|r| !(arms.fixed && r.0 == "Landing gear"));
    let own: Vec<(String, usize)> = arms.rows().into_iter().filter_map(|(l, _, at)| Some((l.to_owned(), at?))).collect();
    if !own.is_empty() {
        // What the game has on that button does nothing in these.
        rows.retain(|r| !own.iter().any(|o| o.1 == r.1) && !(arms.gun && r.0 == "Fire"));
        let at = rows.iter().position(|r| r.0 == "Get out").unwrap_or(rows.len());
        rows.splice(at..at, own);
    }
    // The button to press, wherever the player put it.
    rows.into_iter().map(|(l, at)| (l, MARKS.get(map.at(at)).copied().unwrap_or(Cap("Left stick", "Left stick")))).collect()
}

/// The same with the game's own buttons. `all`: what does nothing at the
/// moment is told too, where it usually is, unless that place is taken.
fn placed(mode: Mode, now: Option<&HashMap<u32, u16>>, all: bool) -> Vec<(String, usize)> {
    let rows = wanted(mode);
    let find = |names: &[&str], usual: usize| -> Option<usize> {
        names.iter().find_map(|n| {
            let bits = *now?.get(&crate::game::action(&format!("INPUT_{n}")))?;
            // Several buttons: the usual one if it is among them.
            if bits & (1u16.checked_shl(usual as u32).unwrap_or(0)) != 0 { Some(usual) } else { Some(bits.trailing_zeros() as usize) }
        })
    };
    let known = rows.iter().filter(|r| find(r.1, r.2).is_some()).count() >= 3;
    let mut out: Vec<(String, usize)> = Vec::new();
    for (label, names, usual, always) in rows {
        let Some(at) = find(names, *usual).or((!known || *always).then_some(*usual)) else { continue };
        // One button, two things at once: one line.
        match out.iter_mut().find(|o| o.1 == at && *label == "Aim") {
            Some(o) => o.0 = format!("{} and aim", o.0),
            None => out.push(((*label).to_owned(), at)),
        }
    }
    if all {
        for (label, names, usual, _) in rows {
            if find(names, *usual).is_none() && !out.iter().any(|o| o.1 == *usual) {
                out.push(((*label).to_owned(), *usual));
            }
        }
    }
    out
}

/// What each of the pad's buttons does in `mode`, by the game's own places:
/// every one but the pause menu's, those with a name first.
pub fn jobs(mode: Mode, style: Style) -> Vec<(usize, String)> {
    // The game's table is of this moment only.
    let now = if keys::now() == Some(mode) { crate::game::buttons() } else { None };
    let mut out: Vec<(usize, String)> = placed(mode, now.as_deref(), true).into_iter().filter(|r| r.1 < padmap::MENU).map(|(l, at)| (at, l)).collect();
    let more: &[(usize, &str)] = match mode {
        Mode::Foot => &[(padmap::DOWN, "Quick menu"), (padmap::LEFT, "Player menu")],
        Mode::Always => &[],
        _ => &[(padmap::LB, "Weapon wheel"), (padmap::RIGHT, "Interact"), (padmap::DOWN, "Quick menu")],
    };
    let more = more.iter().map(|(b, l)| (*b, (*l).to_owned()));
    let rest = (0..padmap::MENU).map(|b| (b, format!("What {} does", padmap::name(b, style))));
    for (b, l) in more.chain(rest) {
        if !out.iter().any(|o| o.0 == b) {
            out.push((b, l));
        }
    }
    out
}

/// What ViceDeck's own weapons in the aircraft flown are fired with: a gun and
/// rockets, and missiles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arms {
    pub gun: bool,
    pub missiles: bool,
    /// Its wheels do not fold.
    pub fixed: bool,
}

/// For the preview, where nobody flies: 1 a gun and rockets, 2 missiles, 4
/// wheels that do not fold, 8 the car with boosters.
pub static PRETEND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

impl Arms {
    fn now(mode: Mode) -> Arms {
        use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
        static LAST: AtomicU8 = AtomicU8::new(0);
        if mode != Mode::Air {
            return Arms::default();
        }
        // Busy for a moment: as it was.
        if let Some((gun, missiles, fixed)) = crate::game::armament() {
            LAST.store(u8::from(gun) | u8::from(missiles) << 1 | u8::from(fixed) << 2, Relaxed);
        }
        let bits = LAST.load(Relaxed) | PRETEND.load(Relaxed);
        Arms { gun: bits & 1 != 0, missiles: bits & 2 != 0, fixed: bits & 4 != 0 }
    }

    /// Their names, keys and buttons (by the game's own places).
    fn rows(self) -> Vec<(&'static str, &'static str, Option<usize>)> {
        let p = store::get();
        // The names the two lists of buttons use, and where they are.
        let button = |names: &[&str], i: usize| match names.get(i) {
            Some(n) if n.starts_with("R1") => Some(11),
            Some(n) if n.starts_with("D-pad right") => Some(1),
            Some(n) if n.starts_with("Cross") => Some(6),
            _ => None,
        };
        let mut out = Vec::new();
        if self.gun {
            out.push(("Gun", keys::shown(gun::GUN_CODES[p.gun_key.min(gun::GUN_CODES.len() - 1)]), button(&gun::GUN_BUTTONS, p.gun_button)));
            out.push(("Rockets", keys::shown(gun::ROCKET_CODES[p.rocket_key.min(gun::ROCKET_CODES.len() - 1)]), button(&gun::ROCKET_BUTTONS, p.rocket_button)));
        }
        if self.missiles {
            out.push(("Missile", keys::shown(missile::KEY_CODES[p.missile_key.min(missile::KEY_CODES.len() - 1)]), button(&missile::BUTTONS, p.missile_button)));
        }
        out
    }
}

/// Two actions that are each other's opposite share a line.
const PAIRS: [(&str, &str, &str); 4] = [
    ("MoveUp", "MoveDown", "Throttle up, down"), ("MoveLeft", "MoveRight", "Roll left, right"),
    ("AircraftPitchForward", "AircraftPitchBack", "Nose down, up"), ("AircraftYawLeft", "AircraftYawRight", "Turn left, right"),
];

/// What the keys do in `mode`: each action with its first key, pairs with two.
fn key_rows(p: &keys::Preset, mode: Mode, arms: Arms) -> Vec<(&'static str, Vec<&'static str>)> {
    let first = |m: Mode, entry: &str| p.keys(m, entry).first().map(|k| keys::shown(*k));
    let lines = keys::lines(mode);
    let (own, everywhere): (Vec<&keys::Line>, Vec<&keys::Line>) = lines
        .iter()
        // Of what works everywhere, not the pause menu: everybody finds it.
        .filter(|l| l.action.shown || l.mode != mode && !matches!(l.action.entry, "Menu" | "DpadDown"))
        // What the game itself would fire: a helicopter of ours has nothing.
        .filter(|l| !(arms.gun && matches!(l.label, "Fire" | "Change weapon")))
        .filter(|l| !(arms.fixed && l.action.entry == "AircraftGear"))
        .partition(|l| l.mode == mode);
    let mut out: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
    for l in own {
        let entry = l.action.entry;
        if let Some((a, b, label)) = PAIRS.iter().find(|q| mode == Mode::Air && (q.0 == entry || q.1 == entry)).copied()
            && let (Some(x), Some(y)) = (first(mode, a), first(mode, b))
        {
            if entry == a {
                out.push((label, vec![x, y]));
            }
            continue;
        }
        out.extend(first(mode, entry).map(|k| (l.label, vec![k])));
    }
    // After the four that fly it.
    let at = out.len().min(PAIRS.len());
    out.splice(at..at, arms.rows().into_iter().map(|(label, key, _)| (label, vec![key])));
    out.extend(everywhere.into_iter().filter_map(|l| Some((l.label, vec![first(l.mode, l.action.entry)?]))));
    out
}

/// In the car with boosters: what their one button does, tapped and held, by
/// its key or by the pad's button that is otherwise the horn. The keyboard's
/// horn stays.
fn boosted(list: &mut Vec<(String, Result<Mark, Vec<&'static str>>)>, l3: Option<Mark>) {
    let horn = list.iter().position(|r| r.0.starts_with("Horn"));
    let at = horn.or_else(|| list.iter().position(|r| r.0 == "Get out")).unwrap_or(list.len());
    let by = l3.map_or_else(|| Err(vec!["Shift"]), Ok);
    let own = [("Jump (tap), flip in the air", by.clone()), (if l3.is_some() { "Boost (hold, with gas)" } else { "Boost (hold)" }, by)];
    match horn {
        Some(i) if l3.is_some() => drop(list.remove(i)),
        Some(i) => list[i].0 = "Horn".to_owned(),
        None => {}
    }
    // Keys nobody would guess; on a pad the stick shows the way of a flip, and
    // the indicators are where they always are.
    let more = [("Flip in the air", Err(vec!["W", "A", "S", "D"])), ("Indicators left, right", Err(vec!["\u{2190}", "\u{2192}"]))];
    let more = more.into_iter().filter(|_| l3.is_none());
    list.splice(at..at, own.into_iter().chain(more).map(|(l, b)| (l.to_owned(), b)));
}

/// Adds the helper to `out`; `wide` is the picture's width in units.
pub fn draw(out: &mut Vec<Cmd>, m: Measure, wide: f32) {
    let (mode, fade, pad) = {
        let st = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = st.as_ref() else { return };
        let Some(mode) = s.mode else { return };
        (mode, s.fade(Instant::now()), s.pad)
    };
    if fade > 0.0 {
        rows(out, m, wide, mode, fade, pad.then(super::pad::style));
    }
}

/// For the preview, and `draw`.
pub fn rows(out: &mut Vec<Cmd>, m: Measure, wide: f32, mode: Mode, fade: f32, pad: Option<Style>) {
    let k = store::get().help.size as f32 / 100.0;
    let (size, pitch, edge) = (17.0 * k, 29.0 * k, 34.0);
    let right = wide - (store::get().help.aside as f32).max(edge);
    let arms = Arms::now(mode);
    let mut list: Vec<(String, Result<Mark, Vec<&'static str>>)> = match pad {
        Some(_) => pad_rows(mode, crate::game::buttons().as_deref(), &padmap::of(mode), arms).into_iter().map(|(l, b)| (l, Ok(b))).collect(),
        None => key_rows(&keys::active(), mode, arms).into_iter().map(|(l, b)| (l.to_owned(), Err(b))).collect(),
    };
    if mode == Mode::Car && (super::aim::BOOSTERS.load(std::sync::atomic::Ordering::Relaxed) || PRETEND.load(std::sync::atomic::Ordering::Relaxed) & 8 != 0) {
        boosted(&mut list, pad.map(|_| MARKS.get(padmap::of(mode).at(10)).copied().unwrap_or(Cap("L3", "LS"))));
    }
    let tall = list.len() as f32 * pitch;
    // Above the PC readings when those stand in this corner.
    let widest = 260.0 * k;
    let mut foot = 1080.0 - (store::get().help.lift as f32).max(edge);
    if let Some(r) = super::hud::drawn()
        && r.right() > right - widest
        && r.x < right
        && r.bottom() > foot - tall
        && r.y > 540.0
    {
        foot = foot.min(r.y - 14.0);
    }
    for (i, (label, key)) in list.iter().enumerate() {
        let mid = foot - tall + (i as f32 + 0.5) * pitch;
        let taken = match key {
            // From the right to the left, the last one first.
            Err(names) => names.iter().rev().fold(0.0, |taken, name| {
                let at = if taken > 0.0 { taken + 5.0 * k } else { 0.0 };
                at + cap(out, m, right - at, mid, name, k, fade)
            }),
            Ok(Cap(sony, xbox)) => cap(out, m, right, mid, if pad == Some(Style::Xbox) { xbox } else { sony }, k, fade),
            Ok(Face(n)) => face(out, m, right, mid, *n, pad.unwrap_or(Style::Xbox), k, fade),
            Ok(Way(to)) => way(out, right, mid, *to, k, fade),
        };
        write(out, right - taken - 10.0 * k - m(label, size), mid, label, size, size, alpha(SOFT, fade));
    }
}

const DARK: Rgba = [18, 22, 26, 255];

/// A white key cap that ends at `right`; how wide it is.
fn cap(out: &mut Vec<Cmd>, m: Measure, right: f32, mid: f32, name: &str, k: f32, fade: f32) -> f32 {
    let (size, h) = (14.0 * k, 23.0 * k);
    let w = (m(name, size) + 14.0 * k).max(h);
    out.push(Cmd::RoundRect { x: right - w, y: mid - h / 2.0 + 1.5 * k, w, h, radius: 6.0 * k, colour: alpha([0, 0, 0, 90], fade) });
    out.push(Cmd::RoundRect { x: right - w, y: mid - h / 2.0, w, h, radius: 6.0 * k, colour: alpha([255, 255, 255, 232], fade) });
    super::hud::text(out, right - (w + m(name, size)) / 2.0, mid, name, size, size, alpha(DARK, fade));
    w
}

fn disc(out: &mut Vec<Cmd>, right: f32, mid: f32, k: f32, fade: f32) -> (f32, f32) {
    let d = 24.0 * k;
    out.push(Cmd::RoundRect { x: right - d, y: mid - d / 2.0, w: d, h: d, radius: d / 2.0, colour: alpha([20, 26, 30, 205], fade) });
    (right - d / 2.0, d)
}

#[allow(clippy::too_many_arguments)]
fn face(out: &mut Vec<Cmd>, m: Measure, right: f32, mid: f32, n: usize, style: Style, k: f32, fade: f32) -> f32 {
    let (cx, d) = disc(out, right, mid, k, fade);
    if style == Style::Xbox {
        let (s, size) = (["A", "B", "X", "Y"][n], 15.0 * k);
        super::hud::text(out, cx - m(s, size) / 2.0, mid, s, size, size, alpha(PAD_XBOX[n], fade));
        return d;
    }
    let (r, ink) = (5.0 * k, alpha(PAD_SONY[n], fade));
    let mut line = |a: (f32, f32), b: (f32, f32)| {
        out.push(Cmd::Line { x1: cx + a.0 * r, y1: mid + a.1 * r, x2: cx + b.0 * r, y2: mid + b.1 * r, width: 2.0 * k, colour: ink });
    };
    match n {
        0 => {
            line((-1.0, -1.0), (1.0, 1.0));
            line((1.0, -1.0), (-1.0, 1.0));
        }
        1 => out.push(Cmd::Circle { x: cx, y: mid, radius: 6.0 * k, width: 2.0 * k, colour: ink }),
        2 => {
            let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            (0..4).for_each(|i| line(c[i], c[(i + 1) % 4]));
        }
        _ => {
            let c = [(0.0, -1.25), (1.2, 0.8), (-1.2, 0.8)];
            (0..3).for_each(|i| line(c[i], c[(i + 1) % 3]));
        }
    }
    d
}

/// The d-pad with one arm lit.
fn way(out: &mut Vec<Cmd>, right: f32, mid: f32, to: usize, k: f32, fade: f32) -> f32 {
    let (cx, d) = disc(out, right, mid, k, fade);
    let (arm, w) = (7.5 * k, 5.0 * k);
    let grey = alpha([112, 124, 130, 255], fade);
    let mut bar = |x: f32, y: f32, w: f32, h: f32, c: Rgba| out.push(Cmd::RoundRect { x, y, w, h, radius: 1.5 * k, colour: c });
    bar(cx - arm, mid - w / 2.0, arm * 2.0, w, grey);
    bar(cx - w / 2.0, mid - arm, w, arm * 2.0, grey);
    let ink = alpha(INK, fade);
    match to {
        0 => bar(cx - w / 2.0, mid - arm, w, arm, ink),
        1 => bar(cx, mid - w / 2.0, arm, w, ink),
        2 => bar(cx - w / 2.0, mid, w, arm, ink),
        _ => bar(cx - arm, mid - w / 2.0, arm, w, ink),
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Roadster: one button, two rows. On the pad it is not the horn there,
    /// on the keyboard N still is.
    #[test]
    fn the_boosters_button_is_told() {
        let start = |by: Result<Mark, Vec<&'static str>>| vec![("Accelerate".to_owned(), by.clone()), ("Horn, nitro with gas".to_owned(), by.clone()), ("Get out".to_owned(), by)];
        let names = |l: &[(String, Result<Mark, Vec<&'static str>>)]| l.iter().map(|r| r.0.clone()).collect::<Vec<_>>();
        let mut pad = start(Ok(Face(0)));
        boosted(&mut pad, Some(MARKS[10]));
        assert_eq!(names(&pad), ["Accelerate", "Jump (tap), flip in the air", "Boost (hold, with gas)", "Get out"]);
        assert!(pad[1].1 == Ok(MARKS[10]) && pad[2].1 == Ok(MARKS[10]));
        let mut keys = start(Err(vec!["N"]));
        boosted(&mut keys, None);
        assert_eq!(names(&keys), ["Accelerate", "Jump (tap), flip in the air", "Boost (hold)", "Flip in the air", "Indicators left, right", "Horn", "Get out"]);
        assert!(keys[1].1 == Err(vec!["Shift"]) && keys[5].1 == Err(vec!["N"]));
    }

    #[test]
    fn it_comes_with_a_new_mode_goes_by_itself_and_comes_back() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let p = Prefs { stay: 8.0, ..Prefs::default() };
        let mut s = State::new(t0);
        let car = Some(Mode::Car);
        s.step(at(0), &p, car, false, false);
        s.step(at(100), &p, car, false, false);
        assert_eq!(s.fade(at(200)), 0.0, "not before it is certain");
        s.step(at(500), &p, car, false, false);
        assert_eq!(s.fade(at(1500)), 1.0);
        assert!((0.1..0.9).contains(&s.fade(at(8200))));
        s.step(at(9000), &p, car, false, false);
        assert!(s.show.is_none());
        // Held is one press.
        s.step(at(9500), &p, car, true, false);
        s.step(at(9900), &p, car, true, false);
        assert_eq!(s.fade(at(10_500)), 1.0);
        s.step(at(11_000), &p, car, false, false);
        s.step(at(11_100), &p, car, false, true);
        s.step(at(11_900), &p, car, false, true);
        assert!(s.show.is_none(), "a second press sends it away");
        // Off is off.
        let off = Prefs { on: false, ..p };
        s.step(at(12_000), &off, Some(Mode::Foot), false, false);
        s.step(at(13_000), &off, Some(Mode::Foot), true, false);
        assert!(s.show.is_none());
    }

    #[test]
    fn it_only_tells_what_belongs_to_the_mode_and_stays_on_the_picture() {
        let m = |s: &str, size: f32| s.chars().count() as f32 * size * 0.55;
        let words = |mode, pad| {
            let mut out = Vec::new();
            rows(&mut out, &m, 1920.0, mode, 1.0, pad);
            for c in &out {
                if let Cmd::Text { x, y, .. } = c {
                    // Under it the game's messages and hints, from 869 down.
                    assert!(*x > 1450.0 && *x < 1890.0 && *y > 380.0 && *y < 805.0, "{x} {y}");
                }
            }
            out.into_iter().filter_map(|c| if let Cmd::Text { text, .. } = c { Some(text) } else { None }).collect::<Vec<_>>()
        };
        for pad in [None, Some(Style::PlayStation), Some(Style::Xbox)] {
            assert!(words(Mode::Foot, pad).iter().any(|w| w == "Sprint"));
            let car = words(Mode::Car, pad);
            assert!(car.iter().any(|w| w == "Handbrake") && !car.iter().any(|w| w == "Sprint" || w == "Crouch"));
            for m in [Mode::Foot, Mode::Car, Mode::Bike, Mode::Boat, Mode::Air] {
                assert!(["Phone", "Map"].iter().all(|n| words(m, pad).iter().any(|w| w == n)), "{m:?}");
            }
        }
    }

    #[test]
    fn a_pads_buttons_are_the_games_own() {
        // As read from his game, on foot, on the layout he plays with.
        let has = |list: &[(&str, usize)]| list.iter().map(|(n, b)| (crate::game::action(&format!("INPUT_{n}")), 1u16 << b)).collect::<HashMap<_, _>>();
        let foot = has(&[("SPRINT", 10), ("JUMP", 6), ("DUCK", 5), ("RELOAD", 7), ("ENTER", 4), ("COVER", 11), ("PHONE", 0)]);
        let own = padmap::Map::default();
        let rows = pad_rows(Mode::Foot, Some(&foot), &own, Arms::default());
        let of = |l: &str| rows.iter().find(|r| r.0 == l).map(|r| r.1);
        assert_eq!((of("Crouch"), of("Sprint"), of("Jump")), (Some(Face(1)), Some(Cap("L3", "LS")), Some(Face(0))));
        assert_eq!(of("Shoot"), None, "nothing to shoot with now");
        assert_eq!(of("Phone"), Some(Way(0)));
        // The other layout.
        let other = has(&[("SPRINT", 6), ("JUMP", 7), ("DUCK", 10), ("RELOAD", 5)]);
        assert_eq!(pad_rows(Mode::Foot, Some(&other), &own, Arms::default()).iter().find(|r| r.0 == "Crouch").unwrap().1, Cap("L3", "LS"));
        let car = has(&[("VEH_CAR_ACCELERATE", 12), ("VEH_CAR_BRAKE", 9), ("VEH_CAR_AIM", 9), ("VEH_HORN", 10)]);
        let rows = pad_rows(Mode::Car, Some(&car), &own, Arms::default());
        assert_eq!(rows.iter().filter(|r| r.1 == Cap("L2", "LT")).map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Brake and aim"]);
        assert!(rows.iter().any(|r| r.0 == "Phone"));
        // Two buttons that changed places are told as they are pressed.
        let mut mine = own;
        mine.give(padmap::RB, padmap::RT);
        let rows = pad_rows(Mode::Car, None, &mine, Arms::default());
        let of = |l: &str| rows.iter().find(|r| r.0 == l).map(|r| r.1);
        assert_eq!((of("Shoot"), of("Accelerate")), (Some(Cap("R2", "RT")), Some(Cap("R1", "RB"))));
    }

    /// Every weapon of ours is told with the key and the button that fire it,
    /// and only in an aircraft that has it.
    #[test]
    fn our_weapons_are_told_where_they_are() {
        let p = keys::Preset::stock();
        let all = Arms { gun: true, missiles: true, fixed: false };
        // An Apache's wheels stay where they are.
        let apache = Arms { fixed: true, ..all };
        assert!(!key_rows(&p, Mode::Air, apache).iter().any(|r| r.0 == "Landing gear") && key_rows(&p, Mode::Air, all).iter().any(|r| r.0 == "Landing gear"));
        assert!(!pad_rows(Mode::Air, None, &padmap::Map::default(), apache).iter().any(|r| r.0 == "Landing gear"));
        let of = |mode, arms| key_rows(&p, mode, arms);
        let air = of(Mode::Air, all);
        let key = |l: &str| air.iter().find(|r| r.0 == l).map(|r| r.1.clone());
        assert_eq!((key("Gun"), key("Rockets"), key("Missile")), (Some(vec!["Left click"]), Some(vec!["B"]), Some(vec!["T"])));
        assert_eq!((key("Throttle up, down"), key("Nose down, up")), (Some(vec!["W", "S"]), Some(vec!["Shift", "Ctrl"])));
        assert_eq!((key("Fire"), key("Look behind"), key("Weapon wheel")), (None, Some(vec!["C"]), Some(vec!["Tab"])));
        // No key does two of them.
        let mut keys: Vec<_> = air.iter().flat_map(|r| r.1.clone()).collect();
        let n = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), n, "{air:?}");
        let jet = of(Mode::Air, Arms { gun: false, missiles: true, fixed: false });
        assert!(jet.iter().any(|r| r.0 == "Fire") && jet.iter().any(|r| r.0 == "Missile") && !jet.iter().any(|r| r.0 == "Gun"));
        assert!(!of(Mode::Air, Arms::default()).iter().any(|r| ["Gun", "Rockets", "Missile"].contains(&r.0)));
        assert!(!of(Mode::Car, Arms::default()).iter().any(|r| r.1.len() != 1));

        let pad = pad_rows(Mode::Air, None, &padmap::Map::default(), all);
        let at = |l: &str| pad.iter().find(|r| r.0 == l).map(|r| r.1);
        assert_eq!((at("Gun"), at("Rockets"), at("Missile")), (Some(Cap("R1", "RB")), Some(Way(1)), Some(Face(0))));
        assert_eq!((at("Fire"), at("Landing gear")), (None, Some(Cap("L3", "LS"))));
        // Every choice in the settings has a place here.
        for (names, n) in [(&gun::GUN_BUTTONS[..], 1), (&gun::ROCKET_BUTTONS[..], 2), (&missile::BUTTONS[..], 2)] {
            assert_eq!(names.iter().filter(|b| ["R1", "D-pad right", "Cross"].iter().any(|s| b.starts_with(s))).count(), n);
        }
    }

    #[test]
    fn every_button_has_one_job_and_words() {
        for m in &keys::MODES[..padmap::MODES] {
            let all = jobs(*m, Style::PlayStation);
            let mut at: Vec<_> = all.iter().map(|j| j.0).collect();
            at.sort();
            assert_eq!(at, (0..padmap::MENU).collect::<Vec<_>>(), "{m:?}");
            assert!(all.iter().all(|j| !j.1.is_empty()));
        }
    }
}
