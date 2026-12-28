// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The added car's moving parts that no file can move: its own wheels stand
//! where the title's do, which are pushed in behind them; the rear lid opens
//! from its own end; the panels over the headlights sink at night; the rear
//! spoiler and the vents come out with speed, the spoiler as an air brake too;
//! a bright strip comes out while it brakes, and it sounds like an electric
//! car. The one button of its boosters, their tank, the jump, the flips and how
//! they turn the car in the air are here too; `car_game.rs` pushes and blows.
//!
//! Every joint used here is one the title draws rigidly. What hangs on another
//! is drawn from the dent grid of the car this one is made after as soon as it
//! was hit: in that car's shape, and torn where ours is larger. And each rests
//! where the part is that hangs on it (`carfix.cs`, the same places): a dent
//! bends every joint by what it does to the place where that rests, and from
//! the front suspension one bump swung the spoiler half a metre down.

use super::*;

pub(in crate::game) const NAME: &str = "vdrstr";
/// Our wheels hang on four joints no rim uses, where none can hide them. For
/// each: that joint, its place on the body and the one above it; the title's
/// wheel, where it rests, and the joints from it up to the body.
struct Wheel {
    on: u32,
    at: [f32; 3],
    above: u32,
    rest: [f32; 3],
    up: [u32; 7],
}
const WHEELS: [Wheel; 4] = [
    Wheel { on: 173, at: [-0.842_0, 1.347_6, -0.007_4], above: 170, rest: [-0.842_0, 1.347_6, -0.007_4], up: [195, 190, 189, 187, 186, 178, 170] },
    Wheel { on: 240, at: [0.842_0, 1.347_6, -0.007_4], above: 237, rest: [0.842_0, 1.347_6, -0.007_4], up: [262, 257, 256, 254, 253, 245, 237] },
    Wheel { on: 209, at: [-0.838_6, -1.353_8, 0.020_7], above: 206, rest: [-0.838_6, -1.353_8, 0.020_7], up: [228, 223, 222, 220, 219, 212, 206] },
    Wheel { on: 208, at: [0.838_6, -1.353_8, 0.020_7], above: 206, rest: [0.838_6, -1.353_8, 0.020_7], up: [295, 290, 289, 287, 286, 279, 273] },
];
/// The title's own wheel is pushed so far in, front and rear: its rim stood as
/// far out as ours, which leaves no room for spokes that lie deep.
const IN: [f32; 2] = [0.085, 0.100];

/// A part that turns about a hinge of its own: its joint and where that rests,
/// the joints above it, the hinge, the line it turns about and how far,
/// degrees, and how far it goes along meanwhile.
struct Part {
    on: u32,
    at: [f32; 3],
    up: &'static [u32],
    hinge: [f32; 3],
    line: [f32; 3],
    angle: f32,
    slide: [f32; 3],
}
/// The rear lid. The title opens the cover of the car this one is made after,
/// which turns at the roof; ours turns at the tail, by as much.
const LID: Part = Part { on: 82, at: [0.0, -1.30, 0.64], up: &[77], hinge: [0.0, -1.628_9, 0.557_7], line: [1.0, 0.0, 0.0], angle: 49.0, slide: [0.0, 0.047_8, 0.052_2] };
/// The joint of the title's rear cover.
const COVER: u32 = 9;
/// The front lid goes as far as the title's own, joint `BOOT`.
const FRONT: Part = Part { on: 83, at: [0.0, 1.95, 0.30], up: &[77], hinge: [0.0, 1.750_2, 0.306_9], line: [1.0, 0.0, 0.0], angle: 52.0, slide: [0.0; 3] };
const BOOT: u32 = 20;
/// The doors: the title's joint, how it rests, and ours, which goes as far. On
/// a joint under the title's own door a door of ours followed the mirror, which
/// folds at a touch, and a door that hangs loose after a bump.
const DOORS: [(u32, [f32; 4], Part); 2] = [
    (51, [-0.029_044, 0.581_074, 0.020_757, 0.813_067], Part { on: 174, at: [-0.93, 0.15, 0.32], up: &[170], hinge: [-0.910_7, 0.761_9, 0.431_8], line: [0.943_7, 0.071_35, 0.323_02], angle: -58.0, slide: [0.0; 3] }),
    (63, [-0.029_044, -0.581_074, -0.020_757, 0.813_068], Part { on: 241, at: [0.93, 0.15, 0.32], up: &[237], hinge: [0.910_7, 0.761_9, 0.431_8], line: [-0.943_7, 0.071_35, 0.323_02], angle: 58.0, slide: [0.0; 3] }),
];
/// A lid or a door the title has open by less than this, degrees, is one that
/// a bump shook loose: ours stays shut.
const LOOSE: f32 = 12.0;
/// The panels that lie over the headlights by day.
const PANELS: [Part; 2] = [
    Part { on: 78, at: [-0.648, 1.98, 0.21], up: &[77], hinge: [-0.648_4, 2.129_1, 0.139_7], line: [1.0, 0.0, 0.0], angle: 9.6, slide: [0.0; 3] },
    Part { on: 80, at: [0.648, 1.98, 0.21], up: &[77], hinge: [0.648_6, 2.129_1, 0.139_7], line: [1.0, 0.0, 0.0], angle: 9.6, slide: [0.0; 3] },
];
/// Behind the front wheels, and before the windscreen.
const VENTS: [Part; 3] = [
    Part { on: 79, at: [-0.99, 0.99, 0.10], up: &[77], hinge: [-0.992_9, 1.035_6, 0.091_1], line: [0.0, 0.0, -1.0], angle: 7.5, slide: [0.0; 3] },
    Part { on: 81, at: [0.99, 0.99, 0.10], up: &[77], hinge: [0.993_1, 1.035_6, 0.091_1], line: [0.0, 0.0, 1.0], angle: 7.5, slide: [0.0; 3] },
    Part { on: 239, at: [0.0, 1.70, 0.32], up: &[237], hinge: [0.0, 1.743_1, 0.305_9], line: [1.0, 0.0, 0.0], angle: 13.0, slide: [0.0; 3] },
];
/// The brake light's strip rests six centimetres inside the bumper.
const STRIP: (u32, [f32; 3]) = (49, [0.0, -1.98, 0.40]);
const STRIP_OUT: f32 = 0.061;
/// A strip of light on a joint of its own: the joint, where it rests and how it
/// lies there (the title's file has some of them turned: set straight, the strip
/// comes out turned the other way), and the joints above it.
struct Lamp {
    on: u32,
    at: [f32; 3],
    lies: [f32; 4],
    up: &'static [u32],
}
const STRAIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
/// Our own indicators, the left ones first: in front, behind and on the side,
/// each on a joint of its own at its place, or a dent in the nose would carry
/// the one on the side onto the door. Off, they are as good as not drawn.
const BLINKS: [Lamp; 6] = [
    Lamp { on: 50, at: [-0.49, 2.19, 0.12], lies: STRAIGHT, up: &[] },
    Lamp { on: 167, at: [-0.744, -1.99, 0.453], lies: [0.000_246, -0.051_223, 0.985_575, 0.161_299], up: &[166] },
    Lamp { on: 144, at: [-1.0, 0.976, 0.277], lies: [-0.016_777, -0.031_827, 0.049_09, 0.998_146], up: &[143, 115] },
    Lamp { on: 89, at: [0.49, 2.19, 0.12], lies: STRAIGHT, up: &[87, 85] },
    Lamp { on: 169, at: [0.744, -1.99, 0.453], lies: [-0.005_597, -0.182_408, 0.982_764, 0.029_529], up: &[168] },
    Lamp { on: 146, at: [1.0, 0.976, 0.277], lies: [0.998_146, -0.049_09, -0.031_827, 0.016_777], up: &[145, 115] },
];
/// The white line across its nose: as on the real one it shines by day too, with
/// the headlights shut; parked, with nobody of ours in it, it is dark.
const NOSE: Lamp = Lamp { on: 165, at: [0.0, 2.235, 0.125], lies: [-0.170_446, -0.166_76, -0.693_789, 0.679_556], up: &[164] };
/// How often a second they come on.
const BEAT: f32 = 1.5;
/// The spoiler's joint, the one above it, where it rests on the body, and the
/// line the spoiler turns about, metres.
const SPOILER: (u32, u32) = (172, 170);
const REST: [f32; 3] = [0.0, -1.95, 0.53];
const HINGE: [f32; 3] = [0.0, -1.827_0, 0.564_8];
/// Out: so far back and up, and so far tilted; as an air brake that much more.
const SLIDE: [f32; 3] = [0.0, -0.222_0, 0.124_4];
const TILT: f32 = 8.0;
const BRAKE_TILT: f32 = 24.0;
/// Metres a second: up above the one, down again below the other.
const UP_AT: f32 = 22.0;
const DOWN_AT: f32 = 14.0;
/// Metres a second lost in a second, when it counts as hard braking, and when
/// the brake light goes on.
const HARD: f32 = 5.5;
const LIT: f32 = 2.2;
/// Seconds the boosters burn on a full tank, and how long it fills.
const BURN: f32 = 6.0;
const FILL: f32 = 9.0;
/// Metres a second gained in a second, and where the push has faded out.
const PUSH: f32 = 24.0;
const TOP: f32 = 135.0;
/// The boosters' button: held for longer than this it is the boost, let go
/// before it was a tap: a jump. Seconds. It was 0.22, and a thumb is slower than
/// that. In the air there is no such limit: every press counts there at once.
pub(in crate::game) const TAP: f32 = 0.30;
/// The jump: how fast it is to go up, metres a second (about nine metres high),
/// how fast it gains that, for how long it is pushed at
/// most, what part of the tank it takes, and how long after it the next one may
/// come. Its speed is told a frame or two late, and the game has but 15 to 20 of
/// them a second: what was given counts as well, or it went up twelve metres and
/// stayed there for three seconds.
const LEAP: f32 = 14.3;
/// The push of a jump acts before its middle and set the nose turning, by so much
/// for each metre a second, radians a second: it stood 28 degrees up on a jump
/// that nobody steered. The front rockets blow that much less.
const TIPS: f32 = 0.05;
const LEAPS_BY: f32 = 100.0;
const LEAPS: f32 = 0.50;
const COSTS: f32 = 0.10;
const AGAIN: f32 = 0.4;
/// The rockets push and that is all they do: what they have set turning turns
/// on, and nothing holds the car up. In the air it falls a little faster than the
/// title would let it, metres a second in a second: with the title's pull alone
/// two tons hang there like a balloon, and with 6.2 more it slammed down.
const PULL: f32 = 9.8;
const WEIGHT: f32 = 2.6;
/// How long the corner rockets burn on a full tank, seconds.
const ALOFT: f32 = 9.0;
/// A flip by itself: a kick that sets it turning, nothing while it goes round,
/// and a kick against it at the end. How fast it may turn at least and at most,
/// radians a second, how hard the kicks are for nose over and about its length,
/// how long a flip needs in the air, seconds, and how much faster upwards the
/// first kick throws it at most when it has not that long, metres a second.
const FLIPS: [f32; 2] = [4.4, 8.6];
const KICKS: [f32; 2] = [38.0, 46.0];
const ROUND: [f32; 2] = [1.75, 1.65];
const POP: f32 = 11.0;
/// Less time than this in the air, that throw included, and no flip begins: it
/// would end on the roof.
const TOO_LATE: f32 = 1.5;
/// And so far off the ground it has to be, metres.
const CLEAR: f32 = 0.5;
/// How much of the time in the air a flip may take.
const SPARE: f32 = 0.75;
/// What the player wants in the air waits so long until it can begin, seconds: a
/// key pressed while the jump still pushes, or in the last bit of a flip. The
/// button alone waits a moment for a direction: fingers do not come down at once.
/// And what is pressed so soon after a flip began still means that same flip.
const WAITS: f32 = 0.8;
const JOINS: f32 = 0.18;
const SAME: f32 = 0.5;
/// A stick this far out is a flip, less far it only leans the car.
pub(in crate::game) const FULL: f32 = 0.65;
/// How hard it is stopped at the end, radians a second in a second: as gently as
/// there is time for. The game has 17 to 23 pictures a second and tells how it
/// lies a picture late: stopped at once it swung back by 36 degrees before it
/// went on. For the same reason what it was given in the last two pictures counts
/// as turning already, so much of it, and it looks so many pictures ahead.
const STOPS: [f32; 4] = [14.0, 19.0, 26.0, 36.0];
const GAVE: [f32; 2] = [0.65, 0.25];
const AHEAD: f32 = 3.6;
/// Before the ground, when nobody steers: from so many seconds away at most they
/// bring it level, how stiff and how damped, and how hard at most.
const HELPS: f32 = 1.5;
const LEVELS: [f32; 2] = [30.0, 9.5];
const HARDEST: [f32; 3] = [16.0, 22.0, 6.0];
/// The landing burn, all four under the corners. It lights when stopping the fall
/// down to `LANDS`, metres a second, would take a pull of `BURNS`, metres a second
/// in a second: from ten metres that is about a second before the ground. From
/// then on it blows as hard as it takes to be that slow there, and never harder
/// than `HARDEST_BURN`. It has to see so far ahead, seconds, as the game tells it
/// everything a picture late.
const LANDS: f32 = 2.5;
const BURNS: f32 = 9.0;
const HARDEST_BURN: f32 = 60.0;
const LATE: f32 = 1.3;
/// Off a ramp or a hill, without the rockets, only a fall that would end faster
/// than this is taken.
const ROUGH: f32 = 8.0;
/// How long the bottom nozzles are still seen to blow after the push of a jump,
/// seconds: that is over within three frames.
const PUFF: f32 = 0.16;
/// A jump that nobody steers follows its own way: the nose up while it rises and
/// down while it falls, by so much of the angle it flies at and never more than
/// that, radians. It swings there softly.
const FOLLOWS: (f32, f32) = (0.50, 0.14);
const SWINGS: [f32; 2] = [21.0, 6.6];
/// The air turns a fast car's nose to where it flies: for each metre a second,
/// squared, and at most.
const VANE: (f32, f32) = (0.002_2, 2.2);
/// The boost throws its weight back: so hard at first and as long as it burns,
/// radians a second in a second, and forward again when it ends.
const THROWS: [f32; 3] = [3.6, 0.9, -2.8];
/// The fans under it hold it to a road that is steep or hangs over: metres a
/// second in a second, and how much of the world's up its own up has left there.
const FANS: f32 = 15.0;
pub(in crate::game) const STEEP: f32 = 0.80;
/// The corner rockets under the stick: how hard they turn it, radians a second
/// in a second, and the speed where that has faded out: nose up, to the right
/// about its length, nose to the right. And what one radian a second takes at
/// the ends, metres a second.
const PUSHES: [f32; 3] = [11.0, 15.0, 4.0];
const RATES: [f32; 3] = [4.4, 6.2, 1.5];
const TAKES: [f32; 3] = [0.58, 0.26, 0.63];
/// Off the ground for less long than this it is a bump or the top of a hill:
/// there the player still steers, and must not roll it over.
const HOP: f32 = 0.3;
/// What can be tried while the game runs, without a new ViceDeck for every try
/// (`roadster.tune.txt` beside the pack, a name and a number on each line): the
/// name, what it is otherwise, and the least and the most it may be.
pub(in crate::game) const TUNES: [(&str, f32, f32, f32); 9] = [("leap", LEAP, 4.0, 30.0), ("weight", WEIGHT, 0.0, 25.0), ("tips", TIPS, -0.2, 0.2), ("push", PUSH, 4.0, 60.0), ("nose", FOLLOWS.1, 0.0, 0.6), ("stops", 1.0, 0.4, 3.0), ("lands", LANDS, 0.5, 9.0), ("burns", BURNS, 2.0, 40.0), ("spokes", 1.0, 0.0, 1.0)];
static TUNED: [AtomicU32; TUNES.len()] = [const { AtomicU32::new(u32::MAX) }; TUNES.len()];

