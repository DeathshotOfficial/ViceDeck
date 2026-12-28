// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Thin light on the picture, as an aircraft's glass shows it: lines at any
//! angle that move by less than a pixel, and letters drawn of strokes. All of
//! it is one command of the overlay, painted in one go: where two strokes
//! meet the brighter one is seen, never both, and the dark edge that keeps
//! them readable on sky and sand lies under all of them.

use std::cell::RefCell;
use std::collections::HashMap;

use super::tokens::Rgba;

pub type P = (f32, f32);

/// Layout units (a picture 1080 high), painted at whatever size that is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ink {
    points: Vec<P>,
    strokes: Vec<Stroke>,
    words: Vec<Word>,
    colours: Vec<[u8; 3]>,
    /// Every third line of the picture is dimmer, as on an old tube.
    pub tube: bool,
    /// Everything's share, 0 to 1.
    pub fade: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    from: u32,
    count: u32,
    width: f32,
    colour: u8,
    alpha: f32,
    /// A shape with no corner that points inwards, filled.
    filled: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Word {
    at: P,
    text: String,
    tall: f32,
    /// 0 begins at its place, 1 ends there.
    align: f32,
    colour: u8,
    alpha: f32,
    /// The way it runs, when that is not simply to the right.
    along: Option<P>,
}

/// How dark the edge is at the stroke itself, and how wide it is.
const EDGE: f32 = 0.56;
const HALO: f32 = 2.7;

impl Ink {
    pub fn new(fade: f32, tube: bool) -> Ink {
        Ink { fade: fade.clamp(0.0, 1.0), tube, ..Ink::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.fade <= 0.004 || (self.strokes.is_empty() && self.words.is_empty())
    }

    fn colour(&mut self, c: Rgba) -> u8 {
        let rgb = [c[0], c[1], c[2]];
        let i = self.colours.iter().position(|k| *k == rgb).unwrap_or_else(|| {
            self.colours.push(rgb);
            self.colours.len() - 1
        });
        i.min(255) as u8
    }

    fn add(&mut self, pts: impl IntoIterator<Item = P>, width: f32, c: Rgba, filled: bool) {
        let from = self.points.len();
        self.points.extend(pts);
        let count = self.points.len() - from;
        let fine = self.points[from..].iter().all(|p| p.0.is_finite() && p.1.is_finite() && p.0.abs() < 2e4 && p.1.abs() < 2e4);
        if count == 0 || !fine || c[3] == 0 {
            self.points.truncate(from);
            return;
        }
        let colour = self.colour(c);
        self.strokes.push(Stroke { from: from as u32, count: count as u32, width, colour, alpha: f32::from(c[3]) / 255.0, filled });
    }

    pub fn path(&mut self, pts: &[P], width: f32, c: Rgba) {
        self.add(pts.iter().copied(), width, c, false);
    }

    pub fn line(&mut self, a: P, b: P, width: f32, c: Rgba) {
        self.add([a, b], width, c, false);
    }

    /// Pieces of `on` with gaps of `off` between them.
    pub fn dashes(&mut self, a: P, b: P, on: f32, off: f32, width: f32, c: Rgba) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy);
        let n = ((long + off) / (on + off).max(1.0)).round().clamp(1.0, 60.0);
        // Whole pieces only, so both ends are drawn.
        let step = (long + off) / n;
        for i in 0..n as usize {
            let (s, e) = (i as f32 * step / long.max(0.01), (i as f32 * step + step - off) / long.max(0.01));
            self.line((a.0 + dx * s, a.1 + dy * s), (a.0 + dx * e, a.1 + dy * e), width, c);
        }
    }

    /// Part of a circle, from one angle to another, degrees, 0 to the right
    /// and on clockwise.
    pub fn arc(&mut self, mid: P, r: f32, from: f32, to: f32, width: f32, c: Rgba) {
        // No corner of it strays a tenth of a unit from the circle.
        let step = 2.0 * (1.0 - 0.1 / r.max(0.5)).clamp(-1.0, 1.0).acos().to_degrees();
        let n = ((to - from).abs() / step).ceil().clamp(1.0, 180.0) as usize;
        self.add((0..=n).map(|i| {
            let (s, k) = (from + (to - from) * i as f32 / n as f32).to_radians().sin_cos();
            (mid.0 + r * k, mid.1 + r * s)
        }), width, c, false);
    }

    pub fn circle(&mut self, mid: P, r: f32, width: f32, c: Rgba) {
        self.arc(mid, r, 0.0, 360.0, width, c);
    }

    pub fn fill(&mut self, pts: &[P], c: Rgba) {
        self.add(pts.iter().copied(), 0.0, c, true);
    }

    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Rgba) {
        let (a, b) = (x + w, y + h);
        let q = r * 0.3;
        self.path(&[
            (x + r, y), (a - r, y), (a - q, y + q), (a, y + r), (a, b - r), (a - q, b - q), (a - r, b),
            (x + r, b), (x + q, b - q), (x, b - r), (x, y + r), (x + q, y + q), (x + r, y),
        ], width, c);
    }

    /// `text`, its letters `tall` high, their middle at `at`. `align`: 0 it
    /// begins there, 0.5 it is centred, 1 it ends there.
    pub fn text(&mut self, at: P, text: &str, tall: f32, align: f32, c: Rgba) {
        self.word(at, text, tall, align, None, c);
    }

    /// The same, running along `along`.
    pub fn turned(&mut self, at: P, text: &str, tall: f32, align: f32, along: P, c: Rgba) {
        self.word(at, text, tall, align, Some(along), c);
    }

    fn word(&mut self, at: P, text: &str, tall: f32, align: f32, along: Option<P>, c: Rgba) {
        if c[3] != 0 && !text.is_empty() && at.0.abs() < 2e4 && at.1.abs() < 2e4 {
            let colour = self.colour(c);
            self.words.push(Word { at, text: text.into(), tall, align, colour, alpha: f32::from(c[3]) / 255.0, along });
        }
    }

    /// The box it is painted in, picture pixels.
    pub fn bounds(&self, scale: f32) -> Option<(i32, i32, i32, i32)> {
        if self.is_empty() {
            return None;
        }
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |x: f32, y: f32, by: f32| {
            b = [b[0].min(x - by), b[1].min(y - by), b[2].max(x + by), b[3].max(y + by)];
        };
        for s in &self.strokes {
            for p in &self.points[s.from as usize..][..s.count as usize] {
                grow(p.0 * scale, p.1 * scale, s.width * scale / 2.0 + HALO + 2.0);
            }
        }
        for w in &self.words {
            // Whichever way it runs.
            let long = wide(&w.text, w.tall) * scale;
            let (sx, sy) = w.along.unwrap_or((1.0, 0.0));
            for k in [-w.align, 1.0 - w.align] {
                grow(w.at.0 * scale + sx * long * k, w.at.1 * scale + sy * long * k, w.tall * scale + HALO + 2.0);
            }
        }
        Some((b[0].floor() as i32, b[1].floor() as i32, b[2].ceil() as i32, b[3].ceil() as i32))
    }

    /// Lays it over `px`, `w` by `h` premultiplied pixels whose corner is at
    /// `origin` on the picture. Says which parts of it that were: left, top,
    /// right, bottom.
    pub fn paint(&self, px: &mut [u8], w: i32, h: i32, origin: (i32, i32), scale: f32) -> Vec<[i32; 4]> {
        let mut painted = Vec::new();
        if self.is_empty() || w <= 0 || h <= 0 || px.len() < (w * h * 4) as usize {
            return painted;
        }
        let put = |p: &P| (p.0 * scale - origin.0 as f32, p.1 * scale - origin.1 as f32);
        let pts: Vec<P> = self.points.iter().map(put).collect();
        // Every stroke and word with the rows it can touch.
        let strokes: Vec<(&[P], &Stroke, Pen, (f32, f32))> = self.strokes.iter().map(|s| {
            let pts = &pts[s.from as usize..][..s.count as usize];
            let pen = Pen::new(s.width * scale, s.alpha * self.fade, s.colour);
            let (a, b) = pts.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.1), r.1.max(p.1)));
            (pts, s, pen, (a - pen.half - HALO - 1.0, b + pen.half + HALO + 1.0))
        }).collect();
        let words: Vec<(&Word, P, (f32, f32))> = self.words.iter().map(|w| {
            let at = put(&w.at);
            let far = w.tall * scale + HALO + 3.0 + w.along.map_or(0.0, |_| wide(&w.text, w.tall) * scale);
            (w, at, (at.1 - far, at.1 + far))
        }).collect();
        GLASS.with_borrow_mut(|g| {
            // From top to bottom, some rows at a time: the glass then stays
            // in the processor's own memory, and that is most of the speed.
            for top in (0..h).step_by(BAND) {
                g.begin(w, (h - top).min(BAND as i32), top);
                let here = |r: &(f32, f32)| r.1 >= top as f32 && r.0 <= (top + BAND as i32) as f32;
                let mut any = false;
                for (pts, s, pen, _) in strokes.iter().filter(|s| here(&s.3)) {
                    any = true;
                    if s.filled {
                        g.fill(pts, *pen);
                    } else {
                        g.path(pts, *pen);
                    }
                }
                for (word, at, _) in words.iter().filter(|w| here(&w.2)) {
                    any = true;
                    g.word(word, *at, scale, self.fade);
                }
                if any {
                    g.lay(px, &self.colours, self.tube.then_some(origin.1), &mut painted);
                }
            }
        });
        painted
    }
}

