// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial

//! The component set. Every screen is assembled from these; a screen never
//! draws a control itself.

use std::collections::HashMap;

use super::canvas::{Canvas, Fonts, Rect};
use super::pad::{Button, Hint, Style};
use super::tokens::{self as t, Rgba, alpha, mix};
use crate::vector::Icon;

/// What a spot on the window does. Rows are indexes among the rows shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    None,
    Move,
    /// The window's edges, as bits: left 1, right 2, top 4, bottom 8.
    Size(u8),
    Close,
    /// The installer's window only: the menu in the game has no taskbar.
    Minimize,
    Zoom,
    Back,
    Search,
    Favourites,
    Category(usize),
    Row(usize),
    /// A stepper's `-`/`<` (false) or `+`/`>` (true): two targets, never one.
    Step(usize, bool),
    Track(usize),
    Field(usize),
    Apply(usize),
    Chip(usize),
    Star,
    Scroll,
    Inspector,
    /// A spot on a page of ours; the page knows what it means.
    Cell(usize),
}

/// Values that glide to their targets.
#[derive(Default)]
pub struct Motion {
    values: HashMap<(Hit, u8), (f32, f32)>,
    pub dt: f32,
    pub moving: bool,
}

impl Motion {
    /// Eases to `to`; a value never met before starts there.
    pub fn ease(&mut self, key: (Hit, u8), to: f32) -> f32 {
        let v = self.values.entry(key).or_insert((to, 0.0));
        v.0 += (to - v.0) * (1.0 - (-self.dt * t::EASE).exp());
        if (to - v.0).abs() < 0.004 {
            v.0 = to;
        } else {
            self.moving = true;
        }
        v.0
    }

    /// Springs to `to`, overshooting a little.
    pub fn spring(&mut self, key: (Hit, u8), to: f32) -> f32 {
        let v = self.values.entry(key).or_insert((to, 0.0));
        // Small fixed steps: a long frame must not blow the spring up.
        let mut left = self.dt.min(0.1);
        while left > 0.0 {
            let h = left.min(0.004);
            v.1 += ((to - v.0) * t::SPRING.0 - v.1 * t::SPRING.1) * h;
            v.0 += v.1 * h;
            left -= h;
        }
        if (to - v.0).abs() < 0.003 && v.1.abs() < 0.05 {
            *v = (to, 0.0);
        } else {
            self.moving = true;
        }
        v.0
    }

    #[cfg(test)]
    pub fn at(&self, key: (Hit, u8)) -> Option<f32> {
        self.values.get(&key).map(|v| v.0)
    }

    pub fn set(&mut self, key: (Hit, u8), v: f32) {
        self.values.insert(key, (v, 0.0));
    }

    /// Place `row` shows another item now: it starts at that item's state
    /// instead of sliding there from the last one's.
    pub fn forget_row(&mut self, row: usize) {
        self.values.retain(|(h, _), _| match *h {
            Hit::Row(i) | Hit::Step(i, _) | Hit::Track(i) | Hit::Field(i) | Hit::Apply(i) => i != row,
            _ => true,
        });
    }

    /// Row-keyed values belong to another page's rows now.
    pub fn forget_rows(&mut self) {
        self.values.retain(|k, _| {
            let h = &k.0;
            *k != (Hit::Scroll, 1) && !matches!(h, Hit::Row(_) | Hit::Step(..) | Hit::Track(_) | Hit::Field(_) | Hit::Apply(_) | Hit::Chip(_) | Hit::Cell(_))
        });
    }
}

/// One frame being drawn.
pub struct Ui<'a> {
    pub c: Canvas,
    pub f: &'a mut Fonts,
    pub m: &'a mut Motion,
    pub hits: Vec<(Rect, Hit)>,
    pub hover: Hit,
    pub down: Hit,
    pub accent: Rgba,
}

