// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the deck writes straight onto the game: white, thin, no boxes, the way
//! the game's own HUD does it. The speedometer is a line that follows the
//! frame of the minimap, with the speed beside it.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::store;
use super::tokens::{Rgba, alpha, mix};
use crate::overlay::{Cmd, SpriteData};

pub const INK: Rgba = [255, 255, 255, 255];
pub const SOFT: Rgba = [222, 226, 228, 255];
/// What is not reached yet, or stands behind.
pub const TRACK: Rgba = [255, 255, 255, 74];
pub const HOT: Rgba = [255, 104, 84, 255];
const SHADE: Rgba = [0, 0, 0, 62];

type Measure<'a> = &'a dyn Fn(&str, f32) -> f32;

/// Text that reads on sky and sand alike: a soft shade lies under it.
pub fn write(out: &mut Vec<Cmd>, x: f32, mid: f32, s: &str, size: f32, beside: f32, colour: Rgba) {
    let shade = alpha(SHADE, f32::from(colour[3]) / 255.0);
    let r = (size * 0.045).max(1.0);
    for (dx, dy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r), (0.0, 2.0 * r)] {
        super::hud::text(out, x + dx, mid + dy, s, size, beside, shade);
    }
    super::hud::text(out, x, mid, s, size, beside, colour);
}

pub fn write_centred(out: &mut Vec<Cmd>, m: Measure, cx: f32, mid: f32, s: &str, size: f32, colour: Rgba) {
    write(out, cx - m(s, size) / 2.0, mid, s, size, size, colour);
}

/// The minimap's frame on a 1080-line picture at the game's own size: left,
/// top, right, bottom, and how round its corners are.
const MAP: [f32; 4] = [33.5, 884.0, 334.0, 1051.0];
const ROUND: f32 = 13.0;
const WIDTH: f32 = 4.0;

/// How the line is fitted to the map: percent, and units to the right and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub size: f64,
    pub right: f64,
    pub up: f64,
    /// From the map to the line: its signs ride on the frame.
    pub gap: f64,
}

impl Default for Fit {
    fn default() -> Fit {
        Fit { size: 100.0, right: 0.0, up: 0.0, gap: 20.0 }
    }
}

impl Fit {
    /// The map grows out of its bottom left corner.
    fn map(&self) -> [f32; 4] {
        let k = self.size as f32 / 100.0;
        let (x, y) = (MAP[0] + self.right as f32, MAP[3] - self.up as f32);
        [x, y - (MAP[3] - MAP[1]) * k, x + (MAP[2] - MAP[0]) * k, y]
    }
}

pub struct Look {
    pub speed: f32,
    pub unit: &'static str,
    /// How much of the line is filled.
    pub share: f32,
    pub gear: Option<String>,
    pub line: Rgba,
    pub ink: Rgba,
    pub fade: f32,
}

/// The fit was changed just now: shown for a moment, in a car or not.
static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

pub fn show() {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

pub fn trying() -> bool {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_secs_f32() < 3.5)
}

/// The line, painted: which one it was, and its picture.
type Kept = ([i32; 6], SpriteData);
static LINE: Mutex<Option<Kept>> = Mutex::new(None);

/// How much of the line's middle a pixel is on (0 to 1), and how far along it
/// that is (0 to 1). The line climbs the right side and runs left over the top;
/// everything in pixels of the line's own picture.
fn on_line(p: (f32, f32), side: f32, top: f32, foot: f32, left: f32, round: f32, half: f32) -> (f32, f32, f32) {
    let up = (foot - top - round).max(0.0);
    let bend = round * std::f32::consts::FRAC_PI_2;
    let over = (side - round - left).max(0.0);
    let all = up + bend + over;
    let (cx, cy) = (side - round, top + round);
    let (d, along) = if p.0 > cx && p.1 < cy {
        let (dx, dy) = (p.0 - cx, cy - p.1);
        ((dx.hypot(dy) - round).abs(), up + round * dy.atan2(dx))
    } else {
        let y = p.1.clamp(cy, foot);
        let x = p.0.clamp(left, cx);
        let a = (p.0 - side).hypot(p.1 - y);
        let b = (p.0 - x).hypot(p.1 - top);
        if a < b { (a, foot - y) } else { (b, up + bend + cx - x) }
    };
    ((half + 0.5 - d).clamp(0.0, 1.0), along, all)
}