/// How wide `text` is, its letters `tall` high.
pub fn wide(text: &str, tall: f32) -> f32 {
    let u = tall / 6.0;
    let sum: f32 = text.chars().map(|c| step(c) * u).sum();
    // The room after the last letter is not part of it.
    (sum - ROOM * u).max(0.0)
}

/// From one letter to the next, and how much of that is empty.
const STEP: f32 = 5.8;
const ROOM: f32 = 1.8;

fn step(c: char) -> f32 {
    match c {
        '.' | ':' | '\u{b0}' => 3.2,
        ' ' => 3.6,
        '(' | ')' | '1' | 'I' => 5.0,
        _ => STEP,
    }
}

/// The letters: strokes through points on a grid of 5 by 7, each two digits,
/// how far right and how far down.
fn glyph(c: char) -> &'static str {
    match c {
        '0' | 'O' => "103041453616050110",
        '1' => "112026 1636",
        '2' => "01103041420646",
        '3' => "0110304142334445361605 1333",
        '4' => "300444 3036",
        '5' => "400003334445361605",
        '6' => "4130100105163645443303",
        '7' => "004016",
        '8' => "103041423313020110 1304051636454433",
        '9' => "0516364541301001021343",
        'A' => "0602204246 0444",
        'B' => "0030414233033344453606 0006",
        'C' => "4130100105163645",
        'D' => "00304145360600",
        'E' => "40000646 0333",
        'F' => "400006 0333",
        'G' => "41301001051636454323",
        'H' => "0006 4046 0343",
        'I' => "1030 2026 1636",
        'J' => "404536160504",
        'K' => "0006 400346",
        'L' => "000646",
        'M' => "0600234046",
        'N' => "06004640",
        'P' => "06003041423303",
        'Q' => "103041453616050110 2446",
        'R' => "06003041423303 2346",
        'S' => "413010010213334445361605",
        'T' => "0040 2026",
        'U' => "000516364540",
        'V' => "002640",
        'W' => "0016223640",
        'X' => "0046 4006",
        'Y' => "002340 2326",
        'Z' => "00400646",
        '.' => "05060605",
        ':' => "0202 0505",
        '-' => "0343",
        '+' => "0343 2125",
        '/' => "4006",
        '%' => "4006 0010110100 3545463635",
        '(' => "30212536",
        ')' => "10212516",
        '\u{b0}' => "0010110100",
        '\u{3b1}' => "42342616050312223446",
        _ => "",
    }
}

