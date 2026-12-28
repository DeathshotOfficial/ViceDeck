// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The controller's side of the key editor: the pad as it lies in the hands,
//! and what each of its buttons does in the mode. Two buttons change places.

use super::board::pad;
use super::canvas::Rect;
use super::helper;
use super::key_page::{KeyPage, ROW, ROW_GAP, SLOT, Zone, marked, said, tag};
use super::keys::{self, Mode};
use super::pad::{Button, Hint, Style};
use super::padmap::{self as pm, Map};
use super::tokens as t;
use super::widgets::{Hit, Ui};

/// A press on the pad's picture: this and the button's number.
pub const BUTTON: usize = 1500;

/// What the pad's buttons do in `mode`: the game's button for it, and words.
fn jobs(mode: Mode) -> Vec<(usize, String)> {
    helper::jobs(mode, super::pad::style())
}

fn map(mode: Mode) -> Map {
    keys::active().pads.get(mode as usize).copied().unwrap_or_default()
}

impl KeyPage {
    /// A button of the pad, while one is waited for.
    pub fn caught_pad(&mut self, press: usize) {
        let Some((at, _)) = self.waits.take() else { return };
        // The pause menu's button is the way out: it cannot be moved anyway.
        if press == pm::MENU {
            return;
        }
        let (mode, style) = (self.mode(), super::pad::style());
        let jobs = jobs(mode);
        let Some((button, label)) = jobs.get(at).cloned() else { return };
        self.pad_give(button, &label, press, &jobs, style);
    }

    /// `press` is `label` from now on, and what it was before goes where that
    /// one was: said in a way that cannot be missed.
    fn pad_give(&mut self, button: usize, label: &str, press: usize, jobs: &[(usize, String)], style: Style) {
        let mode = self.mode();
        let mut moved = None;
        if !self.change(|p| moved = p.pads[mode as usize].give(button, press)) {
            return;
        }
        let name = |b| pm::name(b, style);
        let Some((other, to)) = moved else {
            return self.say(format!("{} is {label} already.", name(press)), false);
        };
        let row = jobs.iter().position(|j| j.0 == other);
        let lost = row.map_or("The other one", |i| jobs[i].1.as_str());
        // A trigger is pulled a little or a lot; a button is not.
        let all = |button, on| if pm::trigger(button) && !pm::trigger(on) { ", all or nothing there" } else { "" };
        self.say_also(
            format!("{} is now {label}{}.", name(press), all(button, press)),
            format!("{lost} moved to {}{}", name(to), all(other, to)),
            row.into_iter().collect(),
        );
    }

    pub(super) fn pad_reset(&mut self) {
        self.also.clear();
        let mode = self.mode();
        if self.change(|p| p.pads[mode as usize] = Map::default()) {
            self.say(format!("{} has the game's own buttons.", mode.label()), false);
        }
    }

    /// The button the cursor is on goes back to where the game has it.
    pub(super) fn pad_back(&mut self) {
        let mode = self.mode();
        let jobs = jobs(mode);
        if let Some((button, label)) = jobs.get(self.cursor).cloned() {
            self.pad_give(button, &label, button, &jobs, super::pad::style());
        }
    }

    pub(super) fn pad_count(&self) -> usize {
        jobs(self.mode()).len()
    }

    /// A button on the picture: that one, or what it does.
    pub(super) fn pad_press(&mut self, press: usize) {
        if self.waits.is_some() {
            return self.caught_pad(press);
        }
        let (mode, style) = (self.mode(), super::pad::style());
        if press == pm::MENU {
            return self.say(format!("{} stays the pause menu, so you can always get there.", pm::name(press, style)), false);
        }
        let m = map(mode);
        if let Some(i) = jobs(mode).iter().position(|j| m.at(j.0) == press) {
            self.show(i);
        }
    }

