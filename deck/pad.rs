// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Controllers: what is held, whose symbols to show, and what each button
//! does. The trainer's own reading of the pads stays; this listens to it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::{Duration, Instant};

use super::{Deck, store};
use crate::input::*;
use crate::model::{Backend, Input, Kind, Menu, Value};
use crate::overlay::Cmd;

/// Whose symbols are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Xbox,
    PlayStation,
}

/// A button by its place on the pad, whatever is printed on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    /// The d-pad, with the arms that matter lit.
    Sides,
    Uprights,
    Menu,
}

/// One look at every pad together, sticks -1..1 with up positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub buttons: u16,
    pub x: f32,
    pub y: f32,
    pub left: f32,
    pub right: f32,
}

impl Sample {
    fn merge(self, o: Sample) -> Sample {
        let far = |a: f32, b: f32| if a.abs() >= b.abs() { a } else { b };
        Sample {
            buttons: self.buttons | o.buttons,
            x: far(self.x, o.x),
            y: far(self.y, o.y),
            left: self.left.max(o.left),
            right: self.right.max(o.right),
        }
    }

    pub fn active(&self) -> bool {
        self.buttons != 0 || self.x.abs() > 0.5 || self.y.abs() > 0.5 || self.left > 0.4 || self.right > 0.4
    }
}

struct Seen {
    xinput: Sample,
    raw: Sample,
    xinput_here: Option<Instant>,
    sony_here: Option<Instant>,
    sony_used: Option<Instant>,
    /// Since when an XInput pad is used with no PlayStation pad moving along.
    /// One that does move along is the real pad behind a virtual Xbox one.
    alone: Option<Instant>,
    /// Every XInput pad is made by a program and a real PlayStation pad is
    /// connected, perhaps hidden from the game: that is the one in hand.
    behind: bool,
}

static SEEN: Mutex<Seen> = Mutex::new(Seen {
    xinput: Sample { buttons: 0, x: 0.0, y: 0.0, left: 0.0, right: 0.0 },
    raw: Sample { buttons: 0, x: 0.0, y: 0.0, left: 0.0, right: 0.0 },
    xinput_here: None,
    sony_here: None,
    sony_used: None,
    alone: None,
    behind: false,
});
/// The slow look at raw pads goes on, to tell whose pad it is: from the
/// start until the menu first closes, then while it is open.
static WATCH: AtomicBool = AtomicBool::new(true);
static STICK: AtomicU16 = AtomicU16::new(0);
/// The stick was seen at rest since the menu opened. Until then it steers
/// nothing: a pad that is stuck, or still held from the game, must not send
/// the menu running.
static RESTED: AtomicBool = AtomicBool::new(false);

fn seen() -> std::sync::MutexGuard<'static, Seen> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn within(at: Option<Instant>, ms: u64) -> bool {
    at.is_some_and(|t| t.elapsed() < Duration::from_millis(ms))
}

pub fn watching() -> bool {
    WATCH.load(Ordering::Relaxed)
}

/// Every XInput slot answered: their pads together.
pub fn xinput(pads: &[Sample]) {
    let all = pads.iter().fold(Sample::default(), |a, p| a.merge(*p));
    let mut s = seen();
    s.xinput = all;
    if pads.is_empty() {
        return;
    }
    s.xinput_here = Some(Instant::now());
    if all.active() {
        if within(s.sony_used, 3000) {
            s.alone = None;
        } else {
            s.alone.get_or_insert_with(Instant::now);
        }
    }
}

/// The pads read past XInput: vendor, buttons, axes 0..1 (left stick, right
/// stick, triggers).
pub fn raw(pads: &[(u16, u16, [f64; 8])]) {
    let mut s = seen();
    s.raw = Sample::default();
    for (vendor, buttons, a) in pads {
        // Nothing sent yet: every axis at zero is no place a stick rests.
        let silent = a[..4].iter().all(|v| *v == 0.0);
        let a = if silent { &[0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0] } else { a };
        let p = Sample {
            buttons: *buttons,
            x: (a[0] * 2.0 - 1.0) as f32,
            y: (1.0 - a[1] * 2.0) as f32,
            left: a[4] as f32,
            right: a[5] as f32,
        };
        s.raw = s.raw.merge(p);
        if *vendor == 0x054C {
            s.sony_here = Some(Instant::now());
            if p.active() {
                s.sony_used = Some(Instant::now());
                s.alone = None;
            }
        }
    }
}