fn tuned(i: usize) -> f32 {
    match TUNED[i].load(Ordering::Relaxed) {
        u32::MAX => TUNES[i].1,
        bits => f32::from_bits(bits),
    }
}

/// Takes the file's numbers over, and whatever it does not name as usual again;
/// `false`, and nothing changed, when a line is not understood.
pub(in crate::game) fn tune(text: &str) -> bool {
    let mut all = [u32::MAX; TUNES.len()];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut words = line.split_whitespace();
        let (Some(i), Some(v), None) = (words.next().and_then(|n| TUNES.iter().position(|t| t.0 == n)), words.next().and_then(|v| v.parse::<f32>().ok()), words.next()) else { return false };
        if !(TUNES[i].2..=TUNES[i].3).contains(&v) {
            return false;
        }
        all[i] = v.to_bits();
    }
    TUNED.iter().zip(all).for_each(|(t, v)| t.store(v, Ordering::Relaxed));
    true
}

/// Where the pushes act, metres from its middle: nose and tail, the sides.
pub(in crate::game) const ENDS: f32 = 1.5;
pub(in crate::game) const SIDES: f32 = 0.8;

pub(super) fn is(key: u32) -> bool {
    static KEYS: OnceLock<[u32; 4]> = OnceLock::new();
    KEYS.get_or_init(|| NAMES.map(joaat)).contains(&key)
}

/// The four of them, each in a skin of its own: white, and the three of the
/// aircraft, Vice, City grey and Night. None wears the title's car paint: it gave
/// the white one a paint by chance, and its own nearest to white is a pink pearl.
pub(in crate::game) const NAMES: [&str; 4] = [NAME, "vdrstrv", "vdrstrc", "vdrstrn"];

/// Whether this vehicle is one.
pub(in crate::game) fn ours(car: usize) -> bool {
    key(car).is_some_and(is)
}

/// What was pressed in the air since the last picture: a direction, nose up and
/// to the right, and the boosters' button. However short or long it was held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::game) struct Press {
    pub way: Option<[f32; 2]>,
    pub button: bool,
}

/// What became of it, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) enum Said {
    /// A flip: nose over (0) or about its length (1), which way, the seconds it has
    /// until the ground, and how much faster upwards its kick throws it.
    Flips(usize, bool, f32, f32),
    /// Once more round.
    Again,
    /// No time for it: so many seconds were left.
    Late(f32),
    /// Not while it lies on its roof or its side: no rocket is up there.
    Lies,
}

/// A flip under way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flip {
    /// Nose over (0) or about its length (1), and which way.
    line: usize,
    way: f32,
    /// How much of it is left, radians, and how fast it is to turn.
    left: f32,
    goal: f32,
    /// How hard it is stopped.
    stops: f32,
    /// The first kick is still on, and how much faster upwards it still throws.
    kicks: bool,
    pop: f32,
    /// Seconds since it began.
    since: f32,
}

/// What one of them does: the player's.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Ride {
    number: u32,
    /// The player sits in it.
    driven: bool,
    speed: f32,
    rim: [f32; 2],
    /// How fast it slows down, smoothed.
    slows: f32,
    held: f32,
    raised: bool,
    /// 0 to 1: the spoiler out, tilted as a brake, the tank.
    pub(in crate::game) up: f32,
    pub(in crate::game) brake: f32,
    pub(in crate::game) tank: f32,
    empty: bool,
    /// Infinite fuel and nitro is on: its tank is one too.
    pub(in crate::game) endless: bool,
    /// Seconds the brake light stays on.
    lit: f32,
    /// The main boosters burn.
    burns: bool,
    /// 0 to 1: the panels down, the lights showing.
    panels: f32,
    /// The indicators, left and right, and how far into a beat they are.
    blinks: [bool; 2],
    beat: f32,
    /// Seconds the jump still pushes, and until the next one may come; what it
    /// has given so far, less what the fall took, metres a second, and how long
    /// it is still seen.
    leaps: f32,
    rests: f32,
    given: f32,
    puff: f32,
    air: bool,
    /// Seconds off the ground.
    aloft: f32,
    /// The button: for how long it has been down.
    down: f32,
    /// It took off by a jump or a boost: until it stands again the stick turns
    /// it. Over a hill it does not.
    armed: bool,
    /// It took off by a tap and nobody has turned it since: they keep it level
    /// all the way, or the push of the jump alone would tip its nose up.
    plain: bool,
    /// The corner rockets burn for the stick or a flip, and whether they burn by
    /// themselves before the ground.
    rocket: bool,
    helps: bool,
    /// How fast it fell when the landing burn began, while that burns.
    lands: Option<f32>,
    /// What the player wants, and since when; and since when the button alone was
    /// pressed.
    wish: Option<([f32; 2], f32)>,
    alone: Option<f32>,
    said: Option<Said>,
    /// How high it is above where it took off, as far as its speed tells.
    over: f32,
    /// How much of the boosters' push is there, 0 to 1, for how long they have
    /// burnt, and for how long they have been out.
    surge: f32,
    burnt: f32,
    out: f32,
    /// After a jump: seconds until the title has to say that the car flies.
    grace: f32,
    /// After a flip: seconds they still stop it turning, and nothing else.
    ends: f32,
    flip: Option<Flip>,
    /// The line of the last flip, and how much it was set turning about that in
    /// the last two pictures, radians a second.
    line: usize,
    gave: [f32; 2],
    /// How much faster upwards the jump has just pushed it.
    shoved: f32,
    /// What the eight corner nozzles blow, 0 to 1: down, then to the sides, each
    /// front left, front right, rear left, rear right.
    jets: [f32; 8],
    was: Option<[[f32; 3]; 3]>,
    rate: [f32; 3],
}

impl Ride {
    pub(in crate::game) const fn new(number: u32) -> Ride {
        Ride { number, driven: false, speed: 0.0, rim: [0.0; 2], slows: 0.0, held: 0.0, raised: false, up: 0.0, brake: 0.0, tank: 1.0, empty: false, endless: false, lit: 0.0, burns: false, panels: 0.0, blinks: [false; 2], beat: 0.0, leaps: 0.0, rests: 0.0, given: 0.0, puff: 0.0, air: false, aloft: 0.0, down: 0.0, armed: false, plain: false, rocket: false, helps: false, lands: None, wish: None, alone: None, said: None, over: 0.0, surge: 0.0, burnt: 0.0, out: 9.0, grace: 0.0, ends: 0.0, flip: None, line: 0, gave: [0.0; 2], shoved: 0.0, jets: [0.0; 8], was: None, rate: [0.0; 3] }
    }

    /// `dt` seconds on; `foot` is the brake pedal. Returns by how much the
    /// boosters push it, metres a second.
    pub(in crate::game) fn go(&mut self, speed: f32, wants: bool, foot: bool, dt: f32) -> f32 {
        if !speed.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        let dt = dt.min(0.1);
        if self.endless {
            self.tank = 1.0;
        }
        let slows = ((self.speed - speed) / dt).clamp(-60.0, 60.0);
        self.slows += (slows - self.slows) * (dt * 12.0).min(1.0);
        self.speed = speed;
        self.raised = if self.raised { speed > DOWN_AT } else { speed > UP_AT };
        self.lit = if foot || self.slows > LIT { 0.12 } else { (self.lit - dt).max(0.0) };
        // A brake let go for a moment does not flap it.
        self.held = if self.slows > HARD && speed > DOWN_AT { 0.45 } else { (self.held - dt).max(0.0) };
        let to = |now: f32, goal: bool, time: f32| if goal { (now + dt / time).min(1.0) } else { (now - dt / time).max(0.0) };
        self.brake = to(self.brake, self.held > 0.0, 0.18);
        self.up = to(self.up, self.raised || self.brake > 0.0, 0.7);
        // An empty tank has to fill a little first, or it would stutter.
        self.burns = false;
        self.empty = self.tank <= 0.0 || (self.empty && self.tank < 0.15);
        if !wants || self.empty {
            // It does not fill while the corner rockets empty it.
            if !self.rocket {
                self.tank = (self.tank + dt / FILL).min(1.0);
            }
            (self.surge, self.burnt, self.out) = (0.0, 0.0, self.out + dt);
            return 0.0;
        }
        self.burns = true;
        self.tank = (self.tank - dt / BURN).max(0.0);
        // The push is there within a tenth of a second, not at once.
        (self.surge, self.burnt, self.out) = ((self.surge + dt / 0.10).min(1.0), self.burnt + dt, 0.0);
        tuned(3) * self.surge * dt * ((TOP - speed) / 40.0).clamp(0.0, 1.0)
    }

    // One advance per script tick, even if the renderer visits a car repeatedly.
    // +Y travel rolls about -X. Radii include the 4 mm shell in car_export.py.
    pub(in crate::game) fn roll(&mut self, forward: f32, dt: f32) {
        if !forward.is_finite() || !dt.is_finite() || dt <= 0.0 { return; }
        let limit = (330.0 * dt).min(23.0);
        for (phase, radius) in self.rim.iter_mut().zip([0.3264, 0.3604]) {
            let step = (forward * dt / radius).to_degrees();
            // Exact rolling at walking pace, then ease into the sampling limit.
            let knee = limit * 0.6;
            let extra = (step.abs() - knee).max(0.0);
            let shown = step.abs().min(knee) + (limit - knee) * (extra / (limit - knee + extra));
            *phase = (*phase - shown.copysign(step)) % 360.0;
        }
    }

    fn rest(&mut self) {
        (self.driven, self.burns, self.leaps, self.puff, self.lit, self.air, self.surge, self.burnt, self.out) = (false, false, 0.0, 0.0, 0.0, false, 0.0, 0.0, 9.0);
        (self.rocket, self.helps, self.ends, self.armed, self.flip, self.jets) = (false, false, 0.0, false, None, [0.0; 8]);
        (self.lands, self.wish, self.alone) = (None, None, None);
    }

    /// Whether the main boosters burn now, and what the corner nozzles blow.
    pub(in crate::game) fn fire(&self) -> (bool, [f32; 8]) {
        (self.burns, self.jets)
    }

    /// What has just become of a press, once.
    pub(in crate::game) fn says(&mut self) -> Option<Said> {
        self.said.take()
    }

    /// Whether it is about to leave the ground, or just has, whatever the title says.
    pub(in crate::game) fn leaves(&self) -> bool {
        self.leaps > 0.0 || self.grace > 0.0
    }

    /// Whether the landing burn is on.
    pub(in crate::game) fn lands(&self) -> bool {
        self.lands.is_some()
    }

    /// The boosters' one button, a frame on: whether it was tapped, just now,
    /// and whether it is held.
    pub(in crate::game) fn button(&mut self, down: bool, dt: f32) -> (bool, bool) {
        let was = self.down;
        self.down = if down { was + dt.clamp(0.0, 0.1) } else { 0.0 };
        (!down && was > 0.0 && was <= TAP, down && self.down > TAP)
    }

    /// Whether the boosters may push it on: on the ground, and as long as it has
    /// left that for a moment only. Their own kick lifts the front wheels, and the
    /// title calls that flying: they went out in the middle of a boost.
    pub(in crate::game) fn may_push(&self, air: bool) -> bool {
        !air || self.burns && self.aloft < HOP
    }

    /// The headlights' panels, a frame on.
    pub(in crate::game) fn light(&mut self, on: bool, dt: f32) {
        let step = dt.clamp(0.0, 0.1) / 0.6;
        self.panels = (self.panels + if on { step } else { -step }).clamp(0.0, 1.0);
    }

    /// The indicators, a frame on: they begin lit.
    pub(in crate::game) fn blink(&mut self, on: [bool; 2], dt: f32) {
        self.beat = if on == [false; 2] { 0.0 } else { (self.beat + dt.clamp(0.0, 0.1) * BEAT).fract() };
        self.blinks = on.map(|o| o && self.beat < 0.55);
    }

