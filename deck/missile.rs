// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Missiles that follow a plane or helicopter: the half that knows no game.
//! How one flies, what it is locked on to, and how both are drawn.

use super::canvas::Rect;
use super::tokens::{self as t, Rgba, alpha};
use crate::overlay::{Cmd, SpriteData};
use std::sync::{Arc, OnceLock};

pub type V = [f32; 3];

/// The keys that can fire one: none of them does anything in the air. (V
/// changes the camera everywhere, Y and Z belong to the emotes.)
pub const KEYS: [&str; 4] = ["T", "B", "N", "H"];
pub const KEY_CODES: [u8; 4] = *b"TBNH";
/// The controller's, by GameInput's bits. In the air the left stick's click is
/// the landing gear, the d-pad's left the radio, Square and Circle turn the
/// nose, R1 is the gun and L1 the weapon wheel: these two are left.
pub const BUTTONS: [&str; 3] = ["Cross / A", "D-pad right", "None"];
pub const BUTTON_BITS: [u32; 3] = [0x04, 0x200, 0];

/// A press is a button going down: `was` remembers how it was at the last look.
pub fn pressed(was: &mut bool, down: bool) -> bool {
    down && !std::mem::replace(was, down) || {
        *was = down;
        false
    }
}

/// How far away and how far from the middle of the view a target may be.
pub const REACH: f32 = 2500.0;
pub const CONE: f32 = 18.0;
/// How long it has to stay there until it is locked, seconds.
pub const LOCK: f32 = 0.7;
/// Metres a second at most, and how fast that is reached.
const TOP: f32 = 520.0;
const PUSH: f32 = 260.0;
/// How quickly it turns, radians a second.
const BEND: f32 = 2.6;
/// It goes off this close to its target, metres.
const FUSE: f32 = 14.0;
const LIFE: f32 = 14.0;
/// How long its motor burns and smokes, seconds.
const BURNS: f32 = 6.0;
/// How many burn at once, the newest: each costs the game's picture something.
pub const BURNING: usize = 3;

/// How the game's own smoke is laid behind a missile. The game makes a puff or
/// two for every metre: thousands a second behind one this fast, more than it
/// has room for, and then none at all. So fewer, and each of them bigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoke {
    /// How big a puff is beside the aircraft, next to the game's own, how many
    /// metres off it is that much bigger again by one, and the most.
    near: f32,
    grows: f32,
    most: f32,
    /// How fast its time runs: the slower, the longer it hangs there.
    pub time: f32,
    /// How many of the game's puffs are made, 1 for all.
    pub puffs: f32,
}

impl Smoke {
    pub const USUAL: Smoke = Smoke { near: 3.4, grows: 110.0, most: 8.0, time: 0.5, puffs: 0.3 };

    /// `near grows most time puffs`, the first line that is no remark; nothing
    /// that is out of all bounds.
    pub fn read(text: &str) -> Option<Smoke> {
        let line = text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).find(|l| !l.is_empty())?;
        let n: Vec<f32> = line.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
        let &[near, grows, most, time, puffs] = n.as_slice() else { return None };
        let fits = (0.2..=20.0).contains(&near) && (10.0..=1e5).contains(&grows) && (near..=20.0).contains(&most);
        (fits && (0.1..=2.0).contains(&time) && (0.02..=1.0).contains(&puffs)).then_some(Smoke { near, grows, most, time, puffs })
    }

    /// How big, so many metres from where the missile left.
    pub fn size(&self, metres: f32) -> f32 {
        (self.near + metres / self.grows).min(self.most)
    }
}

/// How far beside, ahead of and below an aircraft's middle its missiles leave
/// it, metres.
pub const LEAVES: V = [2.2, 6.0, 1.0];
/// The Apache's racks, under its short wings.
pub const RACKS: V = [1.68, 1.9, 0.45];

