// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Controller buttons that change places, on their own for walking, cars,
//! bikes, boats and aircraft. The game asks for its pad at one door; there
//! the button that was pressed is handed on as another one. Every button
//! keeps a job: two change places, none is ever lost.
//!
//! Only while playing: in menus, shops, on the map, the phone and the weapon
//! wheel each button is itself, as the game's own prompts say there.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use super::keys::{self, Mode};
use super::pad::Style;

pub const COUNT: usize = 16;
// The game's numbers for the buttons, as its own table has them.
pub const UP: usize = 0;
pub const RIGHT: usize = 1;
pub const DOWN: usize = 2;
pub const LEFT: usize = 3;
pub const Y: usize = 4;
pub const B: usize = 5;
pub const A: usize = 6;
pub const X: usize = 7;
pub const LB: usize = 8;
pub const LT: usize = 9;
pub const LS: usize = 10;
pub const RB: usize = 11;
pub const RT: usize = 12;
pub const RS: usize = 13;
pub const VIEW: usize = 14;
/// The pause menu: it stays where it is, so everybody finds back.
pub const MENU: usize = 15;

/// The names presets use, Xbox's.
const NAMES: [&str; COUNT] = ["Up", "Right", "Down", "Left", "Y", "B", "A", "X", "LB", "LT", "LS", "RB", "RT", "RS", "View", "Menu"];
const SONY: [&str; COUNT] = [
    "D-pad up", "D-pad right", "D-pad down", "D-pad left", "Triangle", "Circle", "Cross", "Square", "L1", "L2", "L3", "R1", "R2", "R3", "Create", "Options",
];
const XBOX: [&str; COUNT] = [
    "D-pad up", "D-pad right", "D-pad down", "D-pad left", "Y", "B", "A", "X", "LB", "LT", "Left stick", "RB", "RT", "Right stick", "View", "Menu",
];

/// GameInput's bits; the triggers have none, they are axes.
const BITS: [u32; COUNT] = [0x40, 0x200, 0x80, 0x100, 0x20, 0x08, 0x04, 0x10, 0x400, 0, 0x1000, 0x800, 0, 0x2000, 0x02, 0x01];
/// XInput's, as the menu reads them.
const MENU_BITS: [u16; COUNT] = [0x1, 0x8, 0x2, 0x4, 0x8000, 0x2000, 0x1000, 0x4000, 0x100, 0, 0x40, 0x200, 0, 0x80, 0x20, 0x10];

pub fn name(button: usize, style: Style) -> &'static str {
    let names = if style == Style::Xbox { &XBOX } else { &SONY };
    names.get(button).copied().unwrap_or("")
}

/// What is printed on it, where that is letters.
pub fn cap(button: usize, style: Style) -> &'static str {
    match button {
        LS if style == Style::Xbox => "LS",
        RS if style == Style::Xbox => "RS",
        b if b >= LB => name(b, style),
        _ => "",
    }
}

pub fn trigger(button: usize) -> bool {
    matches!(button, LT | RT)
}

/// Which button of the menu's own reading was pressed.
pub fn pressed(now: u16, was: u16, left: bool, right: bool) -> Option<usize> {
    (0..COUNT).find(|b| match *b {
        LT => left,
        RT => right,
        b => now & !was & MENU_BITS[b] != 0,
    })
}

/// By the button pressed: the one the game is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map([u8; COUNT]);

impl Default for Map {
    fn default() -> Map {
        Map(std::array::from_fn(|i| i as u8))
    }
}

impl Map {
    pub fn plain(&self) -> bool {
        *self == Map::default()
    }

    /// The button to press for what the game calls `button`.
    pub fn at(&self, button: usize) -> usize {
        self.0.iter().position(|g| usize::from(*g) == button).unwrap_or(button)
    }

    /// `press` does from now on what `button` does in the game. The two
    /// change places: the answer is what moved and where to.
    pub fn give(&mut self, button: usize, press: usize) -> Option<(usize, usize)> {
        if button >= MENU || press >= MENU {
            return None;
        }
        let old = self.at(button);
        if old == press {
            return None;
        }
        let other = usize::from(self.0[press]);
        self.0.swap(old, press);
        Some((other, old))
    }

