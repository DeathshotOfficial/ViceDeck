// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The glass in front of a pilot's eyes: speed, height, heading, how the
//! aircraft lies and where it really goes, over the game's own picture. The
//! half that knows no game: the arithmetic and the drawing. Every number on
//! it is read from the game or worked out from what is; what the game does
//! not say (fuel, radar, torque, rounds left) is not on it.
//!
//! Two looks, after the player's own design (`gta6-aircraft-hud`): "VICE-35",
//! a modern jet's helmet, and "IHADSS", a gunship's green tube.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::ink::{Ink, P};
use super::missile::{self, Marks, Spot, V, dot, long};
use super::tokens::{Rgba, alpha};
use crate::overlay::Cmd;

pub const STYLES: [&str; 3] = ["Fits the aircraft", "VICE-35", "IHADSS"];
pub const VIEWS: [&str; 3] = ["Both views", "First person only", "Third person only"];
pub const UNITS: [&str; 2] = ["Knots and feet", "km/h and metres"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub on: bool,
    pub style: usize,
    pub view: usize,
    pub units: usize,
    /// Percent.
    pub size: f64,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { on: true, style: 0, view: 0, units: 0, size: 100.0 }
    }
}

const G: f32 = 9.81;
const KNOTS: f32 = 1.943_844;
const FEET: f32 = 3.280_84;

/// What was read of the aircraft the player flies.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    /// A helicopter; else a plane.
    pub heli: bool,
    pub name: String,
    /// Its middle, and how it lies: right, ahead, up.
    pub at: V,
    pub axes: [V; 3],
    /// Metres a second, in the world.
    pub v: V,
    /// What presses the pilot into the seat, 1 at rest, and the most so far.
    pub g: f32,
    pub most: f32,
    /// How high the ground under it is, when something was found there.
    pub ground: Option<f32>,
    /// 0 to 1, and whether the afterburner burns: of the jets that tell.
    pub throttle: Option<(f32, bool)>,
    /// How far the wheels are down, 0 to 1, when it says so.
    pub gear: Option<f32>,
    /// It can fire missiles; it has the Apache's gun and rockets too.
    pub missiles: bool,
    pub guns: bool,
    pub first_person: bool,
}

/// The camera, and how wide the picture is.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: V,
    pub axes: [V; 3],
    /// Degrees from top to bottom.
    pub height: f32,
    pub wide: f32,
}

impl Eye {
    fn spot(&self, p: V) -> Option<P> {
        missile::spot(p, self.at, self.axes, self.height, self.wide).map(|s| (s.x, s.y))
    }

    /// Where something very far away in the direction `d` is seen.
    fn way(&self, d: V) -> Option<P> {
        let z = dot(d, self.axes[1]);
        let k = 540.0 / (self.height.to_radians() / 2.0).tan();
        (z > 0.05).then(|| (self.wide / 2.0 + dot(d, self.axes[0]) / z * k, 540.0 - dot(d, self.axes[2]) / z * k))
    }

    /// The direction of a place on the picture.
    fn back(&self, p: P) -> V {
        let k = (self.height.to_radians() / 2.0).tan() / 540.0;
        let (x, y) = ((p.0 - self.wide / 2.0) * k, (540.0 - p.1) * k);
        std::array::from_fn(|i| self.axes[1][i] + self.axes[0][i] * x + self.axes[2][i] * y)
    }
}

/// The direction so many degrees round from north and above the horizon.
fn toward(round: f32, above: f32) -> V {
    let ((s, c), (h, l)) = (round.to_radians().sin_cos(), above.to_radians().sin_cos());
    [s * l, c * l, h]
}

/// What the numbers above mean to a pilot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    /// Metres a second.
    pub speed: f32,
    pub climb: f32,
    /// Degrees: 0 north, 90 east; nose up; right wing down.
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    /// How far above and beside where it goes its nose points.
    pub attack: f32,
    pub slip: f32,
    pub mach: f32,
    /// Over the ground: ahead and to the right.
    pub drift: P,
    /// Metres under the wheels.
    pub over: Option<f32>,
}

impl Values {
    pub fn of(f: &Flight) -> Values {
        let [right, ahead, up] = f.axes;
        let speed = long(f.v);
        let level = ahead[0].hypot(ahead[1]);
        // Straight up or down the belly says where it faces.
        let face = if level > 0.05 { [ahead[0], ahead[1]] } else { [-up[0] * ahead[2].signum(), -up[1] * ahead[2].signum()] };
        let heading = face[0].atan2(face[1]).to_degrees().rem_euclid(360.0);
        let (fx, fy) = heading.to_radians().sin_cos();
        // Slower than this, hovering or rolling out, the wind says nothing.
        let moves = speed > 12.0;
        let (vr, va, vu) = (dot(f.v, right), dot(f.v, ahead), dot(f.v, up));
        // The speed of sound falls with the cold up there.
        let kelvin = (288.15 - 0.0065 * f.at[2].clamp(0.0, 11_000.0)).max(216.65);
        Values {
            speed,
            climb: f.v[2],
            heading,
            pitch: ahead[2].clamp(-1.0, 1.0).asin().to_degrees(),
            roll: (-right[2]).atan2(up[2]).to_degrees(),
            attack: if moves { (-vu).atan2(va).to_degrees() } else { 0.0 },
            slip: if moves { vr.atan2(va.hypot(vu)).to_degrees() } else { 0.0 },
            mach: speed / (20.05 * kelvin.sqrt()),
            drift: (f.v[0] * fx + f.v[1] * fy, f.v[0] * fy - f.v[1] * fx),
            over: f.ground.map(|g| (f.at[2] - g).max(0.0)),
        }
    }

    /// It will be in the ground in a moment, and the wheels are not out.
    pub fn pull_up(&self, heli: bool, gear: Option<f32>) -> bool {
        let (Some(over), sink) = (self.over, -self.climb) else { return false };
        let landing = !heli && gear.is_some_and(|g| g > 0.5) && sink < 8.0;
        let (least, before) = if heli { (6.0, 3.5) } else { (5.0, 4.5) };
        over > 1.0 && sink > least && !landing && (over / sink < before || (!heli && over < 80.0 && sink > 9.0))
    }
}

/// How it feels to sit in it, from how it moves at each frame of the game.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    last: Option<V>,
    pub g: f32,
    pub most: f32,
}

impl Feel {
    pub const NEW: Feel = Feel { last: None, g: 1.0, most: 1.0 };

    /// It goes `v` now, `dt` seconds after the last look, its roof to `up`.
    pub fn see(&mut self, v: V, up: V, dt: f32) {
        let was = self.last.replace(v);
        let Some(was) = was.filter(|_| dt > 0.0 && dt < 0.3) else { return };
        let push: V = std::array::from_fn(|i| (v[i] - was[i]) / dt + if i == 2 { G } else { 0.0 });
        // Put somewhere else, or it hit something: that is no turn.
        if !(long(push) < 25.0 * G) {
            return;
        }
        let now = dot(push, up) / G;
        self.g += (now - self.g) * (1.0 - (-dt / 0.16).exp());
        self.most = self.most.max(self.g);
    }
}

/// The colours of a look.
struct Tones {
    main: Rgba,
    second: Rgba,
    soft: Rgba,
    accent: Rgba,
    caution: Rgba,
    warning: Rgba,
    enemy: Rgba,
    ground: Rgba,
    panel: Rgba,
    rim: Rgba,
}

