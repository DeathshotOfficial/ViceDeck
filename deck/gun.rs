// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The gun and rockets of the Apache and the Ka-52, and how they turn quicker:
//! the half that knows no game. (Their guided missiles are in `missile`.)

use super::missile::{V, dot, long, sub};

/// What can fire the gun and the rockets, on the keyboard and a controller.
pub const GUN_KEYS: [&str; 5] = ["Left mouse button", "B", "N", "H", "T"];
pub const GUN_CODES: [u8; 5] = [0x01, b'B', b'N', b'H', b'T'];
pub const GUN_BUTTONS: [&str; 2] = ["R1 / RB", "None"];
pub const GUN_BITS: [u32; 2] = [0x800, 0];
pub const ROCKET_KEYS: [&str; 4] = ["B", "T", "N", "H"];
pub const ROCKET_CODES: [u8; 4] = *b"BTNH";
pub const ROCKET_BUTTONS: [&str; 3] = ["D-pad right", "Cross / A", "None"];
pub const ROCKET_BITS: [u32; 3] = [0x200, 0x04, 0];

/// Where a helicopter's arms are, metres from its middle, and how far its gun
/// turns, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arms {
    /// The gun's muzzle: beside, ahead, above.
    pub muzzle: V,
    /// The rocket pods' and the guided missiles' mouths: beside, ahead, below,
    /// as `missile::leaves` takes them.
    pub pods: V,
    pub racks: V,
    /// Left, right, down, up.
    pub turns: [f32; 4],
}

pub const APACHE: Arms = Arms { muzzle: [0.02, 4.1, -0.69], pods: [2.39, 1.6, 0.38], racks: super::missile::RACKS, turns: [86.0, 86.0, 60.0, 20.0] };
/// Its gun sits on its right side. The real one hardly turns; this one looks
/// after the pilot nearly as the Apache's does (up to 1.52 it stopped 14 degrees
/// to the left, and what was shot at there was missed).
pub const KA52: Arms = Arms { muzzle: [0.965, 2.994, -0.19], pods: [2.33, 1.394, 0.13], racks: [3.01, 2.044, 0.06], turns: [60.0, 90.0, 60.0, 20.0] };

/// Our helicopters that have them, by the names in their packs; paints of one
/// begin alike.
pub const ARMED: [(&str, &Arms); 7] =
    [("vdah64", &APACHE), ("vdah64c", &APACHE), ("vdah64n", &APACHE), ("vdka52", &KA52), ("vdka52v", &KA52), ("vdka52c", &KA52), ("vdka52n", &KA52)];

/// Shots a second, metres a second, and how far one goes.
pub const GUN_RATE: f32 = 10.4;
const SHELL: f32 = 805.0;
pub const RANGE: f32 = 1500.0;
pub const ROCKET_RATE: f32 = 6.5;
/// Nothing goes off this near to its own helicopter, metres.
pub const NEAR: f32 = 14.0;

fn unit(a: V) -> V {
    let l = long(a).max(1e-6);
    a.map(|c| c / l)
}

/// From an aircraft's own right, ahead and up into the world.
pub fn out(axes: [V; 3], p: V) -> V {
    std::array::from_fn(|i| axes[0][i] * p[0] + axes[1][i] * p[1] + axes[2][i] * p[2])
}

/// How many are due while a trigger is held: the first at once, then at the
/// rate, however fast the pictures come.
#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    wait: f32,
}

impl Ripple {
    pub const NEW: Ripple = Ripple { wait: 0.0 };

    pub fn due(&mut self, held: bool, rate: f32, dt: f32) -> usize {
        self.wait -= dt;
        if !held {
            self.wait = self.wait.max(0.0);
            return 0;
        }
        let mut n = 0;
        // Never a whole burst after the game stood still.
        while self.wait <= 0.0 && n < 3 {
            self.wait += 1.0 / rate;
            n += 1;
        }
        self.wait = self.wait.max(0.0);
        n
    }
}