/// Where the next one leaves an aircraft at `at` that lies along `right`,
/// `ahead` and `up`: from its two sides in turn.
pub fn leaves(at: V, [right, ahead, up]: [V; 3], [side, far, below]: V, left: bool) -> V {
    let side = if left { -side } else { side };
    std::array::from_fn(|i| at[i] + right[i] * side + ahead[i] * far - up[i] * below)
}
/// Puffs at most, and metres from one to the next.
const TRAIL: usize = 90;
const APART: f32 = 6.0;

pub fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn long(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn along(a: V, d: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + d[i] * k)
}
fn unit(a: V) -> V {
    let l = long(a).max(1e-6);
    a.map(|c| c / l)
}

#[derive(Clone, Debug)]
pub struct Missile {
    pub at: V,
    /// Where it left.
    from: V,
    /// How far it went in the last step, metres.
    pub went: f32,
    pub ahead: V,
    pub speed: f32,
    pub age: f32,
    /// The smoke it left: where, when, and a number for each puff. The oldest
    /// first.
    pub smoke: Vec<(V, f32, f32)>,
    /// How far it flew since the last puff.
    since: f32,
    /// The game itself shows its fire and smoke: none is drawn here.
    pub lit: bool,
    /// It is gone, and only its smoke still hangs there.
    pub over: bool,
    /// A rocket from a pod: smaller, and it follows nobody.
    pub small: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    On,
    /// It reached its target.
    Hit,
    /// It burnt out.
    Spent,
}

impl Missile {
    pub fn new(at: V, ahead: V, speed: f32) -> Missile {
        Missile { at, from: at, went: 0.0, ahead: unit(ahead), speed: speed.clamp(0.0, 400.0) + 40.0, age: 0.0, smoke: Vec::new(), since: 0.0, lit: false, over: false, small: false }
    }

    /// An unguided one: its motor burns for a moment, and it goes on.
    pub fn rocket(at: V, ahead: V, speed: f32) -> Missile {
        let m = Missile::new(at, ahead, speed);
        Missile { small: true, age: BURNS - 1.4, speed: m.speed + 120.0, ..m }
    }

    /// `dt` seconds on; `target` is where that is now and how it moves. In
    /// short steps, so that it neither jumps over anything nor turns in one.
    pub fn fly(&mut self, dt: f32, target: Option<(V, V)>) -> Flight {
        if self.over {
            self.age += dt;
            self.fade();
            return Flight::On;
        }
        self.went = 0.0;
        let n = (dt / 0.01).ceil().clamp(1.0, 40.0) as usize;
        let h = dt / n as f32;
        for i in 0..n {
            self.speed = (self.speed + PUSH * h).min(TOP);
            if let Some((now, v)) = target {
                // Where the target was at this step, not only at its end.
                let there = along(now, v, -((n - 1 - i) as f32) * h);
                let off = sub(there, self.at);
                // To where they meet, found in a few rounds.
                let mut wait = long(off) / self.speed;
                for _ in 0..3 {
                    wait = (long(along(off, v, wait)) / self.speed).min(6.0);
                }
                let want = unit(along(off, v, wait));
                let angle = dot(self.ahead, want).clamp(-1.0, 1.0).acos();
                let k = if angle < 1e-4 { 1.0 } else { (BEND * h / angle).min(1.0) };
                let mixed = along(self.ahead, sub(want, self.ahead), k);
                // Straight behind: any side will do to begin the turn.
                self.ahead = unit(if long(mixed) < 0.05 { along(mixed, [0.0, 0.0, 1.0], 0.1) } else { mixed });
            }
            let step = self.speed * h;
            if let Some((now, v)) = target {
                let off = sub(along(now, v, -((n - 1 - i) as f32) * h), self.at);
                let k = dot(off, self.ahead).clamp(0.0, step);
                if long(sub(off, self.ahead.map(|c| c * k))) < FUSE {
                    return Flight::Hit;
                }
            }
            self.at = along(self.at, self.ahead, step);
            self.since += step;
            self.went += step;
            if self.since >= APART && !self.lit && self.age + h * ((i + 1) as f32) < BURNS {
                self.since = 0.0;
                let n = self.smoke.last().map_or(0.37, |p| (p.2 * 97.0 + 0.61).fract());
                self.smoke.push((along(self.at, self.ahead, -Self::LONG), self.age + h * (i + 1) as f32, n));
            }
        }
        self.age += dt;
        self.fade();
        if self.age > LIFE { Flight::Spent } else { Flight::On }
    }

