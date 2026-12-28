// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The nozzles of the F-22 (two flat ones) and of the Su-57 (two round ones).
//! The jets' files hang them on joints the title does not know by name (second
//! airbrakes, exhaust, wing pieces of the jet they are made after). The
//! first airbrakes it does know, and puts back every frame: what hung on them
//! stood still.
//! Here they move: they follow the stick as the tail does, close for cruising
//! and stand open for the afterburner, the turbines turn, and the fire comes
//! out of the hull, where it waits unseen while nothing burns. The round ones
//! have petals that open on hinges, and each goes its own way: up and down with
//! its side's tail and with the roll, sideways with the rudders.
//!
//! Once a frame for each of those jets, at the place where the title turns its
//! gear doors, and by the title's own routine for that. The numbers can be
//! changed while the game runs: `vdf22.nozzle.txt` beside the pack.

use super::*;

#[path = "aircraft_rotor.rs"]
mod rotor;
pub(super) use rotor::known as turns;
#[path = "aircraft_car.rs"]
pub(in crate::game) mod car;

/// The title goes through its vehicles here, once a frame: push rsi; push rdi;
/// sub rsp, 28h; then it reads the vehicle's number (+9C).
const EACH: (usize, &[u8]) = (0x528_A6C0, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0xB9, 0x9C, 0, 0, 0, 0x48, 0x89, 0xCE, 0x89, 0xF9]);
/// Sets joints: the vehicle's body, 1, the settings, how many, and whether
/// what hangs on the vehicle is told. A joint the body does not keep (a jet
/// parked far away has only some) is passed over.
const SET: (usize, &[u8]) = (0x4E2_A370, &[
    0x48, 0x83, 0xEC, 0x58, 0x8A, 0x84, 0x24, 0x80, 0, 0, 0, 0x4C, 0x8D, 0x54, 0x24, 0x40, 0xC5, 0xF8, 0x57, 0xC0,
    0xC6, 0x44, 0x24, 0x28, 1, 0xC4, 0xC1, 0x78, 0x29, 2, 0x4C, 0x89, 0x54, 0x24, 0x20, 0x88, 0x44, 0x24, 0x30, 0xE8,
]);
/// From a vehicle's number to the record whose +18 is its body, or zero.
const BODY: (usize, &[u8]) = (0x4E2_5990, &[
    0xB8, 0x11, 5, 0, 0, 0x48, 0x8D, 0x15, 0x14, 0x9A, 0xD9, 5, 0xC4, 0xE2, 0x78, 0xF7, 0xC1, 0x4C, 0x69, 0xC0, 0x38, 2, 0, 0,
    0x41, 0x8B, 0x44, 0x10, 0x14, 0x85, 0xC0, 0x74, 0x41, 0x4C, 1, 0xC2, 0x44, 0x0F, 0xB6, 0x42, 0x61,
]);
/// How a joint of a body stands now: the body, the joint, where it goes.
const JOINT: (usize, &[u8]) = (0x4F5_3410, &[
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0xB9, 0x70, 1, 0, 0, 0x4C, 0x89, 0xC6, 0x48, 0x85, 0xFF, 0x0F, 0x84,
]);

/// The joints, by their numbers in the jet's file: wing_l_mesh, airbrake_l2,
/// wing_r_mesh, airbrake_r2, the two airbrake meshes, exhaust_nozzle_01 and
/// its skin joint, afterburner, overheat; and the tail, which the title moves.
const UPPER: u32 = 147;
const LOWER: u32 = 4;
const HOT_UPPER: u32 = 161;
const HOT_LOWER: u32 = 7;
const FAN_LEFT: u32 = 3;
const FAN_RIGHT: u32 = 6;
const FIRE: u32 = 20;
const EMBER: u32 = 21;
const FLAME_LEFT: u32 = 1;
const FLAME_RIGHT: u32 = 78;
const TAIL: u32 = 15;

/// Where they are in the jet, metres (right, ahead, up), as nozzle.py has
/// them: the flaps' hinge lines and the middle between them, the glowing skins'
/// and the fire's way out of the hull, an engine's middle.
const HINGE: f32 = -5.613_33;
const UP: f32 = 0.482_77;
const MIDDLE: f32 = 0.175_80;
const DOWN: f32 = -0.131_17;
const SIDE: f32 = 0.546_58;
const FAN: f32 = -4.163_74;
const FLAME: f32 = -6.240_07;
const HOT_WAY: f32 = 2.472_83;
const FIRE_AT: f32 = -4.402_50;
const FIRE_WAY: f32 = 2.063_53;
const EMBER_AT: f32 = -4.061_42;
const EMBER_WAY: f32 = 1.108_51;
/// The glowing skins are made for flaps that stand this far open, degrees.
const HOT_AT: f32 = 10.0;

/// The Su-57's, left and right: each nozzle swings as a whole (section and
/// hoops on one joint), its sixteen petals open on hinges, two and two on a
/// joint, the turbine turns in it, and it has a fire and embers of its own.
/// The petals' are the LAZER's gear struts, hung on the jet itself. Only joints
/// that carried something in the LAZER will do: what hangs on another (there
/// are some that only aim) is never drawn. fire.py has the same list.
const SWING: [u32; 2] = [4, 7];
const PETALS: [[u32; 8]; 2] = [[3, 31, 36, 55, 81, 83, 107, 108], [6, 41, 56, 85, 90, 92, 122, 123]];
const WHEEL: [u32; 2] = [147, 161];
const FIRES: [u32; 2] = [20, 21];
const EMBERS: [u32; 2] = [22, 23];
const FLAMES: [u32; 2] = [FLAME_LEFT, FLAME_RIGHT];
/// Its front flaps, left and right: the slats before the wings (the LAZER's
/// fuel tanks) and the LEVCONs before them (its nose and engine); the right
/// ones' back edges, which they turn about, from the inner to the outer end.
const SLATS: [u32; 2] = [146, 160];
const LEVCONS: [u32; 2] = [77, 19];
const SLAT: [[f32; 3]; 2] = [[2.615_2, -0.414_5, 0.234_7], [5.397_6, -3.605_3, 0.205_7]];
const LEVCON: [[f32; 3]; 2] = [[1.077_0, 1.540_7, 0.252_6], [2.463_5, 0.404_9, 0.234_7]];
/// How far their front edges go down, degrees: with the gear out, pulling hard
/// and pushing hard. A slat never goes above the wing. A LEVCON goes both ways:
/// sharply down in slow and steep flight, as the pictures show, and up
/// when the nose is pushed down. Nobody has published its angles; these are an
/// arc of thirty degrees.
const SLAT_DOWN: [f32; 3] = [17.0, 17.0, 0.0];
const LEVCON_DOWN: [f32; 3] = [16.0, 20.0, -10.0];
/// The main legs and their doors, how they stand with the gear out: folded and
/// closed each is turned by a hundred degrees.
const LEGS: [(u32, [f32; 4]); 4] =
    [(98, [0.0, -0.382_7, 0.0, 0.923_9]), (113, [0.0, 0.382_7, 0.0, 0.923_9]), (33, [0.0, 0.0, 0.0, 1.0]), (38, [0.0, 0.0, 0.0, 1.0])];
const LEG_FOLDS: f32 = 100.0;
/// The nose leg folds by 120 degrees in the title, which its maker drew for
/// 106: folded, its upper end came out through the door. The wheel stays with
/// the title; the leg, on a joint of its own, is turned back about the axle by
/// what is too much. How the title's joint rests, ours on it, and the axle.
const NOSE_LEG: (u32, [f32; 4]) = (42, [0.0, 0.0, 1.0, 0.0]);
const NOSE_FOLDS: f32 = 120.0;
const NOSE_MADE: f32 = 106.0;
const NOSE_OLEO: u32 = 43;
const OLEO_AT: [f32; 3] = [0.0, 0.725_4, -0.318_0];
const AXLE_AT: [f32; 3] = [0.0, 0.432_0, -1.060_1];
/// Where, metres: the line they swing about, an engine's middle; and how far
/// behind that line hinges, turbine, fire, embers and the edge are.
const R_LINE: f32 = -6.138_7;
const R_SIDE: f32 = 1.149_3;
const R_MIDDLE: f32 = 0.146_5;
const R_PETALS: f32 = 0.536_3;
const R_WHEEL: f32 = 0.358_1;
const R_FIRE: f32 = 0.580_0;
const R_EMBER: f32 = 0.580_0;
const R_EDGE: f32 = 1.360_0;
/// How far ahead of their places fire and embers wait.
const R_WAY: f32 = 3.41;
/// How far from an engine's middle the petals are hinged, how long they are and
/// how wide the way out is at rest, metres (half).
const R_RIM: f32 = 0.500_5;
const R_LONG: f32 = 0.832;
const R_OUT: f32 = 0.344;
/// How far the petals stand open cruising and burning, degrees; idling they are
/// as they were made. And how far outward the nozzles point while they burn.
const R_SHUT: f32 = -5.0;
const R_OPEN: f32 = 5.5;
const R_SPLAY: f32 = 2.5;
/// How far they swing at most, up or down and sideways.
const R_MOST: [f32; 2] = [20.0, 12.0];