/// Where the gun points when the player looks along `want`, as far as it
/// `turns`. Says too whether it gets there.
pub fn reach(want: V, axes: [V; 3], [left, right, down, up_]: [f32; 4]) -> (V, bool) {
    let [x, y, z] = [dot(want, axes[0]), dot(want, axes[1]), dot(want, axes[2])];
    let (side, up) = (x.atan2(y).to_degrees(), z.atan2(x.hypot(y)).to_degrees());
    let (s, u) = (side.clamp(-left, right), up.clamp(-down, up_));
    let (s, u, there) = (s.to_radians(), u.to_radians(), (s - side).abs() < 1.0 && (u - up).abs() < 1.0);
    (out(axes, [s.sin() * u.cos(), s.cos() * u.cos(), u.sin()]), there)
}

/// A little off, never twice the same way: `n` is the shot, `wide` radians.
pub fn scatter(d: V, axes: [V; 3], n: u32, wide: f32) -> V {
    let odd = |k: u32| (n.wrapping_mul(k).wrapping_add(0x9E37_79B9) ^ (n << 7)).wrapping_mul(0x85EB_CA6B) >> 16;
    let part = |k: u32| (odd(k) & 0xFFFF) as f32 / 65535.0 * 2.0 - 1.0;
    let (a, b) = (part(0x6C07_8965) * wide, part(0x5D58_8B65) * wide);
    unit(std::array::from_fn(|i| d[i] + axes[0][i] * a + axes[2][i] * b))
}

/// How many shells a vehicle stands, and for how long they count, seconds.
const STANDS: u32 = 4;
const COUNTS: f32 = 20.0;

/// What was hit how often: the title's explosion of one shell scratches a car.
#[derive(Clone, Debug, Default)]
pub struct Wounds(Vec<([u64; 2], u32, f32)>);

impl Wounds {
    pub const NEW: Wounds = Wounds(Vec::new());

    /// So much later.
    pub fn go(&mut self, dt: f32) {
        self.0.iter_mut().for_each(|w| w.2 -= dt);
        self.0.retain(|w| w.2 > 0.0);
    }

    /// One more hit; `true` when that was enough.
    pub fn hit(&mut self, who: [u64; 2]) -> bool {
        let i = self.0.iter().position(|w| w.0 == who).unwrap_or_else(|| {
            self.0.push((who, 0, 0.0));
            self.0.len() - 1
        });
        let w = &mut self.0[i];
        (w.1, w.2) = (w.1 + 1, COUNTS);
        let enough = w.1 >= STANDS;
        if enough {
            self.0.swap_remove(i);
        }
        enough
    }
}

/// How far beside where the player looks somebody is still meant, degrees.
pub const MEANT: f32 = 2.0;

/// Where to look for them next: round and round, on a near ring and a far one.
pub fn beside(axes: [V; 3], n: u32) -> V {
    let wide = if n / 8 % 2 == 0 { 0.4 } else { 0.85 } * MEANT.to_radians();
    let (sin, cos) = (f32::from((n * 3 % 8) as u8) * std::f32::consts::FRAC_PI_4).sin_cos();
    unit(std::array::from_fn(|i| axes[1][i] + axes[0][i] * cos * wide + axes[2][i] * sin * wide))
}

/// One shell on its way to where it was found to hit.
#[derive(Clone, Copy, Debug)]
pub struct Shell {
    pub at: V,
    dir: V,
    left: f32,
    gone: f32,
    /// Where it goes off; nowhere when it meets nothing.
    pub hits: Option<V>,
    /// Who was there when it was fired, by the title's two numbers for them.
    pub who: [u64; 2],
}

impl Shell {
    pub fn new(from: V, dir: V, hits: Option<(V, [u64; 2])>) -> Shell {
        let (hits, who) = (hits.map(|h| h.0), hits.map_or([0; 2], |h| h.1));
        let left = hits.map_or(RANGE, |h| long(sub(h, from)));
        Shell { at: from, dir: unit(dir), left, gone: 0.0, hits: hits.filter(|_| left > NEAR), who }
    }

    /// `dt` seconds on; `true` once it is there.
    pub fn fly(&mut self, dt: f32) -> bool {
        let step = (SHELL * dt).min(self.left);
        self.at = std::array::from_fn(|i| self.at[i] + self.dir[i] * step);
        self.left -= step;
        self.gone += step;
        self.left <= 0.01
    }