    fn fade(&mut self) {
        let (age, more) = (self.age, self.smoke.len().saturating_sub(TRAIL));
        self.smoke.drain(..more);
        self.smoke.retain(|p| age - p.1 < HANGS);
    }

    /// How far it is from where it left, metres.
    pub fn gone(&self) -> f32 {
        long(sub(self.at, self.from))
    }

    /// Whether its motor still burns.
    pub fn burns(&self) -> bool {
        !self.over && self.age < BURNS
    }

    /// A failed lookup can happen after a successful one. Start a fresh
    /// fallback trail there so no line bridges a gap in the old smoke.
    pub fn trail_available(&mut self, available: bool) {
        if self.lit && !available {
            self.smoke.clear();
            self.since = 0.0;
            self.smoke.push((along(self.at, self.ahead, -Self::LONG), self.age, 0.37));
        }
        self.lit = available;
    }

    /// Where the game puts its fire and smoke: at its tail, lying as the
    /// title's own things do, to the right, ahead, up and the place.
    pub fn frame(&self) -> [[f32; 4]; 4] {
        let (side, top) = self.axes();
        let row = |v: V| [v[0], v[1], v[2], 0.0];
        [row(side), row(self.ahead), row(top), row(along(self.at, self.ahead, -Self::LONG))]
    }

    fn axes(&self) -> (V, V) {
        let up = if self.ahead[2].abs() > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let side = unit(cross(self.ahead, up));
        (side, cross(side, self.ahead))
    }
}

/// A place on the picture, 1080-line units, and how far away it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub far: f32,
    /// How many units a metre is there.
    pub scale: f32,
}

/// `p` seen by a camera whose picture shows `height` degrees from top to
/// bottom and is `wide` units wide. Nothing behind it.
pub fn spot(p: V, eye: V, axes: [V; 3], height: f32, wide: f32) -> Option<Spot> {
    let [right, ahead, up] = axes;
    let d = sub(p, eye);
    let z = dot(d, ahead);
    let k = 540.0 / (height.to_radians() / 2.0).tan();
    let (x, y) = (wide / 2.0 + dot(d, right) / z * k, 540.0 - dot(d, up) / z * k);
    (z > 1.0 && x.abs() < 9000.0 && y.abs() < 9000.0).then_some(Spot { x, y, far: long(d), scale: k / z })
}

/// What a gun's mark says: nobody there, somebody it hits, or that the gun
/// cannot turn that far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gun {
    Free,
    On,
    Past,
}

/// What there is to draw now.
#[derive(Clone, Debug, Default)]
pub struct Marks {
    /// The target, and how far the lock is, 1 when it holds.
    pub target: Option<(Spot, f32)>,
    pub shots: Vec<Seen>,
    /// The gun's shells, back and front of each.
    pub streaks: Vec<(Spot, Spot)>,
    /// Where the gun hits now, and what is there; where the nose points, and
    /// the rockets go.
    pub gun: Option<(Spot, Gun)>,
    pub nose: Option<Spot>,
}

/// A missile as the picture shows it.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub nose: Option<Spot>,
    pub tail: Option<Spot>,
    /// Four fins, from the body outwards.
    pub fins: Vec<(Option<Spot>, Option<Spot>)>,
    /// Puffs, the oldest first: where, how old, and a number of its own.
    pub smoke: Vec<(Spot, f32, f32)>,
    /// The game shows its fire.
    pub lit: bool,
    pub flicker: f32,
}

impl Missile {
    /// How long it is, metres. More than a real one, to be seen at all.
    pub const LONG: f32 = 4.2;

