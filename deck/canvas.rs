// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial

//! The drawing surface: antialiased soft shapes, text, icons and pictures,
//! in layout units, onto a premultiplied RGBA picture.

use std::collections::HashMap;

use super::tokens::Rgba;
use crate::font::{Atlas, Face, FontSource};
use crate::vector::Icon;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    pub fn inset(&self, by: f32) -> Rect {
        Rect::new(self.x + by, self.y + by, (self.w - 2.0 * by).max(0.0), (self.h - 2.0 * by).max(0.0))
    }
}

/// Glyph atlases by face and pixel size.
pub struct Fonts {
    source: Box<dyn FontSource + Send>,
    made: HashMap<(Face, u32), Atlas>,
}

impl Fonts {
    pub fn new(source: Box<dyn FontSource + Send>) -> Fonts {
        Fonts { source, made: HashMap::new() }
    }

    fn atlas(&mut self, bold: bool, size: f32, scale: f32) -> &Atlas {
        let face = if bold { Face::Bold } else { Face::Body };
        let px = (size * scale).round().max(7.0) as u32;
        // A resize through many scales must not keep every size it met.
        if self.made.len() > 24 && !self.made.contains_key(&(face, px)) {
            self.made.clear();
        }
        self.made.entry((face, px)).or_insert_with(|| self.source.atlas(face, px))
    }

    pub fn width(&mut self, text: &str, bold: bool, size: f32, scale: f32) -> f32 {
        self.atlas(bold, size, scale).measure(text) as f32 / scale
    }

    /// `text`, cut with an ellipsis when wider than `max`.
    pub fn fit(&mut self, text: &str, bold: bool, size: f32, scale: f32, max: f32) -> String {
        if self.width(text, bold, size, scale) <= max {
            return text.to_owned();
        }
        let mut cut: Vec<char> = text.chars().collect();
        while !cut.is_empty() {
            cut.pop();
            let s: String = cut.iter().collect::<String>().trim_end().to_owned() + "\u{2026}";
            if self.width(&s, bold, size, scale) <= max {
                return s;
            }
        }
        String::new()
    }

    /// `text` in at most `lines` lines no wider than `max`.
    pub fn wrap(&mut self, text: &str, size: f32, scale: f32, max: f32, lines: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if line.is_empty() || self.width(&next, false, size, scale) <= max {
                line = next;
            } else {
                out.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
        if out.len() > lines {
            let rest = out.split_off(lines.saturating_sub(1)).join(" ");
            out.push(rest);
        }
        out.iter().map(|l| self.fit(l, false, size, scale, max)).collect()
    }
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub scale: f32,
    /// Every colour's alpha is multiplied by this.
    pub fade: f32,
    /// Added to every position, layout units.
    pub origin: (f32, f32),
    /// Nothing is painted outside this: left, top, right, bottom in pixels.
    clip: [i32; 4],
}

impl Canvas {
    pub fn new(w: f32, h: f32, scale: f32) -> Canvas {
        let (w, h) = ((w * scale).ceil().max(1.0) as i32, (h * scale).ceil().max(1.0) as i32);
        Canvas { w, h, px: vec![0; (w * h * 4) as usize], scale, fade: 1.0, origin: (0.0, 0.0), clip: [0, 0, w, h] }
    }

    /// Keeps what follows inside `r`; the answer undoes it.
    pub fn clip(&mut self, r: Rect) -> [i32; 4] {
        let (x0, y0, x1, y1) = self.at(r);
        let c = self.clip;
        let new = [c[0].max(x0.round() as i32), c[1].max(y0.round() as i32), c[2].min(x1.round() as i32), c[3].min(y1.round() as i32)];
        std::mem::replace(&mut self.clip, new)
    }

    pub fn unclip(&mut self, was: [i32; 4]) {
        self.clip = was;
    }

    /// A picture already at its size, its middle at (`cx`, `cy`).
    pub fn stamp(&mut self, cx: f32, cy: f32, t: &super::pictures::Thumb) {
        let x0 = ((cx + self.origin.0) * self.scale - t.w as f32 / 2.0).round() as i32;
        let y0 = ((cy + self.origin.1) * self.scale - t.h as f32 / 2.0).round() as i32;
        let (from, to) = (x0.max(self.clip[0]), (x0 + t.w).min(self.clip[2]));
        let fade = (self.fade.clamp(0.0, 1.0) * 256.0) as u32;
        if to <= from {
            return;
        }
        for y in y0.max(self.clip[1])..(y0 + t.h).min(self.clip[3]) {
            let src = &t.px[(((y - y0) * t.w + from - x0) * 4) as usize..][..((to - from) * 4) as usize];
            let dst = &mut self.px[((y * self.w + from) * 4) as usize..((y * self.w + to) * 4) as usize];
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                if s[3] == 0 {
                    continue;
                }
                let keep = 255 - (u32::from(s[3]) * fade >> 8);
                for k in 0..4 {
                    d[k] = ((u32::from(s[k]) * fade >> 8) + (u32::from(d[k]) * keep + 127) / 255).min(255) as u8;
                }
            }
        }
    }