/// Asks Windows, every few seconds, what is really plugged in: programs that
/// turn a PlayStation pad into an Xbox one hide the real pad from games, but
/// not from the device list. Reads names only; opens nothing.
#[cfg(windows)]
pub fn look_behind() {
    static AT: Mutex<Option<Instant>> = Mutex::new(None);
    if !watching() || within(*AT.lock().unwrap_or_else(|e| e.into_inner()), 3000) {
        return;
    }
    *AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let made: Vec<bool> = devices::present("USB")
        .iter()
        .filter(|id| id.contains("VID_045E") && !id.contains("IG_") && !id.contains("MI_"))
        .filter_map(|id| devices::parent(id))
        .map(|p| p.starts_with("ROOT\\"))
        .collect();
    let sony = devices::present("HID").iter().any(|id| real_sony(id));
    seen().behind = sony && !made.is_empty() && made.iter().all(|m| *m);
}

/// A DualSense or DualSense Edge by any road, or a DualShock 4 by Bluetooth:
/// by cable a DualShock 4 cannot be told from a program's imitation.
fn real_sony(id: &str) -> bool {
    let vendor = id.contains("VID_054C") || id.contains("VID&0002054C");
    let sense = ["0CE6", "0DF2"].iter().any(|p| id.contains(&format!("PID_{p}")) || id.contains(&format!("PID&{p}")));
    let shock = id.contains("00001124") && ["05C4", "09CC"].iter().any(|p| id.contains(&format!("PID&{p}")));
    vendor && (sense || shock)
}

#[cfg(windows)]
mod devices {
    #[link(name = "cfgmgr32")]
    unsafe extern "system" {
        fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
        fn CM_Get_Device_ID_ListW(filter: *const u16, out: *mut u16, len: u32, flags: u32) -> u32;
        fn CM_Locate_DevNodeW(node: *mut u32, id: *const u16, flags: u32) -> u32;
        fn CM_Get_Parent(parent: *mut u32, node: u32, flags: u32) -> u32;
        fn CM_Get_Device_IDW(node: u32, out: *mut u16, len: u32, flags: u32) -> u32;
    }
    /// One enumerator's devices, those present now.
    const FLAGS: u32 = 0x1 | 0x100;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn present(enumerator: &str) -> Vec<String> {
        let name = wide(enumerator);
        let mut len = 0;
        // SAFETY: a NUL-ended filter, and a buffer of the length asked for.
        unsafe {
            if CM_Get_Device_ID_List_SizeW(&mut len, name.as_ptr(), FLAGS) != 0 || len == 0 || len > 1 << 20 {
                return Vec::new();
            }
            let mut out = vec![0u16; len as usize];
            if CM_Get_Device_ID_ListW(name.as_ptr(), out.as_mut_ptr(), len, FLAGS) != 0 {
                return Vec::new();
            }
            out.split(|c| *c == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf16_lossy(s).to_uppercase()).collect()
        }
    }

    pub fn parent(id: &str) -> Option<String> {
        let id = wide(id);
        let (mut node, mut up, mut out) = (0, 0, [0u16; 260]);
        // SAFETY: a NUL-ended id and local outs; the length leaves the NUL.
        unsafe {
            (CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) == 0
                && CM_Get_Parent(&mut up, node, 0) == 0
                && CM_Get_Device_IDW(up, out.as_mut_ptr(), 259, 0) == 0)
                .then(|| String::from_utf16_lossy(&out).trim_end_matches('\0').to_uppercase())
        }
    }
}

/// The pad as the game itself was given it, before anything was hidden.
static GAME: Mutex<Option<(Sample, [f32; 2], Instant)>> = Mutex::new(None);

/// The game read its pad: XInput's button bits; triggers, left stick, right
/// stick.
pub fn game(buttons: u16, axes: &[f32; 6]) {
    let s = Sample { buttons, x: axes[2], y: axes[3], left: axes[0], right: axes[1] };
    *GAME.lock().unwrap_or_else(|e| e.into_inner()) = Some((s, [axes[4], axes[5]], Instant::now()));
}

/// The game's own pad, for one nobody else can read: the port may keep a
/// DualSense to itself. It also turns keys and mouse buttons into pad
/// buttons, so it is not listened to while any of those is down.
fn from_game() -> Option<Sample> {
    let (s, _, at) = (*GAME.lock().unwrap_or_else(|e| e.into_inner()))?;
    if at.elapsed() > Duration::from_millis(250) || !s.active() || crate::poll::any_key() {
        return None;
    }
    Some(s)
}