const VICE: Tones = Tones {
    main: [66, 245, 200, 255],
    second: [158, 251, 227, 255],
    soft: [66, 245, 200, 107],
    accent: [123, 240, 255, 255],
    caution: [255, 190, 59, 255],
    warning: [255, 59, 92, 255],
    enemy: [255, 66, 94, 255],
    ground: [255, 157, 59, 255],
    panel: [5, 18, 22, 92],
    rim: [66, 245, 200, 89],
};

const TUBE: Tones = Tones {
    main: [87, 255, 122, 255],
    second: [184, 255, 198, 255],
    soft: [87, 255, 122, 112],
    accent: [163, 255, 102, 255],
    caution: [255, 210, 63, 255],
    warning: [255, 59, 48, 255],
    enemy: [255, 69, 58, 255],
    ground: [255, 210, 63, 255],
    panel: [4, 18, 8, 107],
    rim: [87, 255, 122, 102],
};

/// How it is to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The green tube; else the jet's helmet.
    pub tube: bool,
    /// 1 as designed.
    pub size: f32,
    pub metric: bool,
    pub fade: f32,
    /// How much of the right side is there: the key helper takes its place.
    pub right: f32,
    /// Seconds, for what blinks.
    pub time: f32,
}

impl Look {
    pub fn of(p: &Prefs, f: &Flight, fade: f32, right: f32, time: f32) -> Look {
        let tube = if p.style == 0 { f.heli } else { p.style == 2 };
        Look { tube, size: p.size as f32 / 100.0, metric: p.units == 1, fade, right, time }
    }
}

/// The sights of the missiles, the gun and the rockets, as the weapons have
/// them: this only draws them in its own way.
#[derive(Clone, Debug, Default)]
pub struct Sights {
    pub target: Option<(Spot, f32)>,
    pub gun: Option<(Spot, missile::Gun)>,
}

impl Sights {
    /// Takes them out of what the weapons would draw themselves.
    pub fn take(marks: &mut Marks) -> Sights {
        marks.nose = None;
        Sights { target: marks.target.take(), gun: marks.gun.take() }
    }
}

struct Draw<'a> {
    ink: Ink,
    back: Vec<Cmd>,
    t: &'static Tones,
    f: &'a Flight,
    n: Values,
    eye: &'a Eye,
    look: &'a Look,
    /// One unit of the design.
    u: f32,
    cx: f32,
    left: f32,
    right: f32,
}

/// The middle of the picture, and where the lowest cards end: the game writes
/// what people say below that.
const MID: f32 = 540.0;
const FOOT: f32 = 948.0;
const TOP: f32 = 44.0;
const LINE: f32 = 2.2;

pub fn draw(out: &mut Vec<Cmd>, f: &Flight, eye: &Eye, sights: &Sights, look: &Look) {
    let size = look.size.clamp(0.6, 1.5);
    let half = ((eye.wide * 0.92).min(1922.0) * size).clamp((eye.wide * 0.88).min(560.0), eye.wide * 0.92) / 2.0;
    let cx = eye.wide / 2.0;
    let mut d = Draw {
        ink: Ink::new(look.fade, look.tube),
        back: Vec::new(),
        t: if look.tube { &TUBE } else { &VICE },
        f,
        n: Values::of(f),
        eye,
        look,
        u: 1.25 * size,
        cx,
        left: cx - half,
        right: cx + half,
    };
    d.ladder();
    d.bank();
    d.nose(sights);
    d.target(sights);
    d.heading();
    d.speed();
    d.height();
    if look.tube {
        d.tube(sights);
    } else {
        d.helmet(sights);
    }
    d.warnings();
    out.append(&mut d.back);
    if !d.ink.is_empty() {
        out.push(Cmd::Ink(d.ink.into()));
    }
}

/// 1 inside, 0 outside `most`, falling over the last `over`.
fn inside(v: f32, most: f32, over: f32) -> f32 {
    ((most - v.abs()) / over).clamp(0.0, 1.0)
}

/// From one heading to another, the short way.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

fn plus(v: f32, digits: usize) -> String {
    let s = format!("{v:+.digits$}");
    // No minus before a nought.
    if s.trim_start_matches(['-', '+']).chars().all(|c| c == '0' || c == '.') { s.replace('-', "+") } else { s }
}