impl Ui<'_> {
    pub fn hit(&mut self, r: Rect, hit: Hit) {
        self.hits.push((r, hit));
    }

    /// How hovered `hit` is, 0 to 1.
    pub fn glow(&mut self, hit: Hit) -> f32 {
        let to = if self.hover == hit { 1.0 } else { 0.0 };
        self.m.ease((hit, 0), to)
    }

    fn pressed(&mut self, hit: Hit) -> f32 {
        let to = if self.down == hit && self.hover == hit { 1.0 } else { 0.0 };
        self.m.spring((hit, 1), to)
    }

    pub fn width(&mut self, s: &str, bold: bool, size: f32) -> f32 {
        self.f.width(s, bold, size, self.c.scale)
    }

    pub fn label(&mut self, x: f32, cy: f32, max: f32, s: &str, bold: bool, size: f32, c: Rgba) {
        let s = self.f.fit(s, bold, size, self.c.scale, max);
        self.c.text(self.f, x, cy, &s, bold, size, c);
    }

    pub fn centred(&mut self, r: Rect, s: &str, bold: bool, size: f32, c: Rgba) {
        let s = self.f.fit(s, bold, size, self.c.scale, r.w);
        let w = self.width(&s, bold, size);
        self.c.text(self.f, r.cx() - w / 2.0, r.cy(), &s, bold, size, c);
    }

    /// A list row's surface.
    pub fn card(&mut self, r: Rect, hit: Hit, selected: bool) {
        let g = self.glow(hit);
        let on = self.m.ease((hit, 2), if selected { 1.0 } else { 0.0 });
        self.c.round(r, t::R_CARD, mix(mix(t::CARD, t::CARD_HOVER, g), t::CARD_ON, on));
        self.hit(r, hit);
    }

    /// A square icon button; `glyph` draws the mark in the given colour.
    pub fn icon_button(&mut self, r: Rect, hit: Hit, on: bool, glyph: fn(&mut Canvas, f32, f32, Rgba)) {
        let g = self.glow(hit);
        let p = self.pressed(hit);
        self.c.round(r.inset(p * 1.5), t::R_CONTROL, alpha(t::CONTROL, 0.35 + 0.65 * g));
        let c = if on { self.accent } else { mix(t::DIM, t::TEXT, g) };
        glyph(&mut self.c, r.cx(), r.cy(), c);
        self.hit(r, hit);
    }

    /// A text button; `strong` fills it with the accent.
    pub fn button(&mut self, r: Rect, hit: Hit, s: &str, strong: bool) {
        let g = self.glow(hit);
        let p = self.pressed(hit);
        let (bg, fg) = if strong {
            (mix(self.accent, t::KNOB, g * 0.18), t::ON_ACCENT)
        } else {
            (mix(t::CONTROL, t::CONTROL_HOVER, g), t::TEXT)
        };
        self.c.round(r.inset(p * 1.5), t::R_CONTROL, bg);
        self.centred(r, s, strong, t::T_SMALL, fg);
        self.hit(r, hit);
    }

    /// The switch, right-aligned on `right`. The row itself is its target.
    pub fn toggle(&mut self, right: f32, cy: f32, key: Hit, on: bool, live: bool) {
        let v = self.m.spring((key, 3), if on { 1.0 } else { 0.0 });
        let r = Rect::new(right - 44.0, cy - 12.0, 44.0, 24.0);
        let k = if live { 1.0 } else { 0.4 };
        self.c.round(r, 12.0, alpha(mix(t::CONTROL, self.accent, v), k));
        // The knob stretches towards where it is going.
        let grow = ((v - v.round()).abs() * 9.0).min(4.5);
        let x = r.x + 3.0 + v.clamp(-0.08, 1.08) * (20.0 - grow);
        self.c.round(Rect::new(x, r.y + 3.0, 18.0 + grow, 18.0), 9.0, alpha(t::KNOB, k));
    }

    /// `[<] value [>]` or `[-] value [+]`: each end is its own button.
    /// `edit` (the typed text and whether it is all selected) turns the
    /// value into the live field.
    #[allow(clippy::too_many_arguments)]
    pub fn stepper(
        &mut self,
        r: Rect,
        row: usize,
        value: &str,
        number: bool,
        edit: Option<(&str, bool, Option<usize>)>,
        pending: bool,
        live: bool,
    ) {
        let k = if live { 1.0 } else { 0.4 };
        self.c.round(r, t::R_CONTROL, alpha(t::WELL, k));
        let b = r.h - 6.0;
        for (up, x) in [(false, r.x + 3.0), (true, r.right() - 3.0 - b)] {
            let hit = Hit::Step(row, up);
            let (g, p) = (self.glow(hit), self.pressed(hit));
            let br = Rect::new(x, r.y + 3.0, b, b);
            self.c.round(br.inset(p * 1.5), t::R_CONTROL - 2.0, alpha(mix(t::CONTROL, t::CONTROL_HOVER, g), k));
            let ink = alpha(mix(t::DIM, t::TEXT, 0.4 + 0.6 * g), k);
            let (cx, cy) = (br.cx(), br.cy());
            if number {
                self.c.stroke(&[(cx - 4.5, cy), (cx + 4.5, cy)], 1.9, ink);
                if up {
                    self.c.stroke(&[(cx, cy - 4.5), (cx, cy + 4.5)], 1.9, ink);
                }
            } else {
                let d = if up { 2.2 } else { -2.2 };
                self.c.stroke(&[(cx - d, cy - 4.5), (cx + d, cy), (cx - d, cy + 4.5)], 1.9, ink);
            }
            // The target takes the whole end, not just the painted square.
            let tx = if up { r.right() - b - 6.0 } else { r.x };
            self.hit(Rect::new(tx, r.y, b + 6.0, r.h), hit);
        }
        let mid = Rect::new(r.x + b + 8.0, r.y, r.w - 2.0 * b - 16.0, r.h);
        if number {
            let hit = Hit::Field(row);
            let g = self.glow(hit);
            if edit.is_none() && g > 0.0 {
                self.c.round(mid.inset(3.0), t::R_CONTROL - 2.0, alpha(t::CONTROL, 0.55 * g));
            }
            self.hit(mid, hit);
        }
        match edit {
            // A pad turns one digit: that one is lit.
            Some((text, _, Some(at))) => {
                let w = self.width(text, true, t::T_BODY);
                let x = mid.cx() - w / 2.0;
                let (before, digit) = (self.width(&text[..at], true, t::T_BODY), self.width(&text[at..at + 1], true, t::T_BODY));
                self.c.round(Rect::new(x + before - 3.0, r.y + 5.0, digit + 6.0, r.h - 10.0), 5.0, self.accent);
                let accent = t::ON_ACCENT;
                self.label(x, r.cy(), mid.w, text, true, t::T_BODY, t::TEXT);
                self.label(x + before, r.cy(), digit + 2.0, &text[at..at + 1], true, t::T_BODY, accent);
            }
            Some((text, all, None)) => {
                let w = self.width(text, true, t::T_BODY).min(mid.w - 8.0);
                let x = mid.cx() - w / 2.0;
                if all && !text.is_empty() {
                    self.c.round(Rect::new(x - 4.0, r.y + 5.0, w + 8.0, r.h - 10.0), 5.0, alpha(self.accent, 0.35));
                }
                self.label(x, r.cy(), mid.w, text, true, t::T_BODY, t::TEXT);
                if !all {
                    self.c.round(Rect::new(x + w + 1.5, r.y + 7.0, 2.0, r.h - 14.0), 1.0, self.accent);
                }
            }
            None => {
                let ink = if pending { self.accent } else { t::TEXT };
                self.centred(mid, value, pending, t::T_BODY, alpha(ink, k));
            }
        }
    }

    pub fn slider(&mut self, r: Rect, row: usize, fraction: f32, held: bool, live: bool) {
        let hit = Hit::Track(row);
        let g = self.glow(hit).max(if held { 1.0 } else { 0.0 });
        // Under a drag the knob is the pointer: no lag.
        let f = if held {
            self.m.set((hit, 4), fraction);
            fraction
        } else {
            self.m.ease((hit, 4), fraction)
        };
        let k = if live { 1.0 } else { 0.4 };
        let (h, x) = (5.0 + g, r.x + f * r.w);
        self.c.round(Rect::new(r.x, r.cy() - h / 2.0, r.w, h), h / 2.0, alpha(t::WELL, k));
        self.c.round(Rect::new(r.x, r.cy() - h / 2.0, (x - r.x).max(h), h), h / 2.0, alpha(self.accent, k));
        self.c.disc(x, r.cy(), 7.0 + 1.5 * g, alpha(t::KNOB, k));
        self.hit(Rect::new(r.x - 9.0, r.y, r.w + 18.0, r.h), hit);
    }

    pub fn nav(&mut self, r: Rect, hit: Hit, icon: Option<Icon>, label: &str, on: bool, compact: bool) {
        let g = self.glow(hit);
        let a = self.m.ease((hit, 2), if on { 1.0 } else { 0.0 });
        if g > 0.0 {
            self.c.round(r, t::R_CARD, alpha(t::CARD, g * (1.0 - a)));
        }
        let ink = mix(mix(t::DIM, t::TEXT, g), self.accent, a);
        let cx = if compact { r.cx() } else { r.x + 22.0 };
        match icon {
            Some(i) => self.c.icon(i, cx, r.cy(), 19.0, ink),
            None => star(&mut self.c, cx, r.cy(), ink),
        }
        if !compact {
            self.label(r.x + 44.0, r.cy(), r.w - 52.0, label, on, t::T_BODY, mix(mix(t::DIM, t::TEXT, g), t::TEXT, a));
        }
        self.hit(r, hit);
    }

    pub fn scrollbar(&mut self, r: Rect, start: f32, share: f32) {
        let g = self.glow(Hit::Scroll).max(if self.down == Hit::Scroll { 1.0 } else { 0.0 });
        let h = (r.h * share).max(34.0);
        let w = 4.0 + 2.0 * g;
        self.c.round(
            Rect::new(r.cx() - w / 2.0, r.y + (r.h - h) * start, w, h),
            w / 2.0,
            mix(t::CONTROL, t::CONTROL_HOVER, g),
        );
        self.hit(r, Hit::Scroll);
    }
}