    fn pack(self) -> u64 {
        self.0.iter().enumerate().fold(0, |a, (i, g)| a | u64::from(*g) << (i * 4))
    }
    fn unpack(v: u64) -> Map {
        Map(std::array::from_fn(|i| (v >> (i * 4) & 0xF) as u8))
    }

    /// The lines of a preset: the game's button, then where it is now.
    pub fn write(&self) -> String {
        (0..MENU).filter(|b| self.at(*b) != *b).map(|b| format!("{} = {}\r\n", NAMES[b], NAMES[self.at(b)])).collect()
    }

    /// One such line. Whatever a file says, no button is ever lost.
    pub fn read(&mut self, button: &str, press: &str) {
        let of = |s: &str| NAMES.iter().position(|n| n.eq_ignore_ascii_case(s.trim()));
        if let (Some(b), Some(p)) = (of(button), of(press)) {
            self.give(b, p);
        }
    }
}

/// The modes that have buttons of their own.
pub const MODES: usize = 5;
pub type Maps = [Map; MODES];

const PLAIN: u64 = 0xFEDC_BA98_7654_3210;
static MAPS: [AtomicU64; MODES] = [const { AtomicU64::new(PLAIN) }; MODES];
/// Any of them is not plain.
static ANY: AtomicBool = AtomicBool::new(false);
/// The game is being played now, as last looked.
static PLAYS: AtomicBool = AtomicBool::new(false);

/// The preset in use has these.
pub fn publish(maps: &Maps) {
    for (a, m) in MAPS.iter().zip(maps) {
        a.store(m.pack(), Ordering::Relaxed);
    }
    ANY.store(maps.iter().any(|m| !m.plain()), Ordering::Release);
}

pub fn any() -> bool {
    ANY.load(Ordering::Acquire)
}

/// Told several times a second: no menu, no map, no phone. What it was.
pub fn playing(yes: bool) -> bool {
    PLAYS.swap(yes, Ordering::Relaxed)
}

/// The buttons in use for `mode`.
pub fn of(mode: Mode) -> Map {
    MAPS.get(mode as usize).map_or(Map::default(), |m| Map::unpack(m.load(Ordering::Relaxed)))
}

/// The button that is held for ViceDeck's own combinations. They were made for
/// RB, which the game only wants tapped. Once aiming or shooting has moved
/// there it is held all the time, and every run or jump would be a
/// combination: they go where RB's own job went.
static HOLD: AtomicU8 = AtomicU8::new(RB as u8);

/// Told by the menu's own beat: the buttons, the triggers, and whether nothing
/// of ViceDeck is open (in there RB is RB). The answer has RB down when the
/// button for the combinations is.
pub fn combine(buttons: u16, triggers: (bool, bool), free: bool) -> u16 {
    let want = if free && any() && crate::trainer_enabled() { keys::now().map_or(RB, |m| of(m).at(RB)) } else { RB };
    let hold = usize::from(HOLD.load(Ordering::Relaxed));
    let hold = settle(buttons, triggers, hold, want);
    HOLD.store(hold as u8, Ordering::Relaxed);
    let drives = free && matches!(keys::now(), Some(Mode::Car | Mode::Bike | Mode::Boat | Mode::Air));
    let joined = [A, B, VIEW].iter().any(|b| *b != hold && down(buttons, triggers, *b));
    static SINCE: Mutex<[Option<Instant>; 2]> = Mutex::new([None; 2]);
    let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    let now = [drives && down(buttons, triggers, hold), drives && joined];
    APART.store(apart(now, APART.load(Ordering::Relaxed), &mut since, Instant::now()), Ordering::Relaxed);
    combined(buttons, triggers)
}

/// In a vehicle the button for the combinations is the one that shoots, and
/// the others brake and turn: all of them are held. So there two make a
/// combination only when they go down at about the same time. This is set as
/// soon as one of them has been held alone for longer, before the next comes.
static APART: AtomicBool = AtomicBool::new(false);
const TOGETHER: Duration = Duration::from_millis(350);

/// `held`: the button for the combinations, and any of those it goes with.
fn apart(held: [bool; 2], was: bool, since: &mut [Option<Instant>; 2], now: Instant) -> bool {
    for (s, h) in since.iter_mut().zip(held) {
        *s = h.then(|| s.unwrap_or(now));
    }
    match *since {
        [None, None] => false,
        [Some(a), Some(b)] => was || a.max(b) - a.min(b) >= TOGETHER,
        [Some(t), None] | [None, Some(t)] => was || now - t >= TOGETHER,
    }
}

