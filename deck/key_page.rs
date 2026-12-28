// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The key editor: a keyboard and a mouse that show what every key does, the
//! list of actions, and the presets.

use std::time::{Duration, Instant};

use super::Key;
use super::board::{Scroll, chip, field, pad};
use super::canvas::Rect;
use super::keys::{self, Mode, MODES, Preset, Trouble};
use super::pad::{Button, Hint};
use super::pad_page::BUTTON;
use super::padmap;
use super::tokens as t;
use super::widgets::{Hit, Ui};
use crate::model::Input;

// What a press means.
const PRESETS: usize = 10;
pub(super) const UNDO: usize = 11;
pub(super) const RESET: usize = 12;
const COPY: usize = 13;
const NAME: usize = 14;
const TROUBLE: usize = 15;
/// The keyboard's side of the page; one more, the controller's.
const SIDE: usize = 16;
const USE: usize = 100;
const DELETE: usize = 300;
const RENAME: usize = 500;
const KEY: usize = 1000;
pub(super) const SLOT: usize = 2000;

pub(super) const ROW: f32 = 40.0;
pub(super) const ROW_GAP: f32 = 6.0;
/// A preset's row with its gap.
const SHEET: f32 = ROW + 6.0 + ROW_GAP;

/// A key's place on the picture: key, words, width in key widths.
type Cap = (u8, &'static str, f32);
const BOARD: [&[Cap]; 5] = [
    &[(0xC0, "`", 1.0), (b'1', "1", 1.0), (b'2', "2", 1.0), (b'3', "3", 1.0), (b'4', "4", 1.0), (b'5', "5", 1.0), (b'6', "6", 1.0), (b'7', "7", 1.0), (b'8', "8", 1.0), (b'9', "9", 1.0), (b'0', "0", 1.0), (0xBD, "-", 1.0), (0xBB, "=", 1.0), (0x08, "Back", 2.0)],
    &[(0x09, "Tab", 1.5), (b'Q', "Q", 1.0), (b'W', "W", 1.0), (b'E', "E", 1.0), (b'R', "R", 1.0), (b'T', "T", 1.0), (b'Y', "Y", 1.0), (b'U', "U", 1.0), (b'I', "I", 1.0), (b'O', "O", 1.0), (b'P', "P", 1.0), (0xDB, "[", 1.0), (0xDD, "]", 1.0), (0xDC, "\\", 1.5)],
    &[(0x14, "Caps", 1.75), (b'A', "A", 1.0), (b'S', "S", 1.0), (b'D', "D", 1.0), (b'F', "F", 1.0), (b'G', "G", 1.0), (b'H', "H", 1.0), (b'J', "J", 1.0), (b'K', "K", 1.0), (b'L', "L", 1.0), (0xBA, ";", 1.0), (0xDE, "'", 1.0), (0x0D, "Enter", 2.25)],
    &[(0x10, "Shift", 2.25), (b'Z', "Z", 1.0), (b'X', "X", 1.0), (b'C', "C", 1.0), (b'V', "V", 1.0), (b'B', "B", 1.0), (b'N', "N", 1.0), (b'M', "M", 1.0), (0xBC, ",", 1.0), (0xBE, ".", 1.0), (0xBF, "/", 1.0), (0x10, "Shift", 2.75)],
    &[(0x11, "Ctrl", 1.5), (0x12, "Alt", 1.5), (0x20, "Space", 6.0), (0x12, "Alt", 1.25), (0x11, "Ctrl", 1.25), (0x25, "\u{2190}", 0.875), (0x26, "\u{2191}", 0.875), (0x28, "\u{2193}", 0.875), (0x27, "\u{2192}", 0.875)],
];
const WIDE: f32 = 15.0;

pub(super) struct Note {
    pub(super) text: String,
    pub(super) warns: bool,
    /// What moved without being asked for: said so that nobody misses it.
    pub(super) also: Option<String>,
    pub(super) at: Instant,
}

impl Note {
    fn over(&self) -> bool {
        self.at.elapsed() > if self.also.is_some() { NOTE * 2 } else { NOTE }
    }
}

/// Where the arrows and the pad are on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Zone {
    #[default]
    List,
    /// The buttons between the picture and the list.
    Line,
    /// The tabs and the preset.
    Top,
}

#[derive(Default)]
pub struct KeyPage {
    mode: usize,
    /// The action (its place) and which of its keys is being given.
    pub(super) waits: Option<(usize, usize)>,
    /// The controller's side is shown; at first whatever is in hand.
    pads: Option<bool>,
    presets: bool,
    /// The preset being named, and the name so far.
    naming: Option<(String, String)>,
    deleting: Option<String>,
    pub(super) note: Option<Note>,
    pub(super) undo: Vec<Preset>,
    pub scroll: Scroll,
    /// The action the pad or a click is on.
    pub(super) cursor: usize,
    slot: usize,
    pub(super) cols: usize,
    pub(super) seen: f32,
    /// The names as they were last drawn: a press means the place it saw.
    names: Vec<String>,
    pub(super) zone: Zone,
    /// The button the arrows are on above the list, by its number: one that
    /// goes away must not hand its press to the next one.
    pub(super) focus: usize,
    /// What was drawn up there last, left to right.
    pub(super) lines: Vec<usize>,
    tops: Vec<usize>,
    /// The rows that changed although others were asked for: marked until
    /// something else is done.
    pub(super) also: Vec<usize>,
    /// The key about to be taken away: the action, which one, and since when.
    clearing: Option<(usize, usize, Instant)>,
}

impl KeyPage {
    pub(super) fn mode(&self) -> Mode {
        MODES[self.mode.min(5)]
    }
    pub fn on_pad(&self) -> bool {
        self.pads == Some(true)
    }
    /// A button of the controller is waited for.
    pub fn waits_pad(&self) -> bool {
        self.on_pad() && self.waits()
    }