    /// Its glowing streak, back and front; not before it is clear of its own
    /// helicopter: what is drawn here lies over everything.
    pub fn streak(&self) -> Option<(V, V)> {
        (self.gone > 26.0).then(|| (std::array::from_fn(|i| self.at[i] - self.dir[i] * 13.0), self.at))
    }
}

/// How fast it can turn on the spot and when fast, radians a second, how
/// quickly it gets there, and how much of the stick counts as holding it.
const SPOT: f32 = 2.3;
const FAST: f32 = 1.05;
const TURN: f32 = 4.5;
const HELD: f32 = 0.15;
/// How long a turn is helped to its end after letting go, seconds.
const STOPS: f32 = 1.0;

/// Helps the tail rotor: the title turns this helicopter as slowly as the one
/// it is made after, or not at all. It measures the turn and pushes the way
/// the player wants, until it is as fast as it should be: one that still turns
/// the other way is stopped first. When the player lets go it stops the turn.
/// (Up to 1.49 it did not know the way and pushed wherever the nose was going:
/// against the key when it still turned, and not at all when it stood.)
#[derive(Clone, Copy, Debug)]
pub struct Turner {
    heading: Option<f32>,
    /// How fast it turns, radians a second, to the left.
    pub rate: f32,
    /// What one radian a second takes at each end: learned, for how heavy it
    /// is at its ends is not known here.
    pub gain: f32,
    held: f32,
    /// For how long the turn is still to be stopped after letting go, seconds.
    stops: f32,
    /// The most reached in this turn, the way it was wanted.
    pub best: f32,
}

impl Turner {
    pub const NEW: Turner = Turner { heading: None, rate: 0.0, gain: 1.8, held: 0.0, stops: 0.0, best: 0.0 };

    /// For the next flight: only what was learned stays.
    pub fn anew(self) -> Turner {
        Turner { gain: self.gain, ..Turner::NEW }
    }

    /// The push for its nose, to the left, in metres a second (its tail gets
    /// the same the other way). `input` is how far the player turns: 1 all to
    /// the left, -1 all to the right.
    pub fn go(&mut self, ahead: V, input: f32, speed: f32, dt: f32) -> f32 {
        if dt <= 0.0 || ahead[0].hypot(ahead[1]) < 0.4 {
            self.heading = None;
            return 0.0;
        }
        let h = (-ahead[0]).atan2(ahead[1]);
        let now = self.heading.replace(h).map_or(0.0, |was| {
            use std::f32::consts::{PI, TAU};
            let d = h - was;
            (if d > PI { d - TAU } else if d < -PI { d + TAU } else { d }) / dt
        });
        // A jump is a new place, not a turn.
        if now.abs() > 12.0 {
            return 0.0;
        }
        self.rate += (now - self.rate) * (1.0 - (-dt * 22.0).exp());
        if input.abs() < HELD {
            self.held = 0.0;
            self.stops = (self.stops - dt).max(0.0);
            if self.stops == 0.0 || self.rate.abs() < 0.08 {
                self.stops = 0.0;
                return 0.0;
            }
            return (-self.rate * 4.0).clamp(-TURN, TURN) * dt * self.gain;
        }
        let way = input.signum();
        if self.held == 0.0 || (self.held > 0.0) != (way > 0.0) {
            (self.held, self.best) = (0.0, 0.0);
        }
        self.held += dt * way;
        self.stops = STOPS;
        self.best = self.best.max(self.rate * way);
        let k = ((speed - 15.0) / 45.0).clamp(0.0, 1.0);
        let want = input.abs().min(1.0) * (SPOT + (FAST - SPOT) * k * k * (3.0 - 2.0 * k));
        let short = want - self.rate * way;
        if short <= 0.0 {
            // Well over: what was learned was too much.
            if short < -0.2 * want {
                self.gain = (self.gain * (1.0 - 1.5 * dt)).max(1.0);
            }
            return 0.0;
        }
        // Held for a while and still far off: more is needed than thought.
        if self.held.abs() > 0.5 && short > want * 0.35 {
            self.gain = (self.gain * (1.0 + 0.9 * dt)).min(4.0);
        }
        (short * 5.0).min(TURN) * dt * self.gain * way
    }
}