// The marks buttons carry.
impl Ui<'_> {
    /// One button or key as it looks on the thing in hand; how wide it is.
    pub fn glyph(&mut self, x: f32, cy: f32, hint: Hint, style: Style) -> f32 {
        let h = 24.0;
        let b = match hint {
            Hint::Key(k) => return self.cap(x, cy, k),
            Hint::Pad(b) => b,
        };
        let face = match b {
            Button::South => 0,
            Button::East => 1,
            Button::West => 2,
            Button::North => 3,
            Button::LeftShoulder | Button::RightShoulder | Button::LeftTrigger | Button::RightTrigger => {
                return self.cap(x, cy, shoulder(b, style));
            }
            Button::Menu => {
                self.c.round(Rect::new(x, cy - 9.0, 30.0, 18.0), 9.0, t::CONTROL);
                for i in -1..=1 {
                    let y = cy + i as f32 * 3.6;
                    self.c.stroke(&[(x + 10.0, y), (x + 20.0, y)], 1.5, t::TEXT);
                }
                return 30.0;
            }
            Button::Sides | Button::Uprights => {
                let (cx, arm, wide) = (x + h / 2.0, 10.5, 7.4);
                for (across, lit) in [(true, b == Button::Sides), (false, b == Button::Uprights)] {
                    if lit {
                        continue;
                    }
                    let r = if across { Rect::new(cx - arm, cy - wide / 2.0, arm * 2.0, wide) } else { Rect::new(cx - wide / 2.0, cy - arm, wide, arm * 2.0) };
                    self.c.round(r, 2.4, t::CONTROL);
                }
                let r = if b == Button::Sides { Rect::new(cx - arm, cy - wide / 2.0, arm * 2.0, wide) } else { Rect::new(cx - wide / 2.0, cy - arm, wide, arm * 2.0) };
                self.c.round(r, 2.4, t::TEXT);
                return h;
            }
        };
        let cx = x + h / 2.0;
        self.c.disc(cx, cy, h / 2.0, t::CONTROL);
        if style == Style::Xbox {
            let ink = t::PAD_XBOX[face];
            self.centred(Rect::new(x, cy - 12.0, h, 24.0), ["A", "B", "X", "Y"][face], true, t::T_SMALL, ink);
            return h;
        }
        let (ink, d) = (t::PAD_SONY[face], 4.8);
        match face {
            0 => {
                self.c.stroke(&[(cx - d, cy - d), (cx + d, cy + d)], 1.9, ink);
                self.c.stroke(&[(cx + d, cy - d), (cx - d, cy + d)], 1.9, ink);
            }
            1 => {
                self.c.disc(cx, cy, 6.6, ink);
                self.c.disc(cx, cy, 4.7, t::CONTROL);
            }
            2 => self.c.stroke(&[(cx - d, cy - d), (cx + d, cy - d), (cx + d, cy + d), (cx - d, cy + d), (cx - d, cy - d)], 1.8, ink),
            _ => self.c.stroke(&[(cx, cy - 6.2), (cx + 6.0, cy + 4.0), (cx - 6.0, cy + 4.0), (cx, cy - 6.2)], 1.8, ink),
        }
        h
    }

    /// A key, or a shoulder button: its name on a soft cap.
    fn cap(&mut self, x: f32, cy: f32, s: &str) -> f32 {
        let w = (self.width(s, true, t::T_SMALL - 1.0) + 14.0).max(24.0);
        self.c.round(Rect::new(x, cy - 11.0, w, 22.0), 7.0, t::CONTROL);
        self.centred(Rect::new(x, cy - 11.0, w, 22.0), s, true, t::T_SMALL - 1.0, t::TEXT);
        w
    }
}