    pub fn seen(&self, spot: &dyn Fn(V) -> Option<Spot>) -> Seen {
        let smoke = self.smoke.iter().filter_map(|p| Some((spot(p.0)?, self.age - p.1, p.2))).collect();
        if self.over {
            return Seen { smoke, ..Seen::default() };
        }
        let (side, top) = self.axes();
        let tail = along(self.at, self.ahead, -Self::LONG);
        let fins = [side, top, side.map(|c| -c), top.map(|c| -c)]
            .map(|d| (spot(along(tail, self.ahead, 0.9)), spot(along(along(tail, self.ahead, 0.2), d, 0.55))));
        Seen {
            nose: spot(self.at),
            tail: spot(tail),
            fins: fins.to_vec(),
            smoke,
            lit: self.lit || !self.burns(),
            flicker: (self.age * 47.0).sin().abs(),
        }
    }
}

/// How long a puff of smoke hangs there, seconds.
const HANGS: f32 = 2.4;

fn ball(out: &mut Vec<Cmd>, x: f32, y: f32, r: f32, colour: Rgba) {
    out.push(Cmd::RoundRect { x: x - r, y: y - r, w: r * 2.0, h: r * 2.0, radius: r, colour });
}

/// The side of a puff's picture, and how many different ones there are.
const PUFF: usize = 48;
const PUFFS: usize = 4;
/// Puffs drawn at most, for all missiles together: the picture is painted by
/// the processor, and the game needs that as well.
const DRAWN: usize = 150;

/// A soft, lumpy cloud: thick in the middle, nothing at the edge.
fn puff(which: usize) -> Vec<u8> {
    let lumps: Vec<[f32; 3]> = (0..9)
        .map(|i| {
            let a = i as f32 * 2.4 + which as f32 * 1.7;
            let r = 0.15 + 0.3 * ((i * 37 + which * 53) % 10) as f32 / 10.0;
            [a.cos() * r, a.sin() * r, 0.2 + 0.18 * ((i * 71 + which * 29) % 10) as f32 / 10.0]
        })
        .collect();
    (0..PUFF * PUFF)
        .flat_map(|i| {
            let at = |v: usize| (v as f32 + 0.5) / PUFF as f32 * 2.0 - 1.0;
            let (x, y) = (at(i % PUFF), at(i / PUFF));
            let thick: f32 = lumps.iter().map(|l| (-((x - l[0]).powi(2) + (y - l[1]).powi(2)) / (l[2] * l[2])).exp()).sum();
            let edge = (1.0 - x.hypot(y)).clamp(0.0, 1.0);
            let a = (1.0 - (-thick * 0.7).exp()) * (edge * edge * (3.0 - 2.0 * edge));
            // Lit from above.
            let shade = (226.0 - 34.0 * (y * 0.5 + 0.5) + 8.0 * thick.min(2.0)).clamp(0.0, 255.0) as u8;
            [shade, shade, shade.saturating_add(3), (a * 255.0) as u8]
        })
        .collect()
}

fn draw_smoke(out: &mut Vec<Cmd>, smoke: &[(Spot, f32, f32)], most: usize) {
    static ALL: OnceLock<Vec<SpriteData>> = OnceLock::new();
    let all = ALL.get_or_init(|| (0..PUFFS).map(|i| SpriteData(Arc::new(puff(i)))).collect());
    let size = |s: &(Spot, f32, f32)| {
        let old = (s.1 / HANGS).clamp(0.0, 1.0);
        ((0.7 + 3.2 * old.sqrt()) * (0.8 + 0.4 * s.2) * s.0.scale).clamp(1.5, 110.0)
    };
    // Near the eye the puffs stand far apart: more of them in between.
    let mut puffs: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    for pair in smoke.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (ra, rb) = (size(a), size(b));
        let n = ((a.0.x - b.0.x).hypot(a.0.y - b.0.y) / (ra.min(rb) * 0.42)).ceil().clamp(1.0, 14.0) as usize;
        for i in 0..n {
            let k = i as f32 / n as f32;
            let mix = |p: f32, q: f32| p + (q - p) * k;
            let odd = ((a.2 + k * 3.7) * 7.3).fract();
            let r = mix(ra, rb) * (0.85 + 0.3 * odd);
            let off = r * 0.16 * (odd * 40.0).sin();
            puffs.push((mix(a.0.x, b.0.x) + off, mix(a.0.y, b.0.y) - off * 0.6, r, mix(a.1, b.1) / HANGS, odd));
        }
    }
    let skip = puffs.len().saturating_sub(most);
    for (x, y, r, old, odd) in puffs.into_iter().skip(skip) {
        let old = old.clamp(0.0, 1.0);
        let alpha = (165.0 * (1.0 - old).powf(1.4)) as u8;
        let pixels = all[(odd * PUFFS as f32) as usize % PUFFS].clone();
        out.push(Cmd::Sprite { x: x - r, y: y - r, w: r * 2.0, h: r * 2.0, src_w: PUFF as u32, src_h: PUFF as u32, alpha, pixels });
    }
}

