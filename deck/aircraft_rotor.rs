// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The Ka-52's lower rotor. The title has helicopters with one rotor over the
//! hull and one at the tail. It flies ours with the upper one, and with a tail
//! rotor nobody sees. The lower one hangs on that tail rotor's two joints, its
//! blades standing still and blurred, which the title shows by turns; they
//! were taken off its shaft. Here it turns: as fast as the upper one, the other
//! way round.
//!
//! And its two hatches, which fold up at the roof. The title opens the doors
//! of the helicopter ours is made after, which turn about a line a metre
//! further ahead; nothing hangs on them. The hatches stand on two joints of
//! their own and open as far as those doors do.
//!
//! Its landing gear folds with the game's own gear key. The title's helicopter has
//! skids: what it stands on, unseen, stays; only what one sees goes in, on seven
//! joints that nothing else needs.
//!
//! And it has no tail rotor to hear. The title's sound of a helicopter gets the
//! pilot's turning, -1 to 1, and swells with it: a tail rotor at work. For ours
//! that stays 0.

use super::*;

/// The upper rotor's joint, and the lower one's two.
const MAIN: u32 = 106;
const LOWER: [u32; 2] = [210, 211];
/// Where the lower one's middle is on the joint above, the tail, metres.
const PLACE: [f32; 3] = [0.0, 5.924_1, 1.717_3];

/// The hatches, left and right: the title's door, the joint ours hangs on (the
/// Valkyrie's fuel tank and nose), the hinge at the roof, metres.
const HATCHES: [(u32, u32, [f32; 3]); 2] = [(25, 46, [-0.226, 2.684_1, 1.09]), (31, 88, [0.226, 2.684_1, 1.09])];
/// Which way the left one folds up (the right one in a mirror) and how far, as
/// its maker has it, and how far the title's door stands open by then, degrees.
const FOLDS: [f32; 3] = [0.0, 0.994_6, -0.103_5];
const HATCH_OPEN: f32 = 77.0;
const DOOR_OPEN: f32 = 55.0;

/// The gear out and folded, as its maker has it: the nose leg, its two doors
/// (left, right), the main legs, their wheels, which stay upright while the leg
/// swings. The joints are the Valkyrie's gun mount, a lever of the mast, the
/// tail's gearbox, two ends of the skids and two lamp housings.
const NOSE_LEG: (u32, [f32; 3], f32) = (216, [0.0, 3.226_1, -0.593], 79.0);
const NOSE_DOORS: ([u32; 2], [f32; 3], f32) = ([178, 204], [0.252, 3.190_1, -0.752], 112.0);
const LEGS: ([u32; 2], [f32; 3], f32) = ([197, 202], [0.926, -1.242_9, -0.115], 98.1);
const LEG_LINE: [f32; 3] = [-0.913_7, 0.180_9, -0.363_9];
const WHEELS: ([u32; 2], [f32; 3]) = ([47, 50], [0.384, 0.089, -0.919]);
/// The gearbox hangs on the tail, which stands here.
const TAIL_AT: [f32; 3] = [0.0, -5.88, 0.258_7];
/// How long it takes, seconds.
const FOLDS_IN: f32 = 3.6;

/// Our helicopters with two rotors, by the names in their packs.
const NAMES: [&str; 4] = ["vdka52", "vdka52v", "vdka52c", "vdka52n"];

pub(in crate::game) fn known(name: &str) -> bool {
    NAMES.contains(&name)
}

pub(super) fn is(key: u32) -> bool {
    static KEYS: OnceLock<[u32; NAMES.len()]> = OnceLock::new();
    KEYS.get_or_init(|| NAMES.map(joaat)).contains(&key)
}

/// For the log: how far the upper one turned since it was last told, in turns,
/// since when, how often it was asked for, and how often it was not there.
struct Told {
    last: Option<f32>,
    turns: f32,
    asked: u32,
    gone: u32,
    since: Option<Instant>,
    before: String,
}

static TOLD: Mutex<Told> = Mutex::new(Told { last: None, turns: 0.0, asked: 0, gone: 0, since: None, before: String::new() });

/// How far a joint is turned about its upright line, radians.
fn angle(turn: &[f32; 4]) -> f32 {
    2.0 * turn[2].atan2(turn[3])
}