impl Draw<'_> {
    /// How high letters of the design's size `s` are.
    fn cap(&self, s: f32) -> f32 {
        s * 0.8 * self.u
    }

    fn text(&mut self, x: f32, y: f32, s: &str, size: f32, align: f32, c: Rgba) {
        let tall = self.cap(size);
        self.ink.text((x, y), s, tall, align, c);
    }

    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r * self.u;
        self.back.push(Cmd::RoundRect { x, y, w, h, radius: r, colour: alpha(self.t.panel, self.look.fade) });
        self.ink.frame(x, y, w, h, r, 1.3, self.t.rim);
    }

    /// How tall and wide the ladder's window is, from its middle.
    fn window(&self) -> P {
        (((self.right - self.left) * 0.22).min(420.0), 265.0 * (self.u / 1.25).clamp(0.8, 1.15))
    }

    /// The horizon and the rungs above and below it, where they really are on
    /// the game's picture.
    fn ladder(&mut self) {
        let ([_, ahead, up], u, t) = (self.eye.axes, self.u, self.t);
        let (wx, wy) = self.window();
        let level = ahead[0].hypot(ahead[1]);
        let face = if level > 0.02 { [ahead[0], ahead[1]] } else { [-up[0] * ahead[2].signum(), -up[1] * ahead[2].signum()] };
        let round = face[0].atan2(face[1]).to_degrees();
        // In the chase view the rungs stand clear of the aircraft.
        let (gap, bar) = if self.f.first_person { (36.0 * u, 74.0 * u) } else { (98.0 * u, 48.0 * u) };
        let eye = *self.eye;
        for step in -17..=17 {
            let deg = step as f32 * 5.0;
            let (Some(c), Some(a), Some(b)) = (eye.way(toward(round, deg)), eye.way(toward(round - 0.5, deg)), eye.way(toward(round + 0.5, deg))) else { continue };
            // Towards the horizon from here.
            let Some(h) = eye.way(toward(round, deg - if deg < 0.0 { -1.0 } else { 1.0 })) else { continue };
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
            let (sx, sy) = ((b.0 - a.0) / l, (b.1 - a.1) / l);
            let (nx, ny) = if (h.0 - c.0) * -sy + (h.1 - c.1) * sx > 0.0 { (-sy, sx) } else { (sy, -sx) };
            let on = inside(c.1 - MID, wy, 70.0) * inside(c.0 - self.cx, wx, 120.0);
            if on <= 0.0 {
                continue;
            }
            let at = |x: f32, y: f32| (c.0 + sx * x + nx * y, c.1 + sy * x + ny * y);
            if step == 0 {
                // Banked, its ends would leave the picture.
                let room = (430.0 - (c.1 - MID).abs()).max(0.0) / sy.abs().max(1e-3);
                let far = wx.min(room).max(gap + 20.0);
                for side in [-1.0, 1.0] {
                    self.ink.path(&[at(side * gap, 0.0), at(side * far, 0.0), at(side * far, 7.0 * u * if self.n_up(sx) { 1.0 } else { -1.0 })], LINE * 1.15, alpha(t.main, on));
                }
                continue;
            }
            let ten = step % 2 == 0;
            let long = if ten { bar } else { bar * 0.56 };
            let dive = deg < 0.0;
            let c = alpha(if dive { t.second } else { t.main }, on);
            for side in [-1.0, 1.0] {
                let (from, to) = (at(side * gap, 0.0), at(side * (gap + long), 0.0));
                if dive {
                    self.ink.dashes(from, to, 7.0 * u, 5.0 * u, LINE, c);
                } else {
                    self.ink.line(from, to, LINE, c);
                }
                self.ink.line(to, at(side * (gap + long - if dive { 4.0 * u } else { 0.0 }), 8.0 * u), LINE, c);
                if ten {
                    let tall = self.cap(11.0);
                    let near = if side < 0.0 { 1.0 } else { 0.0 };
                    self.ink.turned(at(side * (gap + long + 8.0 * u), 0.0), &format!("{:.0}", deg.abs()), tall, near, (sx, sy), c);
                }
            }
        }
    }

    /// Whether the picture is the right way up, for the horizon's ends.
    fn n_up(&self, sx: f32) -> bool {
        sx >= 0.0 && self.eye.axes[2][2] >= 0.0
    }

    /// The scale over the middle that shows how far it leans.
    fn bank(&mut self) {
        let (u, t, r) = (self.u, self.t, 175.0 * self.u);
        let mid = (self.cx, MID);
        for deg in [-60.0f32, -45.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 45.0, 60.0] {
            let (s, c) = deg.to_radians().sin_cos();
            let far = r + if deg % 30.0 == 0.0 { 11.0 } else { 6.0 } * u;
            self.ink.line((mid.0 + s * r, mid.1 - c * r), (mid.0 + s * far, mid.1 - c * far), LINE * 0.9, t.main);
        }
        let (s, c) = (-self.n.roll).to_radians().sin_cos();
        let at = |x: f32, y: f32| (mid.0 + c * x + s * y, mid.1 + s * x - c * y);
        let tip = r - 2.0 * u;
        self.ink.path(&[at(0.0, tip), at(-6.0 * u, tip - 10.0 * u), at(6.0 * u, tip - 10.0 * u), at(0.0, tip)], LINE * 0.9, t.main);
        let slip = (self.n.slip * 1.8).clamp(-18.0, 18.0) * u;
        let colour = if self.n.slip.abs() > 6.0 { t.caution } else { t.main };
        self.ink.line(at(slip - 4.0 * u, tip - 14.0 * u), at(slip + 4.0 * u, tip - 14.0 * u), 3.6 * u, colour);
    }

    /// Where the nose points, where it really goes, and the gun's mark.
    fn nose(&mut self, sights: &Sights) {
        let (u, t) = (self.u, self.t);
        let on_picture = |p: &P| (self.left + 20.0..self.right - 20.0).contains(&p.0) && (TOP..1010.0).contains(&p.1);
        // The same place the rockets' own mark has.
        let nose = self.eye.spot(std::array::from_fn(|i| self.f.at[i] + self.f.axes[1][i] * 700.0)).filter(on_picture);
        let knots = self.n.speed * KNOTS;
        let hover = if self.f.heli { (1.0 - (knots - 22.0) / 22.0).clamp(0.0, 1.0) } else { 0.0 };
        if let Some((x, y)) = nose {
            if self.f.heli {
                let (g, l) = (7.0 * u, 18.0 * u);
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    self.ink.line((x + dx * g, y + dy * g), (x + dx * l, y + dy * l), LINE * 1.1, t.main);
                }
                self.ink.line((x, y), (x, y), 3.6 * u, t.main);
                if hover > 0.05 {
                    self.drift((x, y), hover);
                }
            } else {
                let s = 12.0 * u;
                let w = [(-1.5, 0.0), (-0.7, 0.0), (-0.35, 0.45), (0.0, 0.0), (0.35, 0.45), (0.7, 0.0), (1.5, 0.0)];
                self.ink.path(&w.map(|(a, b)| (x + a * s, y + b * s)), LINE * 1.1, t.main);
            }
        }
        if hover < 0.95 && self.n.speed > 4.0 {
            self.path_mark(1.0 - hover);
        }
        if let Some((g, says)) = sights.gun {
            let there = says != missile::Gun::Past;
            let colour = match says {
                missile::Gun::Free => t.accent,
                missile::Gun::On => t.warning,
                missile::Gun::Past => t.soft,
            };
            let s = 11.0 * u;
            self.ink.path(&[(g.x, g.y - s), (g.x + s, g.y), (g.x, g.y + s), (g.x - s, g.y), (g.x, g.y - s)], LINE, colour);
            self.ink.line((g.x, g.y), (g.x, g.y), 3.4, colour);
            if !there {
                self.text(g.x, g.y + s + 11.0 * u, "LIMIT", 9.5, 0.5, colour);
            }
        }
    }

    /// The little aircraft that shows where it goes, not where it points.
    fn path_mark(&mut self, share: f32) {
        let (u, t) = (self.u, self.t);
        let to: V = std::array::from_fn(|i| self.f.at[i] + self.f.v[i] / self.n.speed * 700.0);
        let Some((x, y)) = self.eye.spot(to) else { return };
        let (mx, my) = ((self.right - self.left) * 0.34, 318.0);
        let at = (x.clamp(self.cx - mx, self.cx + mx), y.clamp(MID - my, MID + my));
        // Held at the edge it is no longer where it says.
        let held = (at.0 - x).abs() > 2.0 || (at.1 - y).abs() > 2.0;
        let c = alpha(t.main, share * if held { 0.4 } else { 1.0 });
        let r = 9.5 * u;
        self.ink.circle(at, r, LINE * 1.1, c);
        for (a, b) in [((-2.2, 0.0), (-1.0, 0.0)), ((1.0, 0.0), (2.2, 0.0)), ((0.0, -1.0), (0.0, -1.85))] {
            self.ink.line((at.0 + a.0 * r, at.1 + a.1 * r), (at.0 + b.0 * r, at.1 + b.1 * r), LINE * 1.1, c);
        }
    }

    /// Hovering: which way it slides, as seen from above.
    fn drift(&mut self, at: P, share: f32) {
        let (u, t) = (self.u, self.t);
        let (ahead, right) = (self.n.drift.0 * KNOTS, self.n.drift.1 * KNOTS);
        let far = |v: f32| (v * 3.8).clamp(-120.0, 120.0) * u;
        let still = ahead.hypot(right) < 5.0;
        let r = 19.0 * u;
        self.ink.frame(at.0 - r, at.1 - r, r * 2.0, r * 2.0, 0.5, LINE, alpha(if still { t.main } else { t.soft }, share));
        let to = (at.0 + far(right), at.1 - far(ahead));
        let c = alpha(t.second, share);
        self.ink.line(at, to, LINE, c);
        self.ink.line(to, to, 8.0 * u, c);
        let says = if self.look.metric { format!("{:.0} KM/H", ahead.hypot(right) / KNOTS * 3.6) } else { format!("{:.0} KT", ahead.hypot(right)) };
        self.text(at.0 + r + 7.0 * u, at.1 + r + 6.0 * u, &says, 11.0, 0.0, c);
    }

    fn far(&self, metres: f32) -> String {
        match (self.look.metric, metres) {
            (true, m) if m < 1000.0 => format!("{m:.0} M"),
            (true, m) => format!("{:.1} KM", m / 1000.0),
            (false, m) => format!("{:.1} NM", m / 1852.0),
        }
    }

    /// Whoever the missile is being locked on to.
    fn target(&mut self, sights: &Sights) {
        let Some((s, lock)) = sights.target else { return };
        let (u, t, held) = (self.u, self.t, lock >= 1.0);
        let c = if held { t.enemy } else { t.main };
        // It closes in while it locks.
        let half = (9000.0 / s.far.max(1.0)).clamp(16.0, 48.0) * (u / 1.25) + 26.0 * (1.0 - lock.clamp(0.0, 1.0));
        self.ink.frame(s.x - half, s.y - half, half * 2.0, half * 2.0, 0.5, LINE * 1.1, c);
        if held {
            let d = half * 1.45;
            self.ink.path(&[(s.x, s.y - d), (s.x + d, s.y), (s.x, s.y + d), (s.x - d, s.y), (s.x, s.y - d)], LINE * 1.1, c);
        }
        let below = s.y + half * if held { 1.45 } else { 1.0 } + 13.0 * u;
        let says = self.far(s.far);
        self.text(s.x, below, &says, 11.0, 0.5, c);
        if held && (self.look.time * 2.2).fract() < 0.65 {
            self.text(s.x, below + 15.0 * u, "SHOOT", 12.0, 0.5, t.warning);
        }
        // How far that is of the missile's reach.
        let (x, tall) = (self.right - 165.0 * u, 140.0 * u);
        let right = |c: Rgba| alpha(c, self.look.right);
        let (top, foot) = (MID - tall / 2.0, MID + tall / 2.0);
        let y = foot - tall * (s.far / missile::REACH).clamp(0.0, 1.0);
        self.ink.line((x, top), (x, foot), LINE, right(t.main));
        for end in [top, foot] {
            self.ink.line((x - 10.0 * u, end), (x, end), LINE, right(t.main));
        }
        let c = right(if held { t.warning } else { t.accent });
        self.ink.fill(&[(x + 3.0, y), (x + 12.0 * u, y - 5.0 * u), (x + 12.0 * u, y + 5.0 * u)], c);
        self.text(x, top - 12.0 * u, "RANGE", 9.5, 0.5, right(t.second));
    }

    fn heading(&mut self) {
        let (u, t, cx) = (self.u, self.t, self.cx);
        let half = ((self.right - self.left) * 0.22).min(190.0 * u);
        let y = TOP + 48.0 * u;
        self.ink.line((cx - half, y), (cx + half, y), LINE * 0.8, t.main);
        let each = half / 30.0;
        let first = (self.n.heading / 5.0).floor() as i32 - 6;
        for i in first..first + 14 {
            let deg = (i * 5).rem_euclid(360);
            let x = turn(self.n.heading, deg as f32) * each;
            let on = inside(x, half, 26.0 * u);
            if on <= 0.0 {
                continue;
            }
            let ten = deg % 10 == 0;
            self.ink.line((cx + x, y), (cx + x, y - if ten { 9.0 } else { 5.0 } * u), LINE * 0.8, alpha(t.main, on));
            if ten {
                let name = match deg {
                    0 => "N".into(),
                    90 => "E".into(),
                    180 => "S".into(),
                    270 => "W".into(),
                    d => format!("{:02}", d / 10),
                };
                let (size, c) = if deg % 90 == 0 { (12.5, t.accent) } else { (10.5, t.main) };
                self.text(cx + x, y - 18.0 * u, &name, size, 0.5, alpha(c, on));
            }
        }
        let (w, h, top) = (54.0 * u, 22.0 * u, y + 6.0 * u);
        self.panel(cx - w / 2.0, top, w, h, 4.0);
        self.ink.fill(&[(cx, y + 1.0), (cx - 4.5 * u, top), (cx + 4.5 * u, top)], t.main);
        let says = format!("{:03}\u{b0}", (self.n.heading.round() as i32).rem_euclid(360));
        self.text(cx, top + h / 2.0, &says, 13.0, 0.5, t.main);
    }

    /// A scale that slides past the number it shows. `side` is where its
    /// ticks point: -1 to the left, 1 to the right.
    #[allow(clippy::too_many_arguments)]
    fn tape(&mut self, x: f32, side: f32, value: f32, span: f32, step: f32, least: f32, share: f32) {
        let (u, half) = (self.u, 160.0 * self.u);
        let main = alpha(self.t.main, share);
        self.ink.line((x, MID - half), (x, MID + half), LINE * 0.8, main);
        let each = half * 2.0 / span;
        let first = ((value - span / 2.0) / step).ceil() as i32;
        for i in first..=((value + span / 2.0) / step).floor() as i32 {
            let v = i as f32 * step;
            if v < least {
                continue;
            }
            let y = MID + (value - v) * each;
            let on = inside(y - MID, half, 26.0 * u);
            let two = i % 2 == 0;
            self.ink.line((x, y), (x + side * if two { 11.0 } else { 6.0 } * u, y), LINE * 0.8, alpha(main, on));
            // Not under the number itself.
            if two && (y - MID).abs() > 21.0 * u {
                self.text(x + side * 15.0 * u, y, &format!("{v:.0}"), 11.0, if side < 0.0 { 1.0 } else { 0.0 }, alpha(main, on));
            }
        }
    }

    fn speed(&mut self) {
        let (u, t, x) = (self.u, self.t, self.left + 92.0 * self.u);
        let (v, unit, span, step) = if self.look.metric { (self.n.speed * 3.6, "KM/H", 240.0, 20.0) } else { (self.n.speed * KNOTS, "KNOTS", 140.0, 10.0) };
        self.tape(x, -1.0, v, span, step, 0.0, 1.0);
        let (w, h) = (66.0 * u, 26.0 * u);
        self.panel(x - w - 4.0 * u, MID - h / 2.0, w, h, 4.0);
        self.text(x - 12.0 * u, MID, &format!("{v:.0}"), 15.5, 1.0, t.main);
        self.text(x, MID - 172.0 * u, unit, 10.0, 1.0, t.second);
        let low = MID + 174.0 * u;
        if self.f.heli {
            let (a, r) = self.n.drift;
            let ground = a.hypot(r) * if self.look.metric { 3.6 } else { KNOTS };
            self.text(x, low, &format!("GS {ground:.0}"), 11.0, 1.0, t.accent);
        } else {
            let c = if self.n.mach >= 1.0 { t.accent } else { t.second };
            self.text(x, low, &format!("M {:.2}", self.n.mach), 11.0, 1.0, c);
        }
    }

    fn height(&mut self) {
        let share = self.look.right;
        if share <= 0.004 {
            return;
        }
        let (u, t, x) = (self.u, self.t, self.right - 92.0 * self.u);
        let c = |c: Rgba| alpha(c, share);
        let metric = self.look.metric;
        let (k, unit, span, step) = if metric { (1.0, "METRES", 320.0, 20.0) } else { (FEET, "FEET", 1000.0, 100.0) };
        let v = self.f.at[2] * k;
        let half = 160.0 * u;
        // The ground rises into the scale.
        if let Some(over) = self.n.over.filter(|o| *o < 152.0) {
            let y = MID + over * k * half * 2.0 / span;
            if y < MID + half {
                let near = over < 36.0;
                let fill = if near { [255, 59, 92, 71] } else { [255, 165, 59, 56] };
                self.back.push(Cmd::Rect { x, y, w: 70.0 * u, h: MID + half - y, colour: alpha(c(fill), self.look.fade) });
                self.ink.line((x, y), (x + 70.0 * u, y), LINE, c(t.ground));
            }
        }
        self.tape(x, 1.0, v, span, step, f32::MIN, share);
        let (w, h) = (74.0 * u, 26.0 * u);
        if share > 0.99 {
            self.panel(x + 4.0 * u, MID - h / 2.0, w, h, 4.0);
        }
        self.text(x + 12.0 * u, MID, &format!("{v:.0}"), 15.5, 0.0, c(t.main));
        // How fast it climbs, beside the scale and below it.
        let climb = self.n.climb;
        let bar = (climb / 20.0).clamp(-1.0, 1.0) * half * 0.72;
        let falls = climb < -11.0;
        if bar.abs() > 1.0 {
            self.ink.line((x - 6.0 * u, MID), (x - 6.0 * u, MID - bar), 3.4 * u, c(if falls { t.caution } else { t.accent }));
        }
        self.text(x, MID - 172.0 * u, unit, 10.0, 0.0, c(t.second));
        let says = if metric { format!("{} M/S", plus(climb, 0)) } else { format!("{} FPM", plus((climb * FEET * 60.0 / 50.0).round() * 50.0, 0)) };
        self.text(x, MID + 174.0 * u, &says, 10.5, 0.0, c(t.second));
        if let Some(over) = self.n.over {
            let y = MID + 186.0 * u;
            if share > 0.99 {
                self.panel(x, y, 76.0 * u, 20.0 * u, 4.0);
            }
            self.text(x + 8.0 * u, y + 10.0 * u, &format!("R {:.0}", over * k), 11.0, 0.0, c(if over < 45.0 { t.caution } else { t.main }));
        }
    }

    fn gauge(&mut self, x: f32, y: f32, w: f32, name: &str, share: f32, c: Rgba) {
        let u = self.u;
        self.text(x, y - 6.0 * u, name, 9.5, 0.0, self.t.second);
        self.text(x + w, y - 6.0 * u, &format!("{:.0}%", share * 100.0), 10.0, 1.0, c);
        let (from, y, wide) = (x + 2.0 * u, y + 7.0 * u, w - 4.0 * u);
        self.ink.line((from, y), (from + wide, y), 4.4 * u, [255, 255, 255, 40]);
        if share > 0.005 {
            self.ink.line((from, y), (from + wide * share.clamp(0.0, 1.0), y), 4.4 * u, c);
        }
    }

    fn wheels(&self) -> Option<(&'static str, Rgba)> {
        self.f.gear.map(|g| match g {
            g if g > 0.985 => ("GEAR DOWN", self.t.main),
            g if g < 0.015 => ("GEAR UP", self.t.second),
            _ => ("GEAR MOVES", self.t.caution),
        })
    }

    /// "G 1.7 (3.2)" and its colour.
    fn load(&self) -> (String, Rgba) {
        (format!("G {:.1} ({:.1})", self.f.g, self.f.most), if self.f.g.abs() > 7.5 { self.t.warning } else { self.t.main })
    }

    fn missile_says(&self, sights: &Sights) -> (&'static str, Rgba) {
        match sights.target {
            Some((_, l)) if l >= 1.0 => ("LOCKED", self.t.warning),
            Some(_) => ("LOCKING", self.t.accent),
            None => ("SEARCH", self.t.second),
        }
    }

    /// The jet's helmet: two arcs round the middle, and its cards below.
    fn helmet(&mut self, sights: &Sights) {
        let (u, t, mid) = (self.u, self.t, (self.cx, MID));
        let r = 148.0 * u;
        if let Some((throttle, burns)) = self.f.throttle {
            self.ink.arc(mid, r, 155.0, 205.0, 3.0 * u, t.soft);
            self.ink.arc(mid, r, 155.0, 155.0 + 50.0 * throttle.clamp(0.0, 1.0), 3.0 * u, if burns { t.accent } else { t.main });
        }
        let g = (self.f.g.abs() / 9.0).clamp(0.0, 1.0);
        self.ink.arc(mid, r, -25.0, 25.0, 3.0 * u, t.soft);
        self.ink.arc(mid, r, 25.0 - 50.0 * g, 25.0, 3.0 * u, if g > 0.78 { t.caution } else { t.accent });
        let name = format!("{} // {}", self.f.name, if self.f.heli { "HELI" } else { "JET" });
        self.text(self.left + 26.0 * u, MID - 204.0 * u, name.trim_start_matches(" // "), 10.5, 0.0, t.second);

        let (h, gap) = (66.0 * u, 12.0 * u);
        let own = if self.f.throttle.is_some() { 290.0 * u } else { 196.0 * u };
        let arms = if self.f.missiles { 176.0 * u } else { 0.0 };
        let all = own + if arms > 0.0 { gap + arms } else { 0.0 };
        let x = self.cx - all / 2.0;
        // On a narrow picture they reach over to the game's map: above it.
        let y = if x < 350.0 { 874.0 } else { FOOT } - h;
        self.panel(x, y, own, h, 6.0);
        let c = if self.n.attack.abs() > 15.0 { t.caution } else { t.main };
        self.text(x + 14.0 * u, y + 21.0 * u, &format!("\u{3b1} {:.1}\u{b0}", self.n.attack), 12.5, 0.0, c);
        let (says, c) = self.load();
        self.text(x + 92.0 * u, y + 21.0 * u, &says, 12.5, 0.0, c);
        if let Some((throttle, burns)) = self.f.throttle {
            self.gauge(x + 198.0 * u, y + 20.0 * u, 80.0 * u, if burns { "A/B" } else { "THR" }, throttle, if burns { t.accent } else { t.main });
        }
        if let Some((says, c)) = self.wheels() {
            self.text(x + own / 2.0, y + 50.0 * u, says, 10.5, 0.5, c);
        }
        if arms > 0.0 {
            let x = x + own + gap;
            self.panel(x, y, arms, h, 6.0);
            let (says, c) = self.missile_says(sights);
            self.text(x + 12.0 * u, y + 17.0 * u, "ARMED", 10.0, 0.0, t.warning);
            self.text(x + arms - 12.0 * u, y + 17.0 * u, says, 10.0, 1.0, c);
            self.text(x + 12.0 * u, y + 44.0 * u, "MISSILE", 14.0, 0.0, t.main);
            if let Some((s, _)) = sights.target {
                let far = self.far(s.far);
                self.text(x + arms - 12.0 * u, y + 44.0 * u, &far, 12.0, 1.0, t.second);
            }
        }
    }

    /// The gunship's tube: its frame, and what stands in the corners of it.
    fn tube(&mut self, sights: &Sights) {
        let (u, t, cx) = (self.u, self.t, self.cx);
        // Never over the game's map.
        let half = (490.0 * u).min(cx - 348.0).max(300.0);
        let (l, r, top, foot, cut) = (cx - half, cx + half, TOP + 12.0, FOOT + 14.0, 34.0 * u);
        let c = alpha(t.soft, 0.85);
        self.ink.path(&[
            (l + cut, top), (r - cut, top), (r, top + cut), (r, foot - cut), (r - cut, foot), (l + cut, foot), (l, foot - cut), (l, top + cut), (l + cut, top),
        ], 1.3, c);
        let b = 14.0 * u;
        for (x, dx) in [(l + cut, 1.0), (r - cut, -1.0)] {
            for (y, dy) in [(top, 1.0), (foot, -1.0)] {
                self.ink.path(&[(x + dx * b, y), (x, y), (x - dx * b * 0.7, y + dy * b * 0.7)], 2.2, t.main);
            }
        }
        let mode = if !self.f.heli {
            self.f.name.clone()
        } else if self.n.speed * KNOTS < 22.0 {
            "HOVER".into()
        } else if self.n.speed * KNOTS < 44.0 {
            "TRANSITION".into()
        } else {
            "FLIGHT".into()
        };
        self.text(r - cut - 4.0 * u, top + 20.0 * u, &mode, 11.0, 1.0, t.accent);
        if self.f.heli {
            let name = self.f.name.clone();
            self.text(l + cut + 4.0 * u, top + 20.0 * u, &name, 11.0, 0.0, t.second);
        }

        let (w, h, edge) = (196.0 * u, 68.0 * u, 16.0 * u);
        let y = foot - edge - h;
        let x = l + edge;
        self.panel(x, y, w, h, 6.0);
        let (says, c) = self.load();
        self.text(x + 12.0 * u, y + 17.0 * u, &says, 11.5, 0.0, c);
        let lies = format!("PITCH {}\u{b0}  BANK {}\u{b0}", plus(self.n.pitch, 0), plus(self.n.roll, 0));
        if let Some((throttle, burns)) = self.f.throttle {
            self.gauge(x + 12.0 * u, y + 38.0 * u, w - 24.0 * u, if burns { "AFTERBURNER" } else { "THRUST" }, throttle, if burns { t.accent } else { t.main });
        } else {
            self.text(x + 12.0 * u, y + 35.0 * u, &lies, 9.5, 0.0, t.second);
        }
        let low = y + 55.0 * u;
        match self.wheels().filter(|_| !self.f.heli) {
            Some((says, c)) => self.text(x + 12.0 * u, low, says, 9.5, 0.0, c),
            None => {
                if self.n.speed > 12.0 {
                    let says = format!("SLIP {}\u{b0}", plus(self.n.slip, 0));
                    self.text(x + 12.0 * u, low, &says, 9.5, 0.0, t.second);
                }
            }
        }
        if self.f.missiles || self.f.guns {
            let x = r - edge - w;
            self.panel(x, y, w, h, 6.0);
            let mut rows: Vec<(&str, &str, Rgba)> = Vec::new();
            if self.f.guns {
                rows.push(match sights.gun {
                    Some((_, missile::Gun::Free)) => ("30MM GUN", "ON EYE", t.main),
                    Some((_, missile::Gun::On)) => ("30MM GUN", "ON TARGET", t.warning),
                    Some((_, missile::Gun::Past)) => ("30MM GUN", "LIMIT", t.second),
                    None => ("30MM GUN", "READY", t.second),
                });
                rows.push(("ROCKETS", "ON NOSE", t.main));
            }
            if self.f.missiles {
                let (says, c) = self.missile_says(sights);
                rows.push(("MISSILE", says, c));
            }
            let each = h / (rows.len() as f32 + 0.4);
            for (i, (name, says, c)) in rows.into_iter().enumerate() {
                let y = y + each * (i as f32 + 0.7);
                self.text(x + 12.0 * u, y, name, 11.0, 0.0, t.main);
                self.text(x + w - 12.0 * u, y, says, 10.0, 1.0, c);
            }
        }
        if let Some((g, _)) = sights.gun {
            self.turret(self.eye.back((g.x, g.y)), foot);
        }
    }

    /// Which way the gun points, as seen from its helicopter.
    fn turret(&mut self, to: V, foot: f32) {
        let (u, t, cx) = (self.u, self.t, self.cx);
        let [x, y, z] = self.f.axes.map(|a| dot(to, a));
        let (side, up) = (x.atan2(y).to_degrees().clamp(-90.0, 90.0), z.atan2(x.hypot(y)).to_degrees().clamp(-60.0, 20.0));
        let (w, h) = (132.0 * u, 38.0 * u);
        let top = foot - 14.0 * u - h;
        self.panel(cx - w / 2.0, top, w, h, 4.0);
        // Its reach: level is a third down, since it can point far down only.
        let level = top + h * 0.32;
        self.ink.line((cx, top + 4.0), (cx, top + h - 4.0), 1.2, t.soft);
        self.ink.line((cx - w / 2.0 + 5.0, level), (cx + w / 2.0 - 5.0, level), 1.2, t.soft);
        let (gx, gy) = (cx + side / 90.0 * w * 0.45, level - up / 60.0 * h * 0.54);
        self.ink.frame(gx - 5.0 * u, gy - 4.0 * u, 10.0 * u, 8.0 * u, 0.5, LINE, t.accent);
        self.text(cx, top - 9.0 * u, &format!("GUN {}\u{b0} / {}\u{b0}", plus(side, 0), plus(up, 0)), 9.5, 0.5, t.second);
    }

    fn warnings(&mut self) {
        if !self.n.pull_up(self.f.heli, self.f.gear) || (self.look.time * 2.4).fract() > 0.62 {
            return;
        }
        let (u, t) = (self.u, self.t);
        let (w, h, y) = (150.0 * u, 26.0 * u, TOP + 108.0 * u);
        self.back.push(Cmd::RoundRect { x: self.cx - w / 2.0, y, w, h, radius: 4.0 * u, colour: alpha([65, 8, 18, 184], self.look.fade) });
        self.ink.frame(self.cx - w / 2.0, y, w, h, 4.0 * u, 1.8, t.warning);
        self.text(self.cx, y + h / 2.0, "PULL UP", 15.0, 0.5, t.warning);
    }
}