    /// The keyboard's side or the controller's, at page `mode`.
    fn face(&mut self, pads: bool, mode: usize) {
        if self.on_pad() != pads {
            self.rest();
            (self.pads, self.cursor, self.slot, self.scroll.to, self.note) = (Some(pads), 0, 0, 0.0, None);
            self.also.clear();
        }
        self.pick(if pads { mode.min(padmap::MODES - 1) } else { mode });
    }
    pub fn waits(&self) -> bool {
        self.waits.is_some()
    }
    pub fn names(&self) -> bool {
        self.naming.is_some()
    }
    pub fn rest(&mut self) {
        (self.waits, self.naming, self.deleting, self.presets) = (None, None, None, false);
    }

    /// The page is left: next time it opens for whatever is in hand then.
    pub fn leave(&mut self) {
        self.rest();
        self.also.clear();
        (self.pads, self.zone) = (None, Zone::List);
    }

    /// Waits no longer; the page stays as it is.
    pub fn stop(&mut self) {
        (self.waits, self.deleting) = (None, None);
    }

    pub(super) fn say(&mut self, text: impl Into<String>, warns: bool) {
        self.note = Some(Note { text: text.into(), warns, also: None, at: Instant::now() });
    }

    /// The same with what happened besides, and the rows it happened to.
    pub(super) fn say_also(&mut self, text: String, also: String, rows: Vec<usize>) {
        self.note = Some(Note { text, warns: false, also: Some(also), at: Instant::now() });
        self.also = rows;
    }

    /// Whether the arrows are on the button `n` above the list.
    pub(super) fn is_on(&self, n: usize) -> bool {
        self.zone != Zone::List && self.focus == n
    }

    /// The arrows are on this preset's row.
    #[cfg(test)]
    pub(super) fn chosen(&self, name: &str) -> bool {
        self.names.get(self.cursor).is_some_and(|n| n == name)
    }

    fn rise(&mut self, zone: Zone) {
        let to = match zone {
            Zone::Top if self.tops.contains(&self.mode) => Some(self.mode),
            Zone::Top => self.tops.first().copied(),
            Zone::Line => self.lines.first().copied(),
            Zone::List => None,
        };
        self.deleting = None;
        (self.zone, self.focus) = to.map_or((Zone::List, 0), |n| (zone, n));
    }

    /// The arrows above the list.
    fn go_above(&mut self, input: Input) -> bool {
        let row = if self.zone == Zone::Top { self.tops.clone() } else { self.lines.clone() };
        let Some(at) = row.iter().position(|n| *n == self.focus) else {
            self.zone = Zone::List;
            return true;
        };
        match input {
            Input::Left => self.focus = row[at.saturating_sub(1)],
            Input::Right => self.focus = row[(at + 1).min(row.len() - 1)],
            Input::Up if self.zone == Zone::Line => self.rise(Zone::Top),
            Input::Up => {}
            Input::Down if self.zone == Zone::Top && !self.presets && !self.lines.is_empty() => self.rise(Zone::Line),
            Input::Select => {
                self.act(self.focus);
                // Undone as far as it goes, or shown in the list.
                if self.focus == UNDO && self.undo.is_empty() || matches!(self.focus, TROUBLE | PRESETS) {
                    self.zone = Zone::List;
                }
            }
            _ => self.zone = Zone::List,
        }
        true
    }

    pub fn moved(&self) -> bool {
        // Once more when a message's time is up.
        self.note.as_ref().is_some_and(Note::over)
    }

    pub(super) fn change(&mut self, f: impl FnOnce(&mut Preset)) -> bool {
        if !self.on_pad() && super::runtime::current().launcher_keys() {
            self.say(keys::LAUNCHER_KEYS, true);
            return false;
        }
        let old = keys::active();
        let mut p = old.clone();
        f(&mut p);
        if p == old {
            return true;
        }
        match keys::keep(p) {
            Ok(_) => {
                if self.undo.len() == 40 {
                    self.undo.remove(0);
                }
                self.undo.push(old);
                true
            }
            Err(e) => {
                self.say(e, true);
                false
            }
        }
    }

    /// Starts waiting for a key for `action`.
    fn ask(&mut self, action: usize, slot: usize) {
        if !self.on_pad() && super::runtime::current().launcher_keys() {
            return self.say(keys::LAUNCHER_KEYS, true);
        }
        self.also.clear();
        (self.cursor, self.slot, self.waits, self.note) = (action, slot, Some((action, slot)), None);
    }

