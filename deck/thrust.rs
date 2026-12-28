// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Nozzles that steer: what the moving nozzles and front panels of the added
//! jets do to their flight. The title flies them as the jet they are made
//! after, whose nozzles stand still. No game in here: only how a jet turns now,
//! where its nozzles point, and what push that asks for.
//!
//! A nozzle that points up pushes the tail down and the nose up; the left one
//! down and the right one up roll it to the right; both to the right turn its
//! nose there. The F-22's only go up and down, the Su-57's every way.

use super::missile::{V, dot, long, sub};

/// How fast nozzles alone can turn a jet, radians a second: nose up or down,
/// about its length, to a side; and how quickly it gets there.
const RATES: V = [1.5, 3.0, 0.7];
const QUICK: V = [2.4, 5.0, 1.2];
/// What the pilot and the wings bear, in weights: nose up or down, to a side.
const BEARS: [f32; 2] = [9.0, 4.0];
const WEIGHT: f32 = 9.81;
/// Slower than this the limit above no longer grows, metres a second.
const SLOW: f32 = 40.0;
/// How far from its middle a pair of pushes acts, metres: nose and tail, the
/// two wings.
pub const ENDS: f32 = 4.5;
pub const WINGS: f32 = 3.0;
/// A nozzle that points less than this part of its way is not steering.
const DEAD: f32 = 0.06;

/// Two pushes against each other at the two ends of a line through an aircraft,
/// so that it turns and does not drift: which way each pushes and where it
/// acts, counted from the aircraft's middle, both in the WORLD's directions.
/// `push` and `end` are in its own (right, ahead, up).
///
/// The title's APPLY_FORCE_TO_ENTITY can turn the push with the entity, but
/// never the place (0x3C36EF6 in 1.0.2.1: place + where the entity is, no more).
/// Up to 1.52 the place was handed over as if it were turned too: the push at
/// the nose acted to the north of the helicopter, wherever that pointed. It
/// turned one that flew north, not one that flew east or west, and the wrong
/// way round one that flew south.
pub fn pair(axes: [V; 3], push: V, end: V) -> [(V, V); 2] {
    let out = |p: V| -> V { std::array::from_fn(|i| axes[0][i] * p[0] + axes[1][i] * p[1] + axes[2][i] * p[2]) };
    let (p, e) = (out(push), out(end));
    [(p, e), (p.map(|c| -c), e.map(|c| -c))]
}

/// Where the nozzles point, each -1 to 1: nose up, roll to the right, nose to
/// the right; and how hard the engines blow, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Points {
    pub way: V,
    pub blow: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Steer {
    was: Option<[V; 3]>,
    /// How fast it turns: nose up, to the right about its length, nose to the
    /// right, radians a second.
    pub rate: V,
    /// What one radian a second takes at the ends: learned, for how heavy it is
    /// there is not known here.
    gain: V,
    held: V,
}

impl Steer {
    pub const NEW: Steer = Steer { was: None, rate: [0.0; 3], gain: [1.4, 0.7, 1.4], held: [0.0; 3] };

    /// For the next moment it flies: only what was learned stays.
    pub fn anew(self) -> Steer {
        Steer { gain: self.gain, ..Steer::NEW }
    }

    /// How fast nozzles that point all the way may turn it at this speed.
    pub fn most(speed: f32) -> V {
        let by = |bears: f32| bears * WEIGHT / speed.max(SLOW);
        [RATES[0].min(by(BEARS[0])), RATES[1], RATES[2].min(by(BEARS[1]))]
    }

    /// The pushes for nose up, roll and nose to the right, metres a second at
    /// one end (the other gets the same the other way). It never holds a jet
    /// back that turns faster by itself. `axes` are right, ahead and up.
    pub fn go(&mut self, axes: [V; 3], points: Points, speed: f32, dt: f32) -> V {
        if dt <= 0.0 {
            return [0.0; 3];
        }
        let Some(was) = self.was.replace(axes) else { return [0.0; 3] };
        let (ahead, right) = (sub(axes[1], was[1]), sub(axes[0], was[0]));
        let now = [dot(ahead, axes[2]) / dt, -dot(right, axes[2]) / dt, dot(ahead, axes[0]) / dt];
        // A jump is a new place, not a turn.
        if now.iter().any(|r| !r.is_finite() || r.abs() > 12.0) {
            return [0.0; 3];
        }
        let share = 1.0 - (-dt * 22.0).exp();
        let most = Steer::most(speed);
        let blow = points.blow.clamp(0.0, 1.0);
        std::array::from_fn(|i| {
            self.rate[i] += (now[i] - self.rate[i]) * share;
            let way = points.way[i].clamp(-1.0, 1.0);
            if way.abs() < DEAD || blow <= 0.0 {
                self.held[i] = 0.0;
                return 0.0;
            }
            if self.held[i] * way < 0.0 {
                self.held[i] = 0.0;
            }
            self.held[i] += dt * way.signum();
            let want = way.abs() * most[i] * blow;
            let short = want - self.rate[i] * way.signum();
            if short <= 0.0 {
                // Well over: what was learned was too much.
                if short < -0.2 * want {
                    self.gain[i] = (self.gain[i] * (1.0 - 1.5 * dt)).max(0.5 * Steer::NEW.gain[i]);
                }
                return 0.0;
            }
            // Held for a while and still far off: more is needed than thought.
            if self.held[i].abs() > 0.5 && short > 0.35 * want {
                self.gain[i] = (self.gain[i] * (1.0 + 0.8 * dt)).min(3.0 * Steer::NEW.gain[i]);
            }
            (short * 5.0).min(QUICK[i] * blow) * dt * self.gain[i] * way.signum()
        })
    }
}