/// How far a helicopter that leans to a side wants to turn that way, as `input`
/// for the `Turner`: 1 all to the left. The title lets one that leans slip
/// sideways and hardly turns it; a pilot who leans at speed wants a curve.
/// Leaning on the spot is sliding, and stays that. `along` is how fast it flies
/// where its nose points.
pub fn lean(right: V, ahead: V, along: f32) -> f32 {
    // Standing on its nose or tail there is no curve to fly.
    if ahead[0].hypot(ahead[1]) < 0.75 {
        return 0.0;
    }
    let up = right[2].clamp(-1.0, 1.0).asin().to_degrees();
    let much = ((up.abs() - 6.0) / 29.0).clamp(0.0, 1.0);
    let quick = ((along - 8.0) / 12.0).clamp(0.0, 1.0);
    0.85 * much * quick * up.signum()
}

/// What turns its way after its nose in a curve: the change of its speed,
/// metres a second. It keeps how fast it is and only goes another way, level.
/// `input` is how far it is turned, either way.
pub fn follow(v: V, ahead: V, input: f32, dt: f32) -> V {
    let (fast, level) = (v[0].hypot(v[1]), ahead[0].hypot(ahead[1]));
    let along = (v[0] * ahead[0] + v[1] * ahead[1]) / level.max(1e-3);
    if input == 0.0 || level < 0.5 || along < 10.0 || dt <= 0.0 {
        return [0.0; 3];
    }
    let off = (v[0] * ahead[1] - v[1] * ahead[0]).atan2(v[0] * ahead[0] + v[1] * ahead[1]);
    // Never harder than two and a half times its weight.
    let most = (24.5 * dt / fast).min(0.5);
    let by = (off * (1.0 - (-2.2 * dt).exp())).clamp(-most, most) * input.abs().min(1.0).sqrt();
    let (sin, cos) = by.sin_cos();
    [v[0] * cos - v[1] * sin - v[0], v[0] * sin + v[1] * cos - v[1], 0.0]
}

/// How fast the added aircraft fly, by the setting: helicopters, jets with the
/// burner lit, metres a second; and what the push adds each second at first.
pub const SPEEDS: [&str; 3] = ["As the game", "Fast", "Very fast"];
const HELI_TOP: [f32; 3] = [0.0, 110.0, 140.0];
/// (The Su-57's physics hold 250 at 0x64, beside the usual limit of one turn a
/// second: by its place the body's top speed, read in the running game but not
/// yet flown up to. The highest setting stays just below it.)
const JET_TOP: [f32; 3] = [0.0, 220.0, 245.0];
const HELI_PULL: f32 = 8.0;
const JET_PULL: f32 = 16.0;
/// With the gear out a jet is not pushed beyond this.
const GEAR_TOP: f32 = 130.0;

/// The push that makes an aircraft as fast as it is set to be. What air and
/// title hold against it is not known: it is learned from how the speed grows.
#[derive(Clone, Copy, Debug)]
pub struct Surge {
    gain: f32,
    was: f32,
    waits: f32,
}

impl Surge {
    pub const NEW: Surge = Surge { gain: 1.0, was: 0.0, waits: 0.0 };

    /// How much faster this moment makes it, metres a second. `along` is how
    /// fast it goes where it is pushed, `share` how much the pilot wants.
    fn go(&mut self, along: f32, top: f32, pull: f32, share: f32, dt: f32) -> f32 {
        if dt <= 0.0 || share <= 0.0 || along >= top {
            (self.was, self.waits) = (along, 0.0);
            return 0.0;
        }
        // Wanted all the way, and not getting any faster: harder.
        self.waits += dt;
        if self.waits >= 0.5 {
            let grew = (along - self.was) / self.waits;
            if share > 0.8 && along < 0.96 * top && grew < 0.25 * pull * (1.0 - along / top) {
                self.gain = (self.gain * 1.12).min(4.0);
            } else if grew > pull {
                self.gain = (self.gain * 0.95).max(1.0);
            }
            (self.was, self.waits) = (along, 0.0);
        }
        // Less and less in the last tenth, so that it does not hunt.
        let near = ((top - along) / (0.1 * top)).clamp(0.0, 1.0);
        pull * self.gain * share.min(1.0) * near * dt
    }