/// The gun's shells and the two marks of the Apache.
fn draw_gun(out: &mut Vec<Cmd>, marks: &Marks) {
    for (a, b) in &marks.streaks {
        for (width, colour) in [(5.0, [255, 120, 30, 60]), (2.0, [255, 214, 130, 235])] {
            out.push(Cmd::Line { x1: a.x, y1: a.y, x2: b.x, y2: b.y, width, colour });
        }
    }
    let mut line = |x1: f32, y1: f32, x2: f32, y2: f32, colour: Rgba| {
        for (width, c) in [(4.0, alpha(t::WINDOW, 0.55)), (2.0, colour)] {
            out.push(Cmd::Line { x1, y1, x2, y2, width, colour: c });
        }
    };
    // The nose: a wide open cross. The rockets go there.
    if let Some(n) = marks.nose {
        for d in [-1.0, 1.0] {
            line(n.x + d * 12.0, n.y, n.x + d * 26.0, n.y, t::TEXT);
            line(n.x, n.y + d * 12.0, n.x, n.y + d * 20.0, t::TEXT);
        }
    }
    // The gun: four corners round a dot, red on somebody it hits, faint when it
    // cannot turn that far.
    if let Some((g, says)) = marks.gun {
        let colour = match says {
            Gun::Free => t::TEXT,
            Gun::On => t::DANGER,
            Gun::Past => alpha(t::TEXT, 0.35),
        };
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (x, y) = (g.x + dx * 9.0, g.y + dy * 9.0);
            line(x, y, x - dx * 5.0, y, colour);
            line(x, y, x, y - dy * 5.0, colour);
        }
        ball(out, g.x, g.y, 1.8, colour);
    }
}

