// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Pages that are not lists of rows: the emote browser and the key editor.
//! They live in the same window and are put together from the same
//! components; this file is what both share and how input reaches them.

use super::canvas::Rect;
use super::pad::{Button, Hint};
use super::widgets::{Hit, Ui};
use super::{Deck, Drag, Key, Pointer, tokens as t};
use crate::model::{Input, Menu};

/// The pages, known by their titles: such a page has no rows of its own.
pub const EMOTES: &str = "Browse emotes";
pub const KEYS: &str = "Change keys";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Emotes,
    Keys,
}

#[derive(Default)]
pub struct Boards {
    pub emotes: super::emote_page::EmotePage,
    pub keys: super::key_page::KeyPage,
}

/// A list that scrolls by the unit, not by the row.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll {
    pub to: f32,
    pub most: f32,
    /// The share of everything that is seen.
    pub share: f32,
}

impl Scroll {
    pub fn by(&mut self, units: f32) -> bool {
        self.set(self.to + units)
    }
    pub fn set(&mut self, to: f32) -> bool {
        let to = to.clamp(0.0, self.most);
        std::mem::replace(&mut self.to, to) != to
    }
    /// Tells it how tall everything is and how much is seen.
    pub fn fit(&mut self, all: f32, seen: f32) {
        self.most = (all - seen).max(0.0).ceil();
        self.share = (seen / all.max(1.0)).min(1.0);
        self.to = self.to.clamp(0.0, self.most);
    }
    pub fn reveal(&mut self, top: f32, tall: f32, seen: f32) {
        if top < self.to {
            self.to = top;
        } else if top + tall > self.to + seen {
            self.to = top + tall - seen;
        }
        self.to = self.to.clamp(0.0, self.most);
    }
}

/// A text field with a caret, for the pages here.
pub fn field(ui: &mut Ui, r: Rect, hit: Hit, text: &str, hint: &str, open: bool) {
    let g = ui.glow(hit);
    ui.c.round(r, r.h / 2.0, t::mix(t::WELL, t::CARD_ON, if open { 1.0 } else { g * 0.7 }));
    ui.hit(r, hit);
    let (x, max) = (r.x + 16.0, r.w - 30.0);
    if text.is_empty() {
        ui.label(x + if open { 6.0 } else { 0.0 }, r.cy(), max, hint, false, t::T_SMALL, t::FAINT);
    } else {
        ui.label(x, r.cy(), max, text, false, t::T_SMALL, t::TEXT);
    }
    if open {
        let w = if text.is_empty() { 0.0 } else { ui.width(text, false, t::T_SMALL).min(max) + 2.0 };
        let accent = ui.accent;
        ui.c.round(Rect::new(x + w, r.cy() - 8.0, 2.0, 16.0), 1.0, accent);
    }
}

/// One of several choices side by side; how wide it is.
pub fn chip(ui: &mut Ui, x: f32, y: f32, hit: Hit, s: &str, on: bool, mark: bool) -> f32 {
    let w = ui.width(s, false, t::T_SMALL) + if mark { 38.0 } else { 26.0 };
    let r = Rect::new(x, y, w, 32.0);
    let g = ui.glow(hit);
    let a = ui.m.ease((hit, 2), if on { 1.0 } else { 0.0 });
    let accent = ui.accent;
    ui.c.round(r, 16.0, t::mix(t::mix(t::CARD, t::CONTROL, g), accent, a));
    ui.label(x + 13.0, r.cy(), w, s, false, t::T_SMALL, t::mix(t::mix(t::DIM, t::TEXT, g), t::ON_ACCENT, a));
    if mark {
        ui.c.disc(r.right() - 15.0, r.cy(), 3.5, t::mix(t::WARN, t::ON_ACCENT, a));
    }
    ui.hit(r, hit);
    w
}

pub fn pad(b: Button) -> Vec<Hint> {
    vec![Hint::Pad(b)]
}

/// What a press on a page's options button means.
pub const OPTIONS: usize = 90;

impl Deck {
    /// The settings that go with the page.
    pub(super) fn board_options(&mut self, menu: &mut Menu) -> bool {
        let row = match self.board(menu) {
            Some(Board::Emotes) => "fun.emote_wheel",
            Some(Board::Keys) => "deck.help.on",
            None => return false,
        };
        self.board_rest();
        self.dirty = true;
        menu.deck_open(row)
    }

    pub fn board(&self, menu: &Menu) -> Option<Board> {
        if menu.deck_searching() || menu.deck_favourites() {
            return None;
        }
        match menu.page().title {
            EMOTES => Some(Board::Emotes),
            KEYS => Some(Board::Keys),
            _ => None,
        }
    }

    /// A page takes letters now, or waits for a key to give away.
    pub fn board_busy(&self) -> bool {
        self.boards.emotes.typing || self.boards.keys.waits() || self.boards.keys.names()
    }

    pub fn board_types(&self) -> bool {
        self.boards.emotes.typing || self.boards.keys.names()
    }

    /// Left, or the menu closed: nothing goes on unseen.
    pub(super) fn board_rest(&mut self) {
        if self.board_busy() {
            self.dirty = true;
        }
        self.boards.emotes.typing = false;
        self.boards.keys.leave();
    }