    pub(super) fn pad_hints(&self, with_pad: bool) -> Vec<(Vec<Hint>, &'static str)> {
        use Button::*;
        let key = |k: &'static str| vec![Hint::Key(k)];
        match (self.waits.is_some(), with_pad) {
            (true, true) => vec![(pad(Menu), "Cancel")],
            (true, false) => vec![(key("Esc"), "Cancel")],
            (false, false) => vec![(key("Enter"), "Change"), (key("Backspace"), "Back")],
            (false, true) => vec![
                (pad(South), "Change"), (pad(West), "Put it back"), (pad(North), "Presets"),
                (vec![Hint::Pad(LeftTrigger), Hint::Pad(RightTrigger)], "Page"), (pad(East), "Back"), (pad(Menu), "Helper"), super::pad::size_hint(super::pad::style()),
            ],
        }
    }

    pub(super) fn pad_paint(&mut self, ui: &mut Ui, r: Rect, with_pad: bool) {
        let mode = self.mode();
        let (jobs, m, style) = (jobs(mode), map(mode), super::pad::style());
        self.cursor = self.cursor.min(jobs.len().saturating_sub(1));
        // As tall as the keyboard: nothing jumps when the sides change.
        let tall = 5.0 * (((r.w - 130.0) / 15.0 * 0.82).clamp(26.0, 40.0) + 4.0) - 4.0;
        self.pad_picture(ui, Rect::new(r.x, r.y, r.w, tall), &jobs, &m, style);
        let y = r.y + tall + 8.0;
        self.pad_line(ui, Rect::new(r.x, y, r.w, 32.0), &jobs, &m, style);
        self.pad_list(ui, Rect::new(r.x, y + 40.0, r.w, r.bottom() - y - 40.0), &jobs, &m, style, with_pad);
    }

    fn pad_picture(&mut self, ui: &mut Ui, r: Rect, jobs: &[(usize, String)], m: &Map, style: Style) {
        let k = r.h / 146.0;
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(r.cx() + x * k, r.y + y * k, w * k, h * k);
        // The body, its two grips, and the touchpad or the maker's light.
        for (b, round) in [(at(-196.0, 42.0, 104.0, 104.0), 44.0), (at(92.0, 42.0, 104.0, 104.0), 44.0), (at(-150.0, 42.0, 300.0, 88.0), 34.0)] {
            ui.c.round(b, round * k, t::CARD_HOVER);
        }
        if style == Style::PlayStation {
            ui.c.round(at(-46.0, 50.0, 92.0, 38.0), 9.0 * k, t::WELL);
        } else {
            let (cx, cy) = (r.cx(), r.y + 62.0 * k);
            ui.c.disc(cx, cy, 9.0 * k, t::WELL);
        }
        combinations(ui, r, 200.0 * k, m, style);
        let here = jobs.get(self.cursor).map(|j| m.at(j.0));
        let also: Vec<usize> = self.also.iter().filter_map(|i| jobs.get(*i)).map(|j| m.at(j.0)).collect();
        let ground = |ui: &mut Ui, press: usize| {
            let hit = Hit::Cell(BUTTON + press);
            let g = ui.glow(hit);
            let a = ui.m.ease((hit, 2), if here == Some(press) { 1.0 } else { 0.0 });
            let accent = ui.accent;
            let rest = if also.contains(&press) { t::mix(t::CONTROL, t::WARN, 0.55) } else if press == pm::MENU { t::WELL } else { t::CONTROL };
            (hit, t::mix(t::mix(rest, t::CONTROL_HOVER, g * 0.8), accent, a), t::mix(if press == pm::MENU { t::FAINT } else { t::TEXT }, t::ON_ACCENT, a), a)
        };
        let caps: [(usize, Rect); 6] = [
            (pm::LT, at(-182.0, 0.0, 88.0, 18.0)), (pm::RT, at(94.0, 0.0, 88.0, 18.0)),
            (pm::LB, at(-188.0, 21.0, 100.0, 18.0)), (pm::RB, at(88.0, 21.0, 100.0, 18.0)),
            (pm::VIEW, at(-104.0, 48.0, 50.0, 17.0)), (pm::MENU, at(54.0, 48.0, 50.0, 17.0)),
        ];
        let size = (11.5 * k).min(t::T_SMALL);
        for (press, b) in caps {
            let (hit, fill, ink, _) = ground(ui, press);
            ui.c.round(b, (b.h / 2.0).min(9.0 * k), fill);
            ui.centred(b, pm::cap(press, style), true, size, ink);
            ui.hit(b, hit);
        }
        for (press, x) in [(pm::LS, -58.0), (pm::RS, 58.0)] {
            let (hit, fill, ink, _) = ground(ui, press);
            let b = at(x - 17.0, 91.0, 34.0, 34.0);
            ui.c.disc(b.cx(), b.cy(), 20.0 * k, t::WELL);
            ui.c.disc(b.cx(), b.cy(), 16.0 * k, fill);
            ui.centred(b, pm::cap(press, style), true, size, ink);
            ui.hit(b, hit);
        }
        // The d-pad: four arms round a middle that is none of them.
        let mid = at(-155.0, 77.0, 18.0, 18.0);
        ui.c.round(Rect::new(mid.x - 2.0, mid.y - 2.0, mid.w + 4.0, mid.h + 4.0), 0.0, t::CONTROL);
        for (press, x, y) in [(pm::UP, -155.0, 58.0), (pm::RIGHT, -136.0, 77.0), (pm::DOWN, -155.0, 96.0), (pm::LEFT, -174.0, 77.0)] {
            let (hit, fill, ink, _) = ground(ui, press);
            let b = at(x, y, 18.0, 18.0);
            ui.c.round(b, 4.5 * k, fill);
            arrow(ui, b.cx(), b.cy(), press, 3.6 * k, ink);
            ui.hit(b, hit);
        }
        for (press, x, y) in [(pm::Y, 146.0, 62.0), (pm::B, 168.0, 86.0), (pm::A, 146.0, 110.0), (pm::X, 124.0, 86.0)] {
            let (hit, fill, _, a) = ground(ui, press);
            let b = at(x - 11.5, y - 11.5, 23.0, 23.0);
            ui.c.disc(b.cx(), b.cy(), 11.5 * k, fill);
            face(ui, b.cx(), b.cy(), press, style, k, a);
            ui.hit(b, hit);
        }
    }