/// How thick the strokes of letters `tall` high are.
fn stem(tall: f32) -> f32 {
    (tall * 0.185).max(1.7)
}

/// A letter's strokes, each through its points on the grid.
fn strokes(c: char) -> impl Iterator<Item = impl Iterator<Item = (f32, f32)>> {
    glyph(c).split(' ').filter(|p| !p.is_empty()).map(|p| p.as_bytes().chunks_exact(2).map(|two| (f32::from(two[0] - b'0'), f32::from(two[1] - b'0'))))
}

/// What a stroke is drawn with, in pixels.
#[derive(Clone, Copy, Debug)]
struct Pen {
    half: f32,
    alpha: f32,
    colour: u8,
}

impl Pen {
    fn new(width: f32, alpha: f32, colour: u8) -> Pen {
        // Thinner than this a line breaks up into dots.
        Pen { half: (width / 2.0).max(0.55), alpha: alpha.clamp(0.0, 1.0) * 255.0, colour }
    }
}

/// A tile is this many pixels wide and high: only touched ones are laid over
/// the picture and wiped.
const TILE: (usize, usize) = (32, 16);
/// How many rows are drawn at a time: whole tiles.
const BAND: usize = 64;

/// The glass, or some rows of it: for every pixel how bright, which colour, how dark its edge.
/// Kept from picture to picture, always wiped at the end.
#[derive(Default)]
struct Glass {
    w: usize,
    h: usize,
    /// The picture's row its first one is.
    top: i32,
    px: Vec<i32>,
    tiles: Vec<bool>,
    across: usize,
    /// Upright letters by size, drawn once.
    letters: HashMap<(char, u32), Letter>,
}

/// A letter on a glass of its own: its size, and where its corner lies from
/// where the letter begins.
struct Letter {
    w: i32,
    h: i32,
    px: Vec<i32>,
}
/// Room around a letter for its dark edge.
const ROUND: i32 = HALO as i32 + 2;

thread_local! {
    static GLASS: RefCell<Glass> = RefCell::new(Glass::default());
}

impl Glass {
    fn begin(&mut self, w: i32, h: i32, top: i32) {
        (self.w, self.h, self.top) = (w as usize, h as usize, top);
        self.across = self.w.div_ceil(TILE.0);
        let (n, t) = (self.w * self.h, self.across * self.h.div_ceil(TILE.1));
        if self.px.len() < n {
            self.px.resize(n, 0);
        }
        self.tiles.clear();
        self.tiles.resize(t, false);
    }

    /// The pixels of row `y` from `l` to `r`, noted as touched.
    #[inline]
    fn row(&mut self, y: i32, l: i32, r: i32) -> &mut [i32] {
        let (y, l, r) = ((y - self.top) as usize, l as usize, r as usize);
        let first = y / TILE.1 * self.across;
        for t in &mut self.tiles[first + l / TILE.0..=first + (r - 1) / TILE.0] {
            *t = true;
        }
        &mut self.px[y * self.w + l..y * self.w + r]
    }

    fn path(&mut self, pts: &[P], pen: Pen) {
        if let [one] = pts {
            self.seg(*one, *one, pen);
        }
        for p in pts.windows(2) {
            self.seg(p[0], p[1], pen);
        }
    }

    /// One straight stroke with round ends.
    fn seg(&mut self, a: P, b: P, pen: Pen) {
        let reach = pen.half + HALO;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy);
        let (ux, uy) = if long > 1e-4 { (dx / long, dy / long) } else { (1.0, 0.0) };
        let y0 = ((a.1.min(b.1) - reach).floor() as i32).max(self.top);
        let y1 = ((a.1.max(b.1) + reach).ceil() as i32).min(self.top + self.h as i32);
        let (left, right) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
        // Straight down, every row between its ends is the same one.
        #[cfg(target_arch = "x86_64")]
        if ux.abs() < 1e-4 && long > 24.0 {
            let (l, r) = (left.max(0.0) as i32, (right.max(-1.0) as i32 + 1).min(self.w as i32));
            let (top, foot) = (a.1.min(b.1).ceil() as i32, a.1.max(b.1).floor() as i32);
            let wide = (r - l).max(0) as usize;
            if (1..=32).contains(&wide) && y1 > y0 {
                let mut one = [0i32; 32];
                fours(&mut one, l as f32 + 0.5 - a.0, long * uy / 2.0, (ux, uy), long, Pen { colour: 0, ..pen });
                for y in y0.max(top)..y1.min(foot) {
                    let row = self.row(y, l, r);
                    let done = stamp(row, &one[..wide], 256, pen.colour);
                    for (p, s) in row.iter_mut().zip(&one).skip(done) {
                        lit(p, s >> 16, s & 0xFF, pen.colour);
                    }
                }
                // Its two ends as any other stroke.
                for y in (y0..y1.min(top)).chain(y0.max(foot)..y1) {
                    let row = self.row(y, l, r);
                    for (i, p) in row.iter_mut().enumerate() {
                        let (px, py) = (l as f32 + i as i32 as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                        let along = least(most(px * ux + py * uy, 0.0), long);
                        let (ex, ey) = (px - along * ux, py - along * uy);
                        dab(p, (ex * ex + ey * ey).sqrt() - pen.half, pen);
                    }
                }
                return;
            }
        }
        for y in y0..y1 {
            let py = y as f32 + 0.5 - a.1;
            // Where the band along the line crosses this row.
            let (mut l, mut r) = (left, right);
            if uy.abs() > 0.02 {
                let (mid, by) = (a.0 + py * ux / uy, reach / uy.abs());
                (l, r) = (l.max(mid - by), r.min(mid + by));
            }
            // Cut off, not rounded: that would be a call for every row.
            let (l, r) = (l.max(0.0) as i32, (r.max(-1.0) as i32 + 1).min(self.w as i32));
            if r <= l {
                continue;
            }
            // Whole fours: nothing happens to a pixel that is too far away.
            let r = (l + (r - l + 3 & !3)).min(self.w as i32);
            let from = l as f32 + 0.5 - a.0;
            let one = |px: f32, p: &mut i32| {
                let along = least(most(px * ux + py * uy, 0.0), long);
                let (ex, ey) = (px - along * ux, py - along * uy);
                dab(p, (ex * ex + ey * ey).sqrt() - pen.half, pen);
            };
            let row = self.row(y, l, r);
            #[cfg(target_arch = "x86_64")]
            let done = fours(row, from, py, (ux, uy), long, pen);
            #[cfg(not(target_arch = "x86_64"))]
            let done = 0;
            for (i, p) in row.iter_mut().enumerate().skip(done) {
                one(from + i as i32 as f32, p);
            }
        }
    }