    pub fn caught(&mut self, vk: u8) {
        if self.on_pad() {
            match vk {
                0x1B => self.waits = None,
                _ => self.say("Press a button on the controller, or click one above.", true),
            }
            return;
        }
        let Some((at, slot)) = self.waits else { return };
        let Some(line) = keys::lines(self.mode()).get(at).copied() else { return };
        let (mode, action) = (line.mode, line.action);
        // Esc leaves, except for the one action it belongs to.
        if vk == 0x1B && action.entry != "Menu" {
            self.waits = None;
            return;
        }
        if vk == 0x2E {
            self.waits = None;
            self.change(|p| p.clear(mode, action.entry, slot));
            return;
        }
        if let Some(why) = Preset::refuses(mode, action, vk) {
            self.say(why, true);
            return;
        }
        self.waits = None;
        let mut lost = Vec::new();
        if !self.change(|p| lost = p.give(mode, action, slot, vk)) {
            return;
        }
        let now = keys::active();
        let bare: Vec<_> = lost.iter().filter(|(m, a)| now.keys(*m, a.entry).is_empty()).collect();
        let key = keys::shown(vk);
        let told = |(m, a): &(Mode, &'static keys::Action)| if *m == mode { a.label.to_owned() } else { format!("{} ({})", a.label, m.label()) };
        let lines = keys::lines(mode);
        let rows = lost.iter().filter_map(|(m, a)| lines.iter().position(|l| l.mode == *m && l.action == *a)).collect();
        match (bare.as_slice(), lost.as_slice()) {
            ([], []) => match ours(vk) {
                Some(what) => self.say(format!("{key} is now {}, but it also {what}.", action.label), true),
                None => self.say(format!("{key} is now {}.", action.label), false),
            },
            ([], l) => {
                let who = l.iter().map(told).collect::<Vec<_>>().join(" and ");
                self.say_also(format!("{key} is now {}.", action.label), format!("No longer {who}"), rows);
            }
            (b, _) => {
                let who = b.iter().map(|l| told(l)).collect::<Vec<_>>().join(" and ");
                let verb = if b.len() == 1 { "has" } else { "have" };
                self.say_also(format!("{key} is now {}.", action.label), format!("{who} {verb} no key any more"), rows);
            }
        }
    }

    pub fn key(&mut self, key: Key) {
        let Some((from, text)) = &mut self.naming else { return };
        match key {
            Key::Char(c) if text.chars().count() < 28 => text.push(c),
            Key::Char(_) => {}
            Key::Backspace => _ = text.pop(),
            Key::Escape => self.naming = None,
            Key::Enter => {
                let (from, to) = (from.clone(), text.clone());
                self.naming = None;
                if to.trim().is_empty() {
                    return;
                }
                if let Err(e) = keys::rename(&from, &to) {
                    self.say(e, true);
                }
                // The steps back carry the old name.
                self.undo.clear();
            }
        }
    }

    pub fn presets(&mut self) {
        let open = !self.presets;
        self.rest();
        self.presets = open;
        self.also.clear();
        (self.scroll.to, self.cursor, self.slot, self.zone) = (0.0, 0, 0, Zone::List);
    }

    pub fn turn(&mut self, next: bool) {
        // Through all of one side, then on to the other.
        let last = |pads: bool| if pads { padmap::MODES - 1 } else { MODES.len() - 1 };
        let on = self.on_pad();
        match (next, self.mode) {
            (true, m) if m >= last(on) => self.face(!on, 0),
            (true, m) => self.pick(m + 1),
            (false, 0) => self.face(!on, last(!on)),
            (false, m) => self.pick(m - 1),
        }
    }

    fn pick(&mut self, mode: usize) {
        self.rest();
        if self.mode != mode {
            (self.mode, self.cursor, self.slot, self.scroll.to, self.note) = (mode, 0, 0, 0.0, None);
            self.also.clear();
        }
    }

    pub fn clear_here(&mut self) {
        if self.presets || self.zone != Zone::List {
            return;
        }
        self.also.clear();
        if self.on_pad() {
            return self.pad_back();
        }
        let slot = self.slot;
        if let Some(line) = keys::lines(self.mode()).get(self.cursor) {
            let (mode, a) = (line.mode, line.action);
            let have = keys::active().keys(mode, a.entry).to_vec();
            let slot = slot.min(have.len().saturating_sub(1));
            let Some(vk) = have.get(slot) else { return self.say(format!("{} has no key to take away.", a.label), false) };
            let (key, at) = (keys::shown(*vk), (self.cursor, slot));
            // Asked twice: it is one press next to everything else.
            if !self.clearing.take().is_some_and(|(c, s, since)| (c, s) == at && since.elapsed() < NOTE) {
                self.clearing = Some((at.0, at.1, Instant::now()));
                let button = padmap::name(padmap::X, super::pad::style());
                return self.say(format!("Press {button} again to take {key} away from {}.", a.label), true);
            }
            if self.change(|p| p.clear(mode, a.entry, slot)) {
                let left = if have.len() > 1 { "lost a key" } else { "has no key any more" };
                self.say_also(format!("{key} is free now."), format!("{} {left}", a.label), vec![at.0]);
            }
        }
    }

    /// Shows `at` in the list.
    pub(super) fn show(&mut self, at: usize) {
        self.cursor = at;
        let row = (at / self.cols.max(1)) as f32;
        self.scroll.reveal(row * (ROW + ROW_GAP), ROW, self.seen);
    }

    /// The mouse on a spot of the page.
    pub fn press(&mut self, n: usize) {
        self.zone = Zone::List;
        self.act(n);
    }

    fn act(&mut self, n: usize) {
        if self.on_pad() && (BUTTON..BUTTON + padmap::COUNT).contains(&n) {
            self.deleting = None;
            return self.pad_press(n - BUTTON);
        }
        // A key on the picture, while one is waited for, is that key.
        if self.waits.is_some() && (KEY..KEY + 256).contains(&n) {
            return self.caught((n - KEY) as u8);
        }
        let waited = self.waits.take();
        if self.naming.is_some() && n != NAME {
            self.key(Key::Enter);
        }
        if !(DELETE..DELETE + 200).contains(&n) {
            self.deleting = None;
        }
        match n {
            0..=5 => self.pick(n),
            PRESETS => self.presets(),
            SIDE => self.face(false, self.mode),
            n if n == SIDE + 1 => self.face(true, self.mode),
            RESET if self.on_pad() => self.pad_reset(),
            UNDO => {
                self.also.clear();
                if let Some(p) = self.undo.pop() {
                    let back = if p.is_stock() {
                        keys::switch(keys::STOCK);
                        Ok(())
                    } else {
                        keys::keep(p).map(|_| ())
                    };
                    match back {
                        Ok(()) => self.say("Undone.", false),
                        Err(e) => self.say(e, true),
                    }
                }
            }
            RESET => {
                self.also.clear();
                let mode = self.mode();
                if self.change(|p| p.reset(mode)) {
                    self.say(format!("{} controls reset to default.", mode.label()), false);
                }
            }
            COPY => match keys::copy() {
                Ok(p) => {
                    self.undo.clear();
                    self.naming = Some((p.name.clone(), p.name));
                }
                Err(e) => self.say(e, true),
            },
            TROUBLE => {
                let all = keys::active().troubles();
                // Those of this page first, each press the next one.
                let mode = self.mode();
                let here: Vec<_> = all.iter().filter(|t| t.mode() == mode).collect();
                let Some(tr) = here.first().copied().or(all.first()) else { return };
                let m = tr.mode();
                self.pick(MODES.iter().position(|x| *x == m).unwrap_or(0));
                let (Trouble::Missing(_, a) | Trouble::Twice(_, _, a, _)) = tr;
                if let Some(i) = keys::actions(m).iter().position(|x| x == *a) {
                    self.show(i);
                }
            }
            SLOT.. => {
                let (a, s) = ((n - SLOT) / 4, (n - SLOT) % 4);
                self.cursor = a;
                if s < keys::SLOTS && waited != Some((a, s)) {
                    self.ask(a, s);
                }
            }
            KEY.. => {
                let mode = self.mode();
                let used = keys::active().uses(mode, (n - KEY) as u8);
                match used.first() {
                    Some((m, a)) => {
                        match keys::lines(mode).iter().position(|l| l.mode == *m && l.action == *a) {
                            Some(i) => self.show(i),
                            None => self.say(format!("{} is {}, under Menus.", keys::shown((n - KEY) as u8), a.label), false),
                        }
                    }
                    None => self.say(format!("{} does nothing here. Pick an action, then this key.", keys::shown((n - KEY) as u8)), false),
                }
            }
            RENAME.. => {
                if let Some(name) = self.names.get(n - RENAME).cloned() {
                    self.naming = Some((name.clone(), name));
                }
            }
            DELETE.. => {
                if let Some(name) = self.names.get(n - DELETE).cloned() {
                    if self.deleting.as_ref() == Some(&name) {
                        keys::delete(&name);
                        self.undo.clear();
                        self.deleting = None;
                    } else {
                        self.deleting = Some(name);
                    }
                }
            }
            USE.. => self.take(n - USE),
            _ => {}
        }
    }

    fn take(&mut self, at: usize) {
        if let Some(name) = self.names.get(at).cloned() {
            self.cursor = at;
            keys::switch(&name);
            self.undo.clear();
            self.say(format!("{name} is in use."), false);
        }
    }

    pub fn go(&mut self, input: Input) -> bool {
        if self.waits.is_some() {
            if input == Input::Back {
                self.waits = None;
            }
            return true;
        }
        if self.zone != Zone::List {
            return self.go_above(input);
        }
        if self.presets {
            // Below the last one is the button for a new one; behind each, the
            // two for its name and its end.
            let (n, at) = (self.names.len(), self.cursor);
            let behind = if self.names.get(at).is_some_and(|p| p != keys::STOCK) { 2 } else { 0 };
            if input != Input::Select {
                self.deleting = None;
            }
            match input {
                Input::Up if at == 0 => self.rise(Zone::Top),
                Input::Up | Input::Down => {
                    (self.cursor, self.slot) = (if input == Input::Up { at - 1 } else { (at + 1).min(n) }, 0);
                    self.scroll.reveal(self.cursor.min(n.saturating_sub(1)) as f32 * SHEET, SHEET, self.seen);
                }
                Input::Left => self.slot = self.slot.saturating_sub(1),
                Input::Right => self.slot = (self.slot + 1).min(behind),
                Input::Select => match self.slot.min(behind) {
                    _ if at >= n => self.act(COPY),
                    0 => self.take(at),
                    1 => self.act(RENAME + at),
                    _ => self.act(DELETE + at),
                },
                Input::Back => self.presets(),
                Input::Toggle => {}
            }
            return true;
        }
        if self.on_pad() {
            let (n, cols, at) = (self.pad_count(), self.cols.max(1), self.cursor);
            match input {
                Input::Select => self.ask(at, 0),
                Input::Right if at % cols + 1 < cols && at + 1 < n => self.show(at + 1),
                Input::Left if at % cols > 0 => self.show(at - 1),
                Input::Up if at >= cols => self.show(at - cols),
                Input::Down if at + cols < n => self.show(at + cols),
                Input::Up => self.rise(Zone::Line),
                Input::Down | Input::Left | Input::Right => {}
                _ => return false,
            }
            return true;
        }
        let list = keys::lines(self.mode());
        let (n, cols) = (list.len(), self.cols.max(1));
        let slots = if list[self.cursor.min(n - 1)].action.single { 1 } else { keys::SLOTS };
        match input {
            Input::Select => self.ask(self.cursor, self.slot.min(slots - 1)),
            Input::Right if self.slot + 1 < slots => self.slot += 1,
            Input::Right if self.cursor % cols + 1 < cols && self.cursor + 1 < n => {
                self.slot = 0;
                self.show(self.cursor + 1);
            }
            Input::Left if self.slot > 0 && slots > 1 => self.slot -= 1,
            Input::Left if self.cursor % cols > 0 => {
                self.slot = if list[self.cursor - 1].action.single { 0 } else { keys::SLOTS - 1 };
                self.show(self.cursor - 1);
            }
            Input::Up if self.cursor >= cols => self.show(self.cursor - cols),
            Input::Down if self.cursor + cols < n => self.show(self.cursor + cols),
            Input::Up => self.rise(Zone::Line),
            Input::Down | Input::Left | Input::Right => {}
            _ => return false,
        }
        true
    }

    pub fn hints(&self, with_pad: bool) -> Vec<(Vec<Hint>, &'static str)> {
        use Button::*;
        let key = |k: &'static str| vec![Hint::Key(k)];
        if with_pad && self.zone != Zone::List {
            return vec![(pad(South), "Select"), (pad(Sides), "Move"), (pad(East), "To the list")];
        }
        if self.on_pad() && !self.presets && self.naming.is_none() {
            return self.pad_hints(with_pad);
        }
        if self.waits.is_some() {
            return if with_pad { vec![(pad(East), "Cancel")] } else { vec![(key("Esc"), "Cancel"), (key("Delete"), "No key")] };
        }
        if self.naming.is_some() && !with_pad {
            return vec![(key("Enter"), "Done"), (key("Esc"), "Cancel")];
        }
        if !with_pad {
            return vec![(key("Enter"), "Change"), (key("Backspace"), "Back")];
        }
        if self.presets {
            let what = match self.slot {
                _ if self.cursor >= self.names.len() => "Create",
                0 => "Use",
                1 => "Rename",
                _ => "Delete",
            };
            return vec![(pad(South), what), (pad(Sides), "Move"), (pad(East), "Close")];
        }
        vec![
            (pad(South), "Change"), (pad(West), "Take the key away"), (pad(North), "Presets"),
            (vec![Hint::Pad(LeftTrigger), Hint::Pad(RightTrigger)], "Page"), (pad(Menu), "Helper"), (pad(East), "Back"),
        ]
    }

    /// The keyboard or the controller; how wide the switch is.
    fn sides(&mut self, ui: &mut Ui, x: f32, y: f32) -> f32 {
        let w = 38.0;
        ui.c.round(Rect::new(x, y, w * 2.0, 32.0), 16.0, t::WELL);
        let at = ui.m.spring((Hit::Cell(SIDE), 3), if self.on_pad() { 1.0 } else { 0.0 });
        let accent = ui.accent;
        ui.c.round(Rect::new(x + at * w, y, w, 32.0), 16.0, accent);
        for i in 0..2 {
            let (hit, b) = (Hit::Cell(SIDE + i), Rect::new(x + i as f32 * w, y, w, 32.0));
            self.tops.push(SIDE + i);
            if self.is_on(SIDE + i) {
                ring(ui, b, 16.0);
                ui.c.round(b, 16.0, if self.on_pad() == (i == 1) { ui.accent } else { t::WELL });
            }
            let g = ui.glow(hit);
            let on = if i == 1 { at } else { 1.0 - at };
            let ink = t::mix(t::mix(t::DIM, t::TEXT, g), t::ON_ACCENT, on.clamp(0.0, 1.0));
            if i == 0 {
                ui.c.icon(crate::vector::Icon::Keyboard, b.cx(), b.cy(), 19.0, ink);
            } else {
                gamepad(ui, b.cx(), b.cy(), ink);
            }
            ui.hit(b, hit);
        }
        w * 2.0
    }

    pub fn paint(&mut self, ui: &mut Ui, r: Rect, with_pad: bool) {
        self.pads.get_or_insert(with_pad);
        if self.on_pad() {
            self.mode = self.mode.min(padmap::MODES - 1);
        }
        let p = keys::active();
        let mode = self.mode();
        let troubles = if self.on_pad() { Vec::new() } else { p.troubles() };
        (self.tops, self.lines) = (Vec::new(), Vec::new());
        let mut x = r.x + self.sides(ui, r.x, r.y) + 10.0;
        // The modes, each with a mark when something is wrong in it.
        for (i, m) in MODES.iter().enumerate().take(if self.on_pad() { padmap::MODES } else { MODES.len() }) {
            let bad = troubles.iter().any(|t| t.mode() == *m);
            self.tops.push(i);
            if self.is_on(i) {
                let w = ui.width(m.label(), false, t::T_SMALL) + if bad { 38.0 } else { 26.0 };
                ring(ui, Rect::new(x, r.y, w, 32.0), 16.0);
            }
            x += chip(ui, x, r.y, Hit::Cell(i), m.label(), self.mode == i, bad) + 6.0;
        }
        // The preset, right.
        let room = r.right() - x - 6.0;
        let label = keys::preset_label(&p.name);
        let words = if room > 230.0 { format!("Preset: {label}") } else { label.to_owned() };
        let w = (ui.width(&words, false, t::T_SMALL) + 44.0).min(room.max(90.0));
        let b = Rect::new(r.right() - w, r.y, w, 32.0);
        self.tops.push(PRESETS);
        if self.is_on(PRESETS) {
            ring(ui, b, 16.0);
        }
        let g = ui.glow(Hit::Cell(PRESETS));
        ui.c.round(b, 16.0, t::mix(t::CONTROL, t::CONTROL_HOVER, g.max(if self.presets { 1.0 } else { 0.0 })));
        ui.label(b.x + 14.0, b.cy(), w - 42.0, &words, false, t::T_SMALL, t::TEXT);
        let (cx, d) = (b.right() - 17.0, if self.presets { -2.0 } else { 2.0 });
        ui.c.stroke(&[(cx - 4.0, b.cy() - d), (cx, b.cy() + d), (cx + 4.0, b.cy() - d)], 1.7, t::DIM);
        ui.hit(b, Hit::Cell(PRESETS));

        let mut y = r.y + 44.0;
        if self.presets {
            return self.sheet(ui, Rect::new(r.x, y, r.w, r.bottom() - y), &p, with_pad);
        }
        if self.on_pad() {
            return self.pad_paint(ui, Rect::new(r.x, y, r.w, r.bottom() - y), with_pad);
        }
        y += self.picture(ui, Rect::new(r.x, y, r.w, 0.0), &p, mode) + 8.0;
        self.line(ui, Rect::new(r.x, y, r.w, 32.0), &p, &troubles);
        y += 40.0;
        self.actions(ui, Rect::new(r.x, y, r.w, r.bottom() - y), &p, mode, &troubles, with_pad);
    }

    /// The keyboard and the mouse; how tall they are.
    fn picture(&mut self, ui: &mut Ui, r: Rect, p: &Preset, mode: Mode) -> f32 {
        let mouse = 116.0;
        let unit = (r.w - mouse - 14.0) / WIDE;
        let h = (unit * 0.82).clamp(26.0, 40.0);
        let current: Vec<u8> = keys::lines(mode).get(self.cursor).map(|l| p.keys(l.mode, l.action.entry).to_vec()).unwrap_or_default();
        let key = |ui: &mut Ui, k: Rect, vk: u8, words: &str| {
            let hit = Hit::Cell(KEY + usize::from(vk));
            let uses = p.uses(mode, vk);
            let g = ui.glow(hit);
            let here = current.iter().any(|c| *c == vk || matches!((c, vk), (0xA0 | 0xA1, 0x10) | (0xA2 | 0xA3, 0x11) | (0xA4 | 0xA5, 0x12)));
            let twice = uses.iter().filter(|u| u.0 == mode).count() > 1 && p.troubles().iter().any(|t| matches!(t, Trouble::Twice(m, k, ..) if *m == mode && *k == vk));
            let a = ui.m.ease((hit, 2), if here { 1.0 } else { 0.0 });
            let rest = if twice { t::WARN } else if uses.is_empty() { t::WELL } else { t::CONTROL };
            let accent = ui.accent;
            ui.c.round(k, 7.0, t::mix(t::mix(rest, t::CONTROL_HOVER, g * 0.8), accent, a));
            let ink = if here || twice { t::ON_ACCENT } else if uses.is_empty() { t::FAINT } else { t::TEXT };
            ui.centred(k, words, false, 13.0, ink);
            ui.hit(k, hit);
        };
        for (n, row) in BOARD.iter().enumerate() {
            let mut x = r.x;
            for (vk, words, w) in row.iter() {
                let k = Rect::new(x, r.y + n as f32 * (h + 4.0), w * unit - 4.0, h);
                key(ui, k, *vk, words);
                x += w * unit;
            }
        }
        let tall = 5.0 * (h + 4.0) - 4.0;
        // The mouse: its two buttons, the wheel between them, the thumb's.
        let m = Rect::new(r.right() - mouse, r.y, mouse, tall);
        let top = tall * 0.44;
        let side = (mouse - 34.0) / 2.0;
        key(ui, Rect::new(m.x, m.y, side - 4.0, top), 0x01, "Left");
        key(ui, Rect::new(m.right() - side + 4.0, m.y, side - 4.0, top), 0x02, "Right");
        let (wx, third) = (m.x + side, (top - 8.0) / 3.0);
        key(ui, Rect::new(wx, m.y, 34.0, third), 0x0E, "\u{2191}");
        key(ui, Rect::new(wx, m.y + third + 4.0, 34.0, third), 0x04, "Mid");
        key(ui, Rect::new(wx, m.y + 2.0 * (third + 4.0), 34.0, third), 0x0F, "\u{2193}");
        let low = (tall - top - 8.0) / 2.0;
        key(ui, Rect::new(m.x, m.y + top + 4.0, mouse, low), 0x06, "Mouse 5");
        key(ui, Rect::new(m.x, m.y + top + 8.0 + low, mouse, low), 0x05, "Mouse 4");
        tall
    }

    /// One line under the picture: what is asked, said, pointed at or wrong.
    fn line(&mut self, ui: &mut Ui, r: Rect, p: &Preset, troubles: &[Trouble]) {
        let mode = self.mode();
        let max = self.line_buttons(ui, r);
        let over = match ui.hover {
            Hit::Cell(n) if (KEY..KEY + 256).contains(&n) => Some((n - KEY) as u8),
            _ => None,
        };
        if let Some((at, _)) = self.waits {
            let a = keys::lines(mode)[at];
            let accent = ui.accent;
            let (text, ink) = match &self.note {
                Some(n) => (n.text.clone(), t::WARN),
                None => (format!("Press a key or mouse button for {}, or click it above.", a.label), accent),
            };
            ui.label(r.x + 2.0, r.cy(), max, &text, false, t::T_BODY, ink);
        } else if let Some(n) = &self.note {
            said(ui, r, max, n);
        } else if let Some(why) = keys::trouble() {
            ui.label(r.x + 2.0, r.cy(), max, &why, false, t::T_SMALL, t::WARN);
        } else if let Some(vk) = over {
            let uses = p.uses(mode, vk);
            let leans = matches!(mode, Mode::Car | Mode::Bike | Mode::Boat) && matches!(vk, 0x10 | 0x11) && uses.is_empty();
            // vodka's own, and not to be moved.
            let what: String = if leans { if vk == 0x10 { "leans forward, always".into() } else { "leans back, always".into() } } else if uses.is_empty() { "nothing".into() } else { uses.iter().map(|u| u.1.label).collect::<Vec<_>>().join(", ") };
            ui.label(r.x + 2.0, r.cy(), max, &format!("{}: {what}", keys::shown(vk)), false, t::T_SMALL, t::TEXT);
        } else if !troubles.is_empty() {
            let here = troubles.iter().find(|t| t.mode() == mode);
            let tr = here.unwrap_or(&troubles[0]);
            let place = if here.is_some() { String::new() } else { format!("{}: ", tr.mode().label()) };
            let more = if troubles.len() > 1 { format!(", and {} more", troubles.len() - 1) } else { String::new() };
            let text = format!("{place}{}{more}", tr.say());
            let w = (ui.width(&text, false, t::T_SMALL) + 46.0).min(max);
            let b = Rect::new(r.x, r.y + 1.0, w, 30.0);
            self.lines.insert(0, TROUBLE);
            if self.is_on(TROUBLE) {
                ring(ui, b, t::R_CONTROL);
                ui.c.round(b, t::R_CONTROL, t::WINDOW);
            }
            let g = ui.glow(Hit::Cell(TROUBLE));
            ui.c.round(b, t::R_CONTROL, t::alpha(t::WARN, 0.16 + 0.1 * g));
            let (cx, cy) = (b.x + 17.0, b.cy());
            ui.c.stroke(&[(cx, cy - 6.5), (cx + 7.0, cy + 5.5), (cx - 7.0, cy + 5.5), (cx, cy - 6.5)], 1.6, t::WARN);
            ui.c.stroke(&[(cx, cy - 1.5), (cx, cy + 1.5)], 1.6, t::WARN);
            ui.label(b.x + 32.0, cy, w - 42.0, &text, false, t::T_SMALL, t::WARN);
            ui.hit(b, Hit::Cell(TROUBLE));
        } else {
            let help = keys::lines(mode).get(self.cursor).map_or("", |l| l.action.help);
            let text = if help.is_empty() { "Pick an action and press its new key. What the key did before is taken off it." } else { help };
            ui.label(r.x + 2.0, r.cy(), max, text, false, t::T_SMALL, t::DIM);
        }
    }

    /// Undo and Reset at the end of the line; how much is left before them.
    pub(super) fn line_buttons(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        if self.note.as_ref().is_some_and(Note::over) {
            self.note = None;
        }
        let mut right = r.right();
        if self.waits.is_none() {
            let reset = format!("Reset {}", self.mode().label().to_lowercase());
            let undo = (!self.undo.is_empty()).then(|| (UNDO, "Undo".to_owned()));
            for (n, words) in [(RESET, reset)].into_iter().chain(undo) {
                let w = ui.width(&words, false, t::T_SMALL) + 26.0;
                let b = Rect::new(right - w, r.y + 1.0, w, 30.0);
                if self.is_on(n) {
                    ring(ui, b, t::R_CONTROL);
                }
                ui.button(b, Hit::Cell(n), &words, false);
                self.lines.insert(0, n);
                right -= w + 8.0;
            }
        }
        right - r.x - 8.0
    }

    fn actions(&mut self, ui: &mut Ui, r: Rect, p: &Preset, mode: Mode, troubles: &[Trouble], with_pad: bool) {
        let list = keys::lines(mode);
        let cols = if r.w > 560.0 { 2 } else { 1 };
        (self.cols, self.seen) = (cols, r.h);
        let rows = list.len().div_ceil(cols);
        self.scroll.fit(rows as f32 * (ROW + ROW_GAP) - ROW_GAP, r.h);
        let at = ui.m.ease((Hit::Scroll, 1), self.scroll.to);
        let body = r.w - if self.scroll.most > 0.0 { 14.0 } else { 0.0 };
        let w = (body + 8.0) / cols as f32 - 8.0;
        let clip = ui.c.clip(Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h));
        for (i, line) in list.iter().enumerate() {
            let a = line.action;
            let k = Rect::new(r.x + (i % cols) as f32 * (w + 8.0), r.y + (i / cols) as f32 * (ROW + ROW_GAP) - at, w, ROW);
            let top = k.y.max(r.y);
            let seen = k.bottom().min(r.bottom()) - top;
            if seen < 6.0 {
                continue;
            }
            let hit = Hit::Cell(SLOT + i * 4 + 3);
            let on = self.cursor == i && self.zone == Zone::List;
            let g = ui.glow(hit);
            let s = ui.m.ease((hit, 2), if on { 1.0 } else { 0.0 });
            ui.c.round(k, t::R_CARD, t::mix(t::mix(t::CARD, t::CARD_HOVER, g), t::CARD_ON, s));
            let lost = self.also.contains(&i);
            marked(ui, k, hit, lost);
            ui.hit(Rect::new(k.x, top, k.w, seen), hit);
            let have = p.keys(line.mode, a.entry);
            let slots = if a.single { 1 } else { keys::SLOTS };
            let mut right = k.right() - 8.0;
            for slot in (0..slots).rev() {
                let hit = Hit::Cell(SLOT + i * 4 + slot);
                let asked = self.waits == Some((i, slot));
                let (words, ink) = match have.get(slot) {
                    _ if asked => ("Press a key", t::ON_ACCENT),
                    Some(vk) => (keys::shown(*vk), t::TEXT),
                    None => (if slot == 0 && a.needed { "None" } else { "+" }, if slot == 0 && a.needed { t::WARN } else { t::FAINT }),
                };
                // The second place only opens behind the first.
                if slot > have.len() && !asked {
                    continue;
                }
                let bad = have.get(slot).is_some_and(|vk| troubles.iter().any(|t| matches!(t, Trouble::Twice(m, q, ..) if *m == mode && q == vk)));
                let w = (ui.width(words, false, t::T_SMALL) + 18.0).max(30.0);
                let c = Rect::new(right - w, k.cy() - 13.0, w, 26.0);
                let g = ui.glow(hit);
                let lit = asked || with_pad && on && self.slot.min(slots - 1).min(have.len()) == slot;
                let accent = ui.accent;
                let ground = if lit && asked { accent } else if have.get(slot).is_some() || lit { t::mix(t::CONTROL, t::CONTROL_HOVER, if lit { 1.0 } else { g }) } else { t::alpha(t::CONTROL, 0.35 + 0.65 * g) };
                ui.c.round(c, 7.0, ground);
                ui.centred(c, words, false, t::T_SMALL, if bad { t::WARN } else { ink });
                if c.y >= r.y - 13.0 && c.y < r.bottom() {
                    ui.hit(c, hit);
                }
                right -= w + 6.0;
            }
            if lost {
                right -= tag(ui, right, k.cy(), "lost a key") + 8.0;
            }
            ui.label(k.x + 14.0, k.cy(), right - k.x - 18.0, line.label, false, t::T_BODY, t::TEXT);
            // Changed here, changed in every kind of thing you do.
            let w = ui.width(line.label, false, t::T_BODY) + 24.0;
            if line.mode != mode && right - k.x - w > 80.0 {
                ui.label(k.x + w, k.cy(), 90.0, "everywhere", false, t::T_SMALL, t::FAINT);
            }
        }
        ui.c.unclip(clip);
        if self.scroll.most > 0.0 {
            ui.scrollbar(Rect::new(r.right() - 11.0, r.y, 12.0, r.h), at / self.scroll.most, self.scroll.share);
        }
    }