/// Both sticks and the triggers as the trainer read them itself, or else as
/// the game has them: noclip and the editor fly by these.
#[allow(clippy::type_complexity)]
pub fn sticks(own: Option<(f32, f32, f32, f32, f32, f32)>) -> Option<(f32, f32, f32, f32, f32, f32)> {
    if own.is_some_and(|(a, b, c, d, e, f)| [a, b, c, d, e, f].iter().any(|v| *v != 0.0)) || crate::poll::any_key() {
        return own;
    }
    let game = *GAME.lock().unwrap_or_else(|e| e.into_inner());
    let Some((s, right, _)) = game.filter(|g| g.2.elapsed() < Duration::from_millis(250)) else { return own };
    let calm = |v: f32, zone: f32| if v.abs() <= zone { 0.0 } else { v.signum() * ((v.abs() - zone) / (1.0 - zone)).min(1.0) };
    Some((calm(s.x, 0.24), calm(s.y, 0.24), calm(right[0], 0.24), calm(right[1], 0.24), calm(s.left, 0.12), calm(s.right, 0.12)))
}

/// The pads now. Raw ones count only where the trainer reads them itself:
/// elsewhere they are looked at too seldom to steer by.
pub fn sample() -> Sample {
    let own = {
        let s = seen();
        if crate::knobs::pad_backend() == 1 { s.xinput.merge(s.raw) } else { s.xinput }
    };
    if own.active() { own } else { from_game().unwrap_or(own) }
}

/// The trainer's own look at the buttons, or else the game's.
pub fn buttons(own: u16) -> u16 {
    if own != 0 { own } else { from_game().map_or(0, |s| s.buttons) }
}

fn told(pick: usize, s: &Seen) -> Style {
    match pick {
        1 => Style::Xbox,
        2 => Style::PlayStation,
        _ if within(s.sony_used, 3000) => Style::PlayStation,
        _ if s.behind => Style::PlayStation,
        // Long enough for the slow look to have caught a pad behind it.
        _ if s.alone.is_some_and(|t| t.elapsed() > Duration::from_millis(400)) => Style::Xbox,
        _ if within(s.sony_here, 10_000) || s.sony_used.is_some() => Style::PlayStation,
        _ => Style::Xbox,
    }
}

pub fn style() -> Style {
    let pick = store::get().pad_icons;
    told(pick, &seen())
}

/// Whether any pad is connected.
fn here() -> bool {
    let s = seen();
    within(s.xinput_here, 10_000) || within(s.sony_here, 10_000)
}

/// `buttons` for the combinations that open things, see `padmap::combine`.
pub fn combine(buttons: u16, free: bool) -> u16 {
    // The triggers only matter where something changed places.
    let triggers = if super::padmap::any() { let s = sample(); (s.left > 0.5, s.right > 0.5) } else { (false, false) };
    super::padmap::combine(buttons, triggers, free)
}

/// The button to hold for them on foot, where it is not RB.
fn moved(second: usize) -> Option<String> {
    let map = super::keys::active().pads[super::keys::Mode::Foot as usize];
    super::padmap::combination(&map, second, style())
}

/// The menu was closed: whoever moved the button it opens with is told where
/// it is now, once.
pub fn closed() {
    static TOLD: Mutex<Option<String>> = Mutex::new(None);
    if !here() {
        return;
    }
    let now = moved(super::padmap::A);
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if *told != now {
        crate::knobs::show_notice(match &now {
            Some(pair) => format!("On foot, {pair} opens ViceDeck now."),
            None => format!("{} opens ViceDeck again.", if style() == Style::Xbox { "RB + A" } else { "R1 + Cross" }),
        });
        *told = now;
    }
}

/// `buttons` with the left stick pressing the d-pad while the menu is open.
pub fn steer(buttons: u16, open: bool) -> u16 {
    if !open {
        STICK.store(0, Ordering::Relaxed);
        RESTED.store(false, Ordering::Relaxed);
        return buttons;
    }
    let s = sample();
    let (x, y) = (s.x, s.y);
    if x.abs().max(y.abs()) < 0.3 {
        RESTED.store(true, Ordering::Relaxed);
    } else if !RESTED.load(Ordering::Relaxed) {
        return buttons;
    }
    let now = if x.abs().max(y.abs()) < 0.4 {
        0
    } else {
        let to = if x.abs() > y.abs() {
            if x > 0.0 { PAD_RIGHT } else { PAD_LEFT }
        } else if y > 0.0 {
            PAD_UP
        } else {
            PAD_DOWN
        };
        // Pushed well over to start, let halfway back to stop.
        if x.abs().max(y.abs()) > 0.6 || STICK.load(Ordering::Relaxed) == to { to } else { 0 }
    };
    STICK.store(now, Ordering::Relaxed);
    buttons | now
}