    /// A shape filled, its corners given in turn, either way round.
    fn fill(&mut self, pts: &[P], pen: Pen) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        let area: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
        let way = if area < 0.0 { -1.0 } else { 1.0 };
        let (mut b, mut sides) = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], Vec::with_capacity(n));
        for i in 0..n {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let long = dx.hypot(dy);
            if long > 1e-3 {
                // How far outside this side.
                sides.push((dy / long * way, -dx / long * way, p));
            }
        }
        let (l, r) = (((b[0] - HALO).floor() as i32).max(0), ((b[2] + HALO).ceil() as i32).min(self.w as i32));
        if r <= l {
            return;
        }
        for y in ((b[1] - HALO).floor() as i32).max(self.top)..((b[3] + HALO).ceil() as i32).min(self.top + self.h as i32) {
            for (i, p) in self.row(y, l, r).iter_mut().enumerate() {
                let (px, py) = ((l + i as i32) as f32 + 0.5, y as f32 + 0.5);
                let off = sides.iter().map(|(nx, ny, s)| (px - s.0) * nx + (py - s.1) * ny).fold(f32::MIN, f32::max);
                dab(p, off, pen);
            }
        }
    }

    fn word(&mut self, w: &Word, at: P, scale: f32, fade: f32) {
        let tall = (w.tall * scale).round().max(5.0);
        let u = tall / 6.0;
        let long = wide(&w.text, tall);
        let mut on = -long * w.align;
        let Some((sx, sy)) = w.along else {
            // Upright letters stand on whole pixels: every 8 looks like every
            // other 8, and their stems are sharp.
            let (mut x, y) = ((at.0 + on).round() as i32, (at.1 - tall / 2.0).round() as i32);
            for c in w.text.chars() {
                self.letter(c, tall, x, y, w.colour, w.alpha * fade);
                x += (step(c) * u).round() as i32;
            }
            return;
        };
        let pen = Pen::new(stem(tall), w.alpha * fade, w.colour);
        for c in w.text.chars() {
            for part in strokes(c) {
                let pts: Vec<P> = part
                    .map(|(gx, gy)| {
                        let (x, y) = (on + gx * u, gy * u - tall / 2.0);
                        (at.0 + sx * x - sy * y, at.1 + sy * x + sx * y)
                    })
                    .collect();
                self.path(&pts, pen);
            }
            on += step(c) * u;
        }
    }

    /// One upright letter, its upper left corner at (`x`, `y`).
    fn letter(&mut self, c: char, tall: f32, x: i32, y: i32, colour: u8, alpha: f32) {
        if self.letters.len() > 600 {
            self.letters.clear();
        }
        let key = (c, tall as u32);
        let mut letters = std::mem::take(&mut self.letters);
        let l = letters.entry(key).or_insert_with(|| {
            let u = tall / 6.0;
            let (w, h) = ((4.0 * u).ceil() as i32 + 1 + 2 * ROUND, tall as i32 + 1 + 2 * ROUND);
            let mut own = Glass::default();
            own.begin(w, h, 0);
            for part in strokes(c) {
                let pts: Vec<P> = part.map(|(gx, gy)| ((gx * u).round() + 0.5 + ROUND as f32, (gy * u).round() + 0.5 + ROUND as f32)).collect();
                own.path(&pts, Pen::new(stem(tall), 1.0, 0));
            }
            Letter { w, h, px: own.px }
        });
        let (x, y) = (x - ROUND, y - ROUND);
        let (from, to) = (x.max(0), (x + l.w).min(self.w as i32));
        let share = (alpha.clamp(0.0, 1.0) * 256.0) as i32;
        if to > from {
            for row in y.max(self.top)..(y + l.h).min(self.top + self.h as i32) {
                let source = &l.px[((row - y) * l.w + from - x) as usize..][..(to - from) as usize];
                let row = self.row(row, from, to);
                #[cfg(target_arch = "x86_64")]
                let done = stamp(row, source, share, colour);
                #[cfg(not(target_arch = "x86_64"))]
                let done = 0;
                for (p, s) in row.iter_mut().zip(source).skip(done) {
                    lit(p, (s >> 16) * share >> 8, (s & 0xFF) * share >> 8, colour);
                }
            }
        }
        self.letters = letters;
    }

    /// Over the picture with it, and the glass is clean again.
    fn lay(&mut self, out: &mut [u8], colours: &[[u8; 3]], tube: Option<i32>, painted: &mut Vec<[i32; 4]>) {
        let mut paint = [u32::MAX; 256];
        for (to, c) in paint.iter_mut().zip(colours) {
            *to = u32::from_le_bytes([c[0], c[1], c[2], 255]);
        }
        let colours = paint;
        let touched: Vec<(usize, usize)> = self.tiles.iter().enumerate().filter(|(_, t)| **t).map(|(t, _)| (t % self.across * TILE.0, t / self.across * TILE.1)).collect();
        for (tx, ty) in touched {
            let end = (tx + TILE.0).min(self.w);
            painted.push([tx as i32, ty as i32 + self.top, end as i32, (ty + TILE.1).min(self.h) as i32 + self.top]);
            for y in ty..(ty + TILE.1).min(self.h) {
                let row = &mut self.px[y * self.w + tx..y * self.w + end];
                let y = y + self.top as usize;
                let dim = tube.is_some_and(|top| (y as i32 + top).rem_euclid(3) == 0);
                let out = &mut out[(y * self.w + tx) * 4..(y * self.w + end) * 4];
                let bright = if dim { 200 } else { 256 };
                #[cfg(target_arch = "x86_64")]
                let done = over(row, out, &colours, bright);
                #[cfg(not(target_arch = "x86_64"))]
                let done = 0;
                for (v, d) in row.iter_mut().zip(out.chunks_exact_mut(4)).skip(done) {
                    let was = std::mem::take(v) as u32;
                    if was != 0 {
                        let new = over_one(u32::from_le_bytes([d[0], d[1], d[2], d[3]]), was, colours[(was >> 8 & 0xFF) as usize], bright);
                        d.copy_from_slice(&new.to_le_bytes());
                    }
                }
            }
        }
    }
}