    /// The jump, after `go`, at `rise` metres a second upwards: how much faster
    /// upwards, metres a second. One tap, one jump, off the ground only, and gas
    /// from the tank. It pushes until the car is as fast as it is to be, however
    /// heavy it is. `stands`: on its wheels, or with a road under them. On its roof
    /// nothing pushes it: there is no rocket up there.
    pub(in crate::game) fn leap(&mut self, tapped: bool, air: bool, stands: bool, rise: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.1);
        self.air = air;
        self.rests = (self.rests - dt).max(0.0);
        if tapped && !air && !stands {
            self.said = Some(Said::Lies);
        } else if tapped && !air && self.rests <= 0.0 && self.leaps <= 0.0 {
            // An empty tank ends the boost, never a jump or a flip: nobody saw why it
            // stayed on the ground.
            self.tank = (self.tank - COSTS).max(0.0);
            (self.leaps, self.rests, self.armed, self.plain, self.over, self.given) = (LEAPS, LEAPS + AGAIN, true, true, 0.0, 0.0);
        }
        self.puff = (self.puff - dt).max(0.0);
        self.shoved = 0.0;
        if self.leaps <= 0.0 {
            return 0.0;
        }
        self.leaps -= dt;
        let lacks = tuned(0) - rise.max(self.given * 0.95);
        // Gravity takes back a part of every push: nearly as fast is enough.
        if lacks <= 1.0 || self.leaps <= 0.0 {
            // Up it is: the stick has the corner rockets at once.
            (self.leaps, self.aloft, self.grace, self.puff) = (0.0, HOP, 0.3, PUFF);
            return 0.0;
        }
        let push = (LEAPS_BY * dt).min(lacks);
        self.given += push - PULL * dt;
        self.shoved = push;
        push
    }

    /// How long until it is down, seconds, from `high` metres and at `rise` metres a
    /// second upwards, if nothing slows it.
    fn left_up(&self, high: f32, rise: f32) -> f32 {
        let g = PULL + if self.armed { tuned(1) } else { 0.0 };
        (rise + (rise * rise + 2.0 * g * high.max(0.0)).sqrt()).max(0.0) / g
    }

    /// Takes in what was pressed; `held` is the direction held meanwhile. A press
    /// is never too short, too long or too early: it waits until it can be done.
    fn hear(&mut self, press: Press, held: [f32; 2], flies: bool, dt: f32) {
        // Over a hill the stick is the title's: there only the button begins it.
        let hears = flies || self.leaps > 0.0;
        if !hears {
            (self.wish, self.alone) = (None, None);
            return;
        }
        self.wish = self.wish.map(|(way, since)| (way, since + dt)).filter(|w| w.1 <= WAITS);
        // A key and the button pressed for the same flip are one wish.
        if self.flip.is_some_and(|f| f.since < SAME) {
            self.alone = None;
            return;
        }
        if let Some(way) = press.way.filter(|_| self.armed || self.alone.is_some() || press.button) {
            (self.wish, self.alone) = (Some((way, 0.0)), None);
        } else if press.button {
            (self.wish, self.alone) = if held == [0.0; 2] { (self.wish, Some(0.0)) } else { (Some((held, 0.0)), None) };
        } else if let Some(since) = &mut self.alone {
            *since += dt;
            if held != [0.0; 2] {
                (self.wish, self.alone) = (Some((held, 0.0)), None);
            } else if *since > JOINS {
                // The button and nothing else: to the left, as a kickflip goes.
                (self.wish, self.alone) = (Some(([0.0, -1.0], 0.0)), None);
            }
        }
    }

    /// Begins the flip that is wished for, `high` metres up and rising at `rise`:
    /// once round and level again before it is down, or not at all.
    fn begin(&mut self, way: [f32; 2], high: f32, rise: f32) {
        let nose = way[0].abs() >= way[1].abs();
        let line = usize::from(!nose);
        // When there is not the time for it, the kick throws it up as well.
        let was = std::mem::replace(&mut self.armed, true);
        let pop = (0..=16).map(|n| POP * n as f32 / 16.0).find(|p| self.left_up(high, rise + p) >= ROUND[line]).unwrap_or(POP);
        let all = self.left_up(high, rise + pop);
        // Lying on the ground it does not fly, whatever the title says.
        if all < TOO_LATE || high < CLEAR {
            (self.said, self.armed) = (Some(Said::Late(self.left_up(high, rise))), was);
            return;
        }
        // As slowly round and as gently stopped as it can be by then, with a
        // quarter of the time left to come level and to land.
        let (time, tau) = (all * SPARE, std::f32::consts::TAU);
        let ways = STOPS.iter().flat_map(|s| (0..=20).map(move |n| (*s, FLIPS[0] + (FLIPS[1] - FLIPS[0]) * n as f32 / 20.0)));
        let (stops, goal) = ways.into_iter().find(|(s, g)| tau / g + g / (2.0 * s) + 0.15 <= time).unwrap_or((STOPS[3], FLIPS[1]));
        let way = way[line].signum();
        (self.line, self.gave) = (line, [0.0; 2]);
        self.flip = Some(Flip { line, way, left: tau, goal, stops: stops * tuned(5), kicks: true, pop, since: 0.0 });
        self.said = Some(Said::Flips(line, way > 0.0, all, pop));
    }

    /// The landing burn: how hard it pushes up, metres a second in a second, when
    /// it falls at `falls` with the ground `high` metres below.
    fn brakes(&mut self, falls: f32, high: f32, dt: f32) -> f32 {
        let g = PULL + if self.armed { tuned(1) } else { 0.0 };
        // What is told is a picture old, and what is given now counts from the next.
        let ahead = dt * LATE;
        let (falls, high) = (if self.lands.is_some() { falls } else { falls + g * ahead }, (high - falls.max(0.0) * ahead).max(0.12));
        let takes = (falls * falls - tuned(6) * tuned(6)) / (2.0 * high);
        if self.lands.is_none() {
            let ends = (falls * falls + 2.0 * g * high).sqrt();
            // Later than its picture allows it would begin too late.
            if falls <= tuned(6) || ends < if self.armed { tuned(6) + 1.0 } else { ROUGH } || takes < tuned(7) {
                return 0.0;
            }
            self.lands = Some(falls);
        }
        // As slow as it is to be, it only carries its weight.
        (if falls > tuned(6) { takes } else { (falls - tuned(6)) * 4.0 } + g).clamp(0.0, HARDEST_BURN)
    }

    /// The corner rockets, after `leap`. `press` is what was pressed since the last
    /// picture, `asked` how the stick or the keys are held, -1 to 1 for nose up, to
    /// the right about its length; `v` how it moves, metres a second, `high` how far
    /// below it the ground is, and `road` whether there is
    /// something solid right under its wheels, however it lies: on its roof there
    /// is not, and the fans would throw it into the sky.
    ///
    /// Every direction is a whole flip, by a press of any length; held on it goes
    /// round again if there is time. The ground always wins: before it the rockets
    /// bring the car onto its wheels and take the fall, whatever is held.
    /// Returns how much faster in the world's directions, metres a second, and
    /// the pushes at one end that turn it; the other end gets the same the other
    /// way.
    pub(in crate::game) fn fly(&mut self, axes: [[f32; 3]; 3], v: [f32; 3], asked: [f32; 2], press: Press, high: Option<f32>, road: bool, dt: f32) -> ([f32; 3], [f32; 3]) {
        let dt = dt.clamp(0.0, 0.1);
        let flies = self.air || self.grace > 0.0;
        self.aloft = if flies { self.aloft + dt } else { 0.0 };
        self.over = if flies || self.leaps > 0.0 { self.over + v[2] * dt } else { 0.0 };
        let mut by = [0.0f32; 3];
        let full = asked.iter().any(|a| a.abs() >= FULL);
        self.hear(press, if full || asked.iter().any(|a| a.abs() > 0.4) { asked } else { [0.0; 2] }, flies && !road, dt);
        // A stick that is only a little out leans it, for as long as it is.
        let leans = !full && asked.iter().any(|a| a.abs() > 0.15);
        if road && self.leaps <= 0.0 && !self.rocket && axes[2][2] < STEEP && crate::deck::missile::long(v) > 3.0 {
            by = axes[2].map(|c| -c * FANS * dt);
        }
        // How hard it is turned, how much of that the rockets do, and how hard the
        // landing burn is seen to blow.
        let (mut turn, mut shown, mut burn) = ([0.0f32; 3], [0.0f32; 3], 0.0);
        if !self.air || dt <= 0.0 {
            // A jump that has just ended is not over because the title still
            // says the car stands.
            self.grace -= dt;
            if self.grace <= 0.0 && self.leaps <= 0.0 {
                (self.armed, self.flip, self.plain) = (self.burns, None, false);
            }
            (self.rocket, self.helps, self.ends, self.lands) = (false, false, 0.0, None);
            (self.was, self.rate) = (None, [0.0; 3]);
            // The boost throws its weight on the rear springs, and lets go of it.
            if self.leaps <= 0.0 && self.grace <= 0.0 && axes[2][2] > 0.7 {
                turn[0] = if self.burns { THROWS[1] + THROWS[0] * (-self.burnt / 0.22).exp() } else if self.out < 0.12 { THROWS[2] } else { 0.0 };
            }
        } else {
            self.grace = 0.0;
            // The ground as it was measured, or as high as it took off.
            let clear = high.unwrap_or(self.over).max(0.0);
            let left = self.left_up(clear, v[2]);
            if self.flip.is_none() && self.aloft >= HOP && self.leaps <= 0.0 && !road && let Some((way, _)) = self.wish.take() {
                self.begin(way, clear, v[2]);
            }
            self.plain &= !leans || self.flip.is_some();
            if let Some(f) = &mut self.flip {
                f.since += dt;
                // Still held near the end of it, and time for one more.
                let whole = (f.left + std::f32::consts::TAU) / f.goal + f.goal / (2.0 * f.stops) + 0.15;
                if !f.kicks && f.left < 2.2 && f.left > f.goal * f.goal / (2.0 * f.stops) + 0.3 && asked[f.line] * f.way >= FULL && whole < left * SPARE {
                    f.left += std::f32::consts::TAU;
                    self.said = Some(Said::Again);
                }
            }
            // It hit something, or the ground came sooner than thought: whatever it
            // was doing, now only its wheels count.
            if left < 0.30 && self.flip.is_some_and(|f| f.left > 0.8) {
                self.flip = None;
            }
            self.ends = (self.ends - dt).max(0.0);
            let falls = -v[2];
            // As early as it needs from how it lies, and no earlier.
            let lies = (1.0 - axes[2][2].clamp(-1.0, 1.0)).max(0.0).sqrt() * 2.2;
            let needs = (0.32 + 2.3 * (lies / HARDEST[1]).sqrt() + self.rate[0].abs().max(self.rate[1].abs()) / HARDEST[0]).min(HELPS);
            self.helps = !road && self.flip.is_none() && self.aloft >= HOP && (high.is_some() || self.armed) && (left < needs || self.helps && left < HELPS || self.lands.is_some());
            self.rocket = self.armed && (self.flip.is_some() || self.tank > 0.0 && leans && !self.helps);
            if self.rocket && self.flip.is_none_or(|f| f.kicks) {
                self.tank = (self.tank - dt / ALOFT).max(0.0);
            }
            if self.armed && self.aloft >= HOP {
                by[2] -= tuned(1) * dt;
            }
            if let Some(f) = &mut self.flip {
                let more = f.pop.min(POP * 6.0 * dt);
                (f.pop, by[2]) = (f.pop - more, by[2] + more);
            }
            // The last bit of a flip may overlap with it.
            if self.flip.is_none_or(|f| f.left < 0.9) && self.aloft >= HOP && !road && axes[2][2] > 0.55 && let Some(high) = high.filter(|_| falls > 0.0) {
                let push = self.brakes(falls, high, dt);
                by[2] += push * dt;
                // Stronger the slower it has become, and seen until it stands.
                burn = self.lands.map_or(0.0, |from| 0.6 + 0.4 * (1.0 - (falls - tuned(6)) / (from - tuned(6)).max(0.5)).clamp(0.0, 1.0));
            }
            if self.aloft >= HOP {
                (turn, shown) = self.stunt(axes, v, if self.rocket { [asked[0], asked[1], 0.0] } else { [0.0; 3] }, dt);
            } else {
                (self.was, self.rate) = (None, [0.0; 3]);
            }
        }
        self.blow(axes, shown, burn, dt);
        let mut ends: [f32; 3] = std::array::from_fn(|i| turn[i] * TAKES[i] * dt);
        ends[0] -= self.shoved * tuned(2) * TAKES[0];
        (by, ends)
    }

    /// What the corner nozzles have to blow for this. A nozzle pushes the car away
    /// from its flame, and only those burn that do the work: to turn it the two
    /// below on the side that goes up, to swing its nose round the ones at its
    /// sides, and all four below for a jump and before the ground alone. A flip that
    /// is thrown up is thrown up by its own two. `turns` is how hard they turn it,
    /// `burn` how hard the landing burn blows, 0 to 1.
    fn blow(&mut self, axes: [[f32; 3]; 3], turns: [f32; 3], burn: f32, dt: f32) {
        let [nose, right] = [0, 1].map(|i| (turns[i] / PUSHES[i] * 1.3).clamp(-1.0, 1.0));
        let lifts = if axes[2][2] < 0.3 { 0.0 } else if self.leaps > 0.0 || self.puff > 0.0 { 1.0 } else { burn };
        // A twitch is nothing to be seen.
        let round = Some(turns[2] / PUSHES[2]).filter(|r| r.abs() > 0.4).unwrap_or(0.0).clamp(-1.0, 1.0);
        let want: [f32; 8] = std::array::from_fn(|i| {
            let (front, left) = (i % 4 < 2, i % 2 == 0);
            let up = if front { nose } else { -nose };
            let over = if left { right } else { -right };
            // The nose goes to the right when the left one in front blows, and the
            // right one behind.
            let swings = if front == left { round } else { -round };
            if i < 4 { lifts + up.max(0.0) + over.max(0.0) } else { swings.max(0.0) * 0.8 }.min(1.0)
        });
        // There at once, and gone a moment later: a kick of a tenth of a second
        // is to be seen. But not while others blow against it: that looks like all
        // of them at once.
        let others = lifts == 0.0 && want.iter().any(|w| *w > 0.1);
        for (is, to) in self.jets.iter_mut().zip(want) {
            if others && to <= 0.0 {
                *is = 0.0;
                continue;
            }
            *is += (to - *is) * (1.0 - (-dt / if to > *is { 0.02 } else { 0.09 }).exp());
        }
    }

    /// How hard it is turned now, radians a second in a second, and how much of
    /// that the rockets do: for the player, for a flip, to land on its wheels.
    /// All else is the air's: what turns, turns on.
    fn stunt(&mut self, axes: [[f32; 3]; 3], v: [f32; 3], asked: [f32; 3], dt: f32) -> ([f32; 3], [f32; 3]) {
        use crate::deck::missile::{dot, long, sub};
        const NONE: ([f32; 3], [f32; 3]) = ([0.0; 3], [0.0; 3]);
        let Some(was) = self.was.replace(axes) else { return NONE };
        let (ahead, right) = (sub(axes[1], was[1]), sub(axes[0], was[0]));
        let now = [dot(ahead, axes[2]) / dt, -dot(right, axes[2]) / dt, dot(ahead, axes[0]) / dt];
        // A jump is a new place, not a turn.
        if now.iter().any(|r| !r.is_finite() || r.abs() > 15.0) {
            return NONE;
        }
        let share = 1.0 - (-dt * 22.0).exp();
        for (is, now) in self.rate.iter_mut().zip(now) {
            *is += (now - *is) * share;
        }
        let rate = self.rate;
        // How far it leans: the nose above the horizon, and how far it has to
        // turn to the right to lie level, the whole way round.
        let nose = axes[1][2].clamp(-1.0, 1.0).asin();
        // On its nose or tail there is no telling left from right.
        let side = if axes[1][2].abs() > 0.9 { 0.0 } else { axes[0][2].atan2(axes[2][2]) };
        let steady = |[stiff, damped]: [f32; 2], to: f32, i: usize| [to - nose, side, 0.0][i] * stiff - rate[i] * damped;
        let follows = (v[2].atan2((v[0] * v[0] + v[1] * v[1]).sqrt().max(12.0)) * FOLLOWS.0).clamp(-tuned(4), tuned(4));
        if let Some(mut f) = self.flip {
            let (i, hard) = (f.line, KICKS[f.line]);
            f.left -= now[i] * f.way * dt;
            let turns = (now[i] + self.gave[0] * GAVE[0] + self.gave[1] * GAVE[1]) * f.way;
            let left = f.left - turns * dt * AHEAD;
            // As fast as it can still be stopped from, and never quite still before
            // it is round.
            let safe = (2.0 * f.stops * (left - 0.10).max(0.0)).sqrt();
            let want = f.goal.min(safe).max((left.max(0.0) * 4.0).min(1.4));
            let kick = if f.kicks && safe >= f.goal * 0.98 {
                f.kicks = turns < 0.9 * f.goal;
                ((f.goal - turns) / dt * 0.7).clamp(0.0, hard)
            } else if turns > want {
                f.kicks = false;
                ((want - turns) / dt * 0.35).max(-2.0 * f.stops)
            } else if turns < 0.65 * want {
                // The air takes some of it.
                ((want - turns) / dt * 0.35).min(hard * 0.5)
            } else {
                0.0
            };
            self.gave = [kick * f.way * dt, self.gave[0]];
            let over = left < 0.14 && turns < 2.2 || f.left < 0.05;
            (self.flip, self.ends) = if over { (None, 0.45) } else { (Some(f), 0.0) };
            // Then it follows its way again, as if nobody had touched it.
            self.plain |= over;
            // The other two lines stay as they were; about its length its nose
            // follows its way meanwhile.
            let all = std::array::from_fn(|k| match k {
                _ if k == i => kick * f.way,
                // On its back up is down for the rockets.
                0 => ((follows - nose) * SWINGS[0] * axes[2][2] - rate[0] * SWINGS[1]).clamp(-6.0, 6.0),
                _ => (-rate[k] * 9.0).clamp(-HARDEST[k], HARDEST[k]),
            });
            return (all, std::array::from_fn(|k| if k == i { kick * f.way } else { 0.0 }));
        }
        let strong = |k: [f32; 2]| -> [f32; 3] { std::array::from_fn(|i| steady(k, 0.0, i).clamp(-HARDEST[i], HARDEST[i])) };
        if self.helps {
            let all = strong(LEVELS);
            return (all, all);
        }
        if self.ends > 0.0 {
            // The last of the turn is stopped; its nose is on its way already.
            let turns = now[self.line] + self.gave[0] * GAVE[0] + self.gave[1] * GAVE[1];
            let mut all: [f32; 3] = std::array::from_fn(|i| if i == self.line { (-turns * 10.8).clamp(-STOPS[0], STOPS[0]) } else { (-rate[i] * 9.0).clamp(-HARDEST[i], HARDEST[i]) });
            self.gave = [all[self.line] * dt, self.gave[0]];
            let shown = [0.0, all[1], all[2]];
            if turns.abs() < 0.8 {
                self.ends = 0.0;
            }
            if self.line != 0 || turns.abs() < 1.2 {
                all[0] = ((follows - nose) * SWINGS[0] * axes[2][2] - rate[0] * SWINGS[1]).clamp(-8.0, 8.0);
            }
            return (all, shown);
        }
        if asked.iter().any(|a| a.abs() > 0.15) {
            let all = std::array::from_fn(|i| {
                let a = if asked[i].abs() > 0.15 { asked[i].clamp(-1.0, 1.0) } else { 0.0 };
                a * PUSHES[i] * (1.0 - rate[i] * a.signum() / RATES[i]).clamp(0.0, 1.5)
            });
            return (all, all);
        }
        let speed = long(v);
        if self.plain {
            // Nobody has touched it: it follows the way it flies.
            return (std::array::from_fn(|i| steady(SWINGS, follows, i).clamp(-8.0, 8.0)), [0.0; 3]);
        }
        // Over a hill, without the rockets, it is all the title's.
        if !self.armed {
            return NONE;
        }
        // Let go: it turns on, and the air has a little of it.
        let vane = (speed * speed * VANE.0).min(VANE.1) / speed.max(1.0);
        let faces = dot(axes[1], v) > 0.0;
        let to = |line: [f32; 3]| if faces { dot(line, v) * vane } else { 0.0 };
        ([to(axes[2]) - rate[0] * 0.25, -rate[1] * 0.25, to(axes[0]) - rate[2] * 0.5], [0.0; 3])
    }
}