/// "R1 + Cross" or "RB + A"; none without a pad.
pub fn open_words() -> String {
    if !here() {
        if super::runtime::separate_toggle() { return "Ctrl+M opens ViceDeck".into(); }
        return "F4 or Insert opens ViceDeck".into();
    }
    let pair = moved(super::padmap::A).unwrap_or_else(|| match style() {
        Style::Xbox => "RB + A".into(),
        Style::PlayStation => "R1 + Cross".into(),
    });
    format!("{} or {pair} opens ViceDeck", super::runtime::toggle_label())
}

/// Whose controller is in hand; none when it is the keyboard.
pub fn in_hand() -> Option<Style> {
    here().then(style)
}

/// The start-up line, with the buttons of the pad in hand.
pub fn open_hint(out: &mut Vec<Cmd>, measure: &dyn Fn(&str, f32) -> f32) {
    use super::tokens as t;
    let style = here().then(style);
    let (y, tall, size) = (16.0, 40.0, 17.0);
    let mid = y + tall / 2.0;
    let mut parts = Vec::new();
    let mut x = 16.0 + 18.0;
    let word = |x: &mut f32, parts: &mut Vec<Cmd>, s: &str, c| {
        super::hud::text(parts, *x, mid, s, size, size, c);
        *x += measure(s, size);
    };
    let cap = |x: &mut f32, parts: &mut Vec<Cmd>, s: &str| {
        let w = measure(s, 15.0) + 16.0;
        parts.push(Cmd::RoundRect { x: *x, y: mid - 12.0, w, h: 24.0, radius: 7.0, colour: t::CONTROL });
        super::hud::text(parts, *x + 8.0, mid, s, 15.0, 15.0, t::TEXT);
        *x += w;
    };
    cap(&mut x, &mut parts, super::runtime::toggle_label());
    if let Some(style) = style {
        x += 9.0;
        word(&mut x, &mut parts, "or", t::DIM);
        x += 9.0;
        let hold = super::keys::active().pads[super::keys::Mode::Foot as usize].at(super::padmap::RB);
        // With A itself it is the old pair, only the other way round.
        let moved = !matches!(hold, super::padmap::RB | super::padmap::A);
        cap(&mut x, &mut parts, if moved { super::padmap::name(hold, style) } else { super::widgets::shoulder(Button::RightShoulder, style) });
        x += 6.0;
        word(&mut x, &mut parts, "+", t::DIM);
        x += 6.0;
        parts.push(Cmd::RoundRect { x, y: mid - 12.0, w: 24.0, h: 24.0, radius: 12.0, colour: t::CONTROL });
        match style {
            Style::Xbox => {
                let w = measure("A", 15.0);
                super::hud::text(&mut parts, x + 12.0 - w / 2.0, mid, "A", 15.0, 15.0, t::PAD_XBOX[0]);
            }
            Style::PlayStation => {
                for (a, b) in [(-1.0, 1.0), (1.0, -1.0)] {
                    parts.push(Cmd::Line {
                        x1: x + 12.0 + 5.0 * a, y1: mid - 5.0, x2: x + 12.0 + 5.0 * b, y2: mid + 5.0,
                        width: 2.0, colour: t::PAD_SONY[0],
                    });
                }
            }
        }
        x += 24.0;
    }
    x += 11.0;
    word(&mut x, &mut parts, "opens ViceDeck", t::TEXT);
    out.push(Cmd::RoundRect { x: 16.0, y, w: x + 18.0 - 16.0, h: tall, radius: 20.0, colour: t::alpha(t::WINDOW, 0.9) });
    out.append(&mut parts);
}

/// What the buttons did last, between two looks.
#[derive(Default)]
pub struct Pad {
    was: u16,
    triggers: (bool, bool),
    /// RB went down here and A has not joined it: letting go is a press.
    shoulder: bool,
    primed: bool,
    /// A button was just given away on the Keys page: until everything is let
    /// go it means nothing else.
    eat: bool,
    /// The button that opens the menu with A went down in here, and A has not
    /// joined it: let go alone, it is a press like any other.
    opener: bool,
}

/// The on-screen keyboard: three rows of thirteen, the last three being
/// space, delete and done.
pub const KEYBOARD: [&str; 3] = ["abcdefghijklm", "nopqrstuvwxyz", "0123456789 <>"];