/// What the title moves when the stick is moved: the two tails, the two
/// ailerons, the two rudders, and how those four stand at rest.
const TAILS: [u32; 2] = [TAIL, 17];
const AILERONS: [(u32, [f32; 4]); 2] = [(140, [0.0, 0.0, -0.080_0, 0.996_8]), (154, [0.0, 0.0, 0.080_0, 0.996_8])];
const RUDDERS: [(u32, [f32; 4]); 2] = [(126, [0.0, -0.199_1, 0.0, 0.980_0]), (132, [0.0, 0.199_1, 0.0, 0.980_0])];

/// One turn after another: first `b`, then `a`.
fn both(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let ([x, y, z, w], [i, j, k, r]) = (a, b);
    [w * i + x * r + y * k - z * j, w * j - x * k + y * r + z * i, w * k + x * j - y * i + z * r, w * r - x * i - y * j - z * k]
}

/// So many degrees about a line of length one.
fn about(line: [f32; 3], degrees: f32) -> [f32; 4] {
    let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
    [line[0] * sin, line[1] * sin, line[2] * sin, cos]
}

fn turned(q: [f32; 4], p: [f32; 3]) -> [f32; 3] {
    let c = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let v = [q[0], q[1], q[2]];
    let t = c(v, p).map(|x| 2.0 * x);
    let u = c(v, t);
    [0, 1, 2].map(|i| p[i] + q[3] * t[i] + u[i])
}

/// How a joint is turned from its rest.
fn from_rest(rest: [f32; 4], is: [f32; 4]) -> [f32; 4] {
    both([-rest[0], -rest[1], -rest[2], rest[3]], is)
}

/// How far the petals stand open, degrees, when the F-22's flaps stand so.
fn petals(open: f32) -> f32 {
    let [idle, cruise, burn] = TUNE.flaps;
    if open < idle { R_SHUT * ((idle - open) / (idle - cruise)).min(1.2) } else { R_OPEN * ((open - idle) / (burn - idle)).min(1.2) }
}

/// The two kinds of nozzle there are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Flat,
    Round,
}

/// The jets that have them, by the names in their packs; paints of one jet
/// begin alike.
const JETS: [(&str, Kind); 5] =
    [("vdf22", Kind::Flat), ("vdsu57", Kind::Round), ("vdsu57v", Kind::Round), ("vdsu57c", Kind::Round), ("vdsu57n", Kind::Round)];

/// Whether a pack's vehicle of this name is one of them.
pub(super) fn known(name: &str) -> bool {
    JETS.iter().any(|j| j.0 == name)
}

/// Those that do not hang on the jet itself but on its wings, which stand
/// still: where these are, metres.
const WINGS: [(u32, [f32; 3]); 4] =
    [(147, [-1.401, -0.878, 0.158]), (161, [1.401, -0.878, 0.158]), (146, [-1.401, -0.878, 0.158]), (160, [1.401, -0.878, 0.158])];

/// One setting, as the title's routine takes it: a turn, a place on the joint
/// above, the joint with the title's own mark for vehicles, a size.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C, align(16))]
struct Set {
    turn: [f32; 4],
    place: [f32; 3],
    what: u32,
    size: [f32; 4],
}

impl Set {
    const fn new(joint: u32, turn: [f32; 4], place: [f32; 3]) -> Set {
        Set { turn, place, what: joint << 16 | 0x200, size: [1.0; 4] }
    }

    /// Whether it can be handed to the title: a joint's number with the mark for
    /// vehicles, and numbers that are some.
    fn sound(&self) -> bool {
        self.what & 0xFFFF == 0x200 && self.what >> 16 < 1024 && self.turn.iter().chain(&self.place).chain(&self.size).all(|x| x.is_finite())
    }

    /// Whether a joint that was set like this and now reads as `is` was left
    /// alone: half a degree and half a centimetre.
    fn stands(&self, is: &Set) -> bool {
        let same = self.turn.iter().zip(&is.turn).map(|(a, b)| a * b).sum::<f32>().abs();
        same > 0.99999 && self.place.iter().zip(&is.place).all(|(a, b)| (a - b).abs() < 0.005)
    }
}

/// What can be changed in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tune {
    /// How far the flaps stand open idling, cruising, burning.
    flaps: [f32; 3],
    /// The parts of full throttle between which the afterburner lights.
    fire: [f32; 2],
    /// How much of the tail's turn the flaps follow.
    follow: f32,
    /// Turns of the turbine in a second.
    turbine: f32,
    /// Whether the title's flame is drawn outside the afterburner too.
    always: bool,
}

const TUNE: Tune = Tune { flaps: [7.0, -1.5, HOT_AT], fire: [0.80, 0.93], follow: 1.0, turbine: 0.33, always: false };

impl Tune {
    /// `word number...` lines, `#` begins a remark. None when one is not
    /// understood or out of all bounds.
    fn read(text: &str) -> Option<Tune> {
        let mut t = TUNE;
        for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()) {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            let n: Vec<f32> = words.map(|w| w.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
            match (name, n.as_slice()) {
                ("flaps", &[a, b, c]) if [a, b, c].iter().all(|v| (-4.0..=12.0).contains(v)) => t.flaps = [a, b, c],
                ("fire", &[a, b]) if 0.05 <= a && a < b && b <= 1.0 => t.fire = [a, b],
                ("follow", &[a]) if (0.0..=1.0).contains(&a) => t.follow = a,
                ("turbine", &[a]) if (0.0..=20.0).contains(&a) => t.turbine = a,
                ("always", &[a]) => t.always = a != 0.0,
                _ => return None,
            }
        }
        Some(t)
    }

    /// How far open the flaps stand at a part of full throttle.
    fn open(&self, throttle: f32) -> f32 {
        let [idle, cruise, burn] = self.flaps;
        let [from, to] = self.fire;
        if throttle < from {
            mix(idle, cruise, smooth(0.08, 0.40_f32.min(from), throttle))
        } else {
            mix(cruise, burn, smooth(from, to, throttle))
        }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a jet's nozzles show at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    /// How far the back ends point up with the stick, degrees.
    stick: f32,
    /// The round ones': the same for the left and the right one, and how far
    /// both point to the right.
    sides: [f32; 2],
    yaw: f32,
    /// The Su-57's front flaps: how far slats and LEVCONs are down, degrees.
    front: [f32; 2],
    /// How far the flaps stand open.
    open: f32,
    /// How far the fire is out, and how far the engine runs: the embers glow and
    /// a ring of small flames stands behind the holders; 0 to 1.
    fire: f32,
    ember: f32,
    /// The turbines' turn, and the fire's: it is half a turn or none, which
    /// shows the same body with another picture.
    fan: f32,
    over: bool,
    /// A little back and forth of the fire, metres.
    shake: f32,
}

impl Look {
    /// About the line through a hinge: the back end goes up.
    fn raised(degrees: f32) -> [f32; 4] {
        let half = -degrees.to_radians() / 2.0;
        [half.sin(), 0.0, 0.0, half.cos()]
    }

    /// How far the small flames are out.
    fn pilot(&self) -> f32 {
        smooth(0.45, 0.65, self.ember)
    }