/// It is on the picture now.
static SHOWS: AtomicBool = AtomicBool::new(false);

/// Whether the glass is there: then the cars' speedometer is not.
pub fn shows() -> bool {
    SHOWS.load(Ordering::Relaxed)
}

/// The glass on its way in or out.
struct Shown {
    share: f32,
    right: f32,
    last: Option<Instant>,
    from: Option<Instant>,
    /// What it showed last, for the way out.
    was: Option<(Flight, Eye)>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { share: 0.0, right: 1.0, last: None, from: None, was: None });

/// Once a picture, before the missiles are drawn: whether the glass is on it,
/// and if so with the weapons' own marks taken over.
pub fn ready(wide: f32, marks: &mut Option<Marks>) -> Option<Ready> {
    let prefs = super::store::get().flight;
    let now = Instant::now();
    let mut s = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let read = prefs.on.then(|| crate::game::flight(wide)).flatten();
    let there = read.as_ref().is_some_and(|(f, _)| fits(prefs.view, f.first_person)) && crate::game::hud_shows();
    let dt = s.last.replace(now).map_or(1.0, |t| now.duration_since(t).as_secs_f32()).min(0.1);
    s.share = (s.share + if there { dt / 0.35 } else { -dt / 0.2 }).clamp(0.0, 1.0);
    let helper = super::helper::showing();
    s.right = (s.right + if helper { -dt / 0.2 } else { dt / 0.4 }).clamp(0.0, 1.0);
    if let Some(r) = read.filter(|_| there) {
        s.was = Some(r);
    }
    SHOWS.store(s.share > 0.0 || there, Ordering::Relaxed);
    if s.share <= 0.0 {
        s.was = None;
        return None;
    }
    let (flight, eye) = s.was.clone()?;
    let from = *s.from.get_or_insert(now);
    let look = Look::of(&prefs, &flight, s.share, s.right, now.duration_since(from).as_secs_f32() % 3600.0);
    let sights = marks.as_mut().map(Sights::take).unwrap_or_default();
    Some(Ready { flight, eye, sights, look })
}