/// The nearest way from one angle to another, radians.
fn way(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// The lower rotor when the upper one stands at an angle.
fn sets(upper: f32) -> [Set; 2] {
    LOWER.map(|joint| Set::new(joint, about([0.0, 0.0, 1.0], -upper.to_degrees()), PLACE))
}

/// The hatches when the title's doors stand open so far, degrees.
fn hatches(doors: [f32; 2]) -> [Set; 2] {
    [0, 1].map(|i| {
        let (_, joint, hinge) = HATCHES[i];
        let part = smooth(0.0, DOOR_OPEN, doors[i]);
        let side = if i == 0 { 1.0 } else { -1.0 };
        Set::new(joint, about(FOLDS, side * HATCH_OPEN * part), hinge)
    })
}

/// Works out what a helicopter's sound goes by, its turning (+5EC) among it,
/// from the title's one caller: push rsi; push rdi; push rbx; sub rsp, 40h;
/// then two registers saved, and what it is about: the rotors' part of a sound,
/// with the vehicle's whole sound at +40, whose vehicle is at +B0. Measured in
/// the running game: hovering 0, the turning keys held -1 and 1, and no other
/// number of that part follows the turning.
pub(super) const HEARD: (usize, &[u8]) = (0x18_F730, &[
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0xC5, 0xF8, 0x29, 0x7C, 0x24, 0x30, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x49, 0x40,
]);
const TURNING: usize = 0x5EC;
static HEARD_ON: AtomicUsize = AtomicUsize::new(0);
/// It was kept silent at least once, and that was told.
static SILENT: AtomicUsize = AtomicUsize::new(0);

/// Whose sound this is: its model's key.
fn heard_from(part: usize) -> Option<u32> {
    let next = |at: usize| mem::read_u64(at).map(|p| p as usize).filter(|p| mem::plausible_ptr(*p));
    let vehicle = next(next(part.checked_add(0x40)?)?.checked_add(0xB0)?)?;
    mem::read_u32(next(vehicle.checked_add(0x20)?)?.checked_add(0x68)?)
}

/// No turning to hear when it is one of ours without a tail rotor.
fn hush(part: usize) -> bool {
    heard_from(part).is_some_and(is) && mem::write(part + TURNING, &0f32.to_le_bytes())
}

unsafe extern "system" fn on_heard(part: usize) {
    // SAFETY: the way to the title's own routine, with what it was given.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(HEARD_ON.load(Ordering::SeqCst))(part) };
    if std::panic::catch_unwind(|| hush(part)).unwrap_or(false) {
        SILENT.fetch_max(1, Ordering::Relaxed);
    }
}

/// Listens where the title works out how a helicopter sounds.
pub(super) fn listen(base: usize) {
    let known = mem::read_vec(base + HEARD.0, HEARD.1.len()).as_deref() == Some(HEARD.1);
    // SAFETY: the bytes compared: seven of them are four whole instructions,
    // none of which names an address; the signature is the title's.
    let done = if known { unsafe { hook(base + HEARD.0, 7, on_heard as *const () as usize, &HEARD_ON) } } else { Err("the code is not the one known") };
    log(&format!("aircraft: the Ka-52 without a tail rotor's sound: {}", done.err().unwrap_or("ready")));
}

/// Once, when it was kept silent for the first time.
pub(super) fn hushed() -> bool {
    SILENT.compare_exchange(1, 2, Ordering::Relaxed, Ordering::Relaxed).is_ok()
}

/// The gear folded so far, 0 out to 1 in: the legs first, then the doors.
fn gear(folded: f32) -> [Set; 7] {
    let (leg, door) = (smooth(0.0, 0.8, folded), smooth(0.76, 1.0, folded));
    let side = |i: usize, p: [f32; 3]| [if i == 0 { -p[0] } else { p[0] }, p[1], p[2]];
    let less = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let doors = [0, 1].map(|i| {
        let (joints, hinge, far) = NOSE_DOORS;
        let hinge = side(i, hinge);
        Set::new(joints[i], about([0.0, if i == 0 { -1.0 } else { 1.0 }, 0.0], far * door), if i == 0 { hinge } else { less(hinge, TAIL_AT) })
    });
    let legs = [0, 1].map(|i| {
        let (joints, hinge, far) = LEGS;
        // The left one's line is the right one's in a mirror.
        let line = if i == 0 { [LEG_LINE[0], -LEG_LINE[1], -LEG_LINE[2]] } else { LEG_LINE };
        Set::new(joints[i], about(line, far * leg), side(i, hinge))
    });
    let wheels = [0, 1].map(|i| {
        let out = turned(legs[i].turn, side(i, WHEELS.1));
        Set::new(WHEELS.0[i], [0.0, 0.0, 0.0, 1.0], less(legs[i].place, out.map(|x| -x)))
    });
    let nose = Set::new(NOSE_LEG.0, about([-1.0, 0.0, 0.0], NOSE_LEG.2 * leg), NOSE_LEG.1);
    [nose, doors[0], doors[1], legs[0], legs[1], wheels[0], wheels[1]]
}

/// One helicopter's gear.
struct Gear {
    car: usize,
    number: u32,
    folded: f32,
    /// Where it is going: folded.
    fold: bool,
    seen: Instant,
    set: Option<[Set; 7]>,
}

static GEARS: Mutex<Vec<Gear>> = Mutex::new(Vec::new());
/// Which of the seven somebody else moved, a bit each; and what was told.
static TAKEN: AtomicUsize = AtomicUsize::new(0);
static TAKEN_TOLD: AtomicUsize = AtomicUsize::new(0);

fn of_car<R>(car: usize, then: impl FnOnce(&mut Gear) -> R) -> Option<R> {
    let number = mem::read_u32(car.checked_add(0x9C)?)?;
    let mut all = GEARS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = all.iter_mut().find(|g| g.car == car && g.number == number) {
        return Some(then(g));
    }
    // Another one stands where that one stood, or it was not seen for long.
    all.retain(|g| g.car != car && g.seen.elapsed() < Duration::from_secs(120));
    if all.len() >= 32 {
        return None;
    }
    all.push(Gear { car, number, folded: 0.0, fold: false, seen: Instant::now(), set: None });
    all.last_mut().map(then)
}

impl Gear {
    /// So much later.
    fn go(&mut self, dt: f32) -> f32 {
        let step = dt.clamp(0.0, 0.1) / FOLDS_IN;
        self.folded = if self.fold { (self.folded + step).min(1.0) } else { (self.folded - step).max(0.0) };
        self.folded
    }
}

/// The gear key was pressed in it: folds it, or puts it out again. Says which;
/// `None` when it is none of ours.
pub(super) fn fold(car: usize) -> Option<bool> {
    key(car).filter(|k| is(*k))?;
    of_car(car, |g| {
        g.fold = !g.fold;
        g.fold
    })
}

/// How far the gear of one of ours is out, 0 to 1.
pub(super) fn out(car: usize) -> Option<f32> {
    key(car).filter(|k| is(*k))?;
    of_car(car, |g| 1.0 - g.folded)
}

/// For the log: joints of the gear that the title moves as well, once each.
pub(super) fn taken() -> Option<String> {
    let now = TAKEN.load(Ordering::Relaxed);
    let new = now & !TAKEN_TOLD.fetch_or(now, Ordering::Relaxed);
    let names: Vec<u32> = gear(0.0).iter().enumerate().filter(|(i, _)| new >> i & 1 == 1).map(|(_, s)| s.what >> 16).collect();
    (new != 0).then(|| format!("the title moves joints of the Ka-52's gear too: {names:?}"))
}

/// The widest a door stood open so far, for the log.
static WIDEST: AtomicUsize = AtomicUsize::new(0);

pub(super) fn turn(car: usize, base: usize) -> Option<()> {
    let body = body(car, base)?;
    let doors = HATCHES.map(|(door, ..)| {
        read(body, base, door).map_or(0.0, |s| 2.0 * s.turn[3].abs().min(1.0).acos().to_degrees())
    });
    WIDEST.fetch_max(doors[0].max(doors[1]).round() as usize, Ordering::Relaxed);
    set(body, base, &hatches(doors));
    of_car(car, |g| {
        let now = Instant::now();
        let folded = g.go(now.duration_since(g.seen).as_secs_f32());
        g.seen = now;
        if let Some(was) = &g.set {
            for (i, s) in was.iter().enumerate() {
                if read(body, base, s.what >> 16).is_some_and(|is| !s.stands(&is)) {
                    TAKEN.fetch_or(1 << i, Ordering::Relaxed);
                }
            }
        }
        let sets = gear(folded);
        set(body, base, &sets);
        g.set = Some(sets);
    });
    let main = read(body, base, MAIN).map(|s| angle(&s.turn));
    if let Ok(mut t) = TOLD.try_lock() {
        t.asked = t.asked.saturating_add(1);
        t.since.get_or_insert_with(Instant::now);
        match main {
            Some(now) => {
                t.turns += t.last.map_or(0.0, |last| way(last, now).abs()) / std::f32::consts::TAU;
                t.last = Some(now);
            }
            None => t.gone = t.gone.saturating_add(1),
        }
    }
    set(body, base, &sets(main?));
    Some(())
}

/// A line for the log, now and then, when there is something new to tell.
pub(super) fn says() -> Option<String> {
    let mut t = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    let seconds = t.since?.elapsed().as_secs_f32();
    if seconds < 5.0 || t.asked == 0 {
        return None;
    }
    let pace = match t.turns / seconds {
        p if p < 0.02 => "stands still".to_string(),
        p => format!("turns {p:.1} times a second as far as one can see"),
    };
    let line = format!("the Ka-52's upper rotor {pace}{}, a door opened {} degrees at most", if t.gone > 0 { ", its joint is not always there" } else { "" }, WIDEST.load(Ordering::Relaxed));
    (t.turns, t.asked, t.gone, t.since) = (0.0, 0, 0, None);
    // The same thing is told once; a door that has opened is something new.
    let kind: String = line.split(", a door").next().unwrap_or("").chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect::<String>() + if WIDEST.load(Ordering::Relaxed) > 5 { "+" } else { "" };
    if kind == t.before {
        return None;
    }
    t.before = kind;
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shut with the doors shut; open, each outer edge is out and up, and one
    /// hatch follows only its own door.
    #[test]
    fn the_hatches_open_with_the_doors() {
        let shut = hatches([0.0; 2]);
        assert!(shut.iter().all(|s| s.turn == [0.0, 0.0, 0.0, 1.0]));
        let open = hatches([90.0, 0.0]);
        assert_eq!(open[1], shut[1]);
        assert_eq!(open.map(|s| s.what >> 16), [46, 88]);
        // Its lower edge: 64 cm outside the hinge, 70 below it.
        for (i, out) in [-1.0f32, 1.0].into_iter().enumerate() {
            let s = hatches([90.0; 2])[i];
            let edge = turned(s.turn, [out * 0.64, -0.6, -0.70]);
            assert!(edge[0] * out > 0.7 && edge[2] > 0.3, "{i}: {edge:?}");
            assert_eq!(s.place, HATCHES[i].2);
        }
        let half = 2.0 * hatches([27.5, 0.0])[0].turn[3].acos().to_degrees();
        assert!((half - HATCH_OPEN / 2.0).abs() < 0.1, "{half}");
    }

    /// Out it is where the model has it; folded, everything is up in the hull,
    /// one side the other's mirror; and the wheels never lean.
    #[test]
    fn the_gear_folds_into_the_hull() {
        let whole = |s: &Set| if s.what >> 16 == 204 { [0, 1, 2].map(|i| s.place[i] + TAIL_AT[i]) } else { s.place };
        let out = gear(0.0);
        assert!(out.iter().all(|s| s.turn == [0.0, 0.0, 0.0, 1.0]));
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-3);
        assert!(near(whole(&out[5]), [-1.310, -1.153_9, -1.034]) && near(whole(&out[6]), [1.310, -1.153_9, -1.034]));
        assert!(near(whole(&out[2]), [0.252, 3.190_1, -0.752]));
        let mut joints = out.map(|s| s.what >> 16);
        joints.sort_unstable();
        assert_eq!(joints, [47, 50, 178, 197, 202, 204, 216]);
        for step in 0..=20 {
            let g = gear(step as f32 / 20.0);
            for (l, r) in [(1, 2), (3, 4), (5, 6)] {
                let (a, b) = (whole(&g[l]), whole(&g[r]));
                assert!(near([-a[0], a[1], a[2]], b), "{step}");
                // A mirror turns the other way about two of the three lines.
                let (p, q) = (g[l].turn, g[r].turn);
                assert!((p[0] - q[0]).abs() + (p[1] + q[1]).abs() + (p[2] + q[2]).abs() + (p[3] - q[3]).abs() < 1e-5);
            }
            assert!(g[5].turn == [0.0, 0.0, 0.0, 1.0] && g[6].turn == g[5].turn);
        }
        // The wheels go up by nearly a metre, back and in.
        let folded = gear(1.0);
        assert!(near(whole(&folded[5]), [-0.739_7, -2.225_2, -0.134_7]), "{:?}", whole(&folded[5]));
        // The doors lie across under the bay: their free edge at the middle.
        let edge = turned(folded[1].turn, [-0.09, 0.0, -0.22]);
        assert!(edge[0] > 0.2 && edge[2].abs() < 0.06, "{edge:?}");
        // Half of the way the doors are still out of the leg's way.
        assert!(gear(0.6)[1].turn == [0.0, -0.0, 0.0, 1.0] && gear(0.6)[0].turn[3] < 0.9);
    }

    #[test]
    fn the_gear_takes_its_time_both_ways() {
        let mut g = Gear { car: 0, number: 0, folded: 0.0, fold: true, seen: Instant::now(), set: None };
        let mut n = 0;
        while g.go(0.02) < 1.0 {
            n += 1;
        }
        assert!((n as f32 * 0.02 - FOLDS_IN).abs() < 0.1, "{n}");
        // Half in, called back; and a long pause is no jump.
        g.fold = false;
        assert!(g.go(5.0) > 0.9);
        while g.go(0.02) > 0.0 {}
        assert_eq!(gear(g.folded), gear(0.0));
    }

    /// Ours without a tail rotor turns unheard; everybody else sounds as ever,
    /// and so does what leads nowhere.
    #[test]
    fn only_the_ka52_turns_unheard() {
        let turning = |name: &str, cut: usize| {
            let at = |v: &Vec<u64>| v.as_ptr() as u64;
            let mut model = vec![0u64; 0x80 / 8];
            model[0x68 / 8] = u64::from(joaat(name));
            let mut vehicle = vec![0u64; 0x100 / 8];
            vehicle[0x20 / 8] = if cut == 1 { 0 } else { at(&model) };
            let mut sound = vec![0u64; 0x100 / 8];
            sound[0xB0 / 8] = if cut == 2 { 0 } else { at(&vehicle) };
            let mut part = vec![0u64; 0x700 / 8];
            part[0x40 / 8] = if cut == 3 { 0 } else { at(&sound) };
            let base = part.as_mut_ptr() as usize;
            assert!(mem::write(base + TURNING, &(-1f32).to_le_bytes()) && mem::write(base + TURNING - 4, &7f32.to_le_bytes()) && mem::write(base + TURNING + 4, &8f32.to_le_bytes()));
            let done = hush(base);
            let [a, b, c] = [TURNING - 4, TURNING, TURNING + 4].map(|o| f32::from_bits(mem::read_u32(base + o).unwrap()));
            assert_eq!((a, c, done), (7.0, 8.0, b == 0.0));
            b
        };
        for name in NAMES {
            assert_eq!(turning(name, 0), 0.0);
            assert_eq!([1, 2, 3].map(|cut| turning(name, cut)), [-1.0; 3]);
        }
        for name in ["valkyrie", "vdah64", "vdah64c", "vdah64n", "vdsu57", "maverick"] {
            assert_eq!(turning(name, 0), -1.0);
        }
    }

    #[test]
    #[ignore = "needs VICEDECK_IMAGE"]
    fn the_sounds_place_fits_the_build() {
        let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        assert_eq!(&image[HEARD.0..HEARD.0 + HEARD.1.len()], HEARD.1);
        assert_eq!(HEARD.0 % 8, 0);
        // One caller; and in there one place that keeps the turning.
        let calls = (0..0x5F0_0000).filter(|&i| image[i] == 0xE8 && i as i64 + 5 + i64::from(i32::from_le_bytes(image[i + 1..i + 5].try_into().unwrap())) == HEARD.0 as i64).count();
        assert_eq!(calls, 1);
        let keeps = [&[0xC5, 0xFA, 0x11, 0x86][..], &(TURNING as u32).to_le_bytes()].concat();
        assert_eq!(image[HEARD.0..HEARD.0 + 0x151].windows(8).filter(|w| *w == keeps).count(), 1);
    }

    #[test]
    fn the_lower_rotor_turns_against_the_upper_one() {
        for degrees in [0.0f32, 30.0, 179.0, -120.0, 300.0] {
            let upper = about([0.0, 0.0, 1.0], degrees);
            let two = sets(angle(&upper));
            assert_eq!(two.map(|s| s.what >> 16), [210, 211]);
            for s in two {
                // A blade that points ahead: the same angle the other way.
                let (a, b) = (turned(upper, [0.0, 1.0, 0.0]), turned(s.turn, [0.0, 1.0, 0.0]));
                assert!((a[0] + b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5 && b[2].abs() < 1e-6, "{degrees}: {a:?} {b:?}");
                assert_eq!(s.place, PLACE);
            }
        }
        assert!((way(3.1, -3.1) - (std::f32::consts::TAU - 6.2)).abs() < 1e-5 && (way(0.2, -0.1) + 0.3).abs() < 1e-6);
        assert!(known("vdka52n") && !known("vdah64") && is(joaat("vdka52v")) && !is(joaat("vdsu57")));
    }
}