    fn sets(&self, kind: Kind) -> Vec<Set> {
        let sets = match kind {
            Kind::Flat => self.flat().to_vec(),
            Kind::Round => self.round(),
        };
        // From places in the jet to places on the joint above.
        let on_its_own = |s: Set| match WINGS.iter().find(|w| w.0 == s.what >> 16) {
            Some((_, on)) => Set { place: std::array::from_fn(|i| s.place[i] - on[i]), ..s },
            None => s,
        };
        sets.into_iter().map(on_its_own).collect()
    }

    fn round(&self) -> Vec<Set> {
        let mut all = Vec::with_capacity(30);
        let open = petals(self.open);
        for (i, out) in [-1.0f32, 1.0].into_iter().enumerate() {
            // First up or down, then sideways.
            let swung = |part: f32| both(about([0.0, 0.0, 1.0], (self.yaw + out * R_SPLAY * self.fire) * part), Self::raised(self.sides[i] * part));
            let swing = swung(1.0);
            let line = [out * R_SIDE, R_LINE, R_MIDDLE];
            // A place in the nozzle, seen from the middle of that line.
            let at = |p: [f32; 3]| {
                let p = turned(swing, p);
                [0, 1, 2].map(|c| line[c] + p[c])
            };
            all.push(Set::new(SWING[i], swing, line));
            for (k, joint) in PETALS[i].into_iter().enumerate() {
                // Where round the nozzle the pair stands; the right one is the
                // left one in a mirror.
                let (sin, cos) = (11.25 + 45.0 * k as f32).to_radians().sin_cos();
                let cos = -out * cos;
                all.push(Set::new(joint, both(swing, about([-sin, 0.0, cos], open)), at([R_RIM * cos, -R_PETALS, R_RIM * sin])));
            }
            // First the wheel turns in the nozzle, then the nozzle swings.
            all.push(Set::new(WHEEL[i], both(swing, about([0.0, 1.0, 0.0], out * self.fan * 360.0)), at([0.0, -R_WHEEL, 0.0])));
            for (joint, back, how) in [(FIRES[i], R_FIRE, self.fire), (EMBERS[i], R_EMBER, self.pilot())] {
                // It swings only as far as it is out: what waits in the hull
                // would come through its skin.
                let swing = swung(how);
                let [x, y, z] = turned(swing, [0.0, -back, 0.0]);
                // Half a turn about its length shows it with another picture.
                let over = both(swing, about([0.0, 1.0, 0.0], if self.over { 180.0 } else { 0.0 }));
                all.push(Set::new(joint, over, [line[0] + x, line[1] + y + R_WAY * (1.0 - how) + self.shake * how, line[2] + z]));
            }
            all.push(Set::new(FLAMES[i], swing, at([0.0, -R_EDGE, 0.0])));
            for (joint, [near, far], down) in [(SLATS[i], SLAT, self.front[0]), (LEVCONS[i], LEVCON, self.front[1])] {
                // The left one's line is the right one's in a mirror.
                let way = [far[0] - near[0], out * (far[1] - near[1]), out * (far[2] - near[2])];
                let long = way.iter().map(|x| x * x).sum::<f32>().sqrt();
                let middle = [out * (near[0] + far[0]) / 2.0, (near[1] + far[1]) / 2.0, (near[2] + far[2]) / 2.0];
                all.push(Set::new(joint, about(way.map(|x| x / long), -down), middle));
            }
        }
        all
    }

    fn flat(&self) -> [Set; 10] {
        let about = |turn: f32| [0.0, (turn * std::f32::consts::PI).sin(), 0.0, (turn * std::f32::consts::PI).cos()];
        let still = [0.0, 0.0, 0.0, 1.0];
        // The skins fit only flaps that are all the way open; before that they
        // would lie in or over them.
        let hot = self.fire > 0.97 && (self.open - HOT_AT).abs() < 0.35;
        let skin = |joint, z: f32| if hot { Set::new(joint, Self::raised(self.stick), [0.0, HINGE, z]) } else { Set::new(joint, still, [0.0, HINGE + HOT_WAY, z]) };
        let (sin, cos) = self.stick.to_radians().sin_cos();
        let back = FLAME - HINGE;
        let flame = |joint, x| Set::new(joint, Self::raised(self.stick), [x, HINGE + back * cos, MIDDLE - back * sin]);
        let burning = if self.fire > 0.0 { self.shake * self.fire } else { 0.0 };
        [
            Set::new(UPPER, Self::raised(self.stick + self.open), [0.0, HINGE, UP]),
            Set::new(LOWER, Self::raised(self.stick - self.open), [0.0, HINGE, DOWN]),
            skin(HOT_UPPER, UP),
            skin(HOT_LOWER, DOWN),
            Set::new(FAN_LEFT, about(-self.fan), [-SIDE, FAN, MIDDLE]),
            Set::new(FAN_RIGHT, about(self.fan), [SIDE, FAN, MIDDLE]),
            Set::new(FIRE, if self.over { [0.0, 1.0, 0.0, 0.0] } else { still }, [0.0, FIRE_AT + FIRE_WAY * (1.0 - self.fire) + burning, MIDDLE]),
            // The small flames come out once the turbine has spun up, and go
            // before it stands. They flicker as the fire does.
            Set::new(EMBER, if self.over { [0.0, 1.0, 0.0, 0.0] } else { still }, [0.0, EMBER_AT + EMBER_WAY * (1.0 - self.pilot()) + self.shake * self.pilot(), MIDDLE]),
            flame(FLAME_LEFT, -SIDE),
            flame(FLAME_RIGHT, SIDE),
        ]
    }
}

/// One of those jets, as long as the title goes through it.
#[derive(Clone, Debug)]
struct Jet {
    kind: Kind,
    /// Frames so far, and what was set in the last one.
    round: u32,
    last: Option<Vec<Set>>,
    car: usize,
    /// The title's number for it: another jet at the same place has another.
    number: u32,
    look: Look,
    /// The throttle it last had and when, and the highest so far: what counts
    /// as full is learned from the jet itself.
    throttle: f32,
    heard: Option<Instant>,
    top: f32,
    /// Whether the title says its engine runs, and when it said so: it is only
    /// asked about the jet the player sits in.
    runs: Option<(bool, Instant)>,
    seen: Instant,
    /// When the fire's picture changes next, seconds.
    flip: f32,
    dice: u32,
}

impl Jet {
    fn new(kind: Kind, car: usize, number: u32, now: Instant) -> Jet {
        let look = Look { open: TUNE.flaps[1], ..Look::default() };
        Jet { kind, round: 0, last: None, car, number, look, throttle: 0.0, heard: None, top: 0.5, runs: None, seen: now, flip: 0.0, dice: number | 1 }
    }

    fn hear(&mut self, throttle: f32, now: Instant) {
        if throttle.is_finite() {
            self.throttle = throttle.clamp(0.0, 1.0);
            self.top = self.top.max(self.throttle);
            self.heard = Some(now);
        }
    }

    /// Where the round nozzles are to point: what the two tails do, half of
    /// what the ailerons do against each other, and the rudders.
    fn steer(&mut self, tails: [f32; 2], ailerons: [f32; 2], rudders: [f32; 2], dt: f32, tune: &Tune) {
        let part = 1.0 - (-14.0 * dt.clamp(0.0, 0.1)).exp();
        let roll = (ailerons[0] - ailerons[1]) / 4.0;
        for (side, to) in self.look.sides.iter_mut().zip([tails[0] + roll, tails[1] - roll]) {
            *side += ((to * tune.follow).clamp(-R_MOST[0], R_MOST[0]) - *side) * part;
        }
        let to = (0.35 * (rudders[0] + rudders[1]) * tune.follow).clamp(-R_MOST[1], R_MOST[1]);
        self.look.yaw += (to - self.look.yaw) * part;
    }

    /// The front flaps: down with the gear out, for slow flight; further down
    /// when the pilot pulls, up when they push. `gear` is how far the legs are
    /// out, 0 to 1.
    fn droop(&mut self, tails: [f32; 2], gear: f32, dt: f32) {
        let stick = (tails[0] + tails[1]) / 2.0;
        let (pull, push) = (smooth(1.5, 14.0, stick), smooth(1.5, 14.0, -stick));
        let part = 1.0 - (-5.0 * dt.clamp(0.0, 0.1)).exp();
        for (down, [out, pulled, pushed]) in self.look.front.iter_mut().zip([SLAT_DOWN, LEVCON_DOWN]) {
            let rest = out * gear;
            let to = rest + (pulled - rest) * pull + (pushed - rest) * push;
            *down += (to - *down) * part;
        }
    }