    fn sheet(&mut self, ui: &mut Ui, r: Rect, p: &Preset, with_pad: bool) {
        self.names = keys::names();
        let names = self.names.clone();
        let foot = 40.0;
        let list = Rect::new(r.x, r.y, r.w, r.h - foot - 40.0);
        self.seen = list.h;
        // Never on something that is gone.
        self.cursor = self.cursor.min(names.len());
        self.scroll.fit(names.len() as f32 * SHEET, list.h);
        let at = ui.m.ease((Hit::Scroll, 1), self.scroll.to);
        let clip = ui.c.clip(Rect::new(list.x - 4.0, list.y, list.w + 8.0, list.h));
        for (i, name) in names.iter().enumerate() {
            let k = Rect::new(list.x, list.y + i as f32 * SHEET - at, list.w - if self.scroll.most > 0.0 { 14.0 } else { 0.0 }, ROW + 6.0);
            if k.y + 10.0 < list.y || k.bottom() - 10.0 > list.bottom() {
                continue;
            }
            let on = *name == p.name;
            let here = self.cursor == i && self.zone == Zone::List;
            if here && with_pad && self.slot == 0 {
                ring(ui, k, t::R_CARD);
            }
            ui.card(k, Hit::Cell(USE + i), on || with_pad && here);
            let mut right = k.right() - 8.0;
            if name != keys::STOCK {
                let sure = self.deleting.as_ref() == Some(name);
                let (words, w) = if sure { ("Really delete?", 124.0) } else { ("Delete", 74.0) };
                let b = Rect::new(right - w, k.cy() - 15.0, w, 30.0);
                if here && self.slot >= 2 {
                    ring(ui, b, t::R_CONTROL);
                }
                ui.button(b, Hit::Cell(DELETE + i), words, sure);
                right -= w + 6.0;
                let b = Rect::new(right - 80.0, k.cy() - 15.0, 80.0, 30.0);
                if here && self.slot == 1 {
                    ring(ui, b, t::R_CONTROL);
                }
                ui.button(b, Hit::Cell(RENAME + i), "Rename", false);
                right -= 92.0;
            }
            match &self.naming {
                Some((from, text)) if from == name => {
                    let f = Rect::new(k.x + 8.0, k.cy() - 15.0, (right - k.x - 8.0).min(320.0), 30.0);
                    field(ui, f, Hit::Cell(NAME), text, "Name", true);
                }
                _ => {
                    let label = keys::preset_label(name);
                    ui.label(k.x + 16.0, k.cy(), right - k.x - 90.0, label, on, t::T_BODY, t::TEXT);
                    let w = ui.width(label, on, t::T_BODY);
                    let accent = ui.accent;
                    let (say, ink) = if on { ("In use", accent) } else if name == keys::STOCK { ("Always here to go back to", t::FAINT) } else { ("", t::FAINT) };
                    ui.label(k.x + 16.0 + w + 14.0, k.cy(), right - k.x - w - 40.0, say, false, t::T_SMALL, ink);
                }
            }
        }
        ui.c.unclip(clip);
        if self.scroll.most > 0.0 {
            ui.scrollbar(Rect::new(r.right() - 11.0, list.y, 12.0, list.h), at / self.scroll.most, self.scroll.share);
        }
        let y = r.bottom() - foot - 28.0;
        let text = match &self.note {
            Some(n) if n.at.elapsed() < NOTE => n.text.clone(),
            _ => "Every preset has its own keys for each thing you do.".into(),
        };
        ui.label(r.x + 2.0, y + 8.0, r.w, &text, false, t::T_SMALL, t::DIM);
        let words = "New preset from this one";
        let w = ui.width(words, true, t::T_SMALL) + 32.0;
        let b = Rect::new(r.x, r.bottom() - foot + 2.0, w, 34.0);
        if with_pad && self.zone == Zone::List && self.cursor >= names.len() {
            ring(ui, b, t::R_CONTROL);
        }
        ui.button(b, Hit::Cell(COPY), words, true);
    }
}