    /// A click beside everything: what was typed so far stays.
    pub(super) fn board_rest_soft(&mut self) {
        self.boards.emotes.typing = false;
        if self.boards.keys.names() {
            self.boards.keys.key(Key::Enter);
        }
        self.boards.keys.stop();
    }

    pub(super) fn board_scroll(&mut self, menu: &Menu) -> Option<&mut Scroll> {
        match self.board(menu)? {
            Board::Emotes => Some(&mut self.boards.emotes.scroll),
            Board::Keys => Some(&mut self.boards.keys.scroll),
        }
    }

    pub(super) fn board_press(&mut self, menu: &mut Menu, n: usize) -> bool {
        self.dirty = true;
        if n == OPTIONS {
            return self.board_options(menu);
        }
        match self.board(menu) {
            Some(Board::Emotes) => self.boards.emotes.press(n),
            Some(Board::Keys) => self.boards.keys.press(n),
            None => return false,
        }
        true
    }

    /// The mouse on a page of ours, before the menu's own rules. `None`: they
    /// apply.
    pub(super) fn board_pointer(&mut self, menu: &Menu, p: Pointer, was: Pointer, hit: Hit) -> Option<bool> {
        let board = self.board(menu)?;
        if self.boards.keys.waits() && !self.boards.keys.on_pad() {
            let vk = if p.right && !was.right {
                0x02
            } else if p.middle && !was.middle {
                0x04
            } else if p.wheel != 0 {
                if p.wheel > 0 { 0x0E } else { 0x0F }
            } else {
                0
            };
            if vk != 0 && p.ours {
                self.caught(vk);
                return Some(true);
            }
        }
        if p.wheel != 0 && p.ours && hit != Hit::None {
            let step = if board == Board::Emotes { 96.0 } else { 80.0 };
            let moved = self.board_scroll(menu).is_some_and(|s| s.by(-p.wheel as f32 * step));
            self.dirty |= moved;
            return Some(moved);
        }
        None
    }

    /// A key or mouse button pressed while the key editor waits for one.
    pub fn caught(&mut self, vk: u8) {
        self.dirty = true;
        self.boards.keys.caught(vk);
    }

    pub fn waits_for_key(&self) -> bool {
        self.boards.keys.waits()
    }

    /// A letter for the open field.
    pub fn board_key(&mut self, key: Key) {
        self.dirty = true;
        if self.boards.emotes.typing {
            self.boards.emotes.key(key);
        } else {
            self.boards.keys.key(key);
        }
        if !self.board_types() {
            self.keyboard = None;
        }
    }

    /// F on the keyboard, Y or Triangle on a pad.
    pub fn board_star(&mut self, menu: &Menu) -> bool {
        match self.board(menu) {
            Some(Board::Emotes) => self.boards.emotes.star(),
            Some(Board::Keys) => self.boards.keys.presets(),
            None => return false,
        }
        self.dirty = true;
        true
    }

    /// A direction, Enter or Back on a page of ours. `None`: the menu's own
    /// answer fits.
    pub(super) fn board_input(&mut self, menu: &Menu, input: Input) -> Option<bool> {
        let board = self.board(menu)?;
        if input == Input::Toggle {
            return None;
        }
        self.dirty = true;
        let used = match board {
            Board::Emotes => self.boards.emotes.go(input),
            Board::Keys => self.boards.keys.go(input),
        };
        used.then_some(true)
    }

    /// L2 and R2.
    pub(super) fn board_turn(&mut self, menu: &Menu, next: bool) -> bool {
        match self.board(menu) {
            Some(Board::Emotes) => self.boards.emotes.turn(next),
            Some(Board::Keys) => self.boards.keys.turn(next),
            None => return false,
        }
        self.dirty = true;
        true
    }

    /// X or Square: search, or take a key away.
    pub(super) fn board_square(&mut self, menu: &Menu) -> bool {
        match self.board(menu) {
            Some(Board::Emotes) => {
                self.boards.emotes.typing = true;
                self.keyboard = Some((0, 0));
            }
            Some(Board::Keys) => self.boards.keys.clear_here(),
            None => return false,
        }
        self.dirty = true;
        true
    }

    pub(super) fn board_hints(&self, board: Board, with_pad: bool) -> Vec<(Vec<Hint>, &'static str)> {
        match board {
            Board::Emotes => self.boards.emotes.hints(with_pad),
            Board::Keys => self.boards.keys.hints(with_pad),
        }
    }

    /// Whether a page moved on by itself: a picture came, a message goes.
    pub(super) fn board_moved(&self) -> bool {
        self.boards.emotes.moved() || self.boards.keys.moved()
    }

    pub(super) fn board_drag(&mut self, menu: &Menu, y: f32, grab: Option<f32>) -> bool {
        let Some(r) = self.rect(Hit::Scroll) else { return false };
        let Some(s) = self.board_scroll(menu) else { return false };
        let h = (r.h * s.share).max(34.0);
        let top = r.y + (r.h - h) * if s.most > 0.0 { s.to / s.most } else { 0.0 };
        let grab = grab.unwrap_or(if y >= top && y < top + h { y - top } else { h / 2.0 });
        let share = ((y - grab - r.y) / (r.h - h).max(1.0)).clamp(0.0, 1.0);
        s.set(share * s.most);
        self.drag = Some(Drag::Scroll { grab });
        self.dirty = true;
        true
    }
}
