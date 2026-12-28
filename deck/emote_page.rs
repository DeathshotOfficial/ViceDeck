// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The emote browser: every emote with its picture, searched and filtered as
//! you type, played with one press.

use super::Key;
use super::board::{Scroll, chip, field, pad};
use super::canvas::Rect;
use super::pad::{Button, Hint};
use super::widgets::{self, Hit, Ui};
use super::{pictures, tokens as t};
use crate::emotewheel as wheel;
use crate::model::Input;

const FILTERS: [&str; 4] = ["All", "Favourites", "Can walk", "With music"];
// What a press means.
const SEARCH: usize = 10;
const STOP: usize = 11;
const WIPE: usize = 12;
const CARD: usize = 1000;
const STAR: usize = 10_000;

const GAP: f32 = 8.0;
const TALL: f32 = 122.0;

#[derive(Default)]
pub struct EmotePage {
    filter: usize,
    search: String,
    pub typing: bool,
    pub scroll: Scroll,
    list: Vec<usize>,
    /// What `list` was made for.
    made: Option<(usize, String, u64)>,
    stars: u64,
    cursor: usize,
    cols: usize,
    seen: f32,
    news: u64,
    waits: bool,
    played: Option<usize>,
}

impl EmotePage {
    fn refresh(&mut self) {
        let key = (self.filter, self.search.clone(), if self.filter == 1 { self.stars } else { 0 });
        if self.made.as_ref() == Some(&key) {
            return;
        }
        // Another list starts at its top; a star taken off does not jump.
        if self.made.as_ref().is_none_or(|m| (m.0, &m.1) != (key.0, &key.1)) {
            (self.cursor, self.scroll.to) = (0, 0.0);
        }
        let want = self.search.trim().to_lowercase();
        let favourites = wheel::deck_favourites();
        let fits = |i: &usize| {
            let e = &wheel::catalog::EMOTES[*i];
            (match self.filter {
                2 => e.can_walk,
                3 => e.has_audio,
                _ => true,
            }) && (want.is_empty() || e.name.to_lowercase().contains(&want))
        };
        self.list = if self.filter == 1 {
            favourites.into_iter().filter(fits).collect()
        } else {
            (0..wheel::catalog::EMOTES.len()).filter(fits).collect()
        };
        self.cursor = self.cursor.min(self.list.len().saturating_sub(1));
        self.made = Some(key);
    }

    fn play(&mut self, at: usize) {
        self.cursor = at;
        let Some(&i) = self.list.get(at) else { return };
        if wheel::active_emote_index() == Some(i) {
            wheel::stop_emote();
        } else {
            wheel::deck_play(i);
            self.played = Some(i);
        }
    }

    pub fn press(&mut self, n: usize) {
        self.typing = n == SEARCH;
        match n {
            0..=3 => self.filter = n,
            STOP => wheel::stop_emote(),
            WIPE => self.search.clear(),
            STAR.. => {
                self.cursor = n - STAR;
                self.star();
            }
            CARD.. => self.play(n - CARD),
            _ => {}
        }
    }

    pub fn star(&mut self) {
        if let Some(&i) = self.list.get(self.cursor) {
            wheel::toggle_favorite_index(i);
            self.stars += 1;
        }
    }

    pub fn key(&mut self, key: Key) {
        match key {
            Key::Char(c) if self.search.chars().count() < 32 => self.search.push(c),
            Key::Char(_) => {}
            Key::Backspace => _ = self.search.pop(),
            Key::Enter => self.typing = false,
            Key::Escape => {
                self.search.clear();
                self.typing = false;
            }
        }
    }

    pub fn turn(&mut self, next: bool) {
        self.filter = (self.filter + if next { 1 } else { FILTERS.len() - 1 }) % FILTERS.len();
    }