/// The arrows are on what stands here: drawn before it.
pub(super) fn ring(ui: &mut Ui, r: Rect, radius: f32) {
    ui.c.round(r.inset(-4.0), radius + 4.0, t::TEXT);
    ui.c.round(r.inset(-1.8), radius + 1.8, t::WINDOW);
}

/// A row that changed although another one was asked for.
pub(super) fn marked(ui: &mut Ui, r: Rect, hit: Hit, on: bool) {
    let a = ui.m.ease((hit, 6), if on { 1.0 } else { 0.0 });
    if a > 0.0 {
        ui.c.round(r, t::R_CARD, t::alpha(t::WARN, 0.24 * a));
    }
}

/// And the word for it, ending at `right`; how wide.
pub(super) fn tag(ui: &mut Ui, right: f32, cy: f32, words: &str) -> f32 {
    let w = ui.width(words, true, t::T_SMALL - 1.0) + 16.0;
    let b = Rect::new(right - w, cy - 11.0, w, 22.0);
    ui.c.round(b, 11.0, t::WARN);
    ui.centred(b, words, true, t::T_SMALL - 1.0, t::ON_ACCENT);
    w
}

/// What was done, and in a colour of its own what happened besides.
pub(super) fn said(ui: &mut Ui, r: Rect, max: f32, n: &Note) {
    let Some(also) = &n.also else {
        return ui.label(r.x + 2.0, r.cy(), max, &n.text, false, t::T_SMALL, if n.warns { t::WARN } else { t::TEXT });
    };
    let w = (ui.width(also, true, t::T_SMALL) + 46.0).min(max);
    let before = ui.width(&n.text, false, t::T_SMALL) + 14.0;
    let mut x = r.x;
    if before + w <= max {
        ui.label(x + 2.0, r.cy(), before, &n.text, false, t::T_SMALL, t::TEXT);
        x += before;
    }
    let b = Rect::new(x, r.y + 1.0, w, 30.0);
    ui.c.round(b, t::R_CONTROL, t::WARN);
    // Two arrows past each other.
    let (cx, cy) = (b.x + 17.0, b.cy());
    for d in [-1.0, 1.0f32] {
        let y = cy + 3.2 * d;
        ui.c.stroke(&[(cx - 6.0, y), (cx + 6.0, y)], 1.8, t::ON_ACCENT);
        ui.c.stroke(&[(cx + 2.6 * d, y - 2.8), (cx + 6.0 * d, y), (cx + 2.6 * d, y + 2.8)], 1.8, t::ON_ACCENT);
    }
    ui.label(b.x + 32.0, cy, w - 42.0, also, true, t::T_SMALL, t::ON_ACCENT);
}