    fn at(&self, r: Rect) -> (f32, f32, f32, f32) {
        let s = self.scale;
        let (x, y) = ((r.x + self.origin.0) * s, (r.y + self.origin.1) * s);
        (x, y, x + r.w * s, y + r.h * s)
    }

    #[inline]
    fn over(&mut self, x: i32, y: i32, c: Rgba, a: f32) {
        if x < self.clip[0] || y < self.clip[1] || x >= self.clip[2] || y >= self.clip[3] {
            return;
        }
        let a = (a.clamp(0.0, 1.0) * f32::from(c[3]) + 0.5) as u32;
        if a == 0 {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let p = &mut self.px[i..i + 4];
        if a >= 255 {
            p.copy_from_slice(&[c[0], c[1], c[2], 255]);
            return;
        }
        let keep = 255 - a;
        for k in 0..3 {
            p[k] = ((u32::from(c[k]) * a + u32::from(p[k]) * keep + 127) / 255) as u8;
        }
        p[3] = (a + (u32::from(p[3]) * keep + 127) / 255).min(255) as u8;
    }

    /// One row of `c`, the same as `over` pixel by pixel.
    fn span(&mut self, y: i32, x0: i32, x1: i32, c: Rgba, fade: f32) {
        let (x0, x1) = (x0.max(self.clip[0]), x1.min(self.clip[2]));
        let a = (fade.clamp(0.0, 1.0) * f32::from(c[3]) + 0.5) as u32;
        if y < self.clip[1] || y >= self.clip[3] || x1 <= x0 || a == 0 {
            return;
        }
        let row = &mut self.px[((y * self.w + x0) * 4) as usize..((y * self.w + x1) * 4) as usize];
        if a >= 255 {
            row.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[c[0], c[1], c[2], 255]));
            return;
        }
        let keep = 255 - a;
        let add = [0, 1, 2].map(|k| u32::from(c[k]) * a + 127);
        for p in row.chunks_exact_mut(4) {
            for k in 0..3 {
                p[k] = ((add[k] + u32::from(p[k]) * keep) / 255) as u8;
            }
            p[3] = (a + (u32::from(p[3]) * keep + 127) / 255).min(255) as u8;
        }
    }

    /// A filled rounded rectangle.
    pub fn round(&mut self, r: Rect, radius: f32, c: Rgba) {
        if r.w <= 0.0 || r.h <= 0.0 || c[3] == 0 || self.fade <= 0.0 {
            return;
        }
        let (x0, y0, x1, y1) = self.at(r);
        let (hw, hh) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let rad = (radius * self.scale).min(hw).min(hh);
        let (cx, cy) = (x0 + hw, y0 + hh);
        let fade = self.fade;
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(self.h) {
            let qy = (y as f32 + 0.5 - cy).abs() - (hh - rad);
            // The wholly covered middle in one go, the round ends by measure.
            let whole = crate::paint::covered(cx, hw - rad, qy, rad);
            if let Some((a, b)) = whole {
                self.span(y, a, b, c, fade);
            }
            let (left, right) = ((x0.floor() as i32).max(0), (x1.ceil() as i32).min(self.w));
            let (a, b) = whole.unwrap_or((right, right));
            for x in (left..a.min(right)).chain(b.max(left)..right) {
                let qx = (x as f32 + 0.5 - cx).abs() - (hw - rad);
                // Well inside both straight spans: no corner to measure.
                let d = if qx < -1.0 && qy < -1.0 {
                    -rad - 1.0
                } else {
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
                };
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.over(x, y, c, cover * fade);
                }
            }
        }
    }

    /// The soft shade around `r`, `blur` wide.
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, c: Rgba) {
        let (x0, y0, x1, y1) = self.at(r);
        let (b, rad) = (blur * self.scale, radius * self.scale);
        let (hw, hh) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let (cx, cy) = (x0 + hw, y0 + hh);
        for y in ((y0 - b) as i32).max(0)..((y1 + b) as i32 + 1).min(self.h) {
            let qy = (y as f32 + 0.5 - cy).abs() - (hh - rad);
            for x in ((x0 - b) as i32).max(0)..((x1 + b) as i32 + 1).min(self.w) {
                let qx = (x as f32 + 0.5 - cx).abs() - (hw - rad);
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                let t = (1.0 - d.max(0.0) / b).clamp(0.0, 1.0);
                self.over(x, y, c, t * t * t);
            }
        }
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgba) {
        self.round(Rect::new(cx - r, cy - r, r * 2.0, r * 2.0), r, c);
    }

    /// Round-capped strokes through `pts`, painted as one shape.
    pub fn stroke(&mut self, pts: &[(f32, f32)], width: f32, c: Rgba) {
        if pts.is_empty() {
            return;
        }
        let s = self.scale;
        let p: Vec<(f32, f32)> =
            pts.iter().map(|p| ((p.0 + self.origin.0) * s, (p.1 + self.origin.1) * s)).collect();
        let hw = (width * s / 2.0).max(0.6);
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &p {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let fade = self.fade;
        for y in ((y0 - hw - 1.0) as i32).max(0)..((y1 + hw + 2.0) as i32).min(self.h) {
            for x in ((x0 - hw - 1.0) as i32).max(0)..((x1 + hw + 2.0) as i32).min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut best = f32::MAX;
                for k in 0..p.len() {
                    let (a, b) = (p[k], p[(k + 1).min(p.len() - 1)]);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let l2 = dx * dx + dy * dy;
                    let t = if l2 > 0.0 { (((fx - a.0) * dx + (fy - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    best = best.min((fx - a.0 - t * dx).powi(2) + (fy - a.1 - t * dy).powi(2));
                }
                self.over(x, y, c, (hw + 0.5 - best.sqrt()).clamp(0.0, 1.0) * fade);
            }
        }
    }

    /// `text` from `x`, centred on `cy`.
    pub fn text(&mut self, f: &mut Fonts, x: f32, cy: f32, text: &str, bold: bool, size: f32, c: Rgba) {
        let s = self.scale;
        let atlas = f.atlas(bold, size, s);
        let mut pen = ((x + self.origin.0) * s).round() as i32;
        let base = ((cy + self.origin.1) * s + (atlas.ascent - atlas.descent) as f32 / 2.0).round() as i32;
        let fade = self.fade;
        for ch in text.chars() {
            let Some(g) = atlas.glyph(ch) else { continue };
            for gy in 0..g.height as i32 {
                for gx in 0..g.width as i32 {
                    let a = g.alpha[(gy * g.width as i32 + gx) as usize];
                    if a != 0 {
                        self.over(pen + g.left + gx, base - g.top + gy, c, f32::from(a) / 255.0 * fade);
                    }
                }
            }
            pen += g.advance;
        }
    }

    /// `icon` centred on (`cx`, `cy`).
    pub fn icon(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, c: Rgba) {
        let s = self.scale;
        let m = crate::vector::mask(icon, size * s, (1.8 * size / 24.0 * s).max(1.0));
        let (x, y) = (
            ((cx + self.origin.0 - size / 2.0) * s).round() as i32 + m.dx,
            ((cy + self.origin.1 - size / 2.0) * s).round() as i32 + m.dy,
        );
        for my in 0..m.h {
            for mx in 0..m.w {
                let a = m.cover[(my * m.w + mx) as usize];
                if a != 0 {
                    self.over(x + mx, y + my, c, f32::from(a) / 255.0 * self.fade);
                }
            }
        }
    }

    /// A straight-RGBA picture fitted whole inside `r`.
    pub fn picture(&mut self, r: Rect, radius: f32, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return;
        }
        let (x0, y0, x1, y1) = self.at(r);
        let k = ((x1 - x0) / w as f32).min((y1 - y0) / h as f32);
        if k <= 0.0 {
            return;
        }
        let (dw, dh) = (w as f32 * k, h as f32 * k);
        let (ox, oy) = ((x0 + x1 - dw) / 2.0, (y0 + y1 - dh) / 2.0);
        let rad = radius * self.scale;
        // Box-averaged when shrinking, so large sources do not shimmer.
        let n = (1.0 / k).ceil().clamp(1.0, 4.0) as i32;
        for y in (oy as i32).max(0)..((oy + dh) as i32).min(self.h) {
            for x in (ox as i32).max(0)..((ox + dw) as i32).min(self.w) {
                let (mut rgb, mut a) = ([0u32; 3], 0u32);
                for j in 0..n {
                    for i in 0..n {
                        let sx = ((x as f32 - ox + (i as f32 + 0.5) / n as f32) / k).clamp(0.0, w as f32 - 1.0) as usize;
                        let sy = ((y as f32 - oy + (j as f32 + 0.5) / n as f32) / k).clamp(0.0, h as f32 - 1.0) as usize;
                        let p = &rgba[(sy * w + sx) * 4..][..4];
                        for c in 0..3 {
                            rgb[c] += u32::from(p[c]) * u32::from(p[3]);
                        }
                        a += u32::from(p[3]);
                    }
                }
                // The corner's share of this pixel.
                let (cx, cy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
                let dx = (rad - cx).max(cx - (dw - rad)).max(0.0);
                let dy = (rad - cy).max(cy - (dh - rad)).max(0.0);
                let edge = (rad - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                if a > 0 && edge > 0.0 {
                    let c = [(rgb[0] / a) as u8, (rgb[1] / a) as u8, (rgb[2] / a) as u8, 255];
                    self.over(x, y, c, a as f32 / (n * n) as f32 / 255.0 * self.fade * edge);
                }
            }
        }
    }
}