pub fn draw(out: &mut Vec<Cmd>, marks: &Marks, measure: &dyn Fn(&str, f32) -> f32) {
    draw_gun(out, marks);
    for shot in &marks.shots {
        // Smoke first, the oldest first.
        draw_smoke(out, &shot.smoke, DRAWN / marks.shots.len().clamp(1, 6));
        let (Some(nose), Some(tail)) = (shot.nose, shot.tail) else { continue };
        // The fire of its motor.
        let f = shot.flicker;
        for (size, colour) in [(1.1, [255, 120, 40, 50]), (0.6, [255, 170, 70, 140]), (0.3, [255, 245, 215, 255])] {
            if shot.lit {
                break;
            }
            ball(out, tail.x, tail.y, (size * (0.85 + 0.3 * f) * tail.scale).max(1.2), colour);
        }
        // Its body: a dark edge, the white tube, a grey nose.
        let mid = |k: f32| (tail.x + (nose.x - tail.x) * k, tail.y + (nose.y - tail.y) * k);
        let w = |m: f32| (m * (nose.scale + tail.scale) / 2.0).max(1.0);
        let mut bar = |a: f32, b: f32, width: f32, colour: Rgba| {
            let ((x1, y1), (x2, y2)) = (mid(a), mid(b));
            out.push(Cmd::Line { x1, y1, x2, y2, width, colour });
        };
        bar(0.0, 1.0, w(0.30), [40, 42, 46, 255]);
        bar(0.03, 0.8, w(0.2), [214, 216, 218, 255]);
        bar(0.8, 1.0, w(0.16), [120, 124, 130, 255]);
        for (root, out_) in &shot.fins {
            if let (Some(a), Some(b)) = (root, out_) {
                out.push(Cmd::Line { x1: a.x, y1: a.y, x2: b.x, y2: b.y, width: w(0.12), colour: [70, 73, 78, 255] });
            }
        }
    }
    let Some((s, lock)) = marks.target else { return };
    let held = lock >= 1.0;
    let colour = if held { t::DANGER } else { t::TEXT };
    // It closes in on the target while it locks.
    let half = (9000.0 / s.far.max(1.0)).clamp(20.0, 60.0) + 26.0 * (1.0 - lock.clamp(0.0, 1.0));
    let r = Rect::new(s.x - half, s.y - half, half * 2.0, half * 2.0);
    let arm = half * 0.5;
    for (x, dx) in [(r.x, arm), (r.x + r.w, -arm)] {
        for (y, dy) in [(r.y, arm), (r.y + r.h, -arm)] {
            for (width, c) in [(5.0, alpha(t::WINDOW, 0.6)), (2.5, colour)] {
                out.push(Cmd::Line { x1: x, y1: y, x2: x + dx, y2: y, width, colour: c });
                out.push(Cmd::Line { x1: x, y1: y, x2: x, y2: y + dy, width, colour: c });
            }
        }
    }
    let says = if held { format!("LOCKED  {:.0} m", s.far) } else { format!("{:.0} m", s.far) };
    let w = measure(&says, 16.0);
    super::onscreen::write(out, s.x - w / 2.0, r.y + r.h + 16.0, &says, 16.0, 16.0, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None of the keys offered does anything else while flying.
    #[test]
    fn the_keys_are_free_in_the_air() {
        use crate::deck::keys::{Mode, Preset};
        let p = Preset::stock();
        for (name, code) in KEYS.iter().zip(KEY_CODES) {
            assert_eq!(name.as_bytes(), [code]);
            // Those that hold everywhere are among them.
            assert!(p.uses(Mode::Air, code).is_empty(), "{name} is taken");
            assert!(!matches!(code, b'Y' | b'Z'), "the emotes' own");
        }
        assert!(!p.uses(Mode::Air, b'V').is_empty(), "the camera, as offered once");
    }

    /// A chase: the target at `at` going `v`, turning `turn` radians a second.
    fn chase(at: V, v: V, turn: f32, fps: f32) -> Option<f32> {
        let (mut p, mut v, dt) = (at, v, 1.0 / fps);
        let mut m = Missile::new([0.0; 3], [0.0, 1.0, 0.0], 150.0);
        loop {
            let (s, c) = (turn * dt).sin_cos();
            v = [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]];
            p = along(p, v, dt);
            match m.fly(dt, Some((p, v))) {
                Flight::On => {}
                Flight::Hit => return Some(m.age),
                Flight::Spent => return None,
            }
        }
    }

    #[test]
    fn it_gets_planes_at_any_frame_rate() {
        for fps in [15.0, 25.0, 60.0, 144.0] {
            // An airliner, a jet flying away, one across, one coming at us, a
            // helicopter, one that turns hard, one behind us.
            for (at, v, turn) in [
                ([200.0, 1500.0, 80.0], [60.0, 40.0, 0.0], 0.0),
                ([0.0, 1200.0, 0.0], [0.0, 220.0, 0.0], 0.0),
                ([-300.0, 900.0, 100.0], [200.0, 0.0, 10.0], 0.0),
                ([100.0, 2400.0, 0.0], [0.0, -200.0, 0.0], 0.0),
                ([50.0, 300.0, -40.0], [0.0, 30.0, 0.0], 0.0),
                ([0.0, 900.0, 0.0], [150.0, 0.0, 0.0], 0.35),
                ([20.0, -700.0, 0.0], [0.0, 60.0, 0.0], 0.0),
            ] {
                assert!(chase(at, v, turn, fps).is_some(), "{fps} fps: {at:?} going {v:?} got away");
            }
        }
    }

    #[test]
    fn without_a_target_it_goes_straight_and_ends() {
        let mut m = Missile::new([0.0; 3], [0.0, 2.0, 0.0], 100.0);
        let mut n = 0;
        while m.fly(0.05, None) == Flight::On {
            n += 1;
            assert!(n < 1000);
        }
        assert!(m.at[0].abs() < 0.01 && m.at[1] > 3000.0 && m.smoke.len() <= TRAIL);
    }

    #[test]
    fn they_leave_from_both_sides() {
        let axes = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let (l, r) = (leaves([5.0, 5.0, 5.0], axes, LEAVES, true), leaves([5.0, 5.0, 5.0], axes, LEAVES, false));
        assert!((l[1] - 7.2).abs() < 1e-5 && (r[1] - 2.8).abs() < 1e-5 && l[0] == r[0] && l[0] > 10.0 && l[2] < 5.0);
        let l = leaves([5.0, 5.0, 5.0], axes, RACKS, true);
        assert!((l[1] - 6.68).abs() < 1e-5 && (l[0] - 6.9).abs() < 1e-5 && (l[2] - 4.55).abs() < 1e-5);
    }

    /// The smoke stays a while where it was, and then nothing is left.
    #[test]
    fn smoke_hangs_on_after_the_missile() {
        let mut m = Missile::new([0.0, 50.0, 0.0], [0.0, 1.0, 0.0], 150.0);
        (0..60).for_each(|_| assert_eq!(m.fly(0.02, None), Flight::On));
        m.over = true;
        let (at, first) = (m.at, m.smoke.last().unwrap().0);
        assert_eq!(m.fly(0.5, None), Flight::On);
        assert!(m.at == at && m.smoke.last().unwrap().0 == first);
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let seen = m.seen(&|p| spot(p, [0.0; 3], axes, 60.0, 1920.0));
        assert!(seen.nose.is_none() && !seen.smoke.is_empty());
        m.fly(HANGS, None);
        assert!(m.smoke.is_empty());
    }

    #[test]
    fn smoke_covers_a_fast_frame_and_recovers_from_a_lost_effect() {
        let mut m = Missile::new([0.; 3], [0., 1., 0.], 400.);
        m.trail_available(true);
        for _ in 0..20 {
            m.fly(0.05, None);
        }
        assert!(m.smoke.is_empty());
        m.trail_available(false);
        m.fly(0.05, None);
        assert!((m.at[1] - Missile::LONG - m.smoke[0].0[1] - 26.).abs() < 0.01);
        assert!(m.smoke.len() >= 3);
        m.trail_available(true);
        m.fly(0.05, None);
        m.trail_available(false);
        assert_eq!(m.smoke.len(), 1);
        m.age = BURNS;
        m.fly(0.05, None);
        assert!(m.smoke.is_empty());
        let s = Smoke::USUAL;
        assert!(s.size(0.) > 2.0 && s.size(0.) < s.size(300.) && s.size(1500.) == s.size(9000.));
        assert_eq!(Smoke::read("# near grows most time puffs\n\n3.4 110 8 0.5 0.3 # so\n"), Some(s));
        for bad in ["", "1 2 3", "3.4 110 8 0.5 0.3 1", "3.4 110 1 0.5 0.3", "3.4 0 8 0.5 0.3", "3.4 110 8 0 0.3", "nan 110 8 0.5 0.3", "3.4 110 8 0.5 7"] {
            assert_eq!(Smoke::read(bad), None, "{bad}");
        }
        let mut m = Missile::new([5., 0., 0.], [0., 1., 0.], 100.);
        assert_eq!(m.gone(), 0.);
        m.fly(0.05, None);
        assert!((m.gone() - m.at[1]).abs() < 0.01 && m.gone() > 5. && (m.went - m.gone()).abs() < 0.01);
        m.fly(0.05, None);
        assert!(m.went < m.gone() && m.went > 5.);
    }

    /// With the game's own fire and smoke none is drawn, only its body.
    #[test]
    fn the_games_smoke_takes_the_place_of_ours() {
        let mut m = Missile::new([0.0, 50.0, 0.0], [0.6, 0.8, 0.0], 150.0);
        m.lit = true;
        (0..60).for_each(|_| assert_eq!(m.fly(0.02, None), Flight::On));
        assert!(m.smoke.is_empty() && m.burns());
        let f = m.frame();
        // Right, ahead and up stand square to each other, as the title's do.
        let v = |i: usize| [f[i][0], f[i][1], f[i][2]];
        for i in 0..3 {
            assert!((long(v(i)) - 1.0).abs() < 1e-4 && dot(v(i), v((i + 1) % 3)).abs() < 1e-4);
        }
        assert!(v(0)[0] > 0.7 && v(2)[2] > 0.99);
        assert!((long(sub(m.at, v(3))) - Missile::LONG).abs() < 1e-2);
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let seen = m.seen(&|p| spot(p, [0.0; 3], axes, 60.0, 1920.0));
        let mut out = Vec::new();
        draw(&mut out, &Marks { shots: vec![seen], ..Marks::default() }, &|_, _| 0.0);
        assert!(!out.is_empty() && out.iter().all(|c| matches!(c, Cmd::Line { .. })));
    }

    #[test]
    fn a_missile_leaves_smoke_and_has_a_body() {
        for fps in [20.0, 60.0] {
            let mut m = Missile::new([0.0, 50.0, 0.0], [0.3, 1.0, 0.1], 150.0);
            (0..(fps * 1.5) as usize).for_each(|_| assert_eq!(m.fly(1.0 / fps, None), Flight::On));
            // Evenly spread, whatever the frame rate.
            assert!(m.smoke.len() > 20 && m.smoke.windows(2).all(|w| (5.0..13.0).contains(&long(sub(w[1].0, w[0].0)))));
            let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let seen = m.seen(&|p| spot(p, [0.0; 3], axes, 60.0, 1920.0));
            assert!(seen.nose.is_some() && seen.tail.is_some() && seen.fins.len() == 4 && seen.smoke.len() > 20);
            let mut out = Vec::new();
            draw(&mut out, &Marks { shots: vec![seen], ..Marks::default() }, &|_, _| 0.0);
            assert!((40..DRAWN + 20).contains(&out.len()), "{} pieces", out.len());
        }
    }

    /// Six at once cost no more smoke than one, and the overlay's list of
    /// things to paint holds them all.
    #[test]
    fn many_missiles_share_the_smoke() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let shots: Vec<Seen> = (0..6)
            .map(|i| {
                let mut m = Missile::new([i as f32 * 3.0, 20.0, 0.0], [0.1, 1.0, 0.1], 150.0);
                (0..60).for_each(|_| assert_eq!(m.fly(0.02, None), Flight::On));
                m.seen(&|p| spot(p, [0.0; 3], axes, 60.0, 1920.0))
            })
            .collect();
        let mut out = Vec::new();
        draw(&mut out, &Marks { shots, ..Marks::default() }, &|_, _| 0.0);
        let puffs = out.iter().filter(|c| matches!(c, Cmd::Sprite { .. })).count();
        assert!((60..=DRAWN).contains(&puffs), "{puffs}");
        assert!(out.len() < crate::overlay::MAX_COMMANDS / 2, "{}", out.len());
    }

    #[test]
    fn every_press_counts_once() {
        let mut was = false;
        let got = [true, true, false, false, true, false, true].map(|d| pressed(&mut was, d));
        assert_eq!(got, [true, false, false, false, true, false, true]);
    }

    #[test]
    fn places_land_where_they_are_seen() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let s = |p| spot(p, [0.0; 3], axes, 90.0, 1920.0);
        let mid = s([0.0, 100.0, 0.0]).unwrap();
        assert!((mid.x - 960.0).abs() < 0.01 && (mid.y - 540.0).abs() < 0.01);
        // Half of 90 degrees up is the top edge.
        assert!(s([0.0, 100.0, 100.0]).unwrap().y.abs() < 0.1);
        assert!(s([10.0, 100.0, 0.0]).unwrap().x > 960.0);
        assert_eq!(s([0.0, -100.0, 0.0]), None);
    }
}