static RIDE: Mutex<Ride> = Mutex::new(Ride::new(0));
/// For the log: how far the front wheels were turned and steered, degrees at
/// most, and that ours were set at all.
static TURNED: AtomicBool = AtomicBool::new(false);
static GONE: AtomicUsize = AtomicUsize::new(0);

/// How the title chooses a car's sound set: push rsi; sub rsp, 20h; then the
/// vehicle at +B0, the set of last resort (`default_car`, or a boat's or
/// bicycle's by the kind at +FA), the search, and what it found to +690. The
/// search looks first for a set forced at +62C, once.
const SOUND: (usize, &[u8]) = (0xDE_F290, &[
    0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x81, 0xB0, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x41, 0xB8, 0xB8, 0xA6, 0xEA, 0x5D, 0xBA, 0xCB, 0x76, 0x75, 0xFB, 0x8A, 0x80, 0xFA, 0x00, 0x00, 0x00, 0x8D, 0x48, 0xF9, 0x80, 0xF9, 0x02, 0x48, 0x89, 0xF1, 0x41, 0x0F, 0x42, 0xD0, 0x3C, 0x02, 0x41, 0x0F, 0x44, 0xD0,
]);
const FORCED: usize = 0x62C;
const LIKE: &str = "raiden";
static SOUND_ON: AtomicUsize = AtomicUsize::new(0);
/// 1: chosen at least once; 2: told.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// Whose sound this is about to be, when it is ours.
fn sounds_ours(sound: usize) -> bool {
    let next = |at: usize| mem::read_u64(at).map(|p| p as usize).filter(|p| mem::plausible_ptr(*p));
    let key = || mem::read_u32(next(next(sound.checked_add(0xB0)?)?.checked_add(0x20)?)?.checked_add(0x68)?);
    key().is_some_and(is)
}

unsafe extern "system" fn on_sound(sound: usize) -> usize {
    let ours = std::panic::catch_unwind(|| sounds_ours(sound) && mem::write(sound + FORCED, &joaat(LIKE).to_le_bytes())).unwrap_or(false);
    if ours {
        CHOSEN.fetch_max(1, Ordering::Relaxed);
    }
    // SAFETY: the way to the title's own routine, with what it was given.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(SOUND_ON.load(Ordering::SeqCst))(sound) }
}

/// Listens where the title chooses the sound of a vehicle.
pub(super) fn listen(base: usize) {
    let known = mem::read_vec(base + SOUND.0, SOUND.1.len()).as_deref() == Some(SOUND.1);
    // SAFETY: the bytes compared: five of them are two whole instructions, none
    // of which names an address; the signature is the title's.
    let done = if known { unsafe { hook(base + SOUND.0, 5, on_sound as *const () as usize, &SOUND_ON) } } else { Err("the code is not the one known") };
    log(&format!("aircraft: the Roadster's electric sound: {}", done.err().unwrap_or("ready")));
}

/// The player's own, a frame on.
pub(in crate::game) fn ride<R>(car: usize, then: impl FnOnce(&mut Ride) -> R) -> Option<R> {
    let number = mem::read_u32(car.checked_add(0x9C)?)?;
    let mut r = RIDE.lock().unwrap_or_else(|e| e.into_inner());
    if r.number != number {
        *r = Ride::new(number);
    }
    r.driven = true;
    Some(then(&mut r))
}

/// The title's note of a flame of ours. Once a picture the title goes through its
/// notes: a flame that was not asked for since the last one is told to end, and
/// asked for again it begins from nothing. Our script has fewer steps than the title
/// draws pictures, so every flame went out and grew anew several times a second.
/// While it is to burn, `turn` sets that mark for every picture.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Kept {
    at: usize,
    key: [u64; 3],
    handle: u32,
    since: Instant,
}
/// The effect pool slot and its generation, immediately after the three key words.
const HANDLE: usize = 0x18;
/// In a note: that it was asked for.
#[cfg(test)]
const ASKED: usize = 0x1C;
/// Without a word from our script for so long the flame may go out.
const FORGOTTEN: Duration = Duration::from_millis(250);

impl Kept {
    pub(in crate::game) fn new(at: usize, key: [u64; 3]) -> Option<Kept> {
        if !mem::plausible_ptr(at) {
            return None;
        }
        Some(Kept { at, key, handle: mem::read_u32(at + HANDLE)?, since: Instant::now() })
    }

    /// A recycled note can have the same nozzle key but a different effect.
    fn checked(&self, mark: bool) -> bool {
        unsafe extern "C" {
            fn vd_roadster_note(at: usize, key: *const u64, handle: u32, mark: bool) -> bool;
        }
        // SAFETY: only game notes from NOTE. The helper validates the three key
        // words and generation at the store and catches inaccessible pool pages.
        unsafe { vd_roadster_note(self.at, self.key.as_ptr(), self.handle, mark) }
    }

    fn mark(&self) -> bool {
        self.since.elapsed() < FORGOTTEN && self.checked(true)
    }

    /// Only the script can renew a requested flame. Resolve the live handle again
    /// before updating its size, even if its note hasn't moved.
    pub(in crate::game) fn renew(self, key: [u64; 3], resolve: impl FnOnce(u32) -> usize) -> Option<(Self, usize)> {
        if key != self.key || self.handle >> 16 == 0 || self.handle & 0xffff >= 512 || !self.checked(false) {
            return None;
        }
        let effect = resolve(self.handle);
        if !mem::plausible_ptr(effect) || !effect.is_multiple_of(16) || !self.checked(true) {
            return None;
        }
        Some((Self { since: Instant::now(), ..self }, effect))
    }
}
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// What burns from now on, and nothing else.
pub(in crate::game) fn keep(now: &mut Vec<Kept>) {
    std::mem::swap(&mut *KEPT.lock().unwrap_or_else(|e| e.into_inner()), now);
    now.clear();
}

/// The player is out of it, however that came: nothing burns on.
pub(in crate::game) fn left() {
    keep(&mut Vec::new());
    RIDE.lock().unwrap_or_else(|e| e.into_inner()).rest();
}

/// The setting that brings joint `on` to a place and a turn on the body, when
/// the joints above it stand so, the nearest first.
fn under(on: u32, turn: [f32; 4], place: [f32; 3], above: &[Set]) -> Set {
    let (q, at) = on_body(above);
    let back = [-q[0], -q[1], -q[2], q[3]];
    Set::new(on, both(back, turn), turned(back, [0, 1, 2].map(|i| place[i] - at[i])))
}

/// How far the title has turned a joint out of its rest, degrees.
fn out(now: [f32; 4], rest: [f32; 4]) -> f32 {
    2.0 * now.iter().zip(rest).map(|(a, b)| a * b).sum::<f32>().abs().min(1.0).acos().to_degrees()
}

/// How far ours is open, 0 to 1 of `part`, when the title's is by `out` degrees.
fn opened(part: &Part, out: f32) -> f32 {
    ((out - LOOSE) * 2.0).min(out).max(0.0).min(part.angle.abs()) / part.angle.abs()
}

fn spoiler(up: f32, brake: f32, above: &[Set]) -> Set {
    let up = smooth(0.0, 1.0, up);
    // The back edge goes up.
    let turn = about([1.0, 0.0, 0.0], -(TILT * up + BRAKE_TILT * smooth(0.0, 1.0, brake)));
    let arm = turned(turn, [0, 1, 2].map(|i| REST[i] - HINGE[i]));
    under(SPOILER.0, turn, [0, 1, 2].map(|i| HINGE[i] + arm[i] + SLIDE[i] * up), above)
}

/// Where a joint stands on the body, from it and those above it.
fn on_body(up: &[Set]) -> ([f32; 4], [f32; 3]) {
    up.iter().fold(([0.0, 0.0, 0.0, 1.0], [0.0; 3]), |(q, p), s| {
        let p = turned(s.turn, p);
        (both(s.turn, q), [0, 1, 2].map(|i| p[i] + s.place[i]))
    })
}

/// The title's own wheel, pushed in. It hangs on the joint above it in the
/// middle; what it reads there may be our own push of the last frame.
fn pushed(w: &Wheel, is: &Set) -> (Set, Set) {
    let side = w.rest[0].signum();
    let by = -side * if w.rest[1] > 0.0 { IN[0] } else { IN[1] };
    let mut place = is.place;
    if (place[0] - by).abs() < 0.02 {
        place[0] -= by;
    }
    (Set::new(w.up[0], is.turn, [place[0] + by, place[1], place[2]]), Set::new(w.up[0], is.turn, place))
}

/// A part turned about its hinge, 0 as it was made to 1 all the way; `above`
/// are the joints over it as they stand now, the nearest first.
fn swung(p: &Part, how: f32, above: &[Set]) -> Set {
    let turn = about(p.line, p.angle * how);
    let arm = turned(turn, [0, 1, 2].map(|i| p.at[i] - p.hinge[i]));
    let place = [0, 1, 2].map(|i| p.hinge[i] + arm[i] + p.slide[i] * how);
    under(p.on, turn, place, above)
}