impl Deck {
    /// One look at the pads, before their directions go through `navigate`.
    pub fn pad(&mut self, menu: &mut Menu, b: &mut dyn Backend, s: Sample) -> bool {
        WATCH.store(menu.is_open() || !self.pad.primed && !self.entered, Ordering::Relaxed);
        if !menu.is_open() {
            // Buttons down at the opening are not presses in it.
            (self.pad.primed, self.keyboard, self.keyboard_done, self.side) = (false, None, false, false);
            return false;
        }
        let was = std::mem::replace(&mut self.pad.was, s.buttons);
        let triggers = std::mem::replace(&mut self.pad.triggers, (s.left > 0.5, s.right > 0.5));
        if !std::mem::replace(&mut self.pad.primed, true) {
            (self.pad.was, self.pad.shoulder, self.pad.opener) = (s.buttons, false, false);
            return false;
        }
        let mut changed = false;
        if s.active() {
            let style = Some(style());
            if self.using != style {
                (self.using, self.hover, self.dirty) = (style, super::Hit::None, true);
                changed = true;
            }
        }
        let pressed = s.buttons & !was;
        let typing = menu.entry_typing() || self.board_types();
        if !typing {
            (self.keyboard, self.keyboard_done) = (None, false);
        } else if self.using.is_some() && self.keyboard.is_none() && !self.keyboard_done {
            self.keyboard = Some((0, 0));
            self.dirty = true;
        }

        if s.buttons == 0 && s.left.max(s.right) < 0.3 {
            self.pad.eat = false;
        }
        if self.boards.keys.waits_pad() {
            let hit = super::padmap::pressed(s.buttons, was, s.left > 0.5 && !triggers.0, s.right > 0.5 && !triggers.1);
            if let Some(button) = hit {
                self.boards.keys.caught_pad(button);
                (self.pad.eat, self.pad.shoulder, self.dirty) = (true, false, true);
            }
            return changed | hit.is_some();
        }
        if self.pad.eat {
            return changed;
        }

        // What opened the menu closes it, and the first of the two does
        // nothing of its own on the way: on the Keys page Square takes a key
        // away, and so walking lost its W.
        let mut pressed = pressed;
        if let Some(hold) = (s.buttons | was != 0).then(super::padmap::opener).flatten() {
            if s.buttons & hold != 0 && pressed & PAD_A != 0 {
                (self.pad.opener, self.pad.eat, self.dirty) = (false, true, true);
                return menu.handle(Input::Toggle, b) | changed;
            }
            if pressed & hold != 0 {
                self.pad.opener = true;
            }
            pressed &= !hold;
            if was & hold != 0 && s.buttons & hold == 0 && std::mem::take(&mut self.pad.opener) {
                pressed |= hold;
            }
        }
        // The window large, and back.
        if pressed & crate::input::PAD_BACK != 0 && s.buttons & PAD_RB == 0 {
            self.toggle_zoom();
            self.dirty = true;
            return true;
        }
        // RB opens the menu's own chord: it counts when let go alone.
        if pressed & PAD_RB != 0 {
            self.pad.shoulder = true;
        }
        if s.buttons & PAD_A != 0 {
            self.pad.shoulder = false;
        }
        let right = was & PAD_RB != 0 && s.buttons & PAD_RB == 0 && std::mem::take(&mut self.pad.shoulder);
        if pressed & PAD_LB != 0 || right {
            self.finish_edit(menu, b, false);
            return self.section(menu, b, right) | changed;
        }
        if let Some(_at) = self.keyboard {
            if pressed & PAD_X != 0 {
                changed |= self.type_back(menu);
            }
            if pressed & PAD_Y != 0 {
                changed |= self.type_char(menu, ' ');
            }
            if pressed & PAD_START != 0 {
                changed |= self.keyboard_finish(menu, b);
            }
            return changed;
        }
        if self.editing() {
            return changed;
        }
        for (now, was, down) in [(s.left > 0.5, triggers.0, false), (s.right > 0.5, triggers.1, true)] {
            if now && !was {
                changed |= self.board_turn(menu, down) || menu.mouse_page(down);
            }
        }
        if pressed & PAD_START != 0 && self.board(menu).is_some() {
            return self.board_options(menu) | changed;
        }
        if pressed & PAD_Y != 0 {
            changed |= self.board_star(menu) || menu.toggle_favourite();
        }
        if pressed & PAD_X != 0 && !self.side && self.board_square(menu) {
            changed = true;
        } else if pressed & PAD_X != 0 {
            self.side = false;
            changed |= menu.search_open();
            (self.keyboard, self.keyboard_done) = (Some((0, 0)), false);
            self.dirty = true;
        }
        changed
    }