/// Never in the middle of a press: it would turn into another one.
fn settle(buttons: u16, triggers: (bool, bool), hold: usize, want: usize) -> usize {
    if [RB, A, B, VIEW, hold, want].iter().any(|b| down(buttons, triggers, *b)) { hold } else { want }
}

fn down(buttons: u16, triggers: (bool, bool), button: usize) -> bool {
    match button {
        LT => triggers.0,
        RT => triggers.1,
        b => buttons & MENU_BITS[b] != 0,
    }
}

/// RB and the button held for it, changed over: the same way there and back.
pub fn combined(buttons: u16, triggers: (bool, bool)) -> u16 {
    let all = turn_over(buttons, triggers, usize::from(HOLD.load(Ordering::Relaxed)));
    if APART.load(Ordering::Relaxed) { all & !MENU_BITS[RB] } else { all }
}

fn turn_over(buttons: u16, triggers: (bool, bool), hold: usize) -> u16 {
    if hold == RB || hold >= MENU {
        return buttons;
    }
    let bit = |b: usize, on: bool| if on { MENU_BITS[b] } else { 0 };
    buttons & !(MENU_BITS[RB] | MENU_BITS[hold]) | bit(RB, down(buttons, triggers, hold)) | bit(hold, down(buttons, triggers, RB))
}

/// A combination in words, for `mode`: "Square + Cross". Nothing where they
/// are as always.
pub fn combination(map: &Map, second: usize, style: Style) -> Option<String> {
    let (hold, press) = pair(map, second);
    (hold != RB).then(|| format!("{} + {}", name(hold, style), name(press, style)))
}

/// The button that opens the menu together with A, where that is one the menu
/// itself has a use for: X or Y, as the menu reads them.
pub fn opener() -> Option<u16> {
    if !any() {
        return None;
    }
    let hold = of(keys::now().filter(|m| (*m as usize) < MODES).unwrap_or(Mode::Foot)).at(RB);
    matches!(hold, X | Y).then(|| MENU_BITS[hold])
}

/// The two buttons to press for the combination of RB with `second`.
pub fn pair(map: &Map, second: usize) -> (usize, usize) {
    let hold = map.at(RB);
    // With the second one itself the pair is the old one, the other way round.
    (hold, if hold == second { RB } else { second })
}

/// A button that is down: what the game is given for it, and whether that is
/// pressed when it is a trigger that stands for a button.
type Held = [Option<(u8, bool)>; COUNT];
static HELD: Mutex<Held> = Mutex::new([None; COUNT]);

/// The pad on its way into the game: GameInput's buttons, and its axes (the
/// two triggers first). The answer is the buttons to hand on.
pub fn turn(buttons: u32, axes: &mut [f32; 6]) -> u32 {
    if !any() || !crate::trainer_enabled() {
        return buttons;
    }
    let map = keys::now().map_or(Map::default(), of);
    // A key the port turned into a button is no button of the pad.
    let play = || PLAYS.load(Ordering::Relaxed) && crate::game::plays() && !crate::poll::any_key();
    step(buttons, axes, &map, &mut HELD.lock().unwrap_or_else(|e| e.into_inner()), play)
}

/// A trigger counts as down from here on, and up again from there on.
const DOWN_AT: f32 = 0.12;
const UP_AT: f32 = 0.06;
/// And as a pressed button.
const PRESS_AT: f32 = 0.5;
const LET_GO_AT: f32 = 0.35;