    /// A helicopter's, level: only while its nose points down, as it flies.
    pub fn heli(&mut self, ahead: V, along: f32, how: usize, dt: f32) -> V {
        let (top, level) = (HELI_TOP[how.min(2)], ahead[0].hypot(ahead[1]));
        let down = (-ahead[2]).atan2(level).to_degrees();
        let share = if level < 0.5 || along < 8.0 { 0.0 } else { ((down - 3.0) / 11.0).clamp(0.0, 1.0) };
        let k = self.go(along, top, HELI_PULL, share, dt) / level.max(0.5);
        [ahead[0] * k, ahead[1] * k, 0.0]
    }

    /// A jet's, where its nose points: from four fifths of the throttle on.
    pub fn jet(&mut self, ahead: V, along: f32, throttle: f32, gear: bool, how: usize, dt: f32) -> V {
        let top = if gear { JET_TOP[how.min(2)].min(GEAR_TOP) } else { JET_TOP[how.min(2)] };
        let share = if along < 40.0 { 0.0 } else { ((throttle - 0.75) / 0.2).clamp(0.0, 1.0) };
        let k = self.go(along, top, JET_PULL, share, dt);
        ahead.map(|c| c * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL: [V; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn the_keys_are_free_in_the_air() {
        use crate::deck::keys::{Mode, Preset};
        let p = Preset::stock();
        for code in GUN_CODES[1..].iter().chain(&ROCKET_CODES) {
            assert!(p.uses(Mode::Air, *code).is_empty(), "{}", *code as char);
        }
        // Missiles, rockets and gun begin with a key and a button each.
        use crate::deck::missile;
        assert!(missile::KEY_CODES[0] != ROCKET_CODES[0] && ROCKET_CODES[0] != GUN_CODES[0]);
        assert!(missile::BUTTON_BITS[0] != ROCKET_BITS[0] && ROCKET_BITS[0] != GUN_BITS[0]);
    }

    #[test]
    fn it_fires_at_its_rate() {
        for fps in [18.0f32, 30.0, 60.0, 144.0] {
            let mut r = Ripple::NEW;
            let n: usize = (0..(4.0 * fps) as usize).map(|_| r.due(true, GUN_RATE, 1.0 / fps)).sum();
            assert!((40..=43).contains(&n), "{fps}: {n}");
        }
        // Tapped quickly it is no faster, and after a pause fires at once.
        let mut r = Ripple::NEW;
        let n: usize = (0..60).map(|i| r.due(i % 2 == 0, 10.0, 1.0 / 60.0)).sum();
        assert!(n <= 11, "{n}");
        r.due(false, 10.0, 1.0);
        assert_eq!((r.due(true, 10.0, 0.01), r.due(true, 10.0, 5.0)), (1, 3));
    }

    #[test]
    fn the_gun_follows_the_eyes_as_far_as_it_can() {
        let (d, there) = reach([0.6, 0.8, 0.0], LEVEL, APACHE.turns);
        assert!(there && long(sub(d, [0.6, 0.8, 0.0])) < 1e-4);
        // Behind it, straight up, straight down.
        for want in [[0.1, -1.0, 0.0], [0.0, 0.1, 1.0], [0.0, 0.1, -1.0]] {
            let (d, there) = reach(unit(want), LEVEL, APACHE.turns);
            assert!(!there && (long(d) - 1.0).abs() < 1e-4, "{want:?}");
        }
        assert!((reach([0.0, 0.0, 1.0], LEVEL, APACHE.turns).0[2] - 20f32.to_radians().sin()).abs() < 1e-3);
        // The Ka-52's: to the right as well, to the left not quite as far.
        let (r, l) = (reach([0.99, 0.14, 0.0], LEVEL, KA52.turns), reach([-0.99, 0.14, 0.0], LEVEL, KA52.turns));
        assert!(r.1 && !l.1 && (l.0[0] + 60f32.to_radians().sin()).abs() < 1e-3 && reach([-0.6, 0.8, 0.0], LEVEL, KA52.turns).1);
        for n in 0..500 {
            let d = scatter([0.0, 1.0, 0.0], LEVEL, n, 0.004);
            assert!((long(d) - 1.0).abs() < 1e-4 && long(sub(d, [0.0, 1.0, 0.0])) < 0.006);
        }
        assert_ne!(scatter([0.0, 1.0, 0.0], LEVEL, 1, 0.004), scatter([0.0, 1.0, 0.0], LEVEL, 2, 0.004));
    }

    #[test]
    fn four_shells_are_enough() {
        let mut w = Wounds::NEW;
        assert_eq!([w.hit([1, 1]), w.hit([1, 1]), w.hit([2, 1]), w.hit([1, 1]), w.hit([1, 1])], [false, false, false, false, true]);
        // Counted anew after that, and forgotten after a while.
        assert!(!w.hit([1, 1]) && w.0.len() == 2);
        w.go(COUNTS + 1.0);
        assert!(w.0.is_empty());
        // All looks beside lie within what counts as meant, all round.
        let looks: Vec<V> = (0..16).map(|n| beside(LEVEL, n)).collect();
        assert!(looks.iter().all(|d| (0.5..MEANT).contains(&d[1].acos().to_degrees())));
        for (i, a) in looks.iter().enumerate() {
            assert!(looks[..i].iter().all(|b| long(sub(*a, *b)) > 0.005));
        }
    }

    #[test]
    fn a_shell_arrives_in_its_time() {
        let mut s = Shell::new([0.0; 3], [0.0, 2.0, 0.0], Some(([0.0, 805.0, 0.0], [7, 8])));
        assert_eq!(s.who, [7, 8]);
        assert!(s.streak().is_none());
        let n = (1..500).find(|_| s.fly(0.01)).unwrap();
        assert!((99..=101).contains(&n) && long(sub(s.at, [0.0, 805.0, 0.0])) < 0.1 && s.streak().is_some());
        // Too near to go off, and one that meets nothing.
        assert!(Shell::new([0.0; 3], [0.0, 1.0, 0.0], Some(([0.0, 9.0, 0.0], [0; 2]))).hits.is_none());
        assert!(Shell::new([0.0; 3], [0.0, 1.0, 0.0], None).hits.is_none());
    }

    /// A helicopter that turns by itself up to `own`, as heavy at its ends as
    /// `inertia` says, with the help or without.
    fn turn(inertia: f32, own: f32, left: f32, fps: f32, secs: f32, speed: f32) -> (f32, f32) {
        let (mut t, mut h, mut w, dt) = (Turner::NEW, 1.0f32, 0.0f32, 1.0 / fps);
        let mut most = 0.0f32;
        for _ in 0..(secs * fps) as usize {
            let push = t.go([-h.sin(), h.cos(), 0.0], left, speed, dt);
            // Its own rotor, and the air that holds it.
            w += (own * left - w) * (1.0 - (-2.0 * dt).exp()) + push / inertia;
            h += w * dt;
            most = most.max(w.abs());
        }
        (w * left, most)
    }

    #[test]
    fn it_turns_faster_and_not_too_fast() {
        for fps in [20.0, 60.0, 120.0] {
            for left in [1.0, -1.0] {
                for inertia in [0.8, 1.9, 4.0] {
                    let (w, most) = turn(inertia, 0.4, left, fps, 5.0, 0.0);
                    assert!((1.5..=2.6).contains(&w) && most < 3.0, "{fps} {left} {inertia}: {w} {most}");
                }
            }
        }
        let fast = turn(1.9, 0.3, 1.0, 60.0, 5.0, 75.0).0;
        assert!((0.7..1.25).contains(&fast), "{fast}");
        // One whose own rotor does nothing at all turns as well.
        for left in [1.0, -1.0] {
            let w = turn(1.9, 0.0, left, 14.0, 4.0, 0.0).0;
            assert!((1.3..=2.6).contains(&w), "{left}: {w}");
        }
        // One that is quick enough by itself is left alone, and so is one the
        // player does not turn.
        assert!((turn(1.9, 2.6, 1.0, 60.0, 5.0, 0.0).0 - 2.6).abs() < 0.05);
        let mut t = Turner::NEW;
        for i in 0..50 {
            let h = i as f32 * 0.01;
            assert_eq!(t.go([-h.sin(), h.cos(), 0.0], 0.0, 0.0, 0.02), 0.0);
        }
        assert!((t.rate - 0.5).abs() < 0.05);
    }

    /// The Ka-52 as it was measured in the game on 25 December: a push of one
    /// metre a second at both ends turns it 9/8 of a radian a second, the air
    /// takes the turn away in 0.6 s, and its own tail does 0.6 a second. It gets
    /// to its speed and goes on through all directions, both ways. Pushed as up
    /// to 1.52, at a place that does not turn with it, it stops across the
    /// compass, as it did: west to the right, east to the left.
    #[test]
    fn it_turns_all_the_way_round() {
        use crate::deck::thrust::pair;
        let fly = |side: f32, from: f32, fps: f32, turns_too: bool| {
            let (mut t, mut h, mut w, dt) = (Turner::NEW, from.to_radians(), 0.0f32, 1.0 / fps);
            let start = h;
            let mut most = 0.0f32;
            for _ in 0..(6.0 * fps) as usize {
                let axes = [[h.cos(), h.sin(), 0.0], [-h.sin(), h.cos(), 0.0], [0.0, 0.0, 1.0]];
                let push = t.go(axes[1], side, 0.0, dt);
                let two = pair(axes, [-push, 0.0, 0.0], [0.0, 4.5, 0.0]);
                let at = |e: V| if turns_too { e } else { [0.0, 4.5 * dot(e, axes[1]).signum(), 0.0] };
                let turn: f32 = two.iter().map(|(p, e)| at(*e)[0] * p[1] - at(*e)[1] * p[0]).sum();
                w += turn / 8.0 + (0.6 * side - w / 0.6) * dt;
                h += w * dt;
                most = most.max(w.abs());
            }
            ((h - start).to_degrees(), h.to_degrees(), w, most)
        };
        for fps in [14.0f32, 27.0, 45.0, 90.0] {
            for from in [-54.0f32, 0.0, 100.0, 180.0, 260.0] {
                for side in [1.0f32, -1.0] {
                    let (went, _, w, most) = fly(side, from, fps, true);
                    assert!(went * side > 500.0 && (1.7..2.6).contains(&(w * side)) && most < 2.9, "{fps} {from} {side}: {went} {w} {most}");
                }
            }
            let (went, ends, ..) = fly(-1.0, -54.0, fps, false);
            assert!(went > -80.0 && (ends + 92.0).abs() < 15.0, "{fps}: {went} {ends}");
        }
    }

    /// What was wrong in 1.49: the other key while it still turned made it turn
    /// on, and a nudge the wrong way at the start decided the way.
    #[test]
    fn it_turns_the_way_the_player_wants() {
        for fps in [14.0f32, 30.0, 60.0, 144.0] {
            for own in [0.0f32, 0.2, 0.5] {
                let (mut t, mut h, mut w, dt) = (Turner::NEW, 0.3f32, -0.3f32, 1.0 / fps);
                let mut fly = |input: f32, secs: f32| {
                    let mut most = 0.0f32;
                    for _ in 0..(secs * fps) as usize {
                        let push = t.go([-h.sin(), h.cos(), 0.0], input, 0.0, dt);
                        w += (own * input - 0.6 * w) * dt + push / 1.9;
                        h += w * dt;
                        most = most.max(w.abs());
                    }
                    (w, most)
                };
                // It drifts to the right; then left, straight on to the right,
                // and nothing.
                let left = fly(1.0, 2.0);
                let right = fly(-1.0, 2.0);
                let let_go = fly(0.0, 1.5);
                assert!(left.0 > 0.8 && right.0 < -0.8, "{fps} {own}: {left:?} {right:?}");
                assert!(let_go.0.abs() < 0.2 && left.1.max(right.1).max(let_go.1) < 3.2, "{fps} {own}: {let_go:?}");
            }
        }
    }

    #[test]
    fn it_flies_faster_only_nose_down() {
        let nose = |deg: f32| [0.0, deg.to_radians().cos(), -deg.to_radians().sin()];
        let push = |deg: f32, along: f32, how: usize| Surge::NEW.heli(nose(deg), along, how, 0.1);
        for (deg, along, how) in [(0.0, 40.0, 1), (-20.0, 40.0, 1), (18.0, 110.0, 1), (18.0, 2.0, 1), (85.0, 40.0, 1), (18.0, 40.0, 0)] {
            assert_eq!(push(deg, along, how), [0.0; 3], "{deg} {along} {how}");
        }
        let s = push(18.0, 40.0, 1);
        assert!((s[1] - 0.8).abs() < 0.001 && s[2] == 0.0, "{s:?}");
        // A jet: with the throttle open, off the runway, wherever its nose is.
        let jet = |along: f32, throttle: f32, gear: bool, how: usize| long(Surge::NEW.jet(nose(-30.0), along, throttle, gear, how, 0.1));
        assert!(jet(100.0, 1.0, false, 1) > 1.5 && Surge::NEW.jet(nose(-30.0), 100.0, 1.0, false, 1, 0.1)[2] > 0.7);
        for (along, throttle, gear, how) in [(100.0, 0.7, false, 1), (30.0, 1.0, false, 1), (221.0, 1.0, false, 1), (131.0, 1.0, true, 2), (100.0, 1.0, false, 0)] {
            assert_eq!(jet(along, throttle, gear, how), 0.0, "{along} {throttle} {gear} {how}");
        }
    }

    /// Whatever the air holds against it, it gets near the speed it is set to,
    /// never beyond, and the engine it has is not made weaker.
    #[test]
    fn it_reaches_the_speed_it_is_set_to() {
        for fps in [14.0f32, 30.0, 60.0, 144.0] {
            // Its own engine alone makes it this fast, pulling so hard.
            for (own_top, own) in [(70.0f32, 9.0f32), (110.0, 14.0), (140.0, 22.0)] {
                for how in [1, 2] {
                    let (mut s, mut v, dt, mut most) = (Surge::NEW, 60.0f32, 1.0 / fps, 0.0f32);
                    for _ in 0..(90.0 * fps) as usize {
                        let push = long(s.jet([0.0, 1.0, 0.0], v, 1.0, false, how, dt));
                        v += (own - own * (v / own_top).powi(2)) * dt + push;
                        most = most.max(v);
                    }
                    let top = JET_TOP[how];
                    // The strongest it may push, against such air.
                    let can = own_top * ((own + JET_PULL * 4.0) / own).sqrt();
                    assert!(v > 0.88 * top.min(can) && most < top + 3.0, "{fps} {own_top} {how}: {v} {most} of {top}, could {can}");
                }
            }
        }
    }

    /// Leaning at speed turns the way it leans, and the way it flies comes
    /// round with the nose without getting slower.
    #[test]
    fn it_flies_a_curve_when_it_leans() {
        // The left side up is leaning to the right.
        let right = |deg: f32| [deg.to_radians().cos(), 0.0, -deg.to_radians().sin()];
        let ahead = [0.0, 1.0, 0.0];
        assert!(lean(right(30.0), ahead, 50.0) < -0.6 && lean(right(-30.0), ahead, 50.0) > 0.6);
        assert!(lean(right(30.0), ahead, 5.0) == 0.0 && lean(right(4.0), ahead, 50.0) == 0.0 && lean(right(70.0), ahead, 50.0) == -0.85);
        assert_eq!(lean(right(30.0), [0.0, 0.6, -0.8], 50.0), 0.0);
        for fps in [14.0f32, 60.0] {
            for side in [1.0f32, -1.0] {
                let dt = 1.0 / fps;
                let (mut v, mut h) = ([0.0f32, 50.0, 0.0], 0.0f32);
                for _ in 0..(3.0 * fps) as usize {
                    h += 0.7 * side * dt;
                    let d = follow(v, [-h.sin(), h.cos(), 0.0], 0.8 * side, dt);
                    v = add3(v, d);
                }
                let went = (-v[0]).atan2(v[1]);
                assert!((v[0].hypot(v[1]) - 50.0).abs() < 0.2, "{v:?}");
                assert!(went * side > 1.1 && went.abs() < h.abs(), "{fps} {side}: {went} of {h}");
            }
        }
        assert_eq!(follow([0.0, 50.0, 0.0], [0.6, 0.8, 0.0], 0.0, 0.05), [0.0; 3]);
        assert_eq!(follow([5.0, 3.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.05), [0.0; 3]);
    }

    fn add3(a: V, b: V) -> V {
        std::array::from_fn(|i| a[i] + b[i])
    }
}