fn line(w: i32, h: i32, scale: f32, round: f32, share: f32, colour: Rgba) -> Vec<u8> {
    let pad = 6.0 * scale;
    let (side, top, foot, left) = (w as f32 - pad, pad, h as f32 - pad, pad);
    let half = WIDTH * scale / 2.0;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let reach = half + 3.0 * scale;
    for y in 0..h {
        for x in 0..w {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            // Only the band along the top and the right holds anything.
            if p.1 > top + round + reach && p.0 < side - reach - 1.0 {
                continue;
            }
            let (on, along, all) = on_line(p, side, top, foot, left, round, half);
            let (wide, ..) = on_line(p, side, top, foot, left, round, half + 2.0 * scale);
            // The full part ends softly, one pixel wide.
            let full = if share <= 0.0 { 0.0 } else { (share * all - along + 0.5).clamp(0.0, 1.0) };
            let c = mix(TRACK, colour, full);
            let (a, shade) = (f32::from(c[3]) / 255.0 * on, wide * 0.16);
            let sum = a + shade * (1.0 - a);
            if sum <= 0.0 {
                continue;
            }
            let i = ((y * w + x) * 4) as usize;
            // The shade under it is black: only the colour's share is left.
            for n in 0..3 {
                px[i + n] = (f32::from(c[n]) * a / sum).round() as u8;
            }
            px[i + 3] = (sum * 255.0).round() as u8;
        }
    }
    px
}

/// Adds the speedometer to `out`; `scale` is pixels per unit.
pub fn draw(out: &mut Vec<Cmd>, m: Measure, scale: f32, look: &Look) {
    if look.fade <= 0.01 {
        return;
    }
    let fit = store::get().speed;
    let (map, gap) = (fit.map(), fit.gap as f32);
    let k = (map[3] - map[1]) / (MAP[3] - MAP[1]);
    let colour = mix(look.line, HOT, (look.share - 0.86) / 0.07);

    let (x0, y0) = (map[0] - 6.0, map[1] - gap - 6.0);
    let (x1, y1) = (map[2] + gap + 6.0, map[3] + 6.0);
    let at = |v: f32| (v * scale).round() as i32;
    let (w, h) = ((at(x1) - at(x0)).max(8), (at(y1) - at(y0)).max(8));
    let round = (ROUND * k + gap) * scale;
    // In steps finer than a pixel of the line, so a steady engine costs nothing.
    let step = (look.share.clamp(0.0, 1.0) * 800.0).round();
    let key = [w, h, scale.to_bits() as i32, (k * 1000.0) as i32, step as i32, i32::from_le_bytes(colour)];
    let mut kept = LINE.lock().unwrap_or_else(|e| e.into_inner());
    let pixels = match &*kept {
        Some((was, p)) if *was == key => p.clone(),
        _ => {
            let p = SpriteData(Arc::new(line(w, h, scale, round, step / 800.0, colour)));
            *kept = Some((key, p.clone()));
            p
        }
    };
    drop(kept);
    out.push(Cmd::Sprite {
        x: at(x0) as f32 / scale, y: at(y0) as f32 / scale, w: w as f32 / scale, h: h as f32 / scale,
        src_w: w as u32, src_h: h as u32, alpha: (look.fade * 255.0) as u8, pixels,
    });

    let s = k.clamp(0.7, 1.4);
    let x = map[2] + gap + 16.0;
    let ink = alpha(look.ink, look.fade);
    let low = map[3] - 8.0 * s;
    write(out, x, low - 40.0 * s, &format!("{:.0}", look.speed), 54.0 * s, 54.0 * s, ink);
    let small = 17.0 * s;
    let soft = alpha(mix(look.ink, [150, 156, 160, 255], 0.25), look.fade);
    write(out, x + 1.0, low, look.unit, small, small, soft);
    if let Some(gear) = &look.gear {
        write(out, x + 1.0 + m("km/h", small) + 14.0 * s, low, gear, small, small, ink);
    }
}