/// A small controller.
fn gamepad(ui: &mut Ui, cx: f32, cy: f32, ink: t::Rgba) {
    let body = [
        (-5.0, -5.0), (5.0, -5.0), (7.6, -3.4), (9.4, 3.4), (8.2, 5.6), (6.2, 5.2), (3.6, 2.4), (-3.6, 2.4), (-6.2, 5.2), (-8.2, 5.6), (-9.4, 3.4),
        (-7.6, -3.4), (-5.0, -5.0), (5.0, -5.0),
    ];
    ui.c.stroke(&body.map(|(x, y)| (cx + x, cy + y)), 1.6, ink);
    ui.c.stroke(&[(cx - 6.0, cy - 1.4), (cx - 2.6, cy - 1.4)], 1.5, ink);
    ui.c.stroke(&[(cx - 4.3, cy - 3.1), (cx - 4.3, cy + 0.3)], 1.5, ink);
    ui.c.disc(cx + 4.3, cy - 1.4, 1.5, ink);
}

/// What ViceDeck itself does with a key while the menu is closed.
fn ours(vk: u8) -> Option<&'static str> {
    if crate::emotewheel::wheel_enabled() {
        match vk {
            b'Z' => return Some("opens the emote wheel"),
            b'Y' => return Some("switches the emote party"),
            _ => {}
        }
    }
    let p = super::store::get();
    if p.missiles && super::missile::KEY_CODES.get(p.missile_key) == Some(&vk) {
        return Some("fires the missile while you fly");
    }
    (super::helper::hotkey() == Some(vk)).then_some("calls the key helper")
}

pub(super) const NOTE: Duration = Duration::from_secs(7);