    pub fn go(&mut self, input: Input) -> bool {
        let (n, cols) = (self.list.len(), self.cols.max(1));
        match input {
            Input::Select => self.play(self.cursor),
            Input::Left if self.cursor % cols > 0 => self.cursor -= 1,
            Input::Right if self.cursor + 1 < n && self.cursor % cols + 1 < cols => self.cursor += 1,
            Input::Up if self.cursor >= cols => self.cursor -= cols,
            Input::Down if self.cursor + cols < n => self.cursor += cols,
            // The last row may be short.
            Input::Down if n > 0 && self.cursor / cols < (n - 1) / cols => self.cursor = n - 1,
            Input::Up | Input::Down | Input::Left | Input::Right => {}
            _ => return false,
        }
        let row = (self.cursor / cols) as f32;
        self.scroll.reveal(row * (TALL + GAP), TALL, self.seen);
        true
    }

    pub fn moved(&self) -> bool {
        self.waits && pictures::news() != self.news
    }

    pub fn hints(&self, with_pad: bool) -> Vec<(Vec<Hint>, &'static str)> {
        use Button::*;
        let playing = wheel::active_emote_index().is_some() && self.list.get(self.cursor).copied() == wheel::active_emote_index();
        let play = if playing { "Stop" } else { "Play" };
        if with_pad {
            return vec![
                (pad(South), play), (pad(North), "Favourite"), (pad(West), "Search"),
                (vec![Hint::Pad(LeftTrigger), Hint::Pad(RightTrigger)], "List"), (pad(Menu), "Options"), (pad(East), "Back"),
            ];
        }
        if self.typing {
            return vec![(vec![Hint::Key("Enter")], "Done"), (vec![Hint::Key("Esc")], "Clear")];
        }
        vec![(vec![Hint::Key("Enter")], play), (vec![Hint::Key("H")], "Favourite"), (vec![Hint::Key("Backspace")], "Back")]
    }