/// Where a line of text around `mid` can stand without lying on the PC
/// readings, whose place is `taken`: below them at the top, above them at the
/// bottom.
fn free(mid: f32, half: (f32, f32), wide: f32, taken: Option<super::canvas::Rect>) -> f32 {
    let Some(r) = taken else { return mid };
    let beside = r.x > wide / 2.0 + half.0 || r.x + r.w < wide / 2.0 - half.0;
    let clear = r.y > mid + half.1 || r.y + r.h < mid - half.1;
    if beside || clear {
        mid
    } else if mid < 540.0 {
        r.y + r.h + half.1 + 8.0
    } else {
        r.y - half.1 - 8.0
    }
}

/// A word from the trainer: small, at the top, gone after a moment.
pub fn message(out: &mut Vec<Cmd>, m: Measure, wide: f32, s: &str) {
    // As large as the game's own notes, smaller only for a long one.
    let size = (24.0 * (wide - 120.0) / m(s, 24.0).max(1.0)).clamp(14.0, 24.0);
    // Under the race's clock while there is one.
    // and under the heading of the aircraft's glass.
    let mid = if crate::race::active() { 240.0 } else if super::aircraft_hud::shows() { 160.0 } else { 74.0 };
    let mid = free(mid, (m(s, size) / 2.0 + 12.0, 16.0), wide, super::hud::drawn());
    write_centred(out, m, wide / 2.0, mid, s, size, INK);
}

/// What flies you while noclip is on, for whatever is in hand.
pub fn noclip(out: &mut Vec<Cmd>, m: Measure, wide: f32) {
    use super::pad::Style;
    let style = super::pad::in_hand();
    let keys: &[(&str, &str)] = match style {
        None => &[("WASD", "Move"), ("Space", "Up"), ("Ctrl", "Down"), ("Shift", "Faster")],
        Some(Style::Xbox) => &[("Left stick", "Move"), ("RT", "Up"), ("LT", "Down"), ("#2", "x5"), ("#0", "x10"), ("#1", "x20")],
        Some(Style::PlayStation) => &[("Left stick", "Move"), ("R2", "Up"), ("L2", "Down"), ("#2", "x5"), ("#0", "x10"), ("#1", "x20")],
    };
    let size = 18.0;
    let face = 20.0;
    let width = |k: &str| if k.starts_with('#') { face } else { m(k, size) };
    let all: f32 = keys.iter().map(|(k, does)| width(k) + 7.0 + m(does, size)).sum::<f32>() + 28.0 * (keys.len() - 1) as f32;
    let mut x = (wide - all) / 2.0;
    let mid = free(1080.0 - 52.0, (all / 2.0 + 12.0, 14.0), wide, super::hud::drawn());
    for (k, does) in keys {
        match k.strip_prefix('#').and_then(|n| n.parse().ok()) {
            Some(n) => button(out, m, x + face / 2.0, mid, n, style.unwrap_or(Style::Xbox)),
            None => write(out, x, mid, k, size, size, INK),
        }
        x += width(k) + 7.0;
        write(out, x, mid, does, size, size, alpha(INK, 0.72));
        x += m(does, size) + 28.0;
    }
}