    fn pad_line(&mut self, ui: &mut Ui, r: Rect, jobs: &[(usize, String)], m: &Map, style: Style) {
        let max = self.line_buttons(ui, r);
        let over = match ui.hover {
            Hit::Cell(n) if (BUTTON..BUTTON + pm::COUNT).contains(&n) => Some(n - BUTTON),
            _ => None,
        };
        let (text, ink, size) = if let Some((at, _)) = self.waits {
            let label = jobs.get(at).map_or("it", |j| j.1.as_str());
            match &self.note {
                Some(n) => (n.text.clone(), t::WARN, t::T_BODY),
                None => (format!("Press the button for {label}, or click it above."), ui.accent, t::T_BODY),
            }
        } else if let Some(n) = &self.note {
            return said(ui, r, max, n);
        } else if let Some(p) = over {
            let does = if p == pm::MENU { "Pause menu, always" } else { jobs.iter().find(|j| m.at(j.0) == p).map_or("nothing", |j| j.1.as_str()) };
            (format!("{}: {does}", pm::name(p, style)), t::TEXT, t::T_SMALL)
        } else {
            ("Two buttons change places. The game's own prompts keep showing its old button.".to_owned(), t::DIM, t::T_SMALL)
        };
        ui.label(r.x + 2.0, r.cy(), max, &text, false, size, ink);
    }