// Without a thought for what is no number: one step of the processor each.
#[inline(always)]
fn least(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
#[inline(always)]
fn most(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// One pixel `off` from the stroke's rim: the brighter light stays, and so
/// does the darker edge. Light, colour, dark: a byte each.
#[inline(always)]
fn dab(p: &mut i32, off: f32, pen: Pen) {
    let q = 1.0 - least(most(off, 0.0), HALO) * (1.0 / HALO);
    let light = least(most(0.5 - off, 0.0), 1.0) * pen.alpha;
    // SAFETY: both are between 0 and 255, and numbers: whatever is none was
    // left out when it was drawn.
    let (dark, light): (i32, i32) = unsafe { ((q * q * (EDGE * pen.alpha)).to_int_unchecked(), light.to_int_unchecked()) };
    lit(p, light, dark, pen.colour);
}

#[inline(always)]
fn lit(p: &mut i32, light: i32, dark: i32, colour: u8) {
    let (top, was, edge) = (light << 16, *p & 0xFF_0000, *p & 0xFF);
    let brighter = if (light > 0) & (top >= was) { top | i32::from(colour) << 8 } else { *p & 0xFF_FF00 };
    *p = brighter | if dark > edge { dark } else { edge };
}

/// A pixel of glass over one of the picture: the dark edge first, the light
/// over it. `bright` is how much of the light there is, of 256. Two bytes at a
/// time: red with blue, green with how solid it is.
fn over_one(old: u32, glass: u32, colour: u32, bright: u32) -> u32 {
    let a = (glass >> 16) * bright >> 8;
    let keep = by(255 - (glass & 0xFF), 255 - a);
    let rb = by(colour & 0xFF_00FF, a) + by(old & 0xFF_00FF, keep);
    let ga = by(colour >> 8 & 0xFF_00FF, a) + by(old >> 8 & 0xFF_00FF, keep) + ((255 - keep - a) << 16);
    rb | ga << 8
}

/// The same along a row, four pixels at a time, and the glass wiped: how many
/// were done.
#[cfg(target_arch = "x86_64")]
fn over(glass: &mut [i32], out: &mut [u8], colours: &[u32; 256], bright: u32) -> usize {
    use std::arch::x86_64::*;
    let n = glass.len().min(out.len() / 4) / 4 * 4;
    // SAFETY: every processor of this kind has these; only whole fours inside
    // both rows are read and written.
    unsafe {
        let (none, full, half, bright) = (_mm_setzero_si128(), _mm_set1_epi32(255), _mm_set1_epi16(128), _mm_set1_epi32(bright as i32));
        // Each number of `x` times the one of `k` over 255, sixteen bits each.
        let by = |x: __m128i, k: __m128i| {
            let t = _mm_add_epi16(_mm_mullo_epi16(x, k), half);
            _mm_srli_epi16::<8>(_mm_add_epi16(t, _mm_srli_epi16::<8>(t)))
        };
        for i in (0..n).step_by(4) {
            let (from, to) = (glass.as_mut_ptr().add(i).cast::<__m128i>(), out.as_mut_ptr().add(i * 4).cast::<__m128i>());
            let new = _mm_loadu_si128(from);
            // Most of a tile is empty.
            if _mm_movemask_epi8(_mm_cmpeq_epi32(new, none)) == 0xFFFF {
                continue;
            }
            _mm_storeu_si128(from, none);
            let old = _mm_loadu_si128(to);
            let (light, dark) = (_mm_srli_epi32::<16>(new), _mm_and_si128(new, full));
            // Much of the rest is only dark edge over nothing.
            if _mm_movemask_epi8(_mm_cmpeq_epi32(_mm_or_si128(old, light), none)) == 0xFFFF {
                _mm_storeu_si128(to, _mm_slli_epi32::<24>(dark));
                continue;
            }
            let mut which = [0u32; 4];
            _mm_storeu_si128(which.as_mut_ptr().cast(), new);
            let [c0, c1, c2, c3] = which.map(|v| colours[(v >> 8 & 0xFF) as usize] as i32);
            let colour = _mm_set_epi32(c3, c2, c1, c0);
            let a = _mm_srli_epi32::<8>(_mm_mullo_epi16(light, bright));
            let keep = _mm_and_si128(by(_mm_sub_epi32(full, dark), _mm_sub_epi32(full, a)), full);
            // One number for all four bytes of its pixel.
            let twice = |v: __m128i| _mm_or_si128(v, _mm_slli_epi32::<16>(v));
            let (aa, kk) = (twice(a), twice(keep));
            let first = _mm_add_epi16(by(_mm_unpacklo_epi8(colour, none), _mm_unpacklo_epi32(aa, aa)), by(_mm_unpacklo_epi8(old, none), _mm_unpacklo_epi32(kk, kk)));
            let second = _mm_add_epi16(by(_mm_unpackhi_epi8(colour, none), _mm_unpackhi_epi32(aa, aa)), by(_mm_unpackhi_epi8(old, none), _mm_unpackhi_epi32(kk, kk)));
            let solid = _mm_slli_epi32::<24>(_mm_sub_epi32(_mm_sub_epi32(full, keep), a));
            _mm_storeu_si128(to, _mm_add_epi8(_mm_packus_epi16(first, second), solid));
        }
    }
    n
}

/// `dab` along a row of a straight stroke, four pixels at a time: how many
/// were done. `from` and `y` say how far the first one is from the stroke's
/// beginning, `to` which way that runs, `long` how far.
#[cfg(target_arch = "x86_64")]
fn fours(row: &mut [i32], from: f32, y: f32, to: (f32, f32), long: f32, pen: Pen) -> usize {
    use std::arch::x86_64::*;
    let n = row.len() / 4 * 4;
    // SAFETY: every processor of this kind has these; only whole fours inside
    // the row are read and written.
    unsafe {
        let all = |v: f32| _mm_set1_ps(v);
        let (zero, one, half, rim) = (all(0.0), all(1.0), all(0.5), all(pen.half));
        let (ux, uy, py) = (all(to.0), all(to.1), all(y));
        let (start, end) = (all(y * to.1), all(long));
        let (halo, share) = (all(HALO), all(1.0 / HALO));
        let (light_of, dark_of) = (all(pen.alpha), all(EDGE * pen.alpha));
        let colour = _mm_set1_epi32(i32::from(pen.colour) << 8);
        let step = _mm_set_ps(3.0, 2.0, 1.0, 0.0);
        for i in (0..n).step_by(4) {
            let px = _mm_add_ps(all(from + i as f32), step);
            let along = _mm_min_ps(_mm_max_ps(_mm_add_ps(_mm_mul_ps(px, ux), start), zero), end);
            let (ex, ey) = (_mm_sub_ps(px, _mm_mul_ps(along, ux)), _mm_sub_ps(py, _mm_mul_ps(along, uy)));
            let off = _mm_sub_ps(_mm_sqrt_ps(_mm_add_ps(_mm_mul_ps(ex, ex), _mm_mul_ps(ey, ey))), rim);
            let q = _mm_sub_ps(one, _mm_mul_ps(_mm_min_ps(_mm_max_ps(off, zero), halo), share));
            let light = _mm_cvttps_epi32(_mm_mul_ps(_mm_min_ps(_mm_max_ps(_mm_sub_ps(half, off), zero), one), light_of));
            let dark = _mm_cvttps_epi32(_mm_mul_ps(_mm_mul_ps(q, q), dark_of));
            let at = row.as_mut_ptr().add(i).cast::<__m128i>();
            _mm_storeu_si128(at, lit4(_mm_loadu_si128(at), light, dark, colour));
        }
    }
    n
}

/// `lit` for four pixels; `colour` where it stands in a pixel.
///
/// # Safety
/// None is needed: every processor of this kind has these.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn lit4(was: std::arch::x86_64::__m128i, light: std::arch::x86_64::__m128i, dark: std::arch::x86_64::__m128i, colour: std::arch::x86_64::__m128i) -> std::arch::x86_64::__m128i {
    use std::arch::x86_64::*;
    // SAFETY: as said above.
    unsafe {
        let top = _mm_slli_epi32::<16>(light);
        let less = _mm_cmpgt_epi32(_mm_and_si128(was, _mm_set1_epi32(0xFF_0000)), top);
        let brighter = _mm_andnot_si128(less, _mm_cmpgt_epi32(light, _mm_setzero_si128()));
        let light = _mm_or_si128(_mm_and_si128(brighter, _mm_or_si128(top, colour)), _mm_andnot_si128(brighter, _mm_and_si128(was, _mm_set1_epi32(0xFF_FF00))));
        _mm_or_si128(light, _mm_max_epi16(dark, _mm_and_si128(was, _mm_set1_epi32(0xFF))))
    }
}

/// A row of a letter onto the glass, four pixels at a time: how many were
/// done. `share` is how much of it there is, of 256.
#[cfg(target_arch = "x86_64")]
fn stamp(row: &mut [i32], letter: &[i32], share: i32, colour: u8) -> usize {
    use std::arch::x86_64::*;
    let n = row.len().min(letter.len()) / 4 * 4;
    // SAFETY: every processor of this kind has these; only whole fours inside
    // both rows are read and written.
    unsafe {
        let (share, colour) = (_mm_set1_epi32(share), _mm_set1_epi32(i32::from(colour) << 8));
        for i in (0..n).step_by(4) {
            let (at, s) = (row.as_mut_ptr().add(i).cast::<__m128i>(), _mm_loadu_si128(letter.as_ptr().add(i).cast()));
            let part = |v: __m128i| _mm_srli_epi32::<8>(_mm_mullo_epi16(v, share));
            let (light, dark) = (part(_mm_srli_epi32::<16>(s)), part(_mm_and_si128(s, _mm_set1_epi32(0xFF))));
            _mm_storeu_si128(at, lit4(_mm_loadu_si128(at), light, dark, colour));
        }
    }
    n
}

/// Two bytes, 16 bits apart, each times `k` of 255, rounded.
fn by(two: u32, k: u32) -> u32 {
    let t = two * k + 0x80_0080;
    (t + (t >> 8 & 0xFF_00FF)) >> 8 & 0xFF_00FF
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Rgba = [66, 245, 200, 255];

    fn painted(ink: &Ink, w: i32, h: i32) -> Vec<u8> {
        let mut px = vec![0; (w * h * 4) as usize];
        ink.paint(&mut px, w, h, (0, 0), 1.0);
        px
    }

    fn at(px: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        px[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn every_letter_is_on_the_grid() {
        for c in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ.:-+/%()\u{b0}\u{3b1}".chars() {
            let g = glyph(c);
            assert!(!g.is_empty(), "{c}");
            for part in g.split(' ') {
                assert!(part.len() % 2 == 0 && part.len() >= 4, "{c}: {part}");
                for two in part.as_bytes().chunks(2) {
                    assert!((b'0'..=b'4').contains(&two[0]) && (b'0'..=b'6').contains(&two[1]), "{c}: {part}");
                }
            }
        }
        assert!(wide("100", 12.0) > wide("99", 12.0) && wide("", 12.0) == 0.0);
    }

    #[test]
    fn a_line_is_where_it_is_said_to_be() {
        let mut ink = Ink::new(1.0, false);
        ink.line((10.0, 20.5), (50.0, 20.5), 2.0, GREEN);
        let px = painted(&ink, 64, 40);
        assert_eq!(at(&px, 64, 30, 20), [66, 245, 200, 255]);
        // Dark beside it, and nothing further off.
        let edge = at(&px, 64, 30, 22);
        assert!(edge[1] < 40 && edge[3] > 40, "{edge:?}");
        assert_eq!(at(&px, 64, 30, 27), [0; 4]);
        assert_eq!(at(&px, 64, 60, 20), [0; 4]);
        // Half a pixel lower it is spread over two rows: no jump.
        let mut ink = Ink::new(1.0, false);
        ink.line((10.0, 21.0), (50.0, 21.0), 2.0, GREEN);
        let px = painted(&ink, 64, 40);
        assert_eq!(at(&px, 64, 30, 20)[1], at(&px, 64, 30, 21)[1]);
    }

    /// Light that lets the game through does not get brighter where its
    /// pieces meet or cross.
    #[test]
    fn strokes_do_not_add_up() {
        let soft = [66, 245, 200, 107];
        let mut ink = Ink::new(1.0, false);
        ink.arc((40.0, 40.0), 25.0, 0.0, 360.0, 3.0, soft);
        ink.line((10.0, 40.5), (70.0, 40.5), 3.0, soft);
        ink.line((40.5, 10.0), (40.5, 70.0), 3.0, soft);
        let px = painted(&ink, 80, 80);
        assert!(px.chunks(4).all(|p| p[1] <= 104), "{:?}", px.chunks(4).map(|p| p[1]).max());
        assert_eq!(at(&px, 80, 40, 40), at(&px, 80, 30, 40));
    }

    /// Straight down goes a shorter way, to the same picture.
    #[test]
    fn straight_down_is_no_different() {
        for (x, y0, y1, width) in [(30.0, 8.0, 150.3, 2.2), (31.37, 150.0, -20.5, 5.5), (62.9, 3.2, 40.0, 1.0), (0.4, 60.0, 99.0, 3.0)] {
            let draw = |lean: f32| {
                let mut ink = Ink::new(1.0, false);
                ink.line((5.0, 70.0), (60.0, 90.0), 2.0, [255, 0, 0, 255]);
                ink.line((x, y0), (x + lean, y1), width, GREEN);
                painted(&ink, 64, 160)
            };
            // So little aslant that nobody could see it, but the long way.
            let (short, long) = (draw(0.0), draw(0.02));
            let most = short.iter().zip(&long).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(most <= 6, "{x}: {most}");
        }
    }

    /// Four at a time comes to the same as one by one.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn four_at_a_time_is_the_same() {
        for (k, (ux, uy)) in [(1.0f32, 0.0f32), (0.0, 1.0), (0.6, -0.8), (-0.28, 0.96)].into_iter().enumerate() {
            let pen = Pen { half: 0.6 + k as f32, alpha: 255.0 - 60.0 * k as f32, colour: k as u8 };
            for y in -6..=6 {
                let y = y as f32 * 0.7;
                let old: Vec<i32> = (0..40).map(|i| if i % 3 == 0 { (i * 6) << 16 | 7 << 8 | i } else { 0 }).collect();
                let mut row = old.clone();
                assert_eq!(fours(&mut row, -9.3, y, (ux, uy), 14.0, pen), 40);
                for (i, (is, was)) in row.iter().zip(&old).enumerate() {
                    let px = -9.3 + i as f32;
                    let along = (px * ux + y * uy).clamp(0.0, 14.0);
                    let mut p = *was;
                    dab(&mut p, (px - along * ux).hypot(y - along * uy) - pen.half, pen);
                    // The last digit of a square root may differ.
                    for shift in [16, 0] {
                        assert!(((is >> shift & 0xFF) - (p >> shift & 0xFF)).abs() <= 1, "{is:x} {p:x}");
                    }
                    if is >> 16 != 0 && (is >> 16 & 0xFF) > (was >> 16) + 1 {
                        assert_eq!(is >> 8 & 0xFF, k as i32);
                    }
                }
            }
        }
    }

    /// Laid four at a time it comes to the same as one by one, whatever lies
    /// below, and the glass is wiped.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn laying_four_at_a_time_is_the_same() {
        let mut n = 7u32;
        let mut any = move || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            n >> 9
        };
        let colours: [u32; 256] = std::array::from_fn(|_| any() | 0xFF00_0000);
        for round in 0..3000u32 {
            let bright = if round % 2 == 0 { 256 } else { 170 };
            // Now and then nothing on the glass, no light, or nothing below.
            let glass: Vec<i32> = (0..8).map(|i| match (round + i) % 5 { 0 => 0, 1 => any() & 0x9F, _ => (any() & 0xFF) << 16 | (any() & 0xFF) << 8 | any() & 0x9F }.cast_signed()).collect();
            // Premultiplied: no colour is more than how solid it is.
            let old: Vec<u32> = (0..8).map(|_| {
                let a = if round % 3 == 0 { 0 } else { any() & 0xFF };
                a << 24 | by(any() & 0xFF_00FF, a) | by(any() & 0xFF, a) << 8
            }).collect();
            let (mut row, mut out) = (glass.clone(), old.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
            assert_eq!(over(&mut row, &mut out, &colours, bright), 8);
            assert_eq!(row, [0; 8]);
            for (i, d) in out.chunks(4).enumerate() {
                let g = glass[i] as u32;
                let one = over_one(old[i], g, colours[(g >> 8 & 0xFF) as usize], bright);
                assert_eq!(u32::from_le_bytes(d.try_into().unwrap()), one, "{:x} {g:x}", old[i]);
                assert!(d[..3].iter().all(|c| *c <= d[3].saturating_add(1)), "{d:?}");
            }
        }
    }

    /// The glass is wiped, whatever was drawn at whatever size before.
    #[test]
    fn nothing_is_left_from_the_picture_before() {
        let mut ink = Ink::new(1.0, true);
        ink.line((3.0, 3.0), (300.0, 190.0), 5.0, GREEN);
        ink.fill(&[(100.0, 20.0), (140.0, 20.0), (120.0, 50.0)], GREEN);
        ink.text((150.0, 100.0), "PULL UP 88", 14.0, 0.5, GREEN);
        ink.turned((150.0, 60.0), "10", 14.0, 1.0, (0.6, 0.8), GREEN);
        for (w, h) in [(320, 200), (77, 33), (400, 210)] {
            assert!(painted(&ink, w, h).iter().any(|v| *v != 0));
        }
        let mut one = Ink::new(1.0, false);
        one.line((1.0, 1.0), (2.0, 1.0), 1.0, GREEN);
        let px = painted(&one, 320, 200);
        assert!(px.chunks(4).enumerate().all(|(i, p)| p == [0; 4] || (i % 320 < 9 && i / 320 < 9)));
    }

    #[test]
    fn it_all_lies_in_its_bounds() {
        let mut ink = Ink::new(1.0, false);
        ink.line((40.0, 30.0), (90.0, 70.0), 3.0, GREEN);
        ink.text((60.0, 50.0), "SPEED 420", 12.0, 1.0, GREEN);
        ink.turned((120.0, 90.0), "20", 12.0, 0.0, (0.0, 1.0), GREEN);
        for scale in [0.6667, 1.0, 2.0] {
            let b = ink.bounds(scale).unwrap();
            let (w, h) = (b.2 + 60, b.3 + 60);
            let mut px = vec![0; (w * h * 4) as usize];
            ink.paint(&mut px, w, h, (0, 0), scale);
            for (i, _) in px.chunks(4).enumerate().filter(|(_, p)| p[3] != 0) {
                let (x, y) = (i as i32 % w, i as i32 / w);
                assert!((b.0..b.2).contains(&x) && (b.1..b.3).contains(&y), "{scale}: {x} {y} {b:?}");
            }
        }
        assert_eq!(Ink::new(0.0, false).bounds(1.0), None);
    }

    /// Off the picture, no size at all, or no number: drawn as far as it can
    /// be, and never a crash.
    #[test]
    fn odd_places_do_no_harm() {
        let mut ink = Ink::new(1.0, false);
        ink.line((-500.0, -90.0), (900.0, 500.0), 2.0, GREEN);
        ink.line((f32::NAN, 0.0), (5.0, 5.0), 2.0, GREEN);
        ink.line((5.0, 5.0), (5.0, 5.0), 2.0, GREEN);
        ink.dashes((5.0, 5.0), (5.0, 5.0), 4.0, 4.0, 2.0, GREEN);
        ink.arc((5.0, 5.0), 0.0, 0.0, 90.0, 2.0, GREEN);
        ink.fill(&[(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)], GREEN);
        ink.fill(&[(-90.0, -90.0), (900.0, -90.0), (0.0, 900.0)], GREEN);
        ink.text((-20.0, 300.0), "OFF", 12.0, 0.0, GREEN);
        ink.text((30.0, 30.0), "\u{e9}?~", 12.0, 0.0, GREEN);
        for s in [1, 7, 64] {
            let _ = painted(&ink, s, s);
        }
    }
}