/// A face button by its place: 0 south, 1 east, 2 west, 3 north.
pub fn button(out: &mut Vec<Cmd>, m: Measure, cx: f32, mid: f32, n: usize, style: super::pad::Style) {
    use super::tokens::{PAD_SONY, PAD_XBOX};
    let mut strokes = |lines: &[[f32; 4]], colour: Rgba| {
        for (off, width, c) in [(1.0, 3.4, SHADE), (0.0, 2.2, colour)] {
            for l in lines {
                out.push(Cmd::Line { x1: cx + l[0], y1: mid + l[1] + off, x2: cx + l[2], y2: mid + l[3] + off, width, colour: c });
            }
        }
    };
    let r = 6.5;
    match (style, n) {
        (super::pad::Style::Xbox, _) => {
            let s = ["A", "B", "X", "Y"][n.min(3)];
            write(out, cx - m(s, 18.0) / 2.0, mid, s, 18.0, 18.0, PAD_XBOX[n.min(3)]);
        }
        (_, 0) => strokes(&[[-r, -r, r, r], [r, -r, -r, r]], PAD_SONY[0]),
        (_, 1) => out.push(Cmd::Circle { x: cx, y: mid, radius: 7.5, width: 2.2, colour: PAD_SONY[1] }),
        (_, 3) => strokes(&[[0.0, -7.5, 7.5, 5.5], [7.5, 5.5, -7.5, 5.5], [-7.5, 5.5, 0.0, -7.5]], PAD_SONY[3]),
        _ => strokes(&[[-r, -r, r, -r], [r, -r, r, r], [r, r, -r, r], [-r, r, -r, -r]], PAD_SONY[2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        px[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn the_line_fills_from_its_foot_over_the_corner() {
        let (w, h) = (320, 190);
        let (side, top) = (w - 6, 6);
        let half = line(w, h, 1.0, 24.0, 0.3, INK);
        // The foot of the right side is full, the far end of the top is not.
        assert!(at(&half, w, side, h - 20)[3] > 240);
        let far = at(&half, w, 40, top);
        assert!(far[3] > 40 && far[3] < 160, "{far:?}");
        // The map itself stays free.
        assert_eq!(at(&half, w, 100, 100)[3], 0);
        let all = line(w, h, 1.0, 24.0, 1.0, INK);
        assert!(at(&all, w, 12, top)[3] > 240);
        let none = line(w, h, 1.0, 24.0, 0.0, INK);
        assert!(at(&none, w, side, h - 20)[3] < 160);
    }

    #[test]
    fn it_never_goes_back_as_the_revs_rise() {
        let count = |s: f32| line(320, 190, 1.0, 24.0, s, INK).chunks_exact(4).map(|p| u64::from(p[3])).sum::<u64>();
        let sums: Vec<u64> = (0..=20).map(|i| count(i as f32 / 20.0)).collect();
        assert!(sums.windows(2).all(|p| p[1] > p[0]), "{sums:?}");
    }

    #[test]
    fn words_make_way_for_the_readings() {
        let at = |x: f32, y: f32, w: f32, h: f32| Some(super::super::canvas::Rect::new(x, y, w, h));
        let half = (200.0, 14.0);
        assert_eq!(free(1028.0, half, 1920.0, None), 1028.0);
        assert_eq!(free(1028.0, half, 1920.0, at(18.0, 700.0, 236.0, 362.0)), 1028.0);
        assert!(free(1028.0, half, 1920.0, at(500.0, 1010.0, 900.0, 40.0)) + 14.0 < 1010.0);
        assert!(free(74.0, half, 1920.0, at(500.0, 50.0, 900.0, 40.0)) - 14.0 > 90.0);
    }

    #[test]
    fn everything_stays_on_the_picture_at_any_fit() {
        for size in [60.0, 100.0, 160.0] {
            let m = Fit { size, ..Fit::default() }.map();
            assert_eq!((m[0], m[3]), (MAP[0], MAP[3]));
            assert!(m[1] - 40.0 > 0.0 && m[2] + 240.0 < 1920.0);
        }
        let measure = |s: &str, size: f32| s.len() as f32 * size * 0.55;
        let mut out = Vec::new();
        message(&mut out, &measure, 1440.0, &"a long word from the trainer ".repeat(4));
        assert!(out.iter().all(|c| !matches!(c, Cmd::Text { x, .. } if *x < 0.0)));
        noclip(&mut out, &measure, 1440.0);
        assert!(out.iter().all(|c| !matches!(c, Cmd::Rect { .. } | Cmd::RoundRect { .. })));
    }
}