    fn pad_list(&mut self, ui: &mut Ui, r: Rect, jobs: &[(usize, String)], m: &Map, style: Style, with_pad: bool) {
        let cols = if r.w > 560.0 { 2 } else { 1 };
        (self.cols, self.seen) = (cols, r.h);
        let rows = jobs.len().div_ceil(cols);
        self.scroll.fit(rows as f32 * (ROW + ROW_GAP) - ROW_GAP, r.h);
        let at = ui.m.ease((Hit::Scroll, 1), self.scroll.to);
        let body = r.w - if self.scroll.most > 0.0 { 14.0 } else { 0.0 };
        let w = (body + 8.0) / cols as f32 - 8.0;
        let clip = ui.c.clip(Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h));
        for (i, (button, label)) in jobs.iter().enumerate() {
            let c = Rect::new(r.x + (i % cols) as f32 * (w + 8.0), r.y + (i / cols) as f32 * (ROW + ROW_GAP) - at, w, ROW);
            let top = c.y.max(r.y);
            let seen = c.bottom().min(r.bottom()) - top;
            if seen < 6.0 {
                continue;
            }
            // The whole row is the button: there is nothing else to pick.
            let hit = Hit::Cell(SLOT + i * 4);
            let on = self.cursor == i && self.zone == Zone::List;
            let g = ui.glow(hit);
            let s = ui.m.ease((hit, 2), if on { 1.0 } else { 0.0 });
            ui.c.round(c, t::R_CARD, t::mix(t::mix(t::CARD, t::CARD_HOVER, g), t::CARD_ON, s));
            let also = self.also.contains(&i);
            marked(ui, c, hit, also);
            ui.hit(Rect::new(c.x, top, c.w, seen), hit);
            let mut right = c.right() - 10.0;
            let press = m.at(*button);
            if self.waits.is_some_and(|w| w.0 == i) {
                let words = if with_pad { "Press a button" } else { "Press or click" };
                let w = ui.width(words, false, t::T_SMALL) + 18.0;
                let b = Rect::new(right - w, c.cy() - 13.0, w, 26.0);
                let accent = ui.accent;
                ui.c.round(b, 7.0, accent);
                ui.centred(b, words, false, t::T_SMALL, t::ON_ACCENT);
                right -= w + 8.0;
            } else {
                right -= symbol(ui, right, c.cy(), press, style) + 8.0;
                if also {
                    right -= tag(ui, right, c.cy(), "moved too") + 8.0;
                } else if press != *button {
                    let was = format!("was {}", pm::name(*button, style));
                    let w = ui.width(&was, false, t::T_SMALL);
                    ui.label(right - w, c.cy(), w + 2.0, &was, false, t::T_SMALL, t::FAINT);
                    right -= w + 8.0;
                }
            }
            ui.label(c.x + 14.0, c.cy(), right - c.x - 18.0, label, false, t::T_BODY, t::TEXT);
        }
        ui.c.unclip(clip);
        if self.scroll.most > 0.0 {
            ui.scrollbar(Rect::new(r.right() - 11.0, r.y, 12.0, r.h), at / self.scroll.most, self.scroll.share);
        }
    }
}

fn side(press: usize) -> Option<Button> {
    Some(match press {
        pm::Y => Button::North,
        pm::B => Button::East,
        pm::A => Button::South,
        pm::X => Button::West,
        _ => return None,
    })
}

/// What opens ViceDeck and its other two, beside the picture and always there:
/// they go along when the button they are held with changes places. `half`: how
/// far the picture reaches from the middle.
fn combinations(ui: &mut Ui, r: Rect, half: f32, m: &Map, style: Style) {
    let room = r.w / 2.0 - half - 10.0;
    let list = [
        (Some("Opens ViceDeck"), pm::A),
        (crate::emotewheel::wheel_enabled().then_some("Emote wheel"), pm::B),
        (super::store::get().help.on.then_some("Key helper"), pm::VIEW),
    ];
    let mut at = [r.y + 14.0; 2];
    for (i, (words, second)) in list.into_iter().enumerate() {
        let Some(words) = words else { continue };
        // The first on the left, the others below each other on the right.
        let right = i > 0;
        let y = at[usize::from(right)];
        let (hold, press) = pm::pair(m, second);
        let moved = hold != pm::RB;
        let sizes = [hold, press].map(|b| mark_width(ui, b, style));
        let wide = sizes[0] + 18.0 + sizes[1];
        if wide.max(ui.width(words, false, t::T_SMALL)) > room {
            continue;
        }
        let line = |w: f32| if right { r.right() - w } else { r.x + 2.0 };
        let w = ui.width(words, false, t::T_SMALL);
        ui.label(line(w), y, w + 2.0, words, false, t::T_SMALL, if moved { t::WARN } else { t::DIM });
        let mut x = line(wide);
        x += sizes[0];
        symbol(ui, x, y + 26.0, hold, style);
        ui.centred(Rect::new(x, y + 14.0, 18.0, 24.0), "+", false, t::T_SMALL, t::DIM);
        symbol(ui, x + 18.0 + sizes[1], y + 26.0, press, style);
        at[usize::from(right)] += 66.0;
    }
}