/// Our wheel round the title's, which is turned and placed so.
fn wheel(w: &Wheel, (q, p): ([f32; 4], [f32; 3]), above: &[Set]) -> Set {
    rolling_wheel(w, (q, p), above, None)
}

fn rolling_wheel(w: &Wheel, (q, p): ([f32; 4], [f32; 3]), above: &[Set], phase: Option<f32>) -> Set {
    // Normalize the side before replacing only the twist around local X.
    let q = if turned(q, [1.0, 0.0, 0.0])[0] < 0.0 { both(q, about([0.0, 0.0, 1.0], 180.0)) } else { q };
    let q = if let Some(angle) = phase {
        // Combined steering and camber contribute to quaternion X too.
        // Rebuild the unrolled basis from the directed axle instead.
        let [x, y, z] = turned(q, [1.0, 0.0, 0.0]);
        let steer = about([0., 0., 1.], y.atan2(x).to_degrees());
        let camber = about([0., 1., 0.], (-z).atan2(x.hypot(y)).to_degrees());
        both(both(steer, camber), about([1., 0., 0.], angle))
    } else { q };
    let arm = turned(q, [0, 1, 2].map(|i| w.at[i] - w.rest[i]));
    under(w.on, q, [0, 1, 2].map(|i| p[i] + arm[i]), above)
}

fn strip(out: bool) -> Set {
    let (joint, [x, y, z]) = STRIP;
    Set::new(joint, [0.0, 0.0, 0.0, 1.0], [x, if out { y - STRIP_OUT } else { y }, z])
}

/// An indicator or the line on the nose: as it was made, or too small to be
/// seen.
fn blinker(lamp: &Lamp, lit: bool, above: &[Set]) -> Set {
    let s = under(lamp.on, lamp.lies, lamp.at, above);
    if lit { s } else { Set { size: [0.001, 0.001, 0.001, 1.0], ..s } }
}

pub(super) fn turn(car: usize, base: usize) -> Option<()> {
    // Never waited for: this is the title's own way through its vehicles.
    if let Ok(kept) = KEPT.try_lock() {
        kept.iter().for_each(|k| { k.mark(); });
    }
    let body = body(car, base)?;
    let number = mem::read_u32(car.checked_add(0x9C)?)?;
    // Held for a few sums only, never while the title is called.
    let r = *RIDE.lock().unwrap_or_else(|e| e.into_inner());
    // Of a car somebody else has, nothing is known: all shut.
    let r = if r.number == number { r } else { Ride::new(number) };
    let rolling = r.driven && tuned(8) >= 0.5;
    for (i, w) in WHEELS.iter().enumerate() {
        let mut up: Vec<Set> = w.up.iter().map_while(|j| read(body, base, *j)).collect();
        if let Some(above) = read(body, base, w.above).filter(|_| up.len() == w.up.len()) {
            let (titles, free) = pushed(w, &up[0]);
            up[0] = free;
            let pose = on_body(&up);
            let rim = if rolling { rolling_wheel(w, pose, &[above], Some(r.rim[i / 2])) } else { wheel(w, pose, &[above]) };
            set(body, base, &[rim, titles]);
            TURNED.store(true, Ordering::Relaxed);
        } else {
            GONE.fetch_add(1, Ordering::Relaxed);
        }
    }
    let part = |p: &Part, how: f32| {
        let above: Vec<Set> = p.up.iter().map_while(|j| read(body, base, *j)).collect();
        if above.len() == p.up.len() {
            set(body, base, &[swung(p, how, &above)]);
        }
    };
    const FLAT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    for (own, rest, p) in [(COVER, FLAT, &LID), (BOOT, FLAT, &FRONT)].into_iter().chain(DOORS.iter().map(|(j, rest, p)| (*j, *rest, p))) {
        if let Some(own) = read(body, base, own) {
            part(p, opened(p, out(own.turn, rest)));
        }
    }
    PANELS.iter().for_each(|p| part(p, smooth(0.0, 1.0, r.panels)));
    VENTS.iter().for_each(|p| part(p, smooth(0.0, 1.0, r.up)));
    if let Some(above) = read(body, base, SPOILER.1) {
        set(body, base, &[spoiler(r.up, r.brake, &[above])]);
    }
    set(body, base, &[strip(r.lit > 0.0)]);
    for (lamp, lit) in BLINKS.iter().enumerate().map(|(i, b)| (b, r.blinks[i / 3])).chain([(&NOSE, r.driven)]) {
        let above: Vec<Set> = lamp.up.iter().map_while(|j| read(body, base, *j)).collect();
        if above.len() == lamp.up.len() {
            set(body, base, &[blinker(lamp, lit, &above)]);
        }
    }
    Some(())
}