/// The lift of the front panels when they go down: the way it flies follows the
/// nose sooner. The change of its speed; how fast it is stays. `pulls` is how
/// many weights they add.
pub fn bend(v: V, ahead: V, pulls: f32, dt: f32) -> V {
    let speed = long(v);
    if speed < SLOW || pulls <= 0.0 || dt <= 0.0 || dot(v, ahead) < 0.5 * speed {
        return [0.0; 3];
    }
    let way = v.map(|c| c / speed);
    let off = dot(ahead, way);
    let side: V = std::array::from_fn(|i| ahead[i] - way[i] * off);
    let far = long(side);
    if far < 1e-4 {
        return [0.0; 3];
    }
    let by = (speed * far.atan2(off) * (1.0 - (-2.0 * dt).exp())).min(pulls * WEIGHT * dt);
    let new: V = std::array::from_fn(|i| v[i] + side[i] / far * by);
    let keeps = speed / long(new);
    std::array::from_fn(|i| new[i] * keeps - v[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cross(a: V, b: V) -> V {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }

    /// Turned about its own lines by so much: nose up, roll and nose to the
    /// right, radians.
    fn turned(axes: [V; 3], by: V) -> [V; 3] {
        // About the right: nose up. About ahead: the right side down. About up,
        // the other way round: nose to the right.
        let line: V = std::array::from_fn(|i| axes[0][i] * by[0] + axes[1][i] * by[1] - axes[2][i] * by[2]);
        let angle = long(line);
        if angle < 1e-9 {
            return axes;
        }
        let k = line.map(|c| c / angle);
        let (sin, cos) = angle.sin_cos();
        axes.map(|a| {
            let (c, d) = (cross(k, a), dot(k, a));
            std::array::from_fn(|i| a[i] * cos + c[i] * sin + k[i] * d * (1.0 - cos))
        })
    }

    const LEVEL: [V; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    /// A jet as heavy at its ends as `heavy` says, which the title turns by
    /// itself up to `own` times the way the nozzles point and holds against
    /// everything else.
    fn fly(points: Points, heavy: V, own: V, speed: f32, fps: f32, secs: f32) -> (V, V) {
        let (mut s, mut axes, mut w, dt) = (Steer::NEW, LEVEL, [0.0f32; 3], 1.0 / fps);
        let mut most = [0.0f32; 3];
        for _ in 0..(secs * fps) as usize {
            let push = s.go(axes, points, speed, dt);
            for i in 0..3 {
                w[i] += (own[i] * points.way[i] - w[i]) * (1.0 - (-1.5 * dt).exp()) + push[i] / heavy[i];
                most[i] = most[i].max(w[i].abs());
            }
            axes = turned(axes, w.map(|c| c * dt));
        }
        (w, most)
    }

    #[test]
    fn nozzles_turn_it_the_way_they_point() {
        for fps in [14.0f32, 30.0, 60.0, 144.0] {
            for heavy in [[1.5, 0.7, 1.6], [2.4, 1.1, 2.6], [4.5, 2.0, 4.5]] {
                for i in 0..3 {
                    for way in [1.0f32, -1.0] {
                        let mut p = Points { way: [0.0; 3], blow: 1.0 };
                        p.way[i] = way;
                        let (w, most) = fly(p, heavy, [0.3, 0.8, 0.1], 60.0, fps, 2.5);
                        let can = Steer::most(60.0)[i];
                        assert!((0.55 * can..1.35 * can).contains(&(w[i] * way)), "{fps} {heavy:?} {i} {way}: {w:?} of {can}");
                        assert!(most[i] < 1.5 * can, "{fps} {heavy:?} {i}: {most:?} of {can}");
                        // And only that way.
                        assert!((0..3).filter(|j| *j != i).all(|j| most[j] < 0.12), "{fps} {i}: {most:?}");
                    }
                }
            }
        }
    }

    /// However it lies, a pair turns it about the same line of its own, as
    /// hard, and does not move it.
    #[test]
    fn a_pair_turns_it_however_it_lies() {
        for (roll, nose, heading) in [(0.0f32, 0.0f32, 0.0f32), (0.0, 0.0, 90.0), (0.0, 0.0, 180.0), (0.0, 0.0, -90.0), (40.0, -30.0, 137.0), (-70.0, 55.0, -20.0), (180.0, 10.0, 250.0)] {
            let mut axes = LEVEL;
            for by in [[0.0, 0.0, heading.to_radians()], [nose.to_radians(), 0.0, 0.0], [0.0, roll.to_radians(), 0.0]] {
                axes = turned(axes, by);
            }
            for (push, end, about, how) in [
                ([0.0, 0.0, 1.0], [0.0, ENDS, 0.0], axes[0], ENDS),
                ([0.0, 0.0, -1.0], [WINGS, 0.0, 0.0], axes[1], WINGS),
                ([1.0, 0.0, 0.0], [0.0, ENDS, 0.0], axes[2].map(|c| -c), ENDS),
            ] {
                let two = pair(axes, push, end);
                let sum: V = std::array::from_fn(|i| two[0].0[i] + two[1].0[i]);
                assert!(long(sum) < 1e-6);
                let turn: V = std::array::from_fn(|i| cross(two[0].1, two[0].0)[i] + cross(two[1].1, two[1].0)[i]);
                assert!((dot(turn, about) - 2.0 * how).abs() < 1e-4 && (long(turn) - 2.0 * how).abs() < 1e-4, "{roll} {nose} {heading}: {turn:?}");
            }
        }
    }

    #[test]
    fn it_only_helps() {
        let full = Points { way: [1.0; 3], blow: 1.0 };
        // Engines off, nozzles straight, the first moment, a jump: nothing.
        let mut s = Steer::NEW;
        assert_eq!(s.go(LEVEL, full, 60.0, 0.03), [0.0; 3]);
        assert_eq!(s.go(LEVEL, Points { blow: 0.0, ..full }, 60.0, 0.03), [0.0; 3]);
        assert_eq!(s.go(LEVEL, Points { way: [0.03, -0.03, 0.0], blow: 1.0 }, 60.0, 0.03), [0.0; 3]);
        assert_eq!(s.go(turned(LEVEL, [2.0, 0.0, 0.0]), full, 60.0, 0.03), [0.0; 3]);
        assert_eq!(s.go(LEVEL, full, 60.0, 0.0), [0.0; 3]);
        // One that turns faster by itself is left alone.
        let p = Points { way: [1.0, 0.0, 0.0], blow: 1.0 };
        let (w, _) = fly(p, [2.4, 1.1, 2.6], [2.5, 0.0, 0.0], 60.0, 60.0, 3.0);
        assert!((w[0] - 2.5).abs() < 0.05, "{w:?}");
        // The harder they blow the more they turn it.
        let at = |blow: f32| fly(Points { way: [1.0, 0.0, 0.0], blow }, [2.4, 1.1, 2.6], [0.0; 3], 60.0, 60.0, 2.5).0[0];
        assert!(at(1.0) > 1.5 * at(0.5) && at(0.5) > 0.2, "{} {}", at(1.0), at(0.5));
        // No more than nine weights, however fast.
        for v in [20.0f32, 60.0, 120.0, 200.0, 320.0] {
            let most = Steer::most(v);
            assert!(v < SLOW || most[0] * v < 9.01 * WEIGHT, "{v}: {most:?}");
        }
        assert!(Steer::most(200.0)[0] < 0.45 && Steer::most(50.0)[0] == 1.5);
    }

    #[test]
    fn front_panels_bend_its_way() {
        let nose = |deg: f32| [0.0, deg.to_radians().cos(), deg.to_radians().sin()];
        for fps in [14.0f32, 60.0] {
            let mut v = [0.0f32, 100.0, 0.0];
            for _ in 0..fps as usize {
                let d = bend(v, nose(30.0), 3.0, 1.0 / fps);
                assert!(long(d) <= 3.05 * WEIGHT / fps, "{d:?}");
                v = std::array::from_fn(|i| v[i] + d[i]);
            }
            let climbs = v[2].atan2(v[1]).to_degrees();
            assert!((long(v) - 100.0).abs() < 0.05 && (12.0..18.0).contains(&climbs), "{fps}: {v:?} {climbs}");
        }
        for (v, a, p) in [([0.0, 100.0, 0.0], nose(0.0), 3.0), ([0.0, 20.0, 0.0], nose(30.0), 3.0), ([0.0, 100.0, 0.0], nose(30.0), 0.0), ([0.0, -100.0, 0.0], nose(0.0), 3.0)] {
            assert_eq!(bend(v, a, p, 0.03), [0.0; 3]);
        }
    }
}