fn fits(view: usize, first_person: bool) -> bool {
    match view {
        1 => first_person,
        2 => !first_person,
        _ => true,
    }
}

pub struct Ready {
    flight: Flight,
    eye: Eye,
    sights: Sights,
    look: Look,
}

impl Ready {
    pub fn draw(&self, out: &mut Vec<Cmd>) {
        draw(out, &self.flight, &self.eye, &self.sights, &self.look);
    }
}

/// A flight that is only pretended, `s` seconds into it: for the preview and
/// the tests.
pub fn pretend(heli: bool, first_person: bool, s: f32, wide: f32) -> (Flight, Eye) {
    let (sin, cos) = ((s * 0.35).sin(), (s * 0.35).cos());
    let (heading, pitch, roll, speed): (f32, f32, f32, f32) = if heli {
        (62.0 + 16.0 * sin, -3.0 + 4.0 * cos, 9.0 * cos, 9.0 + 11.0 * (s * 0.2).sin().max(-0.6))
    } else {
        (41.0 + 40.0 * sin, 4.0 + 9.0 * cos, 34.0 * cos, 212.0 + 40.0 * sin)
    };
    let lies = |heading: f32, pitch: f32, roll: f32| -> [V; 3] {
        let ahead = toward(heading, pitch);
        let (right, up) = (toward(heading + 90.0, 0.0), toward(heading, pitch + 90.0));
        let (s, c) = roll.to_radians().sin_cos();
        [std::array::from_fn(|i| right[i] * c - up[i] * s), ahead, std::array::from_fn(|i| right[i] * s + up[i] * c)]
    };
    let axes = lies(heading, pitch, roll);
    let goes = if heli { toward(heading + 38.0, 1.0 - 4.0 * cos) } else { toward(heading - 0.8, pitch - 4.2) };
    let at = [420.0, -1250.0, if heli { 88.0 + 20.0 * sin } else { 540.0 + 90.0 * sin }];
    let flight = Flight {
        heli,
        name: if heli { "AH-64E APACHE" } else { "F-22A RAPTOR" }.into(),
        at,
        axes,
        v: goes.map(|c| c * speed),
        g: if heli { 1.0 + 0.2 * cos } else { 2.6 + 2.2 * cos },
        most: if heli { 1.4 } else { 6.3 },
        ground: Some(if heli { 6.0 } else { 38.0 }),
        throttle: (!heli).then_some(((0.72 + 0.32 * sin).clamp(0.0, 1.0), sin > 0.5)),
        gear: Some(if heli { 1.0 } else { 0.0 }),
        missiles: true,
        guns: heli,
        first_person,
    };
    let (from, lies) = if first_person {
        (at, axes)
    } else {
        let lies = lies(heading, pitch * 0.45 - 4.0, roll * 0.12);
        let (far, high) = if heli { (17.0, 4.6) } else { (22.0, 4.4) };
        (std::array::from_fn(|i| at[i] - lies[1][i] * far + lies[2][i] * high), lies)
    };
    (flight, Eye { at: from, axes: lies, height: 50.0, wide })
}