    /// The words at the page's top right.
    pub fn count(&self) -> String {
        match self.list.len() {
            1 => "1 emote".into(),
            n => format!("{n} emotes"),
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, r: Rect, with_pad: bool) {
        self.refresh();
        let playing = wheel::active_emote_index();
        // The lists, then the search in what room is left.
        let mut x = r.x;
        for (i, name) in FILTERS.iter().enumerate() {
            x += chip(ui, x, r.y, Hit::Cell(i), name, self.filter == i, false) + 6.0;
        }
        let mut right = r.right();
        if playing.is_some() {
            right -= 66.0;
            ui.button(Rect::new(right, r.y, 66.0, 32.0), Hit::Cell(STOP), "Stop", true);
            right -= 8.0;
        }
        let f = Rect::new(x + 4.0, r.y, (right - x - 4.0).max(60.0), 32.0);
        field(ui, f, Hit::Cell(SEARCH), &self.search, "Search emotes", self.typing);
        if !self.search.is_empty() {
            ui.icon_button(Rect::new(f.right() - 28.0, f.y + 4.0, 24.0, 24.0), Hit::Cell(WIPE), false, widgets::cross);
        }

        let body = Rect::new(r.x, r.y + 44.0, r.w - 14.0, r.h - 44.0);
        self.seen = body.h;
        let cols = (((body.w + GAP) / (118.0 + GAP)) as usize).max(3);
        self.cols = cols;
        let w = (body.w + GAP) / cols as f32 - GAP;
        let rows = self.list.len().div_ceil(cols);
        self.scroll.fit(rows as f32 * (TALL + GAP) - GAP, body.h);
        let at = ui.m.ease((Hit::Scroll, 1), self.scroll.to);

        if self.list.is_empty() {
            let (say, more) = match (self.filter, self.search.is_empty()) {
                (1, true) => ("No favourites yet", "Star an emote and it is kept here and on the wheel."),
                _ => ("Nothing matches", "Try fewer letters, or another list."),
            };
            ui.centred(Rect::new(body.x, body.y + body.h * 0.34, body.w, 26.0), say, true, t::T_BODY, t::DIM);
            ui.centred(Rect::new(body.x, body.y + body.h * 0.34 + 26.0, body.w, 22.0), more, false, t::T_SMALL, t::FAINT);
            return;
        }

        let favourites = wheel::deck_favourites();
        self.waits = false;
        self.news = pictures::news();
        let clip = ui.c.clip(Rect::new(body.x - 4.0, body.y, body.w + 8.0, body.h));
        let first = (at / (TALL + GAP)) as usize * cols;
        let last = ((((at + body.h) / (TALL + GAP)) as usize + 1) * cols).min(self.list.len());
        for n in first..last {
            let i = self.list[n];
            let e = &wheel::catalog::EMOTES[i];
            let card = Rect::new(body.x + (n % cols) as f32 * (w + GAP), body.y + (n / cols) as f32 * (TALL + GAP) - at, w, TALL);
            let seen = Rect::new(card.x, card.y.max(body.y), card.w, card.bottom().min(body.bottom()) - card.y.max(body.y));
            if seen.h <= 0.0 {
                continue;
            }
            // Keyed by the emote: a scrolled card keeps its own glow.
            let hit = Hit::Cell(CARD + n);
            let key = Hit::Cell(CARD + n);
            let over = ui.hover == hit || ui.hover == Hit::Cell(STAR + n);
            let g = ui.m.ease((key, 0), if over { 1.0 } else { 0.0 });
            let on = playing == Some(i);
            let mark = with_pad && n == self.cursor;
            let ground = if on { ui.accent } else { t::mix(t::mix(t::CARD, t::CARD_HOVER, g), t::CARD_ON, if mark { 1.0 } else { 0.0 }) };
            ui.c.round(card, t::R_CARD, ground);
            if mark && !on {
                // Where the pad is: the picture stands on the accent's tone.
                let accent = t::alpha(ui.accent, 0.3);
                ui.c.round(card, t::R_CARD, accent);
            }
            ui.hit(seen, hit);
            let side = 76.0;
            let px = (side * ui.c.scale).round() as u32;
            let (coming, picture) = pictures::get(i, px);
            self.waits |= coming;
            match picture {
                Some(p) => ui.c.stamp(card.cx(), card.y + 10.0 + side / 2.0, &p),
                None if !coming => {
                    let letter: String = e.name.chars().take(1).collect();
                    ui.centred(Rect::new(card.x, card.y + 10.0, card.w, side), &letter, true, 30.0, if on { t::ON_ACCENT } else { t::FAINT });
                }
                None => {}
            }
            let ink = if on { t::ON_ACCENT } else { t::TEXT };
            ui.centred(Rect::new(card.x + 8.0, card.bottom() - 32.0, card.w - 16.0, 24.0), e.name, false, t::T_SMALL, ink);
            let starred = favourites.contains(&i);
            if starred || g > 0.0 {
                let s = Rect::new(card.right() - 32.0, card.y + 4.0, 28.0, 28.0);
                let accent = ui.accent;
                let ink = match (starred, on) {
                    (_, true) => t::ON_ACCENT,
                    (true, _) => accent,
                    _ => t::alpha(if ui.hover == Hit::Cell(STAR + n) { t::TEXT } else { t::DIM }, g),
                };
                widgets::star(&mut ui.c, s.cx(), s.cy(), ink);
                if s.y > body.y - 10.0 {
                    ui.hit(s, Hit::Cell(STAR + n));
                }
            }
        }
        ui.c.unclip(clip);
        if self.scroll.most > 0.0 {
            ui.scrollbar(Rect::new(r.right() - 11.0, body.y, 12.0, body.h), at / self.scroll.most, self.scroll.share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_filters_searches_and_walks_the_grid() {
        let mut p = EmotePage { cols: 5, seen: 400.0, ..EmotePage::default() };
        p.refresh();
        let all = p.list.len();
        assert_eq!(all, wheel::catalog::EMOTES.len());
        p.scroll.fit(all as f32 / 5.0 * 130.0, 400.0);
        p.go(Input::Left);
        assert_eq!(p.cursor, 0);
        p.go(Input::Right);
        p.go(Input::Down);
        assert_eq!(p.cursor, 6);
        (0..400).for_each(|_| _ = p.go(Input::Down));
        assert_eq!(p.cursor / 5, (all - 1) / 5);
        assert!(p.scroll.to > 0.0);
        for c in "FLOSS".chars() {
            p.key(Key::Char(c));
        }
        p.refresh();
        assert!(!p.list.is_empty() && p.list.len() < 40 && p.cursor == 0 && p.scroll.to == 0.0);
        p.key(Key::Escape);
        p.turn(false);
        p.refresh();
        assert!(p.list.iter().all(|i| wheel::catalog::EMOTES[*i].has_audio));
    }
}