/// What a button means is settled when it goes down and stays until it is let
/// go: somebody who holds the button that opened the car's door is not to
/// press another one by getting in.
fn step(buttons: u32, axes: &mut [f32; 6], map: &Map, held: &mut Held, play: impl FnOnce() -> bool) -> u32 {
    let level: [f32; COUNT] = std::array::from_fn(|b| match b {
        LT => axes[0],
        RT => axes[1],
        b => f32::from(u8::from(buttons & BITS[b] != 0)),
    });
    let mut play = Some(play);
    let mut plays = None;
    let mut out = [0f32; COUNT];
    for b in 0..COUNT {
        let to = usize::from(map.0[b]);
        if level[b] <= if held[b].is_some() { UP_AT } else { DOWN_AT } {
            held[b] = None;
            // The first bit of a trigger, where it is still itself.
            if trigger(b) && to == b {
                out[b] = out[b].max(level[b]);
            }
            continue;
        }
        let (to, was) = held[b].map_or_else(
            || {
                let same = to == b || !*plays.get_or_insert_with(|| play.take().is_some_and(|p| p()));
                (if same { b } else { to }, false)
            },
            |(to, on)| (usize::from(to), on),
        );
        let on = level[b] > if was { LET_GO_AT } else { PRESS_AT };
        held[b] = Some((to as u8, on));
        out[to] = out[to].max(if trigger(to) { level[b] } else { f32::from(u8::from(on)) });
    }
    (axes[0], axes[1]) = (out[LT], out[RT]);
    let ours = BITS.iter().fold(0, |a, b| a | b);
    (0..COUNT).filter(|b| out[*b] > 0.0).fold(buttons & !ours, |a, b| a | BITS[b])
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = [None; COUNT];

    /// Buttons by number, the triggers' travel; what the game gets.
    fn go(down: &[usize], lt: f32, rt: f32, map: &Map, held: &mut Held, play: bool) -> (Vec<usize>, f32, f32) {
        let mut axes = [lt, rt, 0.25, -0.5, 0.75, 1.0];
        let bits = down.iter().fold(0x4000_0000, |a, b| a | BITS[*b]);
        let out = step(bits, &mut axes, map, held, || play);
        assert_eq!(out & 0x4000_0000, 0x4000_0000, "a bit it does not know is kept");
        assert_eq!(axes[2..], [0.25, -0.5, 0.75, 1.0], "the sticks are left alone");
        ((0..COUNT).filter(|b| out & BITS[*b] != 0).collect(), axes[0], axes[1])
    }

    #[test]
    fn two_buttons_change_places_and_none_is_lost() {
        let mut m = Map::default();
        assert_eq!(m.give(RB, RT), Some((RT, RB)));
        assert_eq!((m.at(RB), m.at(RT)), (RT, RB));
        assert_eq!(m.give(RB, RT), None);
        // A third one joins: still everybody has a place.
        assert_eq!(m.give(A, RT), Some((RB, A)));
        let mut all: Vec<_> = (0..COUNT).map(|b| m.at(b)).collect();
        all.sort();
        assert_eq!(all, (0..COUNT).collect::<Vec<_>>());
        // The pause menu stays, from both sides.
        assert_eq!((m.give(MENU, A), m.give(A, MENU), m.at(MENU)), (None, None, MENU));
    }

    /// The player's own: aim on R1, jump on Circle, cover on Square; crouching
    /// went to Cross and reloading to L2.
    #[test]
    fn aiming_with_r1_is_no_combination() {
        let bits = |b: &[usize]| b.iter().fold(0, |a, b| a | MENU_BITS[*b]);
        let mut m = Map::default();
        m.give(LT, RB);
        m.give(A, B);
        m.give(RB, X);
        assert_eq!((m.at(LT), m.at(A), m.at(RB), m.at(B), m.at(X)), (RB, B, X, A, LT));
        // In the game: held R1 aims, Circle on top of it jumps, nothing else.
        let mut h = NONE;
        assert_eq!(go(&[RB], 0.0, 0.0, &m, &mut h, true), (vec![], 1.0, 0.0));
        assert_eq!(go(&[RB, B], 0.0, 0.0, &m, &mut h, true), (vec![A], 1.0, 0.0));
        assert_eq!(go(&[RB], 0.0, 0.0, &m, &mut h, true), (vec![], 1.0, 0.0));
        assert_eq!(go(&[RB, A], 0.0, 0.0, &m, &mut h, true), (vec![B], 1.0, 0.0));
        assert_eq!(go(&[X], 0.0, 0.0, &m, &mut h, true).0, [RB]);
        assert_eq!(go(&[], 1.0, 0.0, &m, &mut h, true).0, [X]);
        let hold = m.at(RB);
        let on = |b: &[usize], l| turn_over(bits(b), (l, false), hold);
        for pair in [[RB, A], [RB, B], [RB, VIEW]] {
            assert_eq!(on(&pair, false) & bits(&[RB]), 0, "aiming and {pair:?}");
            assert_eq!(on(&[X, pair[1]], false), bits(&pair), "Square stands in for R1");
            // And what is kept from the game are the buttons really down.
            assert_eq!(on(&pair, false), bits(&[X, pair[1]]));
        }
        assert_eq!(combination(&m, A, Style::PlayStation).unwrap(), "Square + Cross");
        assert_eq!(combination(&Map::default(), A, Style::Xbox), None);
        // Cover on a trigger, and on the second button itself.
        let mut m = Map::default();
        m.give(LT, RB);
        assert_eq!(turn_over(bits(&[A]), (true, false), m.at(RB)), bits(&[RB, A]));
        assert_eq!(turn_over(bits(&[RB, A]), (false, false), m.at(RB)), bits(&[A]));
        assert_eq!(turn_over(bits(&[RB, B]), (false, false), B), bits(&[RB, B]));
        assert_eq!(turn_over(bits(&[RB, B]), (true, true), RB), bits(&[RB, B]), "as always");
        let mut m = Map::default();
        m.give(RB, A);
        assert_eq!(combination(&m, A, Style::Xbox).unwrap(), "A + RB");
    }

    /// In a vehicle R1 shoots and the others brake and turn: what is held is no
    /// half of a combination; both pressed together still are one.
    #[test]
    fn whoever_shoots_opens_nothing() {
        let t = Instant::now();
        // What is held when, milliseconds; the answer at the end of it.
        let run = |looks: &[(u64, bool, bool)]| {
            let (mut since, mut was) = ([None; 2], false);
            for (ms, gun, other) in looks {
                was = apart([*gun, *other], was, &mut since, t + Duration::from_millis(*ms));
            }
            was
        };
        // The gun, then a missile on top, and another one.
        assert!(run(&[(0, true, false), (200, true, false), (400, true, false), (500, true, true)]));
        assert!(run(&[(0, true, false), (400, true, false), (500, true, true), (600, true, false), (700, true, true)]));
        // Turning or braking first, then the gun.
        assert!(run(&[(0, false, true), (200, false, true), (400, false, true), (410, true, true)]));
        // Together, whichever is first, and held to the end.
        assert!(!run(&[(0, true, false), (150, true, true), (3000, true, true)]));
        assert!(!run(&[(0, false, true), (150, true, true), (3000, true, true)]));
        // All let go: from the start again.
        assert!(!run(&[(0, true, false), (400, true, false), (500, false, false), (510, true, true), (900, true, true)]));
    }

    /// The menu's own loop, look by look, with the player's layout.
    #[test]
    fn the_menu_opens_with_the_layout_of_the_player() {
        use crate::input::{Held, Keys};
        use crate::model::Input;
        let mut m = Map::default();
        m.give(LT, RB);
        m.give(A, B);
        m.give(RB, X);
        assert_eq!((pair(&m, A), pair(&m, B), pair(&Map::default(), A)), ((X, A), (X, B), (RB, A)));
        let bits = |b: &[usize]| b.iter().fold(0, |a, b| a | MENU_BITS[*b]);
        let opens = |downs: &[&[usize]]| {
            let (mut keys, mut hold) = (Keys::default(), RB);
            let t = std::time::Instant::now();
            downs.iter().enumerate().any(|(i, d)| {
                hold = settle(bits(d), (false, false), hold, m.at(RB));
                let held = Held::of_pad(turn_over(bits(d), (false, false), hold));
                keys.step(held, t + std::time::Duration::from_millis(16 * i as u64)).contains(&Input::Toggle)
            })
        };
        assert!(opens(&[&[], &[X], &[X, A]]), "Square, then Cross");
        assert!(opens(&[&[], &[A], &[X, A]]), "Cross, then Square");
        assert!(opens(&[&[], &[X, A]]), "both at once");
        assert!(!opens(&[&[], &[RB], &[RB, A], &[RB, B]]), "aiming");
        assert!(!opens(&[&[], &[X], &[X, B]]), "that is the emote wheel");
    }

    #[test]
    fn a_map_survives_its_file_and_its_number() {
        let mut m = Map::default();
        m.give(RB, RT);
        m.give(A, B);
        m.give(X, UP);
        assert_eq!(Map::unpack(m.pack()), m);
        assert_eq!(Map::default().pack(), PLAIN);
        let mut r = Map::default();
        for l in m.write().lines() {
            let (b, p) = l.split_once('=').unwrap();
            r.read(b, p);
        }
        assert_eq!(r, m);
        // Nonsense in the file: every button still has one place.
        let mut w = Map::default();
        for (b, p) in [("A", "B"), ("B", "B"), ("X", "B"), ("Menu", "A"), ("A", "Nose"), ("", "")] {
            w.read(b, p);
        }
        let mut all: Vec<_> = (0..COUNT).map(|b| w.at(b)).collect();
        all.sort();
        assert_eq!(all, (0..COUNT).collect::<Vec<_>>());
        assert_eq!((w.at(X), w.at(MENU)), (B, MENU));
        assert!(Map::default().write().is_empty());
    }

    #[test]
    fn the_game_is_given_the_other_button() {
        let (mut m, mut h) = (Map::default(), NONE);
        m.give(A, B);
        assert_eq!(go(&[A], 0.0, 0.0, &m, &mut h, true).0, [B]);
        assert_eq!(go(&[A, B, X], 0.0, 0.0, &m, &mut h, true).0, [B, A, X]);
        assert!(go(&[], 0.0, 0.0, &m, &mut h, true).0.is_empty());
        // In a menu, or with a key down, a button is itself.
        assert_eq!(go(&[A], 0.0, 0.0, &m, &mut h, false).0, [A]);
    }

    #[test]
    fn a_trigger_and_a_button_stand_in_for_each_other() {
        let (mut m, mut h) = (Map::default(), NONE);
        m.give(RB, RT);
        // Pulled a little it is no press yet, and lets go below that again.
        assert_eq!(go(&[], 0.0, 0.4, &m, &mut h, true), (vec![], 0.0, 0.0));
        assert_eq!(go(&[], 0.0, 0.6, &m, &mut h, true), (vec![RB], 0.0, 0.0));
        assert_eq!(go(&[], 0.0, 0.4, &m, &mut h, true), (vec![RB], 0.0, 0.0));
        assert_eq!(go(&[], 0.0, 0.3, &m, &mut h, true), (vec![], 0.0, 0.0));
        // The button is the whole trigger; the other trigger keeps its travel.
        assert_eq!(go(&[RB], 0.35, 0.0, &m, &mut h, true), (vec![], 0.35, 1.0));
        // Two triggers changed over keep their travel.
        let (mut m, mut h) = (Map::default(), NONE);
        m.give(LT, RT);
        assert_eq!(go(&[], 0.3, 0.8, &m, &mut h, true), (vec![], 0.8, 0.3));
    }

    #[test]
    fn a_held_button_keeps_its_meaning() {
        let (mut car, foot, mut h) = (Map::default(), Map::default(), NONE);
        car.give(Y, X);
        // Held from the street into the car, and only then pressed anew.
        assert_eq!(go(&[Y], 0.0, 0.0, &foot, &mut h, true).0, [Y]);
        assert_eq!(go(&[Y], 0.0, 0.0, &car, &mut h, true).0, [Y]);
        assert!(go(&[], 0.0, 0.0, &car, &mut h, true).0.is_empty());
        assert_eq!(go(&[Y], 0.0, 0.0, &car, &mut h, true).0, [X]);
        // A menu opens while it is held: still the same, then itself.
        assert_eq!(go(&[Y], 0.0, 0.0, &car, &mut h, false).0, [X]);
        assert!(go(&[], 0.0, 0.0, &car, &mut h, false).0.is_empty());
        assert_eq!(go(&[Y], 0.0, 0.0, &car, &mut h, false).0, [Y]);
    }

    #[test]
    fn a_plain_map_changes_nothing() {
        let mut h = NONE;
        for (lt, rt) in [(0.0, 0.0), (0.05, 0.1), (0.3, 0.49), (1.0, 1.0)] {
            assert_eq!(go(&[A, LB, UP], lt, rt, &Map::default(), &mut h, true), (vec![UP, A, LB], lt, rt));
        }
    }

    #[test]
    fn the_menu_knows_which_was_pressed() {
        assert_eq!(pressed(0x2000, 0, false, false), Some(B));
        assert_eq!(pressed(0x2000, 0x2000, false, false), None);
        assert_eq!(pressed(0, 0, false, true), Some(RT));
        assert_eq!(pressed(0x0010, 0, false, false), Some(MENU));
    }
}