/// The pretended flight's sights: a plane ahead, and the gun a little aside.
pub fn pretend_sights(f: &Flight, eye: &Eye, s: f32) -> Sights {
    let k = s % 6.0;
    let place = |side: f32, ahead: f32, up: f32| std::array::from_fn(|i| f.at[i] + eye.axes[0][i] * side + eye.axes[1][i] * ahead + eye.axes[2][i] * up);
    let spot = |p: V| missile::spot(p, eye.at, eye.axes, eye.height, eye.wide);
    Sights {
        target: spot(place(-190.0 + 22.0 * k, 900.0, 70.0)).filter(|_| k > 0.8).map(|p| (p, ((k - 0.8) / missile::LOCK).min(1.0))),
        gun: f.guns.then(|| spot(place(150.0 + 40.0 * (s * 0.5).sin(), 520.0, -78.0))).flatten().map(|p| (p, if (s * 0.11).fract() < 0.8 { missile::Gun::Free } else { missile::Gun::On })),
    }
}

/// The horizon's place on the picture, left and right.
#[cfg(test)]
fn horizon(eye: &Eye) -> Option<[f32; 4]> {
    let [_, ahead, _] = eye.axes;
    let round = ahead[0].atan2(ahead[1]).to_degrees();
    let (a, b) = (eye.way(toward(round - 20.0, 0.0))?, eye.way(toward(round + 20.0, 0.0))?);
    Some([a.0, a.1, b.0, b.1])
}