pub fn shoulder(b: Button, style: Style) -> &'static str {
    match (b, style) {
        (Button::LeftShoulder, Style::Xbox) => "LB",
        (Button::RightShoulder, Style::Xbox) => "RB",
        (Button::LeftTrigger, Style::Xbox) => "LT",
        (Button::RightTrigger, Style::Xbox) => "RT",
        (Button::LeftShoulder, _) => "L1",
        (Button::RightShoulder, _) => "R1",
        (Button::LeftTrigger, _) => "L2",
        _ => "R2",
    }
}

pub fn cross(c: &mut Canvas, x: f32, y: f32, ink: Rgba) {
    c.stroke(&[(x - 4.5, y - 4.5), (x + 4.5, y + 4.5)], 1.8, ink);
    c.stroke(&[(x + 4.5, y - 4.5), (x - 4.5, y + 4.5)], 1.8, ink);
}
pub fn dash(c: &mut Canvas, x: f32, y: f32, ink: Rgba) {
    c.stroke(&[(x - 5.0, y), (x + 5.0, y)], 1.8, ink);
}
pub fn back(c: &mut Canvas, x: f32, y: f32, ink: Rgba) {
    c.stroke(&[(x + 2.5, y - 5.0), (x - 2.5, y), (x + 2.5, y + 5.0)], 1.9, ink);
}
pub fn zoom(c: &mut Canvas, x: f32, y: f32, ink: Rgba) {
    c.stroke(&[(x + 0.5, y - 5.0), (x + 5.0, y - 5.0), (x + 5.0, y - 0.5)], 1.8, ink);
    c.stroke(&[(x - 0.5, y + 5.0), (x - 5.0, y + 5.0), (x - 5.0, y + 0.5)], 1.8, ink);
}
pub fn star(c: &mut Canvas, x: f32, y: f32, ink: Rgba) {
    let p: Vec<(f32, f32)> = (0..=10)
        .map(|i| {
            let r = if i % 2 == 0 { 7.6 } else { 3.5 };
            let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
            (x + r * a.cos(), y + 0.5 + r * a.sin())
        })
        .collect();
    c.stroke(&p, 1.6, ink);
}