    /// The next moment, `dt` seconds on, with the tail standing at `stick`.
    fn go(&mut self, stick: f32, now: Instant, dt: f32, tune: &Tune) {
        let dt = dt.clamp(0.0, 0.1);
        // Nothing heard: it is far away or its engines are off.
        let near = self.heard.is_some_and(|t| now.duration_since(t) < Duration::from_millis(700));
        let runs = self.runs.filter(|(_, t)| now.duration_since(*t) < Duration::from_secs(3)).map(|(r, _)| r);
        let throttle = if near && runs != Some(false) { (self.throttle / self.top).min(1.0) } else { 0.0 };
        let l = &mut self.look;
        let toward = |from: f32, to: f32, rate: f32| from + (to - from) * (1.0 - (-rate * dt).exp());
        l.stick = toward(l.stick, (stick * tune.follow).clamp(-20.0, 20.0), 25.0);
        let open = tune.open(throttle);
        l.open = toward(l.open, open, 7.0);
        if (l.open - open).abs() < 0.05 {
            l.open = open;
        }
        let lit = throttle >= mix(tune.fire[0], tune.fire[1], if l.fire > 0.0 { 0.2 } else { 0.7 });
        l.fire = (l.fire + if lit { dt / 0.28 } else { -dt / 0.35 }).clamp(0.0, 1.0);
        let runs = runs.unwrap_or(throttle > 0.02);
        l.ember = (l.ember + if runs { dt / 1.6 } else { -dt / 2.5 }).clamp(0.0, 1.0);
        l.fan = (l.fan + tune.turbine * l.ember * dt).fract();
        self.flip -= dt;
        if self.flip <= 0.0 {
            // An ordinary xorshift: anything uneven will do.
            self.dice ^= self.dice << 13;
            self.dice ^= self.dice >> 17;
            self.dice ^= self.dice << 5;
            let part = |bits: u32| (bits & 0xFF) as f32 / 255.0;
            self.flip = mix(0.035, 0.085, part(self.dice));
            l.over = !l.over;
            l.shake = mix(-0.012, 0.012, part(self.dice >> 8));
        }
    }
}

static ON: AtomicUsize = AtomicUsize::new(0);
static JETS_NOW: Mutex<Vec<Jet>> = Mutex::new(Vec::new());
static CHANGED: Mutex<Option<Tune>> = Mutex::new(None);
/// Told once each, by whoever may write to the log.
static MOVED: AtomicBool = AtomicBool::new(false);
/// Which of the settings of either kind, one bit each, did not stand any more a
/// frame later: something in the title moves that joint too.
static UNDONE: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
/// The same for joints that are not there to be set.
static MISSING: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

fn tune() -> Tune {
    CHANGED.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or(TUNE)
}

/// What nozzles the model with this key has.
pub(super) fn of(key: u32) -> Option<Kind> {
    static KEYS: OnceLock<[(u32, Kind); JETS.len()]> = OnceLock::new();
    KEYS.get_or_init(|| JETS.map(|(name, kind)| (joaat(name), kind))).iter().find(|k| k.0 == key).map(|k| k.1)
}

/// What nozzles this vehicle has, if it is one of those jets.
pub(super) fn kind(car: usize) -> Option<Kind> {
    of(key(car)?)
}

/// The key of a vehicle's model.
fn key(car: usize) -> Option<u32> {
    // SAFETY: the title reads the same two places of every vehicle it draws,
    // unasked; this is called for vehicles it has in hand.
    unsafe {
        let model = std::ptr::read_volatile((car + 0x20) as *const usize);
        if !mem::plausible_ptr(model) {
            return None;
        }
        Some(std::ptr::read_volatile((model + 0x68) as *const u32))
    }
}

fn with<R>(kind: Kind, car: usize, then: impl FnOnce(&mut Jet) -> R) -> Option<R> {
    let number = mem::read_u32(car + 0x9C)?;
    // Held for a moment only, by nobody who waits for anything else: a flame
    // that is let through by mistake would be seen.
    let mut jets = JETS_NOW.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if let Some(j) = jets.iter_mut().find(|j| j.car == car && j.number == number) {
        return Some(then(j));
    }
    jets.retain(|j| j.car != car && now.duration_since(j.seen) < Duration::from_secs(20));
    if jets.len() >= 32 {
        return None;
    }
    jets.push(Jet::new(kind, car, number, now));
    jets.last_mut().map(then)
}

/// The title's flame of one of the pack's jets, with its throttle. Says how
/// much higher than at rest it may be and how much further ahead it begins,
/// metres, or that no flame is to be drawn now.
pub(super) fn heard(car: usize, throttle: f32) -> Option<(f32, f32)> {
    let as_ever = Some((1.0, 0.0));
    let Some(kind) = kind(car).filter(|_| ON.load(Ordering::Relaxed) != 0) else { return as_ever };
    let tune = tune();
    with(kind, car, |j| {
        j.hear(throttle, Instant::now());
        way_out(&j.look, &tune, kind)
    })
    .unwrap_or(as_ever)
}

fn way_out(l: &Look, tune: &Tune, kind: Kind) -> Option<(f32, f32)> {
    if kind == Kind::Round {
        // As wide as the petals let it, the same all round.
        return (tune.always || l.fire > 0.05).then(|| (1.0 + R_LONG * petals(l.open).to_radians().sin() / R_OUT, 0.12 * l.fire));
    }
    // The way out is 25 cm high at rest, and a flap's edge 65 cm behind its
    // hinge.
    let high = |open: f32| 0.249 + 2.0 * 0.647 * open.to_radians().sin();
    // Wide open it begins at the fire's end, so that nothing dark is between.
    (tune.always || l.fire > 0.05).then(|| ((high(l.open) / high(0.0)).clamp(0.5, 2.2), 0.18 * l.fire))
}

/// The gear key was pressed in a helicopter: whether it folds now, `None` when
/// it is none whose gear does.
pub(in crate::game) fn fold(car: usize) -> Option<bool> {
    rotor::fold(car).filter(|_| ON.load(Ordering::Relaxed) != 0)
}

/// How far the gear of a helicopter whose gear folds is out, 0 to 1.
pub(in crate::game) fn wheels(car: usize) -> Option<f32> {
    rotor::out(car)
}

/// What the title says about the player's own: whether its engine runs.
pub(in crate::game) fn engine(car: usize, runs: bool) {
    if ON.load(Ordering::Relaxed) != 0 && mem::plausible_ptr(car) && let Some(kind) = kind(car) {
        with(kind, car, |j| j.runs = Some((runs, Instant::now())));
    }
}

/// The throttle of one of the pack's jets, 0 to 1, and whether its fire is
/// out: for the pilot's glass. None when the title has not said so just now.
pub(in crate::game) fn throttle(car: usize) -> Option<(f32, bool)> {
    let jets = JETS_NOW.lock().unwrap_or_else(|e| e.into_inner());
    let j = jets.iter().find(|j| j.car == car)?;
    j.heard.filter(|t| t.elapsed() < Duration::from_millis(700)).map(|_| ((j.throttle / j.top).min(1.0), j.look.fire > 0.5))
}

/// Where a jet's nozzles point and how hard they blow, for what that does to
/// its flight, and how far its front panels are down, 0 to 1.
pub(in crate::game) fn points(car: usize) -> Option<(crate::deck::thrust::Points, f32)> {
    let (throttle, _) = throttle(car)?;
    let jets = JETS_NOW.lock().unwrap_or_else(|e| e.into_inner());
    let j = jets.iter().find(|j| j.car == car)?;
    let l = &j.look;
    let way = match j.kind {
        Kind::Flat => [l.stick / R_MOST[0], 0.0, 0.0],
        // The ailerons turn each one half as far as the tails do.
        Kind::Round => [(l.sides[0] + l.sides[1]) / 2.0 / R_MOST[0], (l.sides[1] - l.sides[0]) / R_MOST[0], l.yaw / R_MOST[1]],
    };
    let blow = 0.25 + 0.55 * throttle + 0.2 * l.fire;
    Some((crate::deck::thrust::Points { way, blow }, (l.front[1] / LEVCON_DOWN[1]).clamp(0.0, 1.0)))
}

unsafe extern "win64" fn on_each(car: usize) {
    // SAFETY: the title's function and argument.
    unsafe {
        let f: unsafe extern "win64" fn(usize) = std::mem::transmute(ON.load(Ordering::Relaxed));
        f(car);
    }
    if mem::plausible_ptr(car) && let Some(key) = key(car) {
        let base = BASE.load(Ordering::Relaxed);
        if let Some(kind) = of(key) {
            let _ = std::panic::catch_unwind(|| move_joints(kind, car, base));
        } else if rotor::is(key) {
            let _ = std::panic::catch_unwind(|| rotor::turn(car, base));
        } else if car::is(key) {
            let _ = std::panic::catch_unwind(|| car::turn(car, base));
        }
    }
}

/// The body of a vehicle, whose joints can be read and set.
fn body(car: usize, base: usize) -> Option<usize> {
    let number = mem::read_u32(car + 0x9C)?;
    // SAFETY: its bytes were compared; it takes any vehicle's number.
    let record = unsafe {
        let f: unsafe extern "win64" fn(u32) -> usize = std::mem::transmute(base + BODY.0);
        f(number)
    };
    let body = mem::read_u64(record.checked_add(0x18).filter(|_| mem::plausible_ptr(record))?)? as usize;
    mem::plausible_ptr(body).then_some(body)
}

/// How a joint stands now; None: the body does not keep it.
fn read(body: usize, base: usize, joint: u32) -> Option<Set> {
    // Nothing is filled in for a joint that is not there.
    let mut is = Set::new(joint, [f32::NAN; 4], [0.0; 3]);
    // SAFETY: its bytes were compared; it takes a body and a joint's number and
    // fills the 48 bytes with the joint's setting.
    unsafe {
        let f: unsafe extern "win64" fn(usize, u32, *mut Set) = std::mem::transmute(base + JOINT.0);
        f(body, joint, &raw mut is);
    }
    // Only the turn and the place are the title's: it leaves something else
    // where the joint's number stands, which must never be handed back to it.
    is.turn.iter().chain(&is.place).all(|x| x.is_finite()).then(|| Set::new(joint, is.turn, is.place))
}

fn set(body: usize, base: usize, sets: &[Set]) {
    // A number that is no joint's makes the title read past its lists.
    if !sets.iter().all(Set::sound) {
        return;
    }
    // SAFETY: its bytes were compared; the settings are laid out as the title
    // lays out its own.
    unsafe {
        let f: unsafe extern "win64" fn(usize, u32, *const Set, u32, u8) = std::mem::transmute(base + SET.0);
        f(body, 1, sets.as_ptr(), sets.len() as u32, 0);
    }
}

fn move_joints(kind: Kind, car: usize, base: usize) -> Option<()> {
    let body = body(car, base)?;
    let tail = |joint| read(body, base, joint).map_or(0.0, |s| standing(&s.turn));
    let stick = tail(TAIL);
    let moved = |(joint, rest): (u32, [f32; 4])| read(body, base, joint).map(|s| from_rest(rest, s.turn));
    // Only asked for where it is used.
    let hands = (kind == Kind::Round).then(|| {
        let ailerons = AILERONS.map(|a| moved(a).map_or(0.0, |q| standing(&q)));
        // About its own upright line: the back edge to the right.
        let rudders = RUDDERS.map(|r| moved(r).map_or(0.0, |[_, _, z, w]| -standing(&[z, 0.0, 0.0, w])));
        let folded = LEGS.iter().filter_map(|l| moved(*l)).map(|q| folds(&q, LEG_FOLDS)).fold(0.0, f32::max);
        let nose = moved(NOSE_LEG).map(|q| nose_leg(folds(&q, NOSE_FOLDS)));
        ([stick, tail(TAILS[1])], ailerons, rudders, 1.0 - folded, nose)
    });
    let tune = tune();
    // Now and then: does what was set last time still stand?
    if let Some(was) = with(kind, car, |j| if j.round % 64 == 63 { j.last.take() } else { None }).flatten() {
        for (i, w) in was.iter().enumerate() {
            match read(body, base, w.what >> 16) {
                None => MISSING[kind as usize].fetch_or(1 << i, Ordering::Relaxed),
                Some(is) if !w.stands(&is) => UNDONE[kind as usize].fetch_or(1 << i, Ordering::Relaxed),
                Some(_) => 0,
            };
        }
    }
    let sets = with(kind, car, |j| {
        let now = Instant::now();
        let dt = now.duration_since(j.seen).as_secs_f32();
        j.seen = now;
        j.go(stick, now, dt, &tune);
        if let Some((tails, ailerons, rudders, gear, _)) = hands {
            j.steer(tails, ailerons, rudders, dt, &tune);
            j.droop(tails, gear, dt);
        }
        let mut sets = j.look.sets(j.kind);
        sets.extend(hands.and_then(|h| h.4));
        j.round = j.round.wrapping_add(1);
        if j.round % 64 == 63 {
            j.last = Some(sets.clone());
        }
        sets
    })?;
    set(body, base, &sets);
    MOVED.store(true, Ordering::Relaxed);
    Some(())
}

/// The nose leg on the title's joint, which is folded so far, 0 to 1.
fn nose_leg(folded: f32) -> Set {
    let back = about([1.0, 0.0, 0.0], (NOSE_FOLDS - NOSE_MADE) * folded);
    let arm = turned(back, [0, 1, 2].map(|i| OLEO_AT[i] - AXLE_AT[i]));
    Set::new(NOSE_OLEO, both(back, [0.0, 0.0, 1.0, 0.0]), [0, 1, 2].map(|i| AXLE_AT[i] + arm[i]))
}

/// How far a leg or its door is folded, 0 to 1, from how it is turned.
fn folds(turn: &[f32; 4], all: f32) -> f32 {
    let far = 2.0 * turn[3].abs().min(1.0).acos().to_degrees() / all;
    if far.is_finite() { far.clamp(0.0, 1.0) } else { 0.0 }
}

/// How far a joint that turns about a line across the jet points its back end
/// up, degrees.
fn standing(turn: &[f32; 4]) -> f32 {
    let [x, _, _, w] = *turn;
    let angle = 2.0 * x.atan2(w);
    let angle = if angle > std::f32::consts::PI { angle - std::f32::consts::TAU } else if angle < -std::f32::consts::PI { angle + std::f32::consts::TAU } else { angle };
    if angle.is_finite() { -angle.to_degrees() } else { 0.0 }
}

/// Listens where the title goes through its vehicles.
pub(super) fn start(base: usize) {
    let known = [EACH, SET, BODY, JOINT].iter().all(|(rva, bytes)| mem::read_vec(base + rva, bytes.len()).as_deref() == Some(*bytes));
    // SAFETY: the bytes compared: six of them are three whole instructions,
    // none of which names an address; the signature is the title's.
    let done = if known { unsafe { hook(base + EACH.0, 6, on_each as *const () as usize, &ON) } } else { Err("the code is not the one known") };
    log(&format!("aircraft: the nozzles: {}", done.err().unwrap_or("ready")));
    if ON.load(Ordering::Relaxed) != 0 {
        let _ = std::thread::Builder::new().name("deck nozzle".into()).spawn(watch);
    }
    if packs().iter().any(|p| p.names().any(rotor::known)) {
        rotor::listen(base);
    }
    if packs().iter().any(|p| p.names().any(|n| n == car::NAME)) {
        car::listen(base);
    }
}

/// Looks for a changed file, and writes to the log what a jet did.
fn watch() {
    let file = folder().join("vdf22.nozzle.txt");
    let (mut seen, mut said, mut told, mut undone) = (None, false, Instant::now(), [0; 4]);
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if now != seen {
            seen = now;
            let new = std::fs::read_to_string(&file).ok().map(|t| Tune::read(&t));
            log(&format!("aircraft: the nozzles' file: {}", match &new {
                None => "none".into(),
                Some(None) => "a line is not understood".into(),
                Some(Some(t)) => format!("{t:?}"),
            }));
            // One that is not understood changes nothing.
            if new != Some(None) {
                *CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = new.flatten();
            }
        }
        if !said && MOVED.load(Ordering::Relaxed) {
            said = true;
            log("aircraft: the nozzles move");
        }
        let all = [(&UNDONE, "moves too", Kind::Flat), (&UNDONE, "moves too", Kind::Round), (&MISSING, "does not keep now", Kind::Flat), (&MISSING, "does not keep now", Kind::Round)];
        for (undone, (which, does, kind)) in undone.iter_mut().zip(all) {
            let now = which[kind as usize].load(Ordering::Relaxed);
            if now == *undone {
                continue;
            }
            *undone = now;
            let joints: Vec<u32> = Look::default().sets(kind).iter().enumerate().filter(|(i, _)| now >> i & 1 == 1).map(|(_, s)| s.what >> 16).collect();
            log(&format!("aircraft: joints of the nozzles the title {does}: {joints:?} ({kind:?})"));
        }
        // While somebody flies one: what the title's throttle says, so that the
        // afterburner can be set right from the log.
        if told.elapsed() > Duration::from_secs(5) {
            told = Instant::now();
            let jet = JETS_NOW.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|j| j.runs.is_some_and(|(r, _)| r)).max_by_key(|j| j.seen).cloned();
            if let Some(j) = jet.filter(|j| j.seen.elapsed() < Duration::from_secs(1)) {
                let round = if j.kind == Kind::Round { format!(", left {:.0} right {:.0} sideways {:.0} petals {:.1} slats {:.0} levcons {:.0}", j.look.sides[0], j.look.sides[1], j.look.yaw, petals(j.look.open), j.look.front[0], j.look.front[1]) } else { String::new() };
                log(&format!("aircraft: nozzle throttle {:.2} of {:.2}, stick {:.0}, open {:.1}, fire {:.2}{round}", j.throttle, j.top, j.look.stick, j.look.open, j.look.fire));
            }
            if rotor::hushed() {
                log("aircraft: the Ka-52 turns without a tail rotor's sound");
            }
            if let Some(says) = rotor::taken() {
                log(&format!("aircraft: {says}"));
            }
            if let Some(says) = car::says() {
                log(&format!("aircraft: {says}"));
            }
            if let Some(says) = rotor::says() {
                log(&format!("aircraft: {says}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of them, its place in the jet.
    fn by(sets: &[Set], joint: u32) -> Set {
        let s = *sets.iter().find(|s| s.what >> 16 == joint).unwrap();
        let on = WINGS.iter().find(|w| w.0 == joint).map_or([0.0; 3], |w| w.1);
        Set { place: std::array::from_fn(|i| s.place[i] + on[i]), ..s }
    }

    #[test]
    fn a_setting_is_laid_out_as_the_titles() {
        assert_eq!((size_of::<Set>(), align_of::<Set>()), (48, 16));
        let s = Set::new(15, [1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0]);
        // SAFETY: 48 plain bytes.
        let words: [u32; 12] = unsafe { std::mem::transmute(s) };
        assert_eq!(words[..7], [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].map(f32::to_bits));
        assert_eq!((words[7], &words[8..]), (0x000F_0200, &[1.0f32.to_bits(); 4][..]));
        for (rva, bytes) in [EACH, SET, BODY, JOINT] {
            assert!(rva % 16 == 0 && bytes.len() >= 17);
        }
    }

    /// What the title left where the joint's number stands crashed the game
    /// when it was handed back (1.60).
    #[test]
    fn a_wrong_joint_is_never_set() {
        assert!(Set::new(295, [0.0, 0.0, 0.0, 1.0], [0.1, 0.0, 0.0]).sound());
        assert!(!Set { what: 0xC563_2281, ..Set::new(195, [0.0, 0.0, 0.0, 1.0], [0.0; 3]) }.sound());
        assert!(!Set::new(5000, [0.0, 0.0, 0.0, 1.0], [0.0; 3]).sound());
        assert!(!Set::new(195, [f32::NAN, 0.0, 0.0, 1.0], [0.0; 3]).sound());
    }

    #[test]
    fn a_joint_put_back_is_noticed() {
        let was = Look { open: 10.0, stick: 5.0, ..Look::default() }.sets(Kind::Flat);
        assert!(was.iter().all(|s| s.stands(s) && s.stands(&Set { turn: s.turn.map(|x| -x), ..*s })));
        // The first airbrakes: put back to their rest every frame.
        assert!(!was[0].stands(&Set::new(UPPER, [0.0, 0.0, 0.0, 1.0], [0.0, HINGE, UP])));
        assert!(!was[6].stands(&Set { place: [0.0, FIRE_AT, MIDDLE], ..was[6] }));
        // No joint twice, and none the title knows by name: airbrake_l and _r.
        let mut joints: Vec<u32> = was.iter().map(|s| s.what >> 16).collect();
        joints.sort_unstable();
        assert!(joints.windows(2).all(|w| w[0] < w[1]) && !joints.contains(&2) && !joints.contains(&5));
    }

    /// The upper flap's edge goes up and the lower one's down when they open,
    /// and both the same way with the stick; so does the flame.
    #[test]
    fn flaps_open_and_follow_the_stick() {
        let edge = |s: Set, z: f32| turned(s.turn, [0.0, -0.65, z])[2] + s.place[2];
        let shut = Look::default().sets(Kind::Flat);
        let open = Look { open: 10.0, ..Look::default() }.sets(Kind::Flat);
        let (u, l) = (edge(by(&open, UPPER), 0.0) - edge(by(&shut, UPPER), 0.0), edge(by(&open, LOWER), 0.0) - edge(by(&shut, LOWER), 0.0));
        assert!((u - 0.113).abs() < 0.002 && (u + l).abs() < 1e-5, "{u} {l}");
        let up = Look { stick: 20.0, ..Look::default() }.sets(Kind::Flat);
        for joint in [UPPER, LOWER] {
            assert!((edge(by(&up, joint), 0.0) - edge(by(&shut, joint), 0.0) - 0.2223).abs() < 0.001);
        }
        let f = by(&up, FLAME_LEFT);
        assert!(f.place[2] > MIDDLE + 0.2 && f.place[1] > FLAME && f.place[0] == -SIDE);
        assert_eq!(by(&shut, FLAME_RIGHT).place, [SIDE, FLAME, MIDDLE]);
    }

    /// Round ones: everything in a nozzle stays with it when it swings, each
    /// goes its own way, and the petals open on their hinges.
    #[test]
    fn round_nozzles_swing_and_open() {
        let rest = Look { open: TUNE.flaps[0], ..Look::default() };
        let l = Look { sides: [12.0, -7.0], yaw: 6.0, open: TUNE.flaps[2], fire: 1.0, ember: 1.0, fan: 0.2, ..Look::default() };
        let (still, up) = (rest.sets(Kind::Round), l.sets(Kind::Round));
        let mut joints: Vec<u32> = up.iter().map(|s| s.what >> 16).collect();
        joints.sort_unstable();
        assert_eq!(joints.len(), 30);
        // None twice, and none the title knows by name.
        assert!(joints.windows(2).all(|w| w[0] < w[1]) && ![2, 5, 15, 17, 126, 132, 140, 154].iter().any(|j| joints.contains(j)));
        assert!(up.iter().chain(&still).all(|s| (s.turn.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5));
        for (i, out) in [-1.0f32, 1.0].into_iter().enumerate() {
            let line = by(&up, SWING[i]);
            assert_eq!(line.place, [out * R_SIDE, R_LINE, R_MIDDLE]);
            let end = turned(line.turn, [0.0, -1.0, 0.0]);
            assert!((end[2] - l.sides[i].to_radians().sin()).abs() < 1e-5, "{end:?}");
            assert!((end[0].atan2(-end[1]).to_degrees() - (6.0 + out * R_SPLAY)).abs() < 1e-3, "{end:?}");
            for (joint, back) in [(WHEEL[i], R_WHEEL), (FLAMES[i], R_EDGE)] {
                let (is, on) = (by(&up, joint), turned(line.turn, [0.0, -back, 0.0]));
                assert!((0..3).all(|c| (is.place[c] - line.place[c] - on[c]).abs() < 1e-5), "{joint}");
                let along = turned(is.turn, [0.0, -1.0, 0.0]);
                assert!((0..3).all(|c| (along[c] - end[c]).abs() < 1e-5), "{joint}");
            }
            for (k, joint) in PETALS[i].into_iter().enumerate() {
                // At rest nothing is turned, and the hinge is where fire.py
                // puts the joint.
                let a = if i == 0 { 11.25 + 45.0 * k as f32 } else { 168.75 - 45.0 * k as f32 }.to_radians();
                let (hinge, now) = (by(&still, joint), by(&up, joint));
                assert!(hinge.turn[3] > 0.999_999);
                let is = [out * R_SIDE + R_RIM * a.cos(), R_LINE - R_PETALS, R_MIDDLE + R_RIM * a.sin()];
                assert!((0..3).all(|c| (hinge.place[c] - is[c]).abs() < 1e-4), "{joint} {hinge:?} {is:?}");
                // Its end moves away from the middle, seen in the nozzle.
                let end = turned(now.turn, [0.0, -R_LONG, 0.0]);
                let back = [-line.turn[0], -line.turn[1], -line.turn[2], line.turn[3]];
                let end = turned(back, end);
                let away = end[0] * a.cos() + end[2] * a.sin();
                assert!((away - R_LONG * R_OPEN.to_radians().sin()).abs() < 1e-4, "{joint} {away}");
            }
            let (waits, burns) = (by(&still, FIRES[i]), by(&up, FIRES[i]));
            assert!(waits.place[1] - burns.place[1] > R_WAY - 0.1 && (waits.place[0] - out * R_SIDE).abs() < 1e-5);
            // What waits lies straight in the hull however the nozzle stands.
            let dark = by(&Look { fire: 0.0, ember: 0.0, ..l }.sets(Kind::Round), FIRES[i]);
            assert!(dark.turn == [0.0, 0.0, 0.0, 1.0] && (dark.place[2] - R_MIDDLE).abs() < 1e-5, "{dark:?}");
            // Half a turn about its own length: another picture, the same place.
            let over = by(&Look { over: true, ..l }.sets(Kind::Round), FIRES[i]);
            let (a, b) = (turned(over.turn, [0.3, 0.2, 0.1]), turned(burns.turn, [-0.3, 0.2, -0.1]));
            assert!(over.place == burns.place && (0..3).all(|c| (a[c] - b[c]).abs() < 1e-5), "{a:?} {b:?}");
        }
        assert!((petals(-1.5) - R_SHUT).abs() < 1e-5 && petals(7.0) == 0.0 && (petals(10.0) - R_OPEN).abs() < 1e-5);
        assert!(known("vdsu57n") && known("vdf22") && !known("vdah64") && !known("vdka52") && turns("vdka52"));
    }

    /// Folded, every point of the nose leg is where its maker folds it to, by
    /// 106 degrees about their pin; let down it is as it was; and the axle stays
    /// in the title's wheel all the way.
    #[test]
    fn the_nose_leg_folds_as_it_was_made() {
        let pin = [0.0f32, 2.856_4, -0.124_3];
        // In the jet: the title's joint, folded by so much, and what ours is on it.
        let title = [0.0f32, 2.963_5, -0.262_2];
        let rest = [0.0f32, 2.238_2, -0.580_3];
        let at = |p: [f32; 3], folded: f32| {
            let s = nose_leg(folded);
            let on = turned(s.turn, [0, 1, 2].map(|i| p[i] - rest[i]));
            let on = [0, 1, 2].map(|i| on[i] + s.place[i]);
            let w = turned(both(about([1.0, 0.0, 0.0], NOSE_FOLDS * folded), NOSE_LEG.1), on);
            [0, 1, 2].map(|i| title[i] + w[i])
        };
        for p in [[0.0, 2.95, -0.05], [0.18, 2.75, -1.35], [-0.1, 2.9, -0.5], [0.0, 2.531_5, -1.322_3]] {
            assert!((0..3).all(|i| (at(p, 0.0)[i] - p[i]).abs() < 2e-3), "{:?}", at(p, 0.0));
            let made = turned(about([1.0, 0.0, 0.0], NOSE_MADE), [0, 1, 2].map(|i| p[i] - pin[i]));
            assert!((0..3).all(|i| (at(p, 1.0)[i] - pin[i] - made[i]).abs() < 6e-3), "{p:?}: {:?} {made:?}", at(p, 1.0));
        }
        let axle = [0.0f32, 2.531_5, -1.322_3];
        for folded in [0.2f32, 0.5, 0.8] {
            let wheel = turned(about([1.0, 0.0, 0.0], NOSE_FOLDS * folded), [0, 1, 2].map(|i| axle[i] - title[i]));
            assert!((0..3).all(|i| (at(axle, folded)[i] - title[i] - wheel[i]).abs() < 2e-3), "{folded}");
        }
    }

    /// What steers the flight is where the nozzles are seen to point: pulled up,
    /// rolled to the right, the nose to the right; the F-22's go up and down
    /// only.
    #[test]
    fn the_flight_is_told_where_they_point() {
        for (kind, car, want) in [(Kind::Round, 0x77_0010usize, [0.5f32, 0.4, 0.5]), (Kind::Flat, 0x77_0020, [0.5, 0.0, 0.0])] {
            let mut j = Jet::new(kind, car, 9, Instant::now());
            j.look = Look { stick: 10.0, sides: [6.0, 14.0], yaw: 6.0, fire: 1.0, front: [17.0, 10.0], ..Look::default() };
            j.top = 1.0;
            assert_eq!(points(car), None);
            j.hear(1.0, Instant::now());
            JETS_NOW.lock().unwrap().push(j);
            let (p, front) = points(car).unwrap();
            assert!((0..3).all(|i| (p.way[i] - want[i]).abs() < 1e-5) && (p.blow - 1.0).abs() < 1e-5, "{p:?}");
            assert_eq!(front, 0.5);
            JETS_NOW.lock().unwrap().retain(|j| j.car != car);
        }
    }

    /// The front flaps turn about their back edges, front down, one like the
    /// other in a mirror; level with the gear in, down on pulling, and the
    /// LEVCONs up on pushing.
    #[test]
    fn front_flaps_go_down() {
        let down = Look { front: [17.0, 19.0], ..Look::default() }.sets(Kind::Round);
        let flat = Look::default().sets(Kind::Round);
        for (joints, [near, far], angle) in [(SLATS, SLAT, 17.0f32), (LEVCONS, LEVCON, 19.0)] {
            for (joint, out) in joints.into_iter().zip([-1.0f32, 1.0]) {
                let (is, rest) = (by(&down, joint), by(&flat, joint));
                assert!(rest.turn == [0.0, 0.0, 0.0, 1.0] && rest.place == is.place, "{joint}");
                // Both ends of the edge stay where they are.
                for end in [near, far] {
                    let arm = [out * end[0] - is.place[0], end[1] - is.place[1], end[2] - is.place[2]];
                    let now = turned(is.turn, arm);
                    assert!((0..3).all(|c| (now[c] - arm[c]).abs() < 1e-3), "{joint} {arm:?} {now:?}");
                }
                // What lies square before the edge goes down.
                let way = [far[0] - near[0], out * (far[1] - near[1])];
                let long = way[0].hypot(way[1]);
                let front = turned(is.turn, [-way[1] / long, way[0] / long, 0.0]);
                assert!(front[2] < 0.0 && (front[2] + angle.to_radians().sin()).abs() < 2e-3, "{joint} {front:?}");
            }
        }
        let after = |tails: [f32; 2], gear: f32| {
            let mut j = Jet::new(Kind::Round, 0x1000, 7, Instant::now());
            for _ in 0..90 {
                j.droop(tails, gear, 1.0 / 30.0);
            }
            j.look.front.map(f32::round)
        };
        assert_eq!((after([0.0; 2], 0.0), after([0.0; 2], 1.0)), ([0.0; 2], [17.0, 16.0]));
        assert_eq!((after([20.0; 2], 0.0), after([20.0; 2], 1.0), after([-20.0; 2], 0.0)), ([17.0, 20.0], [17.0, 20.0], [0.0, -10.0]));
        // Everything between: small stick, small movement.
        let some = after([7.0; 2], 0.0)[1];
        assert!((3.0..15.0).contains(&some), "{some}");
        // Legs out, half way, folded.
        let leg = |by: f32| folds(&from_rest(LEGS[0].1, both(LEGS[0].1, about([1.0, 0.0, 0.0], by))), LEG_FOLDS);
        assert!(leg(0.0) < 0.02 && (leg(50.0) - 0.5).abs() < 0.01 && leg(100.0) > 0.98 && leg(-100.0) > 0.98);
    }

    /// The stick to the right: the left nozzle down, the right one up. Pulled:
    /// both up. A pedal: both to one side. Flaps let down alone: nothing.
    #[test]
    fn round_nozzles_follow_the_hands() {
        let steer = |tails, ailerons, rudders| {
            let mut j = Jet::new(Kind::Round, 0x1000, 7, Instant::now());
            for _ in 0..60 {
                j.steer(tails, ailerons, rudders, 1.0 / 30.0, &TUNE);
            }
            (j.look.sides, j.look.yaw)
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let ([l, r], y) = steer([10.0, 10.0], [0.0; 2], [0.0; 2]);
        assert!(near(l, 10.0) && near(r, 10.0) && y == 0.0);
        let ([l, r], _) = steer([0.0; 2], [-16.0, 16.0], [0.0; 2]);
        assert!(near(l, -8.0) && near(r, 8.0), "{l} {r}");
        let ([l, r], _) = steer([0.0; 2], [-20.0, -20.0], [0.0; 2]);
        assert!(l == 0.0 && r == 0.0);
        assert!(near(steer([0.0; 2], [0.0; 2], [10.0, 10.0]).1, 7.0) && steer([0.0; 2], [0.0; 2], [10.0, -10.0]).1 == 0.0);
        let ([l, _], y) = steer([60.0; 2], [0.0; 2], [90.0; 2]);
        assert!(l <= R_MOST[0] && y <= R_MOST[1]);
        // What a joint does from its rest is told apart from how it rests.
        let (_, rest) = AILERONS[1];
        assert!((standing(&from_rest(rest, both(rest, Look::raised(9.0)))) - 9.0).abs() < 1e-2);
    }

    #[test]
    fn the_tail_tells_the_stick() {
        for d in [-20.0f32, -3.0, 0.0, 7.5, 20.0] {
            let q = Look::raised(d);
            assert!((standing(&q) - d).abs() < 1e-3 && (standing(&q.map(|x| -x)) - d).abs() < 1e-3, "{d}");
        }
        assert_eq!(standing(&[f32::NAN; 4]), 0.0);
    }

    /// Idle: relaxed. Cruise: narrow, embers, no flame. Full throttle: wide
    /// open, the fire out, the skins on the flaps. Engine off: all of it gone.
    #[test]
    fn a_flight() {
        let t0 = Instant::now();
        let mut j = Jet::new(Kind::Flat, 0x1000, 7, t0);
        let mut clock = 0.0f32;
        let mut fly = |j: &mut Jet, runs: Option<bool>, throttle: f32, seconds: f32| {
            for _ in 0..(seconds * 30.0) as u32 {
                clock += 1.0 / 30.0;
                let now = t0 + Duration::from_secs_f32(clock);
                j.hear(throttle, now);
                if let Some(r) = runs {
                    j.runs = Some((r, now));
                }
                j.go(5.0, now, 1.0 / 30.0, &TUNE);
            }
            j.look
        };
        let waits = |l: &Look| by(&l.sets(Kind::Flat), FIRE).place[1];
        let ring = |l: &Look| by(&l.sets(Kind::Flat), EMBER).place[1];
        assert_eq!(ring(&j.look), EMBER_AT + EMBER_WAY);
        let l = fly(&mut j, Some(true), 0.0, 3.0);
        // The small flames burn as soon as the engine runs.
        assert!((ring(&l) - EMBER_AT).abs() < 0.013, "{}", ring(&l));
        assert!((l.open - 7.0).abs() < 0.1 && l.fire == 0.0 && l.ember == 1.0 && (l.stick - 5.0).abs() < 0.01, "{l:?}");
        // The first push shows what full throttle is on this title.
        let l = fly(&mut j, Some(true), 0.9, 3.0);
        assert!(l.fire == 1.0 && l.open == 10.0 && j.top == 0.9, "{l:?}");
        assert!((waits(&l) - FIRE_AT).abs() < 0.013);
        assert!(by(&l.sets(Kind::Flat), HOT_UPPER).place.iter().zip([0.0, HINGE, UP]).all(|(a, b)| (a - b).abs() < 1e-4));
        let (high, ahead) = way_out(&l, &TUNE, Kind::Flat).unwrap();
        assert!((high - 1.902).abs() < 0.01 && ahead == 0.18, "{high}");
        let l = fly(&mut j, Some(true), 0.5, 3.0);
        assert!((l.open + 1.5).abs() < 0.1 && l.fire == 0.0 && l.ember == 1.0, "{l:?}");
        assert!(way_out(&l, &TUNE, Kind::Flat).is_none() && way_out(&l, &Tune { always: true, ..TUNE }, Kind::Flat).unwrap().0 < 0.9);
        assert_eq!((waits(&l), by(&l.sets(Kind::Flat), HOT_LOWER).place[1]), (FIRE_AT + FIRE_WAY, HINGE + HOT_WAY));
        let l = fly(&mut j, Some(false), 0.9, 4.0);
        assert!(l.fire == 0.0 && l.ember == 0.0 && ring(&l) == EMBER_AT + EMBER_WAY, "{l:?}");
        // The turbine stands still with it.
        let fan = l.fan;
        assert_eq!(fly(&mut j, Some(false), 0.9, 1.0).fan, fan);
        // Left running and climbed out of: nobody is asked any more, and it
        // goes dark once the title gives it no throttle.
        assert_eq!(fly(&mut j, Some(true), 0.0, 3.0).ember, 1.0);
        assert_eq!(fly(&mut j, None, 0.0, 7.0).ember, 0.0);
    }

    /// The fire's picture changes at uneven moments, never faster than the eye.
    #[test]
    fn the_fire_flickers() {
        let t0 = Instant::now();
        let mut j = Jet::new(Kind::Flat, 0x1000, 9, t0);
        let (mut last, mut since, mut gaps) = (false, 0, Vec::new());
        for i in 0..2000u32 {
            let now = t0 + Duration::from_millis(u64::from(i) * 5);
            j.hear(1.0, now);
            j.go(0.0, now, 0.005, &TUNE);
            if j.look.over != last {
                gaps.push(i - since);
                (last, since) = (j.look.over, i);
            }
        }
        assert!(gaps.iter().skip(1).all(|g| (6..=19).contains(g)), "{gaps:?}");
        gaps.sort_unstable();
        gaps.dedup();
        assert!(gaps.len() > 6);
    }

    #[test]
    fn the_file_is_read() {
        let t = Tune::read("# nozzle\nflaps 5 0 10\nfire 0.7 0.9 # earlier\n\nfollow 0.5\nturbine 1\nalways 1\n").unwrap();
        assert_eq!(t, Tune { flaps: [5.0, 0.0, 10.0], fire: [0.7, 0.9], follow: 0.5, turbine: 1.0, always: true });
        assert_eq!(Tune::read(""), Some(TUNE));
        for bad in ["flaps 5 0", "flaps 5 0 40", "fire 0.9 0.7", "fire 0 1", "follow 2", "turbine nan", "wings 3", "always"] {
            assert_eq!(Tune::read(bad), None, "{bad}");
        }
    }

    /// The four places in the title's own code are what this expects.
    #[test]
    #[ignore = "needs VICEDECK_IMAGE"]
    fn the_nozzles_places_fit_the_build() {
        let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        for (rva, bytes) in [EACH, SET, BODY, JOINT] {
            assert_eq!(&image[rva..rva + bytes.len()], bytes, "{rva:x}");
        }
        // One caller, a plain loop over the vehicles.
        let calls = (0..0x5F0_0000).filter(|&i| image[i] == 0xE8 && i as i64 + 5 + i64::from(i32::from_le_bytes(image[i + 1..i + 5].try_into().unwrap())) == EACH.0 as i64).count();
        assert_eq!(calls, 1);
    }
}