#[cfg(test)]
mod tests {
    use super::super::ink::wide;
    use super::super::missile::sub;
    use super::*;

    fn level(heading: f32, v: V) -> Flight {
        let (mut f, _) = pretend(false, false, 0.0, 1920.0);
        f.axes = [toward(heading + 90.0, 0.0), toward(heading, 0.0), [0.0, 0.0, 1.0]];
        f.v = v;
        f
    }

    fn near(a: f32, b: f32, by: f32) -> bool {
        (a - b).abs() <= by
    }

    #[test]
    fn a_pilot_reads_the_right_numbers() {
        // East, level, 100 m/s, climbing a little.
        let mut f = level(90.0, [100.0, 0.0, 10.0]);
        f.at = [0.0, 0.0, 300.0];
        f.ground = Some(20.0);
        let n = Values::of(&f);
        assert!(near(n.heading, 90.0, 0.01) && near(n.pitch, 0.0, 0.01) && near(n.roll, 0.0, 0.01), "{n:?}");
        assert!(near(n.speed, 100.5, 0.01) && n.climb == 10.0 && n.over == Some(280.0));
        // It rises though its nose is level: the wind comes from above.
        assert!(near(n.attack, -5.71, 0.01) && near(n.slip, 0.0, 0.01), "{n:?}");
        assert!(near(n.mach, 100.5 / 339.0, 0.002));
        assert!(near(n.drift.0, 100.0, 0.01) && near(n.drift.1, 0.0, 0.01));
        // Nose up 10, right wing down 30, going where it looks.
        for heading in [0.0, 77.0, 181.0, 359.5] {
            let ahead = toward(heading, 10.0);
            let (r, u) = (toward(heading + 90.0, 0.0), toward(heading, 100.0));
            let (s, c) = 30f32.to_radians().sin_cos();
            f.axes = [std::array::from_fn(|i| r[i] * c - u[i] * s), ahead, std::array::from_fn(|i| r[i] * s + u[i] * c)];
            f.v = ahead.map(|x| x * 200.0);
            let n = Values::of(&f);
            assert!(turn(n.heading, heading).abs() < 0.05 && near(n.pitch, 10.0, 0.01) && near(n.roll, 30.0, 0.01), "{n:?}");
            assert!(near(n.attack, 0.0, 0.02) && near(n.slip, 0.0, 0.02));
        }
        // Standing still nothing blows from anywhere, straight up is no crash.
        f.v = [0.0, 0.0, 0.4];
        assert_eq!(Values::of(&f).attack, 0.0);
        f.axes = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
        let n = Values::of(&f);
        assert!(near(n.pitch, 90.0, 0.01) && near(n.heading, 0.0, 0.01), "{n:?}");
    }