/// How wide `symbol` draws it.
fn mark_width(ui: &mut Ui, press: usize, style: Style) -> f32 {
    if side(press).is_some() || press < 4 {
        return 24.0;
    }
    (ui.width(pm::cap(press, style), true, t::T_SMALL - 1.0) + 14.0).max(24.0)
}

/// A button as it looks on the pad in hand, ending at `right`; how wide.
fn symbol(ui: &mut Ui, right: f32, cy: f32, press: usize, style: Style) -> f32 {
    if let Some(b) = side(press) {
        return ui.glyph(right - 24.0, cy, Hint::Pad(b), style);
    }
    if press < 4 {
        let cx = right - 12.0;
        ui.c.disc(cx, cy, 12.0, t::CONTROL);
        arrow(ui, cx, cy, press, 4.4, t::TEXT);
        return 24.0;
    }
    let words = pm::cap(press, style);
    let w = (ui.width(words, true, t::T_SMALL - 1.0) + 14.0).max(24.0);
    ui.glyph(right - w, cy, Hint::Key(words), style)
}

/// An arrow head for one arm of the d-pad.
fn arrow(ui: &mut Ui, cx: f32, cy: f32, press: usize, d: f32, ink: t::Rgba) {
    let h = d * 0.55;
    let p = match press {
        pm::UP => [(cx - d, cy + h), (cx, cy - h), (cx + d, cy + h)],
        pm::DOWN => [(cx - d, cy - h), (cx, cy + h), (cx + d, cy - h)],
        pm::LEFT => [(cx + h, cy - d), (cx - h, cy), (cx + h, cy + d)],
        _ => [(cx - h, cy - d), (cx + h, cy), (cx - h, cy + d)],
    };
    ui.c.stroke(&p, d * 0.45, ink);
}

/// What is printed on a face button, `lit` when it stands on the accent.
fn face(ui: &mut Ui, cx: f32, cy: f32, press: usize, style: Style, k: f32, lit: f32) {
    let n = [pm::A, pm::B, pm::X, pm::Y].iter().position(|b| *b == press).unwrap_or(0);
    let ink = |c: t::Rgba| t::mix(c, t::ON_ACCENT, lit);
    if style == Style::Xbox {
        let c = ink(t::PAD_XBOX[n]);
        return ui.centred(Rect::new(cx - 12.0, cy - 12.0, 24.0, 24.0), ["A", "B", "X", "Y"][n], true, 13.0 * k, c);
    }
    let (c, d, w) = (ink(t::PAD_SONY[n]), 4.4 * k, 1.7 * k);
    match n {
        0 => {
            ui.c.stroke(&[(cx - d, cy - d), (cx + d, cy + d)], w, c);
            ui.c.stroke(&[(cx + d, cy - d), (cx - d, cy + d)], w, c);
        }
        1 => {
            let round: Vec<_> = (0..=24).map(|i| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos()).map(|(s, o)| (cx + d * 1.15 * o, cy + d * 1.15 * s)).collect();
            ui.c.stroke(&round, w, c);
        }
        2 => ui.c.stroke(&[(cx - d, cy - d), (cx + d, cy - d), (cx + d, cy + d), (cx - d, cy + d), (cx - d, cy - d)], w, c),
        _ => ui.c.stroke(&[(cx, cy - d * 1.25), (cx + d * 1.25, cy + d * 0.8), (cx - d * 1.25, cy + d * 0.8), (cx, cy - d * 1.25)], w, c),
    }
}