    /// The section before or after this one, round and round.
    fn section(&mut self, menu: &mut Menu, b: &mut dyn Backend, next: bool) -> bool {
        if menu.deck_searching() {
            menu.handle(Input::Back, b);
        }
        let sections = menu.view(b).categories;
        let count = sections.len() + 1;
        let at = if menu.deck_favourites() { Some(0) } else { sections.iter().position(|c| c.active).map(|i| i + 1) };
        let to = match (at, next) {
            (Some(i), true) => (i + 1) % count,
            (Some(i), false) => (i + count - 1) % count,
            (None, true) => 1,
            (None, false) => count - 1,
        };
        self.dirty = true;
        self.go(menu, b, to)
    }

    /// Opens section `to`: the favourites, then the trainer's own.
    pub(super) fn go(&mut self, menu: &mut Menu, b: &mut dyn Backend, to: usize) -> bool {
        // Out of the search first: the trainer counts differently from its
        // front page, and leaving the search may land there.
        if menu.deck_searching() {
            menu.handle(Input::Back, b);
        }
        if to > 0 {
            menu.deck_leave_favourites();
        }
        match to {
            0 => menu.favourites_open(),
            i => menu.mouse_category(i - 1 + usize::from(menu.depth() == 0), b),
        }
    }

    /// A direction, A or B from a pad. `None`: the trainer's own answer fits.
    pub(super) fn pad_input(&mut self, menu: &mut Menu, b: &mut dyn Backend, input: Input) -> Option<bool> {
        if !menu.is_open() || input == Input::Toggle {
            return None;
        }
        if self.pad.eat {
            return Some(true);
        }
        if let Some((row, col)) = self.keyboard {
            self.dirty = true;
            self.keyboard = Some(match input {
                Input::Up => ((row + 2) % 3, col),
                Input::Down => ((row + 1) % 3, col),
                Input::Left => (row, (col + 12) % 13),
                Input::Right => (row, (col + 1) % 13),
                Input::Back => {
                    self.keyboard = None;
                    if self.board_types() {
                        self.board_key(super::Key::Escape);
                        return Some(true);
                    }
                    return Some(menu.entry_cancel());
                }
                _ => {
                    return Some(match KEYBOARD[row].as_bytes()[col] {
                        b'<' => self.type_back(menu),
                        b'>' => self.keyboard_finish(menu, b),
                        c => self.type_char(menu, c as char),
                    });
                }
            });
            return Some(true);
        }
        if self.edit.is_some() {
            return Some(match input {
                Input::Select => self.finish_edit(menu, b, true),
                Input::Back => self.finish_edit(menu, b, false),
                _ => self.turn_digit(menu, input),
            });
        }
        if self.side {
            self.dirty = true;
            match input {
                Input::Up => _ = self.section(menu, b, false),
                Input::Down => _ = self.section(menu, b, true),
                Input::Back => return Some(menu.close()),
                Input::Left => {}
                _ => self.side = false,
            }
            return Some(true);
        }
        if let Some(done) = self.board_input(menu, input) {
            return Some(done);
        }
        let front = menu.depth() <= 1 && !menu.deck_searching() || menu.deck_favourites();
        // Back from a section's rows goes to the sections, and from there
        // out: the same way everywhere.
        if front && input == Input::Back {
            (self.side, self.dirty) = (true, true);
            return Some(true);
        }
        let Some(item) = menu.selected().cloned() else {
            if front && input == Input::Left {
                (self.side, self.dirty) = (true, true);
                return Some(true);
            }
            return None;
        };
        // Left where a row has no use for it.
        if front && input == Input::Left && matches!(item.kind, Kind::Submenu(_) | Kind::Action | Kind::Toggle) {
            (self.side, self.dirty) = (true, true);
            return Some(true);
        }
        match input {
            Input::Select if matches!(item.kind, Kind::Number { .. }) && !b.renamable(item.id) => {
                if menu.deck_pending(item.id) {
                    return Some(self.guarded_select(menu, b));
                }
                self.begin_edit(menu, b);
                if let (Some(e), Kind::Number { min, max, step, decimals, .. }) = (&mut self.edit, &item.kind) {
                    let (lo, hi) = super::number::places(*min, *max, *decimals);
                    e.place = Some((step.log10().floor() as i32).clamp(lo, hi));
                }
                Some(true)
            }
            _ => None,
        }
    }