    #[test]
    fn a_turn_presses_and_rest_does_not() {
        for fps in [20.0f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let mut feel = Feel::NEW;
            for _ in 0..(2.0 * fps) as usize {
                feel.see([0.0, 180.0, 0.0], [0.0, 0.0, 1.0], dt);
            }
            assert!(near(feel.g, 1.0, 0.001), "{}", feel.g);
            // A level turn with 60 degrees of bank is two G.
            let (speed, pull) = (180.0f32, 3f32.sqrt() * G);
            let rate = pull / speed;
            for i in 0..(3.0 * fps) as usize {
                let a = rate * i as f32 * dt;
                let up = [-a.sin() * 0.5 * 0.0 + a.cos() * 0.866, -a.sin() * 0.866, 0.5];
                feel.see([speed * a.sin(), speed * a.cos(), 0.0], up, dt);
            }
            assert!(near(feel.g, 2.0, 0.06), "{fps}: {}", feel.g);
            // Put elsewhere, or after a pause: no jump in it.
            let was = feel.g;
            feel.see([-900.0, 0.0, 0.0], [0.0, 0.0, 1.0], dt);
            feel.see([500.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4.0);
            assert!(feel.g == was && feel.most < 2.5);
        }
    }

    #[test]
    fn it_warns_of_the_ground_only_when_it_comes() {
        let at = |over: f32, climb: f32| {
            let mut f = level(0.0, [0.0, 120.0, climb]);
            f.at[2] = over;
            f.ground = Some(0.0);
            Values::of(&f)
        };
        assert!(at(100.0, -40.0).pull_up(false, Some(0.0)));
        assert!(!at(900.0, -40.0).pull_up(false, Some(0.0)) && !at(100.0, 5.0).pull_up(false, None));
        // Coming in to land, and standing there.
        assert!(!at(12.0, -4.0).pull_up(false, Some(1.0)) && !at(20.0, -6.0).pull_up(false, Some(1.0)));
        assert!(!at(0.4, -9.0).pull_up(false, None));
        assert!(!at(15.0, -4.0).pull_up(true, None) && at(30.0, -14.0).pull_up(true, None));
        let mut f = level(0.0, [0.0, 0.0, -90.0]);
        f.ground = None;
        assert!(!Values::of(&f).pull_up(false, None));
    }

    /// The horizon's line lies on the game's horizon however the camera is
    /// turned, and the nose's mark is where the rockets have theirs.
    #[test]
    fn marks_lie_on_the_world() {
        for (heli, first) in [(false, false), (false, true), (true, false), (true, true)] {
            for i in 0..40 {
                let (f, eye) = pretend(heli, first, i as f32 * 0.7, 1920.0);
                let [ax, ay, bx, by] = horizon(&eye).unwrap();
                // Something level with the eye and very far off.
                let far = toward(Values::of(&f).heading + 6.0, 0.0);
                let p = eye.spot(std::array::from_fn(|k| eye.at[k] + far[k] * 40_000.0)).unwrap();
                let y = ay + (by - ay) * (p.0 - ax) / (bx - ax);
                assert!(near(p.1, y, 0.6), "{} {y}", p.1);
                let nose = missile::spot(std::array::from_fn(|k| f.at[k] + f.axes[1][k] * 700.0), eye.at, eye.axes, eye.height, 1920.0).unwrap();
                if first {
                    assert!(near(nose.x, 960.0, 0.5) && near(nose.y, 540.0, 0.5));
                }
                let back = eye.back((nose.x, nose.y));
                let to = sub(std::array::from_fn(|k| f.at[k] + f.axes[1][k] * 700.0), eye.at);
                assert!(dot(back, to) / long(back) / long(to) > 0.99999);
            }
        }
    }

    fn picture(heli: bool, first: bool, tube: bool, s: f32, size: f32) -> Vec<Cmd> {
        let (f, eye) = pretend(heli, first, s, 1920.0);
        let mut out = Vec::new();
        draw(&mut out, &f, &eye, &pretend_sights(&f, &eye, s), &Look { tube, size, metric: heli, fade: 1.0, right: 1.0, time: s });
        out
    }

    /// The weapons draw nothing of what the glass has taken over.
    #[test]
    fn no_sight_is_drawn_twice() {
        let (f, eye) = pretend(true, false, 3.0, 1920.0);
        let s = pretend_sights(&f, &eye, 3.0);
        let mut marks = Marks { target: s.target, gun: s.gun, nose: s.gun.map(|g| g.0), ..Marks::default() };
        let taken = Sights::take(&mut marks);
        assert!(taken.target.is_some() && taken.gun.is_some());
        let mut out = Vec::new();
        missile::draw(&mut out, &marks, &|_, _| 0.0);
        assert!(out.is_empty());
    }

    /// It stays on the picture, clear of the map, at every size and shape.
    #[test]
    fn it_stays_where_there_is_room() {
        let map = (33.0, 884.0, 334.0, 1051.0);
        for wide in [1440.0, 1728.0, 1920.0, 2560.0, 3840.0] {
            for size in [0.7, 1.0, 1.4] {
                for (heli, tube) in [(false, false), (true, true), (false, true), (true, false)] {
                    for i in 0..12 {
                        let (f, eye) = pretend(heli, i % 2 == 0, i as f32 * 1.3, wide);
                        let mut out = Vec::new();
                        // Without a target: that is wherever it is.
                        draw(&mut out, &f, &eye, &Sights::default(), &Look { tube, size, metric: false, fade: 1.0, right: 1.0, time: 0.0 });
                        let w = wide as i32;
                        let mut px = vec![0u8; (w * 1080 * 4) as usize];
                        for c in &out {
                            match c {
                                Cmd::Ink(ink) => {
                                    let b = ink.bounds(1.0).unwrap();
                                    assert!(b.0 >= 0 && b.1 >= 0 && b.2 <= w && b.3 <= 1080, "{wide} {size} {tube}: {b:?}");
                                    if i % 4 < 2 {
                                        ink.paint(&mut px, w, 1080, (0, 0), 1.0);
                                    }
                                }
                                Cmd::RoundRect { x, y, w, h, .. } | Cmd::Rect { x, y, w, h, .. } => {
                                    let free = x + w < map.0 || *x > map.2 || y + h < map.1 || *y > map.3;
                                    assert!(*x > 0.0 && x + w < wide && *y > 0.0 && y + h < 1080.0 && free, "{wide} {size} {tube}: {c:?}");
                                }
                                c => panic!("{c:?}"),
                            }
                        }
                        let on_map = (map.1 as i32..map.3 as i32).any(|y| (map.0 as i32..map.2 as i32).any(|x| px[((y * w + x) * 4 + 3) as usize] != 0));
                        assert!(!on_map, "over the map: {wide} {size} {tube}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_nought_has_no_minus() {
        assert_eq!((plus(-0.2, 0), plus(-3.4, 0), plus(12.0, 0), plus(-0.04, 1)), ("+0".into(), "-3".into(), "+12".into(), "+0.0".into()));
        assert!(near(turn(350.0, 10.0), 20.0, 1e-3) && near(turn(10.0, 350.0), -20.0, 1e-3));
    }

    #[test]
    fn it_shows_in_the_view_asked_for() {
        assert!(fits(0, true) && fits(0, false) && fits(1, true) && !fits(1, false) && fits(2, false) && !fits(2, true));
    }

    /// Painted by the game's own painter on a full picture, one after the
    /// other as in the game. Other tests may keep the PC busy meanwhile: it is
    /// tried again for a while, and then the middle one of a hundred counts.
    /// A build without the optimiser is not judged.
    #[cfg(windows)]
    #[test]
    fn it_is_drawn_in_under_a_millisecond() {
        let mut painter = crate::overlay::Painter::new(Box::new(crate::gdi::Gdi));
        for (heli, tube) in [(false, false), (true, true)] {
            for first in [true, false] {
                let (from, mut best) = (Instant::now(), f64::MAX);
                for round in 0.. {
                    let mut all: Vec<f64> = (0..100)
                        .map(|i| {
                            let at = Instant::now();
                            let cmds = picture(heli, first, tube, (round * 100 + i) as f32 * 0.05, 1.0);
                            let painted = painter.paint(&cmds, 1.0).unwrap();
                            let took = at.elapsed().as_secs_f64() * 1e3;
                            painter.reuse(painted.layers.into());
                            took
                        })
                        .collect();
                    all.sort_by(f64::total_cmp);
                    best = best.min(all[50]);
                    if (best < 1.0 && round > 0) || cfg!(debug_assertions) || from.elapsed().as_secs() >= 10 {
                        break;
                    }
                }
                println!("heli {heli} first person {first}: {best:.2} ms");
                assert!(best < 1.0 || cfg!(debug_assertions), "{best}");
            }
        }
    }

    #[test]
    fn letters_fit_their_boxes() {
        let u = 1.25;
        for (text, size, room) in [("12345", 15.5, 74.0 - 8.0), ("1234", 15.5, 66.0 - 8.0), ("G 12.5 (12.5)", 12.5, 104.0), ("R 12345", 11.0, 76.0 - 8.0), ("359\u{b0}", 13.0, 54.0)] {
            assert!(wide(text, size * 0.8 * u) < room * u, "{text}: {}", wide(text, size * 0.8 * u) / u);
        }
    }
}