/// For the log, once each.
pub(super) fn says() -> Option<String> {
    static TOLD: OnceLock<Instant> = OnceLock::new();
    static SAID: AtomicBool = AtomicBool::new(false);
    if CHOSEN.compare_exchange(1, 2, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        return Some(format!("the Roadster sounds like the {LIKE}"));
    }
    if !TURNED.load(Ordering::Relaxed) || TOLD.get_or_init(Instant::now).elapsed() < Duration::from_secs(20) || SAID.swap(true, Ordering::Relaxed) {
        return None;
    }
    Some(format!("the Roadster's wheels stand round the title's; {} times one could not be read", GONE.load(Ordering::Relaxed)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn rims_roll_at_walking_speed_and_keep_direction_at_spoke_alias_speeds() {
        for fps in [15., 20., 30., 60.] {
            let dt = 1. / fps;
            let mut r = Ride::new(1);
            r.roll(1., dt);
            assert!((r.rim[0] + (dt / 0.3264).to_degrees()).abs() < 0.001);
            assert!((r.rim[1] + (dt / 0.3604).to_degrees()).abs() < 0.001);
            let stopped = r.rim;
            r.roll(0., dt);
            assert_eq!(r.rim, stopped);
            for speed in [5., 10., 30., 90., -3., -15.] {
                for _ in 0..60 {
                    let prev = r.rim;
                    r.roll(speed, dt);
                    for (a, b) in r.rim.into_iter().zip(prev) {
                        let delta = (a - b + 180.).rem_euclid(360.) - 180.;
                        assert!(delta * speed < 0. && delta.abs() <= 23.001);
                    }
                }
            }
        }
    }

    #[test]
    fn rim_phase_preserves_steering_camber_and_suspension_on_both_sides() {
        let steer = both(about([0., 0., 1.], 28.), about([0., 1., 0.], 4.));
        for w in &WHEELS {
            let p = [w.rest[0], w.rest[1], w.rest[2] + 0.05];
            for side in [0., 180.] {
                let raw = both(both(steer, about([1., 0., 0.], 142.)), about([0., 0., 1.], side));
                let (q, at) = on_body(&[rolling_wheel(w, (raw, p), &[], Some(-19.))]);
                assert!(out(q, both(steer, about([1., 0., 0.], -19.))) < 0.1);
                assert_eq!(at, p);
            }
        }
    }

    use super::*;

    fn drive(r: &mut Ride, from: f32, to: f32, time: f32, wants: bool) -> f32 {
        let n = (time * 60.0) as usize;
        (1..=n).map(|i| r.go(from + (to - from) * i as f32 / n as f32, wants, false, 1.0 / 60.0)).sum()
    }

    #[test]
    fn the_spoiler_rises_with_speed_and_brakes() {
        let mut r = Ride::new(1);
        drive(&mut r, 0.0, 20.0, 4.0, false);
        assert_eq!((r.up, r.brake), (0.0, 0.0));
        drive(&mut r, 20.0, 30.0, 3.0, false);
        assert_eq!((r.up, r.brake), (1.0, 0.0));
        // Letting go of the gas is no braking; standing on the brake is.
        drive(&mut r, 30.0, 26.0, 2.0, false);
        assert_eq!(r.brake, 0.0);
        drive(&mut r, 26.0, 17.0, 0.9, false);
        assert_eq!(r.brake, 1.0);
        drive(&mut r, 17.0, 16.0, 1.5, false);
        assert_eq!((r.up, r.brake), (1.0, 0.0));
        drive(&mut r, 16.0, 5.0, 4.0, false);
        assert_eq!((r.up, r.brake), (0.0, 0.0));
    }

    #[test]
    fn it_lies_as_made_when_it_is_down_and_its_back_edge_goes_up() {
        let down = spoiler(0.0, 0.0, &[]);
        assert!(down.stands(&Set::new(SPOILER.0, [0.0, 0.0, 0.0, 1.0], REST)));
        // Where a point of its back edge goes.
        let edge = |s: Set| {
            let p = turned(s.turn, [0, 1, 2].map(|i| [0.0, -2.13, 0.51][i] - REST[i]));
            [0, 1, 2].map(|i| s.place[i] + p[i])
        };
        let (rest, up, brake) = (edge(down), edge(spoiler(1.0, 0.0, &[])), edge(spoiler(1.0, 1.0, &[])));
        assert!(up[2] > rest[2] + 0.12 && up[1] < rest[1] - 0.08, "{rest:?} {up:?}");
        assert!(brake[2] > up[2] + 0.07, "{up:?} {brake:?}");
    }

    #[test]
    fn the_boosters_burn_empty_and_fill_again() {
        let mut r = Ride::new(1);
        let gained = drive(&mut r, 20.0, 60.0, 5.0, true);
        assert!((gained - PUSH * 4.95).abs() < 1.0, "{gained}");
        drive(&mut r, 60.0, 60.0, 1.1, true);
        assert!(r.tank < 0.16, "{}", r.tank);
        drive(&mut r, 60.0, 60.0, 9.5, false);
        assert_eq!(r.tank, 1.0);
        assert_eq!(drive(&mut r, 140.0, 140.0, 0.5, true), 0.0);
        assert_eq!(r.go(f32::NAN, true, false, 0.02), 0.0);
    }

    #[test]
    fn the_brake_light_comes_on_with_the_brake_only() {
        let mut r = Ride::new(1);
        drive(&mut r, 0.0, 20.0, 3.0, false);
        assert_eq!(r.lit, 0.0);
        drive(&mut r, 20.0, 19.0, 1.5, false);
        assert_eq!(r.lit, 0.0);
        drive(&mut r, 19.0, 15.0, 0.8, false);
        assert!(r.lit > 0.0);
        drive(&mut r, 15.0, 15.0, 1.0, false);
        assert_eq!(r.lit, 0.0);
        r.go(0.0, false, true, 0.02);
        assert!(r.lit > 0.0);
        assert!(strip(true).place[1] < strip(false).place[1] - 0.06 && strip(false).place == STRIP.1);
    }

    /// At rest ours lies as it was made; turned and lifted, every point of it
    /// goes where the same point of the title's wheel goes.
    #[test]
    fn our_wheels_go_with_the_titles() {
        for w in &WHEELS {
            let still = wheel(w, ([0.0, 0.0, 0.0, 1.0], w.rest), &[]);
            assert!(still.stands(&Set::new(w.on, [0.0, 0.0, 0.0, 1.0], w.at)));
            // Its joints: the wheel spins, one above it steers, one lifts it.
            let up = [Set::new(0, about([1.0, 0.0, 0.0], 70.0), [0.0; 3]), Set::new(0, about([0.0, 0.0, 1.0], 25.0), [0.1, 0.0, 0.02]), Set::new(0, [0.0, 0.0, 0.0, 1.0], [0.1f32.mul_add(-1.0, w.rest[0]), w.rest[1], w.rest[2] + 0.05])];
            let (q, p) = on_body(&up);
            let ours = wheel(w, (q, p), &[]);
            // Fitted the other way round, it still looks outwards and goes along.
            let round = wheel(w, (both(q, about([0.0, 0.0, 1.0], 180.0)), p), &[]);
            assert!(round.stands(&ours), "{round:?} {ours:?}");
            let rim = [0.0, 0.2, 0.1];
            let titles = turned(about([0.0, 0.0, 1.0], 25.0), turned(about([1.0, 0.0, 0.0], 70.0), rim));
            let middle = [w.rest[0], w.rest[1], w.rest[2] + 0.07];
            let made = [0, 1, 2].map(|i| w.rest[i] + rim[i] - w.at[i]);
            let now = turned(ours.turn, made);
            for i in 0..3 {
                assert!((ours.place[i] + now[i] - middle[i] - titles[i]).abs() < 1e-4, "{} {i}", w.on);
            }
            // Under a joint that stands anyhow, it still comes to the same place.
            let above = Set::new(0, about([0.0, 0.6, 0.8], 20.0), [-0.8, 1.3, 0.1]);
            let hung = on_body(&[wheel(w, (q, p), &[Set { ..above }]), above]);
            for i in 0..3 {
                assert!((hung.1[i] - ours.place[i]).abs() < 1e-4 && (turned(hung.0, rim)[i] - turned(ours.turn, rim)[i]).abs() < 1e-4);
            }
        }
    }

    /// A lid or a door the title shook loose stays shut; one it opens goes as
    /// far, and none further than it was made for.
    #[test]
    fn doors_and_lids_open_with_the_titles_and_do_not_hang_loose() {
        let flat = [0.0, 0.0, 0.0, 1.0];
        for (_, rest, p) in &DOORS {
            // The title turns its door about the door's own upright.
            let by = |a: f32| opened(p, out(both(about(p.line, a), *rest), *rest));
            assert!(by(0.0) == 0.0 && by(8.0) == 0.0 && by(-11.0) == 0.0);
            assert!((by(-30.0) - 30.0 / 58.0).abs() < 0.01 && by(72.0) == 1.0);
        }
        let by = |a: f32| opened(&LID, out(about([1.0, 0.0, 0.0], a), flat));
        assert!(by(5.0) == 0.0 && (by(-24.5) - 0.5).abs() < 0.01 && by(70.0) == 1.0);
        // Never a jump on the way.
        let mut last = 0.0;
        for i in 0..=720 {
            let now = opened(&FRONT, i as f32 * 0.1);
            assert!(now >= last && now - last < 0.006);
            last = now;
        }
        // The doors go up and out, the front lid's edge up.
        let end = |p: &Part, at: [f32; 3]| {
            let turn = turned(about(p.line, p.angle), [0, 1, 2].map(|i| at[i] - p.hinge[i]));
            [0, 1, 2].map(|i| p.hinge[i] + turn[i])
        };
        for (_, _, p) in &DOORS {
            let side = p.hinge[0].signum();
            let to = end(p, [side * 0.99, -0.35, 0.1]);
            assert!(to[2] > 0.7 && side * to[0] > 0.8, "{to:?}");
        }
        assert!(end(&FRONT, [0.3, 2.24, 0.13])[2] > 0.5);
    }

    /// Two parts on one joint would go together.
    #[test]
    fn every_part_has_a_joint_of_its_own() {
        let mut all: Vec<u32> = WHEELS.iter().map(|w| w.on).chain([LID.on, FRONT.on]).chain(DOORS.iter().map(|d| d.2.on)).chain(PANELS.iter().chain(&VENTS).map(|p| p.on)).chain(BLINKS.iter().map(|b| b.on)).chain([SPOILER.0, STRIP.0, NOSE.on]).collect();
        let many = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!((all.len(), many), (22, 22));
        assert!(all.iter().all(|j| *j < 256));
    }

    #[test]
    #[ignore = "needs the player's own game"]
    fn the_sounds_choice_fits_the_build() {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        let mut b = vec![0; SOUND.1.len()];
        f.seek(SeekFrom::Start(SOUND.0 as u64)).unwrap();
        f.read_exact(&mut b).unwrap();
        assert_eq!(b, SOUND.1);
        assert!(SOUND.0.is_multiple_of(8));
    }

    /// Shut, every part lies as it was made, however the joints above it stand;
    /// open, a point of it goes round its hinge.
    #[test]
    fn parts_turn_about_their_own_hinges() {
        let above = [Set::new(0, about([0.0, 0.6, 0.8], 33.0), [0.1, -0.2, 0.3]), Set::new(0, about([1.0, 0.0, 0.0], -12.0), [0.0, 0.4, 0.1])];
        let all = [&LID, &FRONT].into_iter().chain(&PANELS).chain(&VENTS).chain(DOORS.iter().map(|d| &d.2));
        for p in all {
            for how in [0.0f32, 0.3, 1.0] {
                let n = p.up.len();
                let s = swung(p, how, &above[..n]);
                let mut chain = vec![s];
                chain.extend(above[..n].iter().map(|a| Set { ..*a }));
                let (q, at) = on_body(&chain);
                // A point of the part, as it was made, and where it is now.
                let made = [p.hinge[0] + 0.2, p.hinge[1] + 0.3, p.hinge[2] - 0.1];
                let arm = turned(q, [0, 1, 2].map(|i| made[i] - p.at[i]));
                let round = turned(about(p.line, p.angle * how), [0.2, 0.3, -0.1]);
                for i in 0..3 {
                    let want = p.hinge[i] + round[i] + p.slide[i] * how;
                    assert!((at[i] + arm[i] - want).abs() < 1e-4, "{} {how} {i}", p.on);
                }
            }
        }
        // The lid's front edge goes up, the panels sink, the vents come out.
        let end = |p: &Part, at: [f32; 3]| {
            let turn = turned(about(p.line, p.angle), [0, 1, 2].map(|i| at[i] - p.hinge[i]));
            [0, 1, 2].map(|i| p.hinge[i] + turn[i] + p.slide[i])
        };
        assert!(end(&LID, [0.0, -0.42, 0.8])[2] > 1.4);
        for p in &PANELS {
            let sinks = 0.258 - end(p, [p.hinge[0], 1.922, 0.258])[2];
            assert!(sinks > 0.03 && sinks < 0.06, "{sinks}");
        }
        for (p, side) in VENTS.iter().zip([-1.0f32, 1.0]) {
            let out = side * end(p, [side * 0.97, 0.77, 0.1])[0] - 0.97;
            assert!(out > 0.02 && out < 0.05, "{out}");
        }
        assert!(end(&VENTS[2], [0.0, 1.549, 0.37])[2] < 0.34);
    }

    /// The title's wheel goes in and stays there, whether the title puts its
    /// joint back every frame or leaves it as we set it; ours does not go along.
    #[test]
    fn the_titles_wheel_is_pushed_in_once() {
        for w in &WHEELS {
            // The title leaves something else where the joint's number stands.
            let title = Set { what: 0xC563_2281, size: [f32::NAN; 4], ..Set::new(w.up[0], about([1.0, 0.0, 0.0], 50.0), [0.003, 0.0, -0.002]) };
            let (first, free) = pushed(w, &title);
            assert!(first.sound() && free.sound() && first.what >> 16 == w.up[0]);
            assert!(free.stands(&title) && (first.place[0] - title.place[0]).abs() > 0.08);
            assert!(w.rest[0].signum() * (first.place[0] - title.place[0]) < 0.0, "not towards the middle");
            let (again, free) = pushed(w, &first);
            assert!(again.stands(&first) && free.stands(&title));
        }
    }

    #[test]
    fn the_panels_go_down_with_the_lights() {
        let mut r = Ride::new(1);
        (0..60).for_each(|_| r.light(true, 1.0 / 60.0));
        assert_eq!(r.panels, 1.0);
        (0..60).for_each(|_| r.light(false, 1.0 / 60.0));
        assert_eq!(r.panels, 0.0);
    }

    const NONE: Press = Press { way: None, button: false };
    const FLAT: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn the_indicators_blink_on_their_own_side() {
        for fps in [20.0f32, 60.0, 144.0] {
            let mut r = Ride::new(1);
            let (mut beats, mut was) = (0, false);
            for _ in 0..(4.0 * fps) as usize {
                r.blink([true, false], 1.0 / fps);
                beats += u32::from(r.blinks[0] && !was);
                was = r.blinks[0];
                assert!(!r.blinks[1]);
            }
            assert!((6..=7).contains(&beats), "{fps}: {beats}");
            r.blink([false; 2], 1.0 / fps);
            assert_eq!(r.blinks, [false; 2]);
        }
        for i in 0..BLINKS.len() {
            let b = &BLINKS[i];
            assert!(b.at[0] < 0.0 && i < 3 || b.at[0] > 0.0 && i >= 3, "left ones first");
            assert!(blinker(b, true, &[]).stands(&Set::new(b.on, b.lies, b.at)));
            assert!(blinker(b, false, &[]).size[0] < 0.01 && blinker(b, false, &[]).sound());
        }
    }

    /// Short is a tap, told once, when it is let go; long is held, and no tap.
    #[test]
    fn one_button_does_both() {
        for fps in [20.0f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let press = |secs: f32| {
                let mut r = Ride::new(1);
                let n = (secs * fps).round().max(1.0) as usize;
                let on: Vec<_> = (0..n).map(|_| r.button(true, dt)).collect();
                (on.iter().any(|b| b.1), on.iter().any(|b| b.0) , r.button(false, dt), r.button(false, dt))
            };
            assert_eq!(press(0.1), (false, false, (true, false), (false, false)));
            assert_eq!(press(0.6), (true, false, (false, false), (false, false)));
        }
    }

    /// One tap, one jump, off the ground only, straight up, and as high whether
    /// the title takes our pushes in full or only half of them: higher than a truck,
    /// and it does not hang there.
    #[test]
    fn one_tap_is_one_jump_and_it_clears_a_truck() {
        for fps in [14.0f32, 20.0, 60.0, 144.0] {
            for takes in [0.85f32, 1.0] {
                let dt = 1.0 / fps;
                let mut r = Ride::new(1);
                assert_eq!(r.leap(true, true, true, 0.0, dt), 0.0);
                assert_eq!(r.leap(false, false, true, 0.0, dt), 0.0);
                let (mut z, mut v, mut top, mut jumps, mut long, mut told) = (0.0f32, 0.0f32, 0.0f32, 0, 0.0f32, 0.0f32);
                for i in 0..(3.2 * fps) as usize {
                    let air = z > 0.05;
                    let before = r.leaps;
                    // Without the boost: a jump needs none.
                    assert_eq!(r.go(0.0, false, false, dt), 0.0);
                    let late = std::mem::replace(&mut told, v);
                    let up = r.leap(i == 0, air, true, late, dt);
                    let (by, _) = r.fly(FLAT, [0.0, 0.0, late], [0.0; 2], NONE, None, false, dt);
                    assert!(by[..2] == [0.0; 2] && by[2] <= 0.0 && r.flip.is_none(), "it flips or flies on by itself");
                    long += if air { dt } else { 0.0 };
                    v += by[2];
                    jumps += u32::from(r.leaps > before);
                    v += up * takes - 9.8 * dt;
                    z += v * dt;
                    if z < 0.0 {
                        (z, v) = (0.0, 0.0);
                    }
                    top = top.max(z);
                }
                assert_eq!(jumps, 1, "{fps} {takes}");
                // A truck is four metres high.
                assert!(top > 6.0 && top < 12.5, "{fps} {takes}: {top}");
                assert!(long < 3.0, "{fps} {takes}: hangs there for {long}");
            }
        }
    }

    /// There is no rocket on its roof: lying on it or on its side a tap does
    /// nothing, and says so.
    #[test]
    fn on_its_roof_nothing_pushes_it() {
        let mut r = Ride::new(1);
        assert_eq!(r.leap(true, false, false, 0.0, 0.05), 0.0);
        assert_eq!((r.leaps, r.armed, r.says(), r.says()), (0.0, false, Some(Said::Lies), None));
        let roof = FLAT.map(|a| turned(about([0.0, 1.0, 0.0], 180.0), a));
        for air in [false, true] {
            r.air = air;
            for _ in 0..60 {
                let (by, turn) = r.fly(roof, [0.0; 3], [0.0; 2], Press { way: Some([1.0, 0.0]), button: true }, Some(0.0), false, 0.05);
                assert!(by == [0.0; 3] && r.flip.is_none(), "{by:?} {turn:?}");
            }
        }
        assert!(r.leap(true, false, true, 0.0, 0.05) > 0.0);
    }

    /// After a jump a stick that is a little out leans the car, and the rockets burn
    /// for exactly as long; over a hill it does nothing; they never push it ahead.
    #[test]
    fn the_stick_keeps_the_rockets_burning() {
        for fps in [30.0f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let mut r = Ride::new(1);
            let run = |r: &mut Ride, secs: f32, asked: [f32; 2]| {
                let mut all = [0.0f32; 3];
                for _ in 0..(secs * fps).round() as usize {
                    r.air = true;
                    let by = r.fly(FLAT, [0.0, 10.0, 0.0], asked, NONE, Some(60.0), false, dt).0;
                    all = std::array::from_fn(|i| all[i] + by[i]);
                }
                all
            };
            assert_eq!(run(&mut r, 0.5, [0.5, 0.0]), [0.0; 3]);
            assert!(!r.rocket);
            r.armed = true;
            let by = run(&mut r, 1.0, [0.0, 0.5]);
            assert!(r.rocket && (by[2] + WEIGHT).abs() < 0.3 && by[..2] == [0.0; 2], "{by:?}");
            run(&mut r, 0.05, [0.0; 2]);
            assert!(!r.rocket);
            run(&mut r, 0.1, [0.0, 0.5]);
            assert!(r.rocket && r.flip.is_none());
            // An empty tank ends it.
            run(&mut r, 2.0 * ALOFT, [0.0, 0.5]);
            assert!(!r.rocket && r.tank < 0.01);
            r.tank = 1.0;
            run(&mut r, 0.1, [0.0, 0.5]);
            assert!(r.rocket && r.fire().1.iter().any(|j| *j > 0.1));
            // Back on its wheels they are out, even with the stick held.
            r.air = false;
            r.fly(FLAT, [0.0; 3], [0.0, 0.5], NONE, None, false, dt);
            assert!(!r.rocket && !r.armed);
            r.rest();
            assert_eq!(r.fire(), (false, [0.0; 8]));
        }
    }

    /// Up in the air as the title has it, with our pushes and the title's pull:
    /// how it lies, how fast it turns, how high it is, how fast upwards.
    struct Flight {
        axes: [[f32; 3]; 3],
        w: [f32; 3],
        z: f32,
        v: f32,
        ahead: f32,
        dt: f32,
        heavy: f32,
        /// What is told: how it lay and flew so many pictures ago, and those.
        late: usize,
        was: Vec<([[f32; 3]; 3], f32, f32)>,
    }

    impl Flight {
        fn step(&mut self, r: &mut Ride, asked: [f32; 2], press: Press) {
            r.air = true;
            self.was.push((self.axes, self.v, self.z));
            let (axes, v, z) = self.was[self.was.len().saturating_sub(1 + self.late)];
            let up = r.leap(false, true, true, v, self.dt);
            let (by, push) = r.fly(axes, [0.0, self.ahead, v], asked, press, Some(z), false, self.dt);
            self.w = std::array::from_fn(|i| self.w[i] + push[i] / TAKES[i] / self.heavy);
            self.axes = spin(self.axes, self.w, self.dt);
            self.v += by[2] + up - PULL * self.dt;
            self.z += self.v * self.dt;
        }
    }

    /// What fingers do: a key goes down at some time and up again later.
    #[derive(Clone, Copy, Debug)]
    struct Finger {
        /// The boosters' button, or a direction.
        way: Option<[f32; 2]>,
        from: f32,
        to: f32,
    }

    #[derive(Debug)]
    struct Landed {
        up: f32,
        falls: f32,
        top: f32,
        /// Turned about its nose and its length, degrees, in all.
        turned: [f32; 2],
        flips: Vec<Said>,
        said: Vec<Said>,
        /// Seconds the landing burn was seen, and pictures on which all four below
        /// burnt for a flip.
        burn: f32,
        wrong: usize,
        long: f32,
    }

    /// A whole jump from the ground, as the game does it: 14 to 60 pictures a
    /// second, all it tells a picture old, the car heavier or lighter than thought,
    /// and fingers that press when they like.
    fn jump(fps: f32, late: usize, heavy: f32, ahead: f32, fingers: &[Finger]) -> Landed {
        jump_over(fps, late, heavy, ahead, fingers, |_| 0.0)
    }

    /// The same, with the ground `ground` metres high after so many seconds: a truck
    /// it comes down on, a ledge it goes over.
    fn jump_over(fps: f32, late: usize, heavy: f32, ahead: f32, fingers: &[Finger], ground: impl Fn(f32) -> f32) -> Landed {
        let dt = 1.0 / fps;
        let mut r = Ride::new(1);
        let (mut axes, mut w, mut z, mut v) = (FLAT, [0.0f32; 3], 0.0f32, 0.0f32);
        let mut was = Vec::new();
        let mut l = Landed { up: 0.0, falls: 0.0, top: 0.0, turned: [0.0; 2], flips: Vec::new(), said: Vec::new(), burn: 0.0, wrong: 0, long: 0.0 };
        for n in 0..(8.0 * fps) as usize {
            let now = n as f32 * dt;
            was.push((axes, v, z));
            let (a, tv, tz) = was[was.len().saturating_sub(1 + late)];
            let floor = ground(now);
            let high = tz - ground((now - late as f32 * dt).max(0.0));
            // Pressed since the last picture, however short.
            let mut press = NONE;
            let mut asked = [0.0f32; 2];
            for f in fingers {
                let new = f.from > now - dt && f.from <= now;
                match f.way {
                    Some(way) => {
                        press.way = if new { Some(way) } else { press.way };
                        if f.from <= now && now < f.to {
                            asked = [0, 1].map(|i| if way[i] == 0.0 { asked[i] } else { way[i] });
                        }
                    }
                    None => press.button |= new,
                }
            }
            let up = r.leap(n == 0, high > 0.05, true, tv, dt);
            let (by, push) = r.fly(a, [0.0, ahead, tv], asked, press, (high > 0.05).then_some(high), false, dt);
            // Each push acts before its middle, and a heavier car takes less.
            w = std::array::from_fn(|i| w[i] + (push[i] / TAKES[i] + if i == 0 { 0.05 * up } else { 0.0 }) / heavy);
            axes = spin(axes, w, dt);
            v += by[2] + up * if heavy > 1.0 { 0.9 } else { 1.0 } - PULL * dt;
            z += v * dt;
            l.top = l.top.max(z);
            for i in 0..2 {
                l.turned[i] += (w[i] * dt).to_degrees();
            }
            if let Some(s) = r.says() {
                if matches!(s, Said::Flips(..) | Said::Again) { l.flips.push(s) }
                l.said.push(s);
            }
            l.burn += if r.lands() { dt } else { 0.0 };
            l.wrong += usize::from(r.flip.is_some_and(|f| f.since > 0.45) && !r.lands() && r.jets[..4].iter().all(|j| *j > SEEN));
            if z <= floor && n > 3 {
                (l.up, l.falls, l.long) = (axes[2][2], -v, now);
                break;
            }
            z = z.max(floor.min(z.max(0.0)));
        }
        l
    }
    /// As `SHUT` in `car_game.rs`.
    const SEEN: f32 = 0.18;
    const WAYS: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

    /// The one thing that counts: whatever is pressed, whenever and for however
    /// long, it comes down on its wheels, softly, and a flip that began was whole.
    fn fine(l: &Landed, says: &str) {
        assert!(l.up > 0.9, "on its roof or its side: {says}: {l:?}");
        assert!(l.falls < 5.0, "it slams down: {says}: {l:?}");
        assert!(l.top > 7.0, "too low: {says}: {l:?}");
        assert!(l.wrong == 0, "all of them burn for a flip: {says}: {l:?}");
        for i in 0..2 {
            let whole = (l.turned[i] / 360.0).round();
            assert!((l.turned[i] - whole * 360.0).abs() < 35.0, "half a flip: {says}: {l:?}");
        }
    }

    fn every_car(mut then: impl FnMut(f32, usize, f32, f32)) {
        for (fps, late) in [(14.0f32, 1), (17.0, 1), (22.0, 1), (22.0, 0), (30.0, 1), (60.0, 1), (60.0, 0)] {
            for heavy in [0.8f32, 1.0, 1.3] {
                for ahead in [0.0f32, 30.0] {
                    then(fps, late, heavy, ahead);
                }
            }
        }
    }

    /// A direction in the air is a whole flip: pressed for a twentieth of a second
    /// or held till the ground, while the jump still pushes or at the top.
    #[test]
    fn a_direction_is_a_whole_flip_however_it_is_pressed() {
        every_car(|fps, late, heavy, ahead| {
            for way in WAYS {
                for from in [0.08f32, 0.2, 0.4, 0.7, 1.0, 1.3] {
                    for held in [0.03f32, 0.15, 0.5, 9.0] {
                        let l = jump(fps, late, heavy, ahead, &[Finger { way: Some(way), from, to: from + held }]);
                        let says = format!("{fps} {late} {heavy} {ahead} {way:?} at {from} for {held}");
                        fine(&l, &says);
                        assert!(!l.flips.is_empty(), "nothing happened: {says}: {l:?}");
                        let i = usize::from(way[0] == 0.0);
                        assert!(l.turned[i] * way[i] > 300.0, "the wrong way: {says}: {l:?}");
                    }
                }
            }
        });
    }

    /// Shift and a direction, one before the other by up to a seventh of a second
    /// and Shift held for as long as one likes: one flip, that way.
    #[test]
    fn the_button_and_a_direction_need_no_timing() {
        every_car(|fps, late, heavy, ahead| {
            for way in WAYS {
                for from in [0.35f32, 0.8] {
                    for apart in [-0.14f32, -0.05, 0.0, 0.05, 0.14] {
                        for held in [0.05f32, 0.3, 1.0] {
                            let l = jump(fps, late, heavy, ahead, &[Finger { way: None, from, to: from + held }, Finger { way: Some(way), from: from + apart, to: from + apart + held }]);
                            let says = format!("{fps} {late} {heavy} {ahead} {way:?} at {from}, {apart} apart, for {held}");
                            fine(&l, &says);
                            assert_eq!(l.flips.len(), 1, "{says}: {l:?}");
                            let i = usize::from(way[0] == 0.0);
                            assert!(l.turned[i] * way[i] > 300.0 && l.turned[1 - i].abs() < 40.0, "the wrong way: {says}: {l:?}");
                        }
                    }
                }
            }
            // The button alone: the kickflip, to the left.
            let l = jump(fps, late, heavy, ahead, &[Finger { way: None, from: 0.5, to: 1.1 }]);
            fine(&l, "alone");
            assert!(l.flips.len() == 1 && l.turned[1] < -300.0, "{fps} {late} {heavy}: {l:?}");
        });
    }

    /// Pressed far too late, all at once, over and over: it may refuse, but it is
    /// never on its roof.
    #[test]
    fn late_and_wild_presses_still_land_on_the_wheels() {
        every_car(|fps, late, heavy, ahead| {
            for way in WAYS {
                for tenth in 14..30 {
                    let from = tenth as f32 * 0.1;
                    for button in [false, true] {
                        let mut all = vec![Finger { way: Some(way), from, to: 9.0 }];
                        if button { all.push(Finger { way: None, from: from + 0.04, to: from + 0.3 }) }
                        let l = jump(fps, late, heavy, ahead, &all);
                        fine(&l, &format!("{fps} {late} {heavy} {ahead} {way:?} late, at {from}"));
                    }
                }
            }
            // Everything, over and over, by chance but the same each time.
            let mut seed = 7u32;
            let mut roll = |n: u32| { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 16) % n };
            for round in 0..std::env::var("WILD").ok().and_then(|w| w.parse().ok()).unwrap_or(100) {
                let all: Vec<Finger> = (0..2 + roll(12)).map(|_| {
                    let from = roll(300) as f32 * 0.01;
                    Finger { way: (roll(4) > 0).then(|| WAYS[roll(4) as usize]), from, to: from + 0.02 + roll(100) as f32 * 0.01 }
                }).collect();
                let l = jump(fps, late, heavy, ahead, &all);
                fine(&l, &format!("{fps} {late} {heavy} {ahead} wild {round} {all:?}"));
            }
        });
    }

    /// The ground is not where it took off: onto a truck, over a ledge, down from a
    /// tall building. With a flip on the way or without.
    #[test]
    fn it_lands_wherever_the_ground_is() {
        every_car(|fps, late, heavy, ahead| {
            for (from, to) in [(0.8f32, 3.0f32), (1.3, 3.5), (0.6, -6.0), (1.0, -20.0), (0.5, -60.0)] {
                for fingers in [vec![], vec![Finger { way: Some([1.0, 0.0]), from: 0.5, to: 0.7 }], vec![Finger { way: Some([0.0, 1.0]), from: 0.9, to: 9.0 }], vec![Finger { way: Some([-1.0, 0.0]), from: 1.4, to: 1.5 }]] {
                    let l = jump_over(fps, late, heavy, ahead, &fingers, |t| if t < from { 0.0 } else { to });
                    let says = format!("{fps} {late} {heavy} {ahead} ground {to} after {from} {fingers:?}: {l:?}");
                    assert!(l.up > 0.85, "not on its wheels: {says}");
                    assert!(l.falls < 6.5, "it slams down: {says}");
                }
            }
        });
    }

    /// What it is like, to read: `cargo test what_a_jump_is_like -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints numbers, proves nothing"]
    fn what_a_jump_is_like() {
        println!("a plain jump at 20 a second: {:?}", jump(20.0, 1, 1.0, 10.0, &[]));
        for (what, late_by) in [("a flip pressed somewhen", 0)] {
            let (mut falls, mut flips, mut late, mut n) = (Vec::new(), 0, 0, 0);
            every_car(|fps, told, heavy, ahead| for way in WAYS { for t in 1..30 {
                let from = (t + late_by) as f32 * 0.1;
                let l = jump(fps, told, heavy, ahead, &[Finger { way: Some(way), from, to: from + 0.2 }]);
                falls.push(l.falls);
                (flips, late, n) = (flips + usize::from(!l.flips.is_empty()), late + usize::from(l.said.iter().any(|s| matches!(s, Said::Late(_)))), n + 1);
            }});
            falls.sort_by(f32::total_cmp);
            println!("{what}: {n} jumps, {flips} flips, {late} refused as too late; touchdown in the middle {:.1}, 95 of 100 under {:.1}, worst {:.1} m/s", falls[n / 2], falls[n * 95 / 100], falls[n - 1]);
        }
        let last = (1..40).map(|t| t as f32 * 0.05).filter(|t| !jump(20.0, 1, 1.0, 10.0, &[Finger { way: Some([1.0, 0.0]), from: *t, to: *t + 0.1 }]).flips.is_empty()).last();
        println!("a flip still begins when pressed {last:?} s after the jump");
    }

    /// Nothing pressed: up, over, and the landing burn is seen for most of a second.
    #[test]
    fn a_jump_ends_in_a_long_soft_landing_burn() {
        every_car(|fps, late, heavy, ahead| {
            let l = jump(fps, late, heavy, ahead, &[]);
            fine(&l, "plain");
            assert!(l.flips.is_empty() && l.burn > 0.55 && l.burn < 1.8 && l.long < 3.6 && l.falls > 0.5, "{fps} {late} {heavy}: {l:?}");
        });
    }

    #[test]
    fn all_four_are_ours() {
        assert!(NAMES.iter().all(|n| is(joaat(n))) && !is(joaat("vitello")) && !is(joaat("vdsu57v")) && !is(0));
    }

    /// After a tap and nothing more it follows its way: the nose a little up, then
    /// a little down, never still and never far; it comes down on its wheels,
    /// though the push alone tips it over; a stick that is moved has it for itself.
    #[test]
    fn a_plain_jump_follows_its_way() {
        for fps in [30.0f32, 60.0, 144.0] {
            for ahead in [0.0f32, 30.0] {
                for steers in [false, true] {
                    let dt = 1.0 / fps;
                    let mut r = Ride::new(1);
                    let mut f = Flight { axes: FLAT, w: [0.0; 3], z: 0.0, v: 0.0, ahead, dt, heavy: 1.0, late: 0, was: Vec::new() };
                    let (mut most, mut least, mut tapped, mut n) = (0.0f32, 0.0f32, true, 0);
                    while n < 1000 && (f.z > 0.0 || f.v >= 0.0) {
                        let air = f.z > 0.02;
                        let up = r.leap(std::mem::take(&mut tapped), air, true, f.v, dt);
                        if up > 0.0 {
                            f.w[0] += 0.067 * up;
                        }
                        let asked = if steers && n as f32 > 0.6 * fps && (n as f32) < 0.8 * fps { [0.5, 0.0] } else { [0.0; 2] };
                        let (by, push) = r.fly(f.axes, [0.0, ahead, f.v], asked, NONE, Some(f.z), false, dt);
                        f.w = std::array::from_fn(|i| f.w[i] + push[i] / TAKES[i]);
                        f.axes = spin(f.axes, f.w, dt);
                        f.v += up + by[2] - PULL * dt;
                        f.z += f.v * dt;
                        let nose = f.axes[1][2].asin().to_degrees();
                        (most, least) = (most.max(nose), least.min(nose));
                        n += 1;
                    }
                    let says = format!("{fps} {ahead} {steers}: up to {most:.0}, down to {least:.0}, {:?}", f.axes[2]);
                    assert!(if steers { most > 15.0 } else { most > 4.0 && most < 20.0 && least < -2.0 && least > -16.0 }, "{says}");
                    assert!(f.axes[2][2] > 0.95, "{says}");
                }
            }
        }
    }

    /// Each move is blown by the nozzles that make it, and by no others: all four
    /// below for a jump and a landing only, never for a flip, though its kick may
    /// throw the car up as well.
    #[test]
    fn only_the_right_nozzles_blow() {
        let lit = |r: &Ride| -> Vec<usize> { r.jets.iter().enumerate().filter(|j| *j.1 > SEEN).map(|j| j.0).collect() };
        let blows = |asked: [f32; 2], press: Press, high: f32, v: f32| -> Vec<usize> {
            let mut r = Ride::new(1);
            (r.aloft, r.armed) = (HOP, true);
            for i in 0..6 {
                r.air = true;
                r.fly(FLAT, [0.0, 10.0, v], asked, if i == 0 { press } else { NONE }, Some(high), false, 1.0 / 60.0);
            }
            lit(&r)
        };
        let to = |way: [f32; 2]| Press { way: Some(way), button: false };
        // Leaning with the stick, a flip with time to spare, and one that has to be
        // thrown up to have it.
        for (way, nozzles, says) in [([1.0f32, 0.0], [0, 1], "nose up: the front ones"), ([-1.0, 0.0], [2, 3], "nose down: the rear ones"), ([0.0, 1.0], [0, 2], "to the right: the left ones"), ([0.0, -1.0], [1, 3], "to the left: the right ones")] {
            assert_eq!(blows(way.map(|w| w * 0.6), NONE, 30.0, 12.5), nozzles, "leans, {says}");
            assert_eq!(blows([0.0; 2], to(way), 30.0, 12.5), nozzles, "flips, {says}");
            assert_eq!(blows([0.0; 2], to(way), 9.0, 0.0), nozzles, "thrown up, {says}");
        }
        assert!(blows([0.0; 2], NONE, 30.0, 12.5).is_empty() && blows([0.0; 2], NONE, 30.0, -3.0).is_empty(), "falling is gravity alone");
        assert_eq!(blows([0.0; 2], NONE, 3.0, -9.0), [0, 1, 2, 3], "the landing burn");
        let mut r = Ride::new(1);
        r.leap(true, false, true, 0.0, 0.016);
        (0..6).for_each(|_| { r.fly(FLAT, [0.0; 3], [0.0; 2], NONE, None, false, 0.016); });
        assert_eq!(lit(&r), [0, 1, 2, 3], "the jump");
        // The nose to the right: the left one in front, the right one behind.
        let mut r = Ride::new(1);
        (0..6).for_each(|_| r.blow(FLAT, [0.0, 0.0, 3.0], 0.0, 0.016));
        assert_eq!(lit(&r), [4, 7]);
    }

    /// Steep and hanging over, the fans hold it, whether or not the title thinks
    /// it flies; on a street, on a hill and on its roof nothing.
    #[test]
    fn the_fans_hold_it_to_a_wall() {
        let dt = 0.02;
        let lies = |degrees: f32| FLAT.map(|a| turned(about([1.0, 0.0, 0.0], degrees), a));
        for air in [false, true] {
            let mut r = Ride::new(1);
            r.air = air;
            for flat in [0.0, 20.0, 35.0] {
                assert_eq!(r.fly(lies(flat), [0.0, 20.0, 0.0], [0.0; 2], NONE, None, true, dt), ([0.0; 3], [0.0; 3]));
            }
            for steep in [60.0f32, 90.0, 130.0] {
                let a = lies(steep);
                let by = r.fly(a, [0.0, 5.0, 20.0], [0.0; 2], NONE, None, true, dt).0;
                let onto = -crate::deck::missile::dot(by, a[2]);
                // More than what gravity pulls it off with.
                assert!(onto > (9.8 * -a[2][2].min(0.0) + 4.0) * dt, "{steep}: {onto}");
            }
            // It stands there; it slides on its roof or its side.
            assert_eq!(r.fly(lies(60.0), [0.0; 3], [0.0; 2], NONE, None, true, dt).0, [0.0; 3]);
            for over in [90.0, 180.0] {
                assert_eq!(r.fly(lies(over), [0.0, 15.0, 0.0], [0.0; 2], NONE, None, false, dt).0, [0.0; 3]);
            }
        }
    }

    /// Let go in the middle of a spin, it turns on, and nothing burns: the air
    /// takes a little of it, no more.
    #[test]
    fn letting_go_keeps_the_spin() {
        for fps in [30.0f32, 60.0, 144.0] {
            for i in 0..2 {
                let mut r = Ride::new(1);
                (r.aloft, r.armed) = (HOP, true);
                let mut f = Flight { axes: FLAT, w: [0.0; 3], z: 50.0, v: 5.0, ahead: 5.0, dt: 1.0 / fps, heavy: 1.0, late: 0, was: Vec::new() };
                let mut asked = [0.0; 2];
                asked[i] = 0.6;
                (0..(0.4 * fps) as usize).for_each(|_| f.step(&mut r, asked, NONE));
                let had = f.w[i];
                (0..(0.6 * fps) as usize).for_each(|_| f.step(&mut r, [0.0; 2], NONE));
                assert!(had > 1.5 && f.w[i] > 0.65 * had && f.w[i] < 1.05 * had, "{fps} {i}: {had} {:?}", f.w);
                assert!(!r.rocket && r.jets.iter().all(|j| *j < 0.05));
            }
        }
    }

    /// Boosted until the tank was empty it did not jump any more, and nothing said
    /// why.
    #[test]
    fn an_empty_tank_does_not_keep_it_down() {
        let mut r = Ride::new(1);
        (0..400).for_each(|_| { r.go(30.0, true, false, 0.05); });
        assert!(r.tank < 0.16);
        r.tank = 0.0;
        assert!(r.leap(true, false, true, 0.0, 0.05) > 0.0);
        (r.leaps, r.rests) = (0.0, 0.0);
        (r.air, r.aloft) = (true, HOP);
        (0..3).for_each(|i| { r.fly(FLAT, [0.0, 5.0, 9.0], [-1.0, 0.0], Press { way: None, button: i == 0 }, Some(6.0), false, 0.05); });
        assert!(r.flip.is_some_and(|f| f.line == 0 && f.way < 0.0));
        r.endless = true;
        (0..400).for_each(|_| { r.go(30.0, true, false, 0.05); });
        assert!(r.burns && r.tank > 0.9);
    }

    /// Only whole files, and only what is known; the usual numbers come back.
    #[test]
    fn numbers_can_be_tried_while_the_game_runs() {
        // What is set here is what is usual: the other tests run beside this one.
        assert!(tune("# to try\nleap 14.3\n\n weight 2.6 \n") && tuned(0) == LEAP && tuned(1) == WEIGHT);
        for wrong in ["leap", "leap x", "leap 99", "leap NaN", "speed 3", "leap 12 13"] {
            assert!(!tune(wrong), "{wrong}");
        }
        assert!(tune("") && (0..TUNES.len()).all(|i| tuned(i) == TUNES[i].1 && (TUNES[i].2..=TUNES[i].3).contains(&TUNES[i].1)));
    }

    /// Its own kick may lift the front wheels without the boost going out; off a
    /// ramp it ends all the same, and in the air it never begins.
    #[test]
    fn a_boost_does_not_put_itself_out() {
        let mut r = Ride::new(1);
        assert!(r.may_push(false) && !r.may_push(true));
        r.go(20.0, true, false, 0.05);
        let mut on = 0;
        for _ in 0..40 {
            r.air = true;
            on += u32::from(r.may_push(true));
            r.go(20.0, r.may_push(true), false, 0.05);
            r.fly(FLAT, [0.0, 20.0, 0.0], [0.0; 2], NONE, None, false, 0.05);
        }
        assert!((3..=8).contains(&on) && !r.burns, "{on}");
    }

    /// Between the flip and the ground it does not stand still in the air: its
    /// nose goes down with the fall.
    #[test]
    fn after_a_flip_it_goes_on_with_its_way() {
        for fps in [15.0f32, 20.0, 60.0] {
            let mut r = Ride::new(1);
            (r.aloft, r.armed, r.over) = (HOP, true, 2.0);
            let mut f = Flight { axes: FLAT.map(|a| turned(about([1.0, 0.0, 0.0], 17.0), a)), w: [0.0; 3], z: 2.0, v: 15.0, ahead: 0.5, dt: 1.0 / fps, heavy: 1.0, late: 0, was: Vec::new() };
            let (mut most, mut least, mut n) = (0.0f32, 0.0f32, 0);
            while f.z > 0.0 && n < 1000 {
                f.step(&mut r, [0.0; 2], Press { way: None, button: n == 0 });
                if f.v < 0.0 {
                    let nose = f.axes[1][2].asin().to_degrees();
                    (most, least) = (most.max(nose), least.min(nose));
                }
                n += 1;
            }
            assert!(least < 1.0 && most - least > 5.0 && f.axes[2][2] > 0.93, "{fps}: {most} {least} {:?}", f.axes[2]);
        }
    }

    /// The boost throws its weight back, and forward again when it ends; standing
    /// or driving without it nothing does.
    #[test]
    fn the_boost_is_felt() {
        let mut r = Ride::new(1);
        let mut turn = |wants: bool| {
            let push = r.go(10.0, wants, false, 0.016);
            (push, r.fly(FLAT, [0.0, 10.0, 0.0], [0.0; 2], NONE, None, true, 0.016).1[0])
        };
        assert_eq!(turn(false), (0.0, 0.0));
        let first = turn(true);
        let later = (0..40).map(|_| turn(true)).last().unwrap();
        assert!(first.0 > 0.0 && first.0 < 0.3 * later.0 && first.1 > 2.0 * later.1 && later.1 > 0.0, "{first:?} {later:?}");
        assert!(turn(false).1 < 0.0);
        assert_eq!((0..20).map(|_| turn(false)).last().unwrap().1, 0.0);
    }

    /// A small bump does not turn it.
    #[test]
    fn a_hop_is_no_flight() {
        for fps in [30.0f32, 60.0, 144.0] {
            let mut r = Ride::new(1);
            for _ in 0..5 {
                for _ in 0..(0.25 * fps) as usize {
                    r.air = true;
                    assert_eq!(r.fly(FLAT, [0.0, 20.0, 0.0], [0.0, 1.0], Press { way: Some([0.0, 1.0]), button: false }, None, false, 1.0 / fps).1, [0.0; 3]);
                }
                r.air = false;
                r.fly(FLAT, [0.0, 20.0, 0.0], [0.0, 1.0], Press { way: Some([0.0, 1.0]), button: false }, None, false, 1.0 / fps);
            }
        }
    }

    fn spin(axes: [[f32; 3]; 3], w: [f32; 3], dt: f32) -> [[f32; 3]; 3] {
        use crate::deck::missile::{V, dot, long};
        let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let line: V = std::array::from_fn(|i| (axes[0][i] * w[0] + axes[1][i] * w[1] - axes[2][i] * w[2]) * dt);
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

    /// Over a hill without the rockets everything is the title's, until it has to
    /// be brought level before the ground.
    #[test]
    fn over_a_hill_nothing_is_ours() {
        let mut r = Ride::new(1);
        let mut f = Flight { axes: FLAT, w: [1.0, 0.0, 0.0], z: 40.0, v: 3.0, ahead: 35.0, dt: 0.02, heavy: 1.0, late: 0, was: Vec::new() };
        (0..60).for_each(|_| f.step(&mut r, [0.0, 1.0], Press { way: Some([0.0, 1.0]), button: false }));
        assert!((f.v - (3.0 - PULL * 1.2)).abs() < 0.01 && f.w == [1.0, 0.0, 0.0] && r.fire() == (false, [0.0; 8]), "{} {:?}", f.v, f.w);
    }

    /// The stick pushes: the turn grows while it is held, up to a limit, and a
    /// heavier car takes longer.
    #[test]
    fn the_stick_pushes_it_round() {
        for fps in [30.0f32, 60.0, 144.0] {
            for heavy in [0.5f32, 1.0, 2.0] {
                for i in 0..2 {
                    for way in [1.0f32, -1.0] {
                        let mut r = Ride::new(1);
                        (r.aloft, r.armed) = (HOP, true);
                        let mut f = Flight { axes: FLAT, w: [0.0; 3], z: 60.0, v: 3.0, ahead: 0.0, dt: 1.0 / fps, heavy, late: 0, was: Vec::new() };
                        let mut asked = [0.0; 2];
                        asked[i] = way * 0.6;
                        (0..(0.1 * fps).round() as usize).for_each(|_| f.step(&mut r, asked, NONE));
                        let early = f.w[i] * way;
                        (0..(1.4 * fps) as usize).for_each(|_| f.step(&mut r, asked, NONE));
                        let late = f.w[i] * way;
                        assert!(early < 0.6 * late && late > 0.4 * RATES[i] && late < 1.25 * RATES[i], "{fps} {heavy} {i} {way}: {early} {late}");
                    }
                }
            }
        }
    }

    /// Let go while it spins, nine metres up: it falls, and before the ground
    /// the rockets have it on its wheels, and softer than it fell.
    #[test]
    fn it_lands_on_its_wheels_when_the_player_lets_go() {
        for fps in [30.0f32, 60.0, 144.0] {
            for start in [[0.0f32, 4.0, 0.0], [3.0, 0.0, 0.0], [-3.0, 1.0, 0.0], [0.0, 0.0, 0.0]] {
                for roll in [0.0f32, 90.0, 170.0, -120.0] {
                    let dt = 1.0 / fps;
                    let mut r = Ride::new(1);
                    r.aloft = 1.0;
                    let mut axes = FLAT.map(|a| turned(about([0.0, 1.0, 0.0], roll), a));
                    let (mut w, mut z, mut v) = (start, 9.0f32, 2.0f32);
                    while z > 0.0 {
                        r.air = true;
                        let (by, push) = r.fly(axes, [0.0, 15.0, v], [0.0; 2], NONE, Some(z), false, dt);
                        w = std::array::from_fn(|i| w[i] + push[i] / TAKES[i]);
                        axes = spin(axes, w, dt);
                        v += by[2] - 9.8 * dt;
                        z += v * dt;
                    }
                    assert!(axes[2][2] > 0.85, "{fps} {start:?} {roll}: lands with its up at {:?}", axes[2]);
                    assert!(v > -9.5, "{fps} {start:?} {roll}: {v}");
                }
            }
        }
        let mut r = Ride::new(1);
        r.air = true;
        assert_eq!(r.fly(FLAT, [0.0, 0.0, -9.0], [1.0; 2], NONE, Some(3.0), false, 0.016).1, [0.0; 3]);
    }

    /// A flame is kept while its note is its own, and for a moment after our script
    /// fell silent; a note that is another's by now is left alone.
    #[test]
    fn a_flame_is_kept_burning_and_no_other() {
        let mut note = [0x1_FFFFu64, 0x5644_0001, 3, 0];
        let at = note.as_mut_ptr() as usize;
        let asked = || mem::read_vec(at + ASKED, 1).unwrap()[0];
        let k = Kept::new(at, [0x1_FFFF, 0x5644_0001, 3]).unwrap();
        assert!(asked() == 0 && k.mark() && asked() == 1);
        assert!(mem::write(at + ASKED, &[0]) && !Kept { since: Instant::now() - FORGOTTEN, ..k }.mark() && asked() == 0);
        assert!(mem::write(at + 16, &4u64.to_le_bytes()) && !k.mark() && asked() == 0, "another's");
        assert!(Kept::new(0, [0; 3]).is_none());
    }

    #[test]
    fn only_the_car_is_one() {
        assert!(is(joaat("vdrstr")) && !is(joaat("vitello")) && !is(joaat("vdf22")));
    }
}