    fn type_char(&mut self, menu: &mut Menu, c: char) -> bool {
        if self.board_types() {
            self.board_key(super::Key::Char(c));
            return true;
        }
        menu.entry_char(c)
    }

    fn type_back(&mut self, menu: &mut Menu) -> bool {
        if self.board_types() {
            self.board_key(super::Key::Backspace);
            return true;
        }
        menu.entry_backspace()
    }

    fn keyboard_finish(&mut self, menu: &mut Menu, b: &mut dyn Backend) -> bool {
        (self.keyboard, self.keyboard_done, self.dirty) = (None, true, true);
        if self.board_types() {
            self.board_key(super::Key::Enter);
            return true;
        }
        // A name is kept; a search leaves its results to walk through.
        if menu.entry_renaming() { menu.handle(Input::Select, b) } else { true }
    }

    fn turn_digit(&mut self, menu: &Menu, input: Input) -> bool {
        let Some(&Kind::Number { min, max, decimals, .. }) = menu.selected().map(|i| &i.kind) else { return false };
        let Some(e) = &mut self.edit else { return false };
        let (lo, hi) = super::number::places(min, max, decimals);
        let place = e.place.unwrap_or(0).clamp(lo, hi);
        let place = match input {
            Input::Left => (place + 1).min(hi),
            Input::Right => (place - 1).max(lo),
            _ => place,
        };
        e.place = Some(place);
        if matches!(input, Input::Up | Input::Down) {
            let by = 10f64.powi(place) * if input == Input::Up { 1.0 } else { -1.0 };
            let grid = 10f64.powi(i32::from(decimals));
            let v = super::number::read(&e.text).unwrap_or(min) + by;
            e.text = super::number::show(((v * grid).round() / grid).clamp(min, max), decimals, "");
            e.all = false;
        }
        self.dirty = true;
        true
    }

    /// What the bottom line says now: the buttons and what each does.
    pub(super) fn hints(&self, menu: &Menu, b: &dyn Backend) -> Vec<(Vec<Hint>, &'static str)> {
        use Button::*;
        let one = |b: Button| vec![Hint::Pad(b)];
        let item = menu.selected();
        if let Some(b) = self.board(menu).filter(|_| self.keyboard.is_none() && !self.side) {
            return self.board_hints(b, self.using.is_some());
        }
        if self.using.is_none() {
            let key = |k: &'static str| vec![Hint::Key(k)];
            if self.edit.is_some() {
                return vec![(key("Enter"), "Apply"), (key("Esc"), "Cancel")];
            }
            if menu.entry_typing() {
                return vec![(key("Enter"), "Open"), (key("Esc"), "Cancel")];
            }
            let mut out = vec![
                (key("Enter"), "Select"),
                (key("Backspace"), "Back"),
                (key("H"), "Favourite"),
                (vec![Hint::Key("Ctrl"), Hint::Key("F")], "Search"),
                (key(super::runtime::toggle_label()), "Close"),
            ];
            if super::body::is_body_page(menu) {
                out.insert(0, (key("Drag game"), "Camera"));
            }
            return out;
        }
        if self.keyboard.is_some() {
            return vec![(one(South), "Type"), (one(West), "Delete"), (one(North), "Space"), (one(Menu), "Done"), (one(East), "Cancel")];
        }
        if self.edit.is_some() {
            return vec![(one(Uprights), "Change"), (one(Sides), "Digit"), (one(South), "Apply"), (one(East), "Cancel")];
        }
        if self.side {
            return vec![(one(Uprights), "Section"), (one(South), "Open"), (one(East), "Close")];
        }
        let mut out = Vec::new();
        if let Some(i) = item {
            let pending = menu.deck_pending(i.id);
            match i.kind {
                Kind::Submenu(_) => out.push((one(South), "Open")),
                Kind::Action => out.push((one(South), "Select")),
                Kind::Toggle => {
                    let on = matches!(b.value(i.id), Value::Bool(true));
                    out.push((one(South), if on { "Turn off" } else { "Turn on" }));
                }
                Kind::Choice(_) => {
                    out.push((one(Sides), "Change"));
                    if pending {
                        out.push((one(South), "Apply"));
                    }
                }
                Kind::Number { .. } => {
                    out.push((one(Sides), "Change"));
                    out.push((one(South), if pending { "Apply" } else { "Edit" }));
                }
            }
        }
        let front = menu.depth() <= 1 && !menu.deck_searching() || menu.deck_favourites();
        out.push((one(East), if front { "Sections" } else { "Back" }));
        out.push((vec![Hint::Pad(LeftShoulder), Hint::Pad(RightShoulder)], "Section"));
        out.push((one(West), "Search"));
        if item.is_some() {
            out.push((one(North), "Favourite"));
        }
        if menu.page().items.len() > menu.visible() {
            out.push((vec![Hint::Pad(LeftTrigger), Hint::Pad(RightTrigger)], "Page"));
        }
        if super::body::is_body_page(menu) {
            out.push((vec![Hint::Key("R-Stick")], "Camera"));
        }
        out.push(size_hint(self.using.unwrap_or(Style::PlayStation)));
        out
    }
}

/// The button that makes the window large and small again.
pub fn size_hint(style: Style) -> (Vec<Hint>, &'static str) {
    (vec![Hint::Key(if style == Style::Xbox { "View" } else { "Create" })], "Size")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hint {
    Pad(Button),
    Key(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Option<Instant> {
        Instant::now().checked_sub(Duration::from_millis(ms))
    }

    fn none() -> Seen {
        Seen { xinput: Sample::default(), raw: Sample::default(), xinput_here: None, sony_here: None, sony_used: None, alone: None, behind: false }
    }

    #[test]
    fn the_real_pad_behind_a_virtual_one_is_named() {
        // An Xbox pad on its own.
        assert_eq!(told(0, &Seen { xinput_here: at(0), alone: at(600), ..none() }), Style::Xbox);
        // A DualSense seen through a virtual Xbox pad: both move.
        assert_eq!(told(0, &Seen { xinput_here: at(0), sony_here: at(50), sony_used: at(50), ..none() }), Style::PlayStation);
        // The first moment, before the slow look: no flash of the wrong one.
        assert_eq!(told(0, &Seen { xinput_here: at(0), sony_here: at(50), alone: at(30), ..none() }), Style::PlayStation);
        // A DualSense lying on the desk while an Xbox pad plays.
        assert_eq!(told(0, &Seen { xinput_here: at(0), sony_here: at(50), sony_used: at(9000), alone: at(900), ..none() }), Style::Xbox);
        // The DualSense hidden from the game, a virtual Xbox pad in its place.
        assert_eq!(told(0, &Seen { xinput_here: at(0), alone: at(900), behind: true, ..none() }), Style::PlayStation);
        // The player's own word wins.
        assert_eq!(told(1, &Seen { sony_used: at(0), ..none() }), Style::Xbox);
        assert_eq!(told(2, &Seen { alone: at(900), ..none() }), Style::PlayStation);
    }

    #[test]
    fn a_real_playstation_pad_is_told_from_an_imitation() {
        assert!(real_sony("HID\\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0CE6\\8&F52BB90&4&0000"));
        assert!(real_sony("HID\\VID_054C&PID_0CE6&MI_03\\7&1&0&0000"));
        assert!(!real_sony("HID\\VID_054C&PID_05C4&REV_0100\\2&130C1E12&0&0000"));
        assert!(!real_sony("HID\\VID_045E&PID_028E&IG_00\\3&17161442&0&0000"));
    }

    /// The DualSense nobody has touched, and a stick stuck since before the
    /// menu opened: neither walks through the menu.
    #[test]
    fn a_silent_or_stuck_stick_moves_nothing() {
        let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
        raw(&[(0x054C, 0, [0.0; 8])]);
        {
            let s = seen();
            assert_eq!((s.raw.x, s.raw.y), (0.0, 0.0));
            assert!(s.sony_here.is_some() && s.sony_used.is_none());
        }
        let push = |y: f32| xinput(&[Sample { y, ..Default::default() }]);
        steer(0, false);
        push(1.0);
        for _ in 0..3 {
            assert_eq!(steer(0, true), 0, "held since before the opening");
        }
        push(0.0);
        assert_eq!(steer(0, true), 0);
        push(1.0);
        assert_eq!(steer(0, true), PAD_UP);
        push(0.0);
        steer(0, false);
    }

    /// The tests that touch the shared look at the pads, one at a time.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn the_keyboard_is_whole() {
        assert!(KEYBOARD.iter().all(|r| r.len() == 13));
        let all: String = KEYBOARD.concat();
        assert!(('a'..='z').chain('0'..='9').chain([' ', '<', '>']).all(|c| all.contains(c)));
    }
}
