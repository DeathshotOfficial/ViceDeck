// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The added car's boosters: ahead, up for a jump, and round in the air; what
//! holds it to a steep road; their fire, out of the nozzles that do the work, and
//! what it costs; and its lamps: the panels over the headlights, the switch
//! and the indicators.

use super::super::super::aircraft_game::nozzle::car;
use super::*;

/// The one button of the boosters: Shift, either one; on a pad the left stick
/// pressed in (`aim::boost`). A tap jumps, any press in the air flips the car over,
/// held it boosts, on the ground only and on a pad with the gas.
const KEYS: [u8; 2] = [0x10, 0xA0];
/// The brake pedal's key; on a pad the car's own slowing down has to tell.
const FOOT: u8 = b'S';
/// In the air after a jump or a boost: nose up, nose down, to the left and to
/// the right about its length. On a pad the left stick, all the way out. Each is a
/// whole flip, however short or long it is pressed.
const TURNS: [u8; 4] = [b'S', 0x11, b'A', b'D'];
/// The nose goes down with this one too, as everybody expects; but it is the gas
/// as well: only pressed anew in the air, or held when Shift is pressed there.
const OVER: u8 = b'W';
/// The port moves the pad's left stick for these while driving: Shift forward,
/// Ctrl back, A and D to the sides. Those are keys then, and no stick: Shift,
/// which fires the boosters, would tip the nose down and undo S and Ctrl.
const TILTS: [u8; 4] = [0x10, 0x11, b'A', b'D'];
/// The hours it is dark, until the title has said once that the lights are on.
const NIGHT: [i32; 2] = [20, 6];
/// Whether one of a vehicle's lamps is on: the vehicle and the lamps' name, as
/// the title's own way of switching them has it: the headlights, the full beam,
/// the left and the right indicators (4EC3E40 lets the one go out when the
/// wheels come back from the left, the other from the right), and all of them.
const LAMP_ON: u64 = 0x4D64_9D5A_69C1_BD17;
const LAMPS: [u32; 5] = [0xC6A2_C4F2, 0xE3A0_BAC9, 0xE91D_4563, 0xF9C8_D7FC, 0x4549_7C0D];
/// How the headlights are switched: the vehicle, 0 by themselves, 1 off, 2 on,
/// the full beam, and one more the title gives as 0. Its own switch goes by the
/// driver's hand, which does not reach this car's; so ViceDeck switches them on
/// the same button: H, on a pad a tap on B (a circle).
const SWITCH: u64 = 0x4F5D_183C_846C_FE99;
const LIGHTS: (u8, u32, f32) = (b'H', 0x08, 0.35);
/// How one lamp is switched: the vehicle, the lamps' name, on or off, and two
/// the title gives as 0. In this car a tap for the one side while the other
/// blinks made it blink on both (seen on 27 December, 0.9.2); the title's own
/// cars go out instead. So its indicators are switched here as well, on the
/// title's keys: the left and the right arrow, on a pad the directional ones.
const ONE_LAMP: u64 = 0x322D_BCF7_D628_E999;
const SIDES: [(u8, u32); 2] = [(0x25, 0x100), (0x27, 0x200)];
/// How far down it looks for the ground, metres.
const DEEP: f32 = 90.0;
/// How far under its middle, its own way, a road counts as under its wheels.
const UNDER: f32 = 1.1;
/// And when the title says it flies: it stands half a metre high.
const NEAR: f32 = 0.95;
/// What comes out of the boosters, the game's own: the effect, how large, and
/// whether it blows against the second line of what says how it lies (a car's
/// nitrous, a rocket) or along the first (a fire extinguisher). `main`: each of the
/// four at the back; `trail`: once behind them all; `corner`: each at the corners;
/// `smoke`: with those below, when they lift the car or let it down; `ring`: in the
/// flames of the four at the back and of those below. The rocket is
/// the title's own `proj_trail_rocket`, flame and smoke, out of the file that a
/// missile's trail is in, which is always there. (`veh_plane_afterburner_core` is no
/// effect but a piece of one; the effect is `veh_plane_afterburner`.) To try others
/// while the game runs, `roadster.fire.txt` beside the pack: a line for each, the
/// effect's name or `none`, its size, `back` or `along`; a second line for the same
/// place burns as well.
#[derive(Clone, Debug, PartialEq)]
struct Blast {
    /// Where, as in `PLACES`.
    at: usize,
    what: String,
    size: f32,
    back: bool,
}
const PLACES: [&str; 5] = ["main", "corner", "trail", "smoke", "ring"];
/// The bright rings that stand in a rocket's flame: how far behind the nozzle,
/// metres, and how large beside the first.
const RINGS: [(f32, f32); 2] = [(0.30, 1.0), (0.52, 0.7)];
const BLASTS: [(usize, &str, f32); 5] = [(0, "veh_exhaust_nitrous", 2.4), (1, "veh_exhaust_nitrous", 2.8), (2, "proj_trail_rocket", 1.0), (3, "proj_trail_rocket", 0.6), (4, "veh_exhaust_nitrous", 1.1)];
/// So many effects may burn at one place, or the pictures a second would tell.
const MANY: usize = 3;

/// What the file says, over what is usual; `None` when a line is not understood.
fn blasts(text: &str) -> Option<Vec<Blast>> {
    let mut own: Vec<Blast> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut words = line.split_whitespace();
        let first = words.next()?;
        let at = PLACES.iter().position(|p| *p == first)?;
        let what = words.next().filter(|w| w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))?.to_owned();
        let size = words.next().map_or(Some(BLASTS[at].2), |w| w.parse().ok().filter(|s: &f32| (0.05..=20.0).contains(s)))?;
        let back = match words.next() {
            None | Some("back") => true,
            Some("along") => false,
            _ => return None,
        };
        if own.iter().filter(|b| b.at == at).count() == MANY {
            return None;
        }
        own.push(Blast { at, what, size, back });
    }
    let usual = BLASTS.iter().filter(|(at, ..)| own.iter().all(|b| b.at != *at)).map(|(at, what, size)| Blast { at: *at, what: (*what).into(), size: *size, back: true }).collect::<Vec<_>>();
    own.extend(usual);
    Some(own)
}
/// Where they leave the car and which way: the four main ones, then the corners'
/// eight as `Ride::fire` has them, downwards and to the sides.
const MAIN: [V; 4] = [[-0.365, -2.13, 0.14], [-0.121, -2.13, 0.14], [0.121, -2.13, 0.14], [0.365, -2.13, 0.14]];
const CORNERS: [(V, V); 8] = [
    ([-0.823, 0.884, -0.27], [0.0, 0.0, -1.0]),
    ([0.823, 0.884, -0.27], [0.0, 0.0, -1.0]),
    ([-0.823, -1.830, -0.10], [0.0, 0.0, -1.0]),
    ([0.823, -1.830, -0.10], [0.0, 0.0, -1.0]),
    ([-0.985, 0.800, -0.12], [-1.0, 0.0, 0.0]),
    ([0.985, 0.800, -0.12], [1.0, 0.0, 0.0]),
    ([-0.985, -0.760, -0.12], [-1.0, 0.0, 0.0]),
    ([0.985, -0.760, -0.12], [1.0, 0.0, 0.0]),
];
/// A nozzle that blows less than this is shut.
const SHUT: f32 = 0.18;

/// How many steps a second the script gets, with the boosters on and without:
/// told in the log after each time they burnt.
#[derive(Clone, Copy, Debug)]
struct Pace {
    without: f32,
    count: f32,
    time: f32,
}

impl Pace {
    /// A frame on; the two numbers when the boosters have just gone out after
    /// having burnt for a third of a second or more.
    fn step(&mut self, burns: bool, dt: f32) -> Option<(f32, f32)> {
        if !(0.001..0.5).contains(&dt) {
            return None;
        }
        if burns {
            (self.count, self.time) = (self.count + 1.0, self.time + dt);
            return None;
        }
        let told = (self.time > 0.33 && self.without > 0.0).then(|| (self.count / self.time, self.without));
        (self.count, self.time) = (0.0, 0.0);
        // The last second or so before the next one.
        self.without += (1.0 / dt - if self.without > 0.0 { self.without } else { 0.0 }) * if self.without > 0.0 { (dt * 1.5).min(1.0) } else { 1.0 };
        told
    }
}

/// The indicators as the player has them: a tap for a side lets that side blink,
/// a second one ends it, one for the other side changes over; after the turn
/// they go out by themselves.
#[derive(Clone, Copy, Debug)]
struct Signal {
    side: Option<usize>,
    /// They were used at least once: from then on ours counts.
    used: bool,
    down: [f32; 2],
    /// How far it has turned to that side since, radians, and for how long it
    /// has gone straight again.
    turned: f32,
    calm: f32,
}

/// Whether a button was tapped, told when it is let go; `held` is for how long
/// it has been down. A press that begins or goes on in the phone, the title's
/// menu or ours (`plays` is false) is theirs until it is let go: the button that
/// closes the phone is the light switch as well.
fn tap(held: &mut f32, down: bool, plays: bool, dt: f32) -> bool {
    if !down {
        let was = std::mem::take(held);
        return plays && was > 0.0 && was <= LIGHTS.2;
    }
    *held = if !plays || *held < 0.0 { -1.0 } else { *held + dt };
    false
}

impl Signal {
    const NEW: Signal = Signal { side: None, used: false, down: [0.0; 2], turned: 0.0, calm: 0.0 };

    /// One tap for a side.
    fn press(&mut self, i: usize) {
        (self.used, self.turned, self.calm) = (true, 0.0, 0.0);
        self.side = if self.side == Some(i) { None } else { Some(i) };
    }

    /// A frame on: `down` are the two buttons, `rate` how fast the car turns to
    /// the right, radians a second. Whether something has changed.
    fn step(&mut self, down: [bool; 2], plays: bool, rate: f32, dt: f32) -> bool {
        let was = self.side;
        for i in 0..2 {
            // Held longer it was the title's menu.
            if tap(&mut self.down[i], down[i], plays, dt) {
                self.press(i);
            }
        }
        if let Some(i) = self.side {
            let to = if i == 1 { rate } else { -rate };
            self.turned = (self.turned + to * dt).max(0.0);
            self.calm = if self.turned > 0.6 && to < 0.06 { self.calm + dt } else { 0.0 };
            if self.calm > 0.35 {
                self.side = None;
            }
        }
        self.side != was
    }

    fn blinks(&self, title: [bool; 2]) -> [bool; 2] {
        if self.used { [0, 1].map(|i| self.side == Some(i)) } else { title }
    }
}

#[derive(Clone, Copy)]
struct Live {
    note: car::Kept,
    frame: u32,
    throttle: f32,
}

impl Live {
    /// A fixed nozzle follows the car between script ticks. Only the flicker
    /// and changes in thrust need updates while the same nozzle stays lit.
    fn update(self, frame: u32, key: [u64; 3], size: f32, throttle: f32,
              resolve: impl FnOnce(u32) -> usize, control: impl FnOnce(usize, f32)) -> Option<Self> {
        if self.frame.wrapping_add(1) != frame {
            return None;
        }
        let (note, effect) = self.note.renew(key, resolve)?;
        if !set_jet(effect, size, None, true) {
            return None;
        }
        if throttle != self.throttle {
            control(effect, throttle);
        }
        Some(Self { note, frame, throttle })
    }
}

/// Script-side scratch space. Each layer has 16 keys, including up to 12 rings.
struct Fire {
    out: Vec<(usize, usize, V, V, f32)>,
    live: Vec<Option<Live>>,
    kept: Vec<car::Kept>,
    reused: usize,
    requests: usize,
    peak_ms: f32,
}

impl Fire {
    const NEW: Self = Self {
        out: Vec::new(), live: Vec::new(), kept: Vec::new(),
        reused: 0, requests: 0, peak_ms: 0.0,
    };

    fn plan(&mut self, main: bool, corners: [f32; 8]) {
        let out = &mut self.out;
        out.clear();
        if main {
            out.extend(MAIN.iter().enumerate().map(|(i, from)| (0, i, *from, [0.0, -1.0, 0.0], 1.0)));
            out.push((2, 0, [0.0, -2.6, 0.14], [0.0, -1.0, 0.0], 1.0));
            for (i, from) in MAIN.iter().enumerate() {
                out.extend(RINGS.iter().enumerate().map(|(k, (far, size))| (4, i * 2 + k, [from[0], from[1] - far, from[2]], [0.0, -1.0, 0.0], *size)));
            }
        }
        let below = corners[..4].iter().all(|c| *c > SHUT);
        for (i, (from, way)) in CORNERS.iter().enumerate().filter(|(i, _)| corners[*i] > SHUT) {
            out.push((1, i, *from, *way, 0.6 + 0.4 * corners[i]));
            if below && i < 4 {
                // The smoke is born at the end of the flame.
                out.push((3, i, std::array::from_fn(|k| from[k] + way[k] * 0.4), *way, corners[i]));
                out.push((4, 8 + i, std::array::from_fn(|k| from[k] + way[k] * RINGS[0].0), *way, corners[i]));
            }
        }
    }
}

struct At {
    car: usize,
    signal: Signal,
    /// `OVER` was let go since it took off; how often a press in the air and a
    /// landing were told.
    anew: bool,
    flips: u32,
    /// The stick was all the way out a picture ago, the pad's button down, and the
    /// boosters' button last went down in the air.
    tilted: bool,
    padded: bool,
    aired: bool,
    flight: Flight,
    /// How often an effect that was not there was told.
    missed: u32,
    /// Where it headed a frame ago, and how often that was told.
    heads: Option<f32>,
    switched: u32,
    own: Motion,
    air: bool,
    frame: u32,
    lit: bool,
    /// What the title last said of the lamps, for the log, and how often that
    /// was told.
    said: [bool; 5],
    told: u32,
    /// The light switch: for how long the button has been down, what the player
    /// last chose, and how often the title had it otherwise again.
    pressed: f32,
    mode: Option<bool>,
    undone: u32,
    /// The ground below, metres, and how it was measured last.
    high: Option<f32>,
    /// The effects, whether the game has them, and when their file changed last.
    blasts: Option<Vec<Blast>>,
    fire: Fire,
    blows: Vec<bool>,
    changed: Option<std::time::SystemTime>,
    tuned: Option<std::time::SystemTime>,
    pace: Pace,
    paced: u32,
    /// Whether the button was the key's.
    keyed: bool,
    /// Whether the game was played a picture ago, no phone and no menu.
    played: bool,
    /// How long ago each of the indicators' keys was down, seconds.
    sided: [f32; 2],
    /// How often the title called it flying in the middle of a boost.
    lifts: u32,
}

impl At {
    const fn new(car: usize) -> At {
        At { car, signal: Signal::NEW, anew: false, flips: 0, tilted: false, padded: false, aired: false, flight: Flight::NEW, missed: 0, heads: None, switched: 0, own: Motion::NEW, air: false, frame: 0, lit: false, said: [false; 5], told: 0, pressed: 0.0, mode: None, undone: 0, high: None, blasts: None, fire: Fire::NEW, blows: Vec::new(), changed: None, tuned: None, pace: Pace { without: 0.0, count: 0.0, time: 0.0 }, paced: 0, keyed: false, played: false, sided: [9.0; 2], lifts: 0 }
    }
}

/// The left stick as the player holds it, not as a key moves it.
fn held(stick: [f32; 2], down: impl Fn(u8) -> bool) -> [f32; 2] {
    if stick == [0.0; 2] || TILTS.iter().any(|k| down(*k)) { [0.0; 2] } else { stick }
}

/// Of a stick only the way it is furthest out, all the way.
fn straight([nose, side]: [f32; 2]) -> [f32; 2] {
    if nose.abs() >= side.abs() { [nose.signum(), 0.0] } else { [0.0, side.signum()] }
}

/// How the keys held at a press mean it to turn: S, Ctrl, A and D as ever, and
/// `OVER` with none of them over the nose.
fn means([up, down, left, right, over]: [bool; 5]) -> [i8; 2] {
    let one = |more: bool, less: bool| i8::from(more) - i8::from(less);
    match [one(up, down), one(right, left)] {
        [0, 0] if over => [-1, 0],
        way => way,
    }
}

/// One flight, for the log: what it was like, not what it was meant to be.
#[derive(Clone, Copy, Debug)]
struct Flight {
    time: f32,
    from: f32,
    top: f32,
    falls: f32,
    up: f32,
    burn: f32,
}

impl Flight {
    const NEW: Flight = Flight { time: 0.0, from: 0.0, top: 0.0, falls: 0.0, up: 1.0, burn: 0.0 };

    /// A picture on; the flight that has just ended, if it was one.
    fn step(&mut self, air: bool, z: f32, rise: f32, up: f32, burns: bool, dt: f32) -> Option<Flight> {
        if !air {
            let was = std::mem::replace(self, Flight { from: z, top: z, ..Flight::NEW });
            return (was.time > 0.6).then_some(Flight { up, ..was });
        }
        *self = Flight { time: self.time + dt, from: self.from, top: self.top.max(z), falls: -rise, up, burn: self.burn + if burns { dt } else { 0.0 } };
        None
    }
}

/// What the keys did. The game has 15 to 20 pictures a second, and a short press
/// fell between two of them. So a thread of our own looks, 250 times a second and
/// only while the player sits in the car.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    /// The boosters' key went down.
    Down,
    /// It came up again soon enough for a tap.
    Tap,
    /// One of the directions went down: `TURNS`, then `OVER`.
    Way(usize),
}

struct Taps {
    since: Option<f32>,
    ways: [bool; 5],
}

impl Taps {
    /// A look at the keys at `now`, seconds; `tell` hears what has changed.
    fn look(&mut self, down: bool, ways: [bool; 5], now: f32, mut tell: impl FnMut(Heard)) {
        let was = std::mem::replace(&mut self.ways, ways);
        (0..5).filter(|i| ways[*i] && !was[*i]).for_each(|i| tell(Heard::Way(i)));
        if down {
            if self.since.is_none() {
                self.since = Some(now);
                tell(Heard::Down);
            }
        } else if self.since.take().is_some_and(|s| now - s <= car::TAP) {
            tell(Heard::Tap);
        }
    }
}

/// What was heard since the last picture, and when.
static HEARD: Mutex<Vec<(Heard, u64)>> = Mutex::new(Vec::new());
/// What is older than this is not answered any more, milliseconds: the game stood
/// still meanwhile, and the car would jump by itself when it goes on.
const STALE: u64 = 400;

/// Which way a direction's key turns it, as `fly` has it.
fn way(i: usize) -> [f32; 2] {
    [[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0], [0.0, 1.0], [-1.0, 0.0]][i.min(4)]
}

/// What it comes to: whether it is to jump, and what was pressed in the air.
/// `flies` is whether it does now, `held` the way the keys are held; `aired`
/// whether the button last went down in the air: let go on the ground, that is no
/// jump.
fn answer(heard: &[Heard], mut flies: bool, held: [f32; 2], aired: &mut bool) -> (bool, car::Press) {
    let (mut jumps, mut press) = (false, car::Press::default());
    for h in heard {
        match h {
            Heard::Down => {
                *aired = flies;
                if flies {
                    press.button = true;
                    press.way = press.way.or((held != [0.0; 2]).then_some(held));
                }
            }
            // Up it goes: what comes after this is pressed in the air.
            Heard::Tap if !*aired => (jumps, flies) = (true, true),
            Heard::Tap => {}
            Heard::Way(i) if flies => press.way = Some(way(*i)),
            Heard::Way(_) => {}
        }
    }
    (jumps, press)
}

fn clock() -> u64 {
    static FROM: OnceLock<std::time::Instant> = OnceLock::new();
    FROM.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// Taps of the indicators' keys, in their order, and when each ended: the tap for
/// the other side was lost in a long picture, and the wrong side blinked on.
static SIDED: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());

/// A look at one of those keys at `now`, seconds; whether a tap has just ended.
fn sided(since: &mut Option<f32>, down: bool, now: f32) -> bool {
    if down {
        since.get_or_insert(now);
        return false;
    }
    since.take().is_some_and(|s| now - s <= LIGHTS.2)
}

/// The taps told since the last picture that are still to be answered.
fn sides(told: Vec<(usize, u64)>, now: u64, plays: bool) -> Vec<usize> {
    told.into_iter().filter(|(_, ended)| plays && now.saturating_sub(*ended) < STALE).map(|(i, _)| i).collect()
}

/// Whether one of the two is held for `Signal::step`: the port presses the pad's
/// button for the key as well, a picture late, and one tap would count twice.
/// `since` is how long ago the key was last down, seconds.
fn by_pads(hears: bool, key: bool, pad: bool, since: f32) -> bool {
    if hears { pad && since > 0.25 } else { key || pad }
}

/// Starts it, once; whether it runs.
fn listens() -> bool {
    static RUNS: OnceLock<bool> = OnceLock::new();
    *RUNS.get_or_init(|| {
        let look = || {
            let (from, mut taps, mut two) = (std::time::Instant::now(), Taps { since: None, ways: [true; 5] }, [None; 2]);
            loop {
                if !crate::deck::aim::BOOSTERS.load(Ordering::Relaxed) {
                    (taps, two) = (Taps { since: None, ways: [true; 5] }, [None; 2]);
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    continue;
                }
                let ways = [TURNS[0], TURNS[1], TURNS[2], TURNS[3], OVER].map(crate::poll::down);
                let down = KEYS.iter().any(|k| crate::poll::down(*k));
                // A key in another window, or in our menu, is none.
                let hears = crate::poll::focused() && !crate::is_open();
                taps.look(down, ways, from.elapsed().as_secs_f32(), |h| {
                    let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
                    // Nobody asks for them while the game stands still.
                    if hears && heard.len() < 64 {
                        heard.push((h, clock()));
                    }
                });
                for (i, since) in two.iter_mut().enumerate() {
                    if sided(since, crate::poll::down(SIDES[i].0), from.elapsed().as_secs_f32()) && crate::poll::focused() && !crate::is_open() {
                        let mut told = SIDED.lock().unwrap_or_else(|e| e.into_inner());
                        // Nobody asks for them while the game stands still.
                        if told.len() < 16 {
                            told.push((i, clock()));
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
        };
        std::thread::Builder::new().name("deck taps".into()).spawn(look).is_ok()
    })
}

/// Whether the panels are to be down: as the player switched them; else by the
/// lamps, or, as long as the title has never said that they are on, by the hour.
fn shows(chosen: Option<bool>, lamps: &[bool], known: bool, hour: Option<i32>) -> bool {
    chosen.unwrap_or(lamps[0] || lamps[1] || !known && hour.is_some_and(|h| h >= NIGHT[0] || h < NIGHT[1]))
}

/// The lamps were seen on once: what the title says of them is right.
static KNOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How a jet lies in the world that leaves the car at `from` and blows `way`:
/// its first line that way, or, `back`, its second one against it.
fn blows(from: V, way: V, back: bool, place: V, axes: [V; 3]) -> [[f32; 4]; 4] {
    let world = |p: V| -> V { std::array::from_fn(|i| axes[0][i] * p[0] + axes[1][i] * p[1] + axes[2][i] * p[2]) };
    let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let way = world(way);
    // Any line across the way it blows will do; the car's ahead is one, or its
    // right for what blows out of the back.
    let across = if missile::dot(way, axes[1]).abs() > 0.5 { axes[0] } else { axes[1] };
    let (x, y) = if back { (across, way.map(|c| -c)) } else { (way, across) };
    let (z, at) = (cross(x, y), world(from));
    let row = |v: V| [v[0], v[1], v[2], 0.0];
    [row(x), row(y), row(z), row(std::array::from_fn(|i| place[i] + at[i]))]
}

/// Fixes an effect to a thing: the effect, the thing, one of its joints or none
/// (-1), and two switches; what the title's own scripts call for it, on the same
/// thread. From then on it goes along with every picture. Put into the world anew
/// by us it stayed metres behind a fast car: the title draws more pictures than our
/// script has steps.
const FIX: (usize, [u8; 32]) = (0x4E9_0590, [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x50, 0x40, 0x8A, 0xAC, 0x24, 0xA0, 0, 0, 0, 0x44, 0x89, 0xCB, 0x44, 0x89, 0xC6, 0x48, 0x89, 0xCF, 0xC7, 0x44, 0x24, 0x3C, 0xFF]);
/// Finds the title's note of an effect by its key; see `car::Kept`.
const NOTE: (usize, [u8; 14]) = (0x523_27E0, [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x40]);
/// The game's effect lookup reads the generation-tagged handle from the note,
/// resolves it, then marks the note as requested. Check the call site as well.
const HANDLE_LOOKUP: (usize, [u8; 14]) = (0x298_3FEE, [0x8B, 0x48, 0x18, 0x49, 0x89, 0xC7, 0xE8, 0x07, 0xC4, 0x4B, 0x02, 0x48, 0x85, 0xC0]);
const RESOLVE: (usize, [u8; 19]) = (0x4E4_0400, [0x56, 0x48, 0x83, 0xEC, 0x30, 0x66, 0xC7, 0x44, 0x24, 0x2E, 0, 0, 0x66, 0xC7, 0x44, 0x24, 0x2C, 0, 0]);
/// Sets one of an effect's own controls: the effect, the control's name, 0 to 1.
/// One that it does not have is passed over. A jet's afterburner has a throttle.
const CONTROL: (usize, [u8; 16]) = (0x4E9_0390, [0x56, 0x48, 0x83, 0xEC, 0x30, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x20, 0x48, 0x8B, 0x01, 0x48, 0x8B]);
/// Use guarded in-process stores for the small, frequent updates. Only the
/// effect returned by the game on this tick may be used here.
fn set_jet(effect: usize, size: f32, transform: Option<&[[f32; 4]; 4]>, attached: bool) -> bool {
    unsafe extern "C" {
        fn vd_roadster_set(effect: usize, size: f32, transform: *const f32, attached: bool) -> bool;
    }
    let matrix = transform.map_or(std::ptr::null(), |m| m.as_flattened().as_ptr());
    // SAFETY: the effect is freshly resolved. The optional matrix contains
    // exactly 16 floats and stays live through the synchronous copy.
    unsafe { vd_roadster_set(effect, size, matrix, attached) }
}

/// Which of the title's routines are the ones known: to make an effect, and to fix
/// it to the car, keep it burning and control it.
fn known(base: usize) -> (bool, bool, bool) {
    static SAME: OnceLock<(bool, bool, bool)> = OnceLock::new();
    *SAME.get_or_init(|| {
        let same = |at: usize, bytes: &[u8]| mem::read_vec(base + at, bytes.len()).as_deref() == Some(bytes);
        let makes = same(EFFECT.0, &EFFECT.1) && same(BEGIN.0, &BEGIN.1);
        let fixes = same(FIX.0, &FIX.1) && same(NOTE.0, &NOTE.1) && same(CONTROL.0, &CONTROL.1);
        let reuse = makes && fixes && same(HANDLE_LOOKUP.0, &HANDLE_LOOKUP.1) && same(RESOLVE.0, &RESOLVE.1);
        log(&format!("car: the boosters' fire: {makes}, fixed to the car: {fixes}, reuse: {reuse}"));
        (makes, fixes, reuse)
    })
}

/// One of the game's own effects out of one of the car's nozzles, for this step:
/// what is not asked for again goes out by itself. `lies` is how it lies on the
/// car, or in the world where it cannot be fixed to it; `share` how hard it blows.
/// `None` when the game does not have it; else what keeps it burning.
///
/// # Safety
/// On a script thread; `car` is a vehicle the title has in hand.
unsafe fn jet(base: usize, car: usize, what: &str, key: [u64; 3], lies: [[f32; 4]; 4], size: f32, share: f32) -> Option<Option<car::Kept>> {
    let (makes, fixes, _) = known(base);
    if !makes {
        return None;
    }
    #[repr(align(16))]
    struct Key([u64; 4]);
    let key = Key([key[0], key[1], key[2], 0]);
    let mut new = 0u8;
    // SAFETY: as for a missile's trail; the others' bytes were compared too, and
    // they are given what the title's own scripts give them.
    unsafe {
        let look: unsafe extern "win64" fn(*const u64, u32, *mut u8, u32, u8, u32) -> usize = std::mem::transmute(base + EFFECT.0);
        let effect = look(key.0.as_ptr(), joaat(what), &raw mut new, 0, 0, 0);
        if !mem::plausible_ptr(effect) || !effect.is_multiple_of(16) {
            return None;
        }
        if fixes && new == 1 {
            let fix: unsafe extern "win64" fn(usize, usize, i32, u32, u8) = std::mem::transmute(base + FIX.0);
            fix(effect, car, -1, 0, 0);
        }
        if !set_jet(effect, size, Some(&lies), fixes) {
            return None;
        }
        if fixes {
            let control: unsafe extern "win64" fn(usize, u32, f32) = std::mem::transmute(base + CONTROL.0);
            control(effect, joaat("throttle"), share.clamp(0.0, 1.0));
        }
        if new == 1 {
            let begin: unsafe extern "win64" fn(usize) = std::mem::transmute(base + BEGIN.0);
            begin(effect);
        }
        if !fixes {
            return Some(None);
        }
        let note: unsafe extern "win64" fn(*const u64) -> usize = std::mem::transmute(base + NOTE.0);
        Some(car::Kept::new(note(key.0.as_ptr()), [key.0[0], key.0[1], key.0[2]]))
    }
}

static AT: Mutex<At> = Mutex::new(At::new(0));

impl Game {
    /// # Safety
    /// On a script thread, once a frame, after the aircraft's.
    pub(super) unsafe fn car_tick(&self, s: &State, base: usize, dt: f32) {
        let Ok(mut at) = AT.try_lock() else { return };
        let at = &mut *at;
        let mine = mem::read_u64(base + LOCAL_PED_RVA).and_then(|me| deck_mode::vehicle_of(base, me as usize)).filter(|v| car::ours(*v));
        crate::deck::aim::BOOSTERS.store(mine.is_some() && deck_mode::doing() == Some(Mode::Car), Ordering::Relaxed);
        let Some(mine) = mine else {
            if std::mem::take(&mut at.car) != 0 {
                car::left();
            }
            return;
        };
        if at.car != mine {
            *at = At::new(mine);
            HEARD.lock().unwrap_or_else(|e| e.into_inner()).clear();
            log("car: in the Roadster");
        }
        let Some(place) = deck_aim::place(mine) else { return };
        let v = at.own.see(place, s.clock);
        let speed = missile::long(v);
        let may = crate::poll::focused() && !crate::is_open() && deck_mode::doing() == Some(Mode::Car);
        let key = |k: u8| may && crate::poll::down(k);
        let on_pad = may && plays();
        let (by_key, by_pad) = (KEYS.iter().any(|k| key(*k)), on_pad && crate::deck::aim::boosts());
        let stick = if on_pad { held(crate::deck::aim::left(), crate::poll::down) } else { [0.0; 2] };
        let Some(axes) = axes(mine) else { return };
        // SAFETY: forwarded from this function's contract; the vehicle the
        // player sits in, which the title has in hand.
        let guid = unsafe { self.entity_guid(mine) };
        if guid[0] == 0 {
            return;
        }
        if by_key || by_pad || at.air || speed > 8.0 || axes[2][2] < 0.9 || at.frame.is_multiple_of(8) {
            // SAFETY: as above.
            at.air = unsafe { self.aim_yes(IS_ENTITY_IN_AIR, &guid) };
        }
        // The light switch: told when it is let go, a pad's button when it was
        // but a tap.
        let down = |k: u8, b: u32| crate::poll::down(k) || crate::deck::aim::pressed(b);
        if tap(&mut at.pressed, down(LIGHTS.0, LIGHTS.1), on_pad, dt) {
            let on = !at.lit;
            (at.mode, at.lit) = (Some(on), on);
            // SAFETY: as above.
            let took = unsafe { self.native(SWITCH, &[guid[0], guid[1], if on { 2 } else { 1 }, 0, 0]) }.is_ok();
            log(&format!("car: the headlights switched {}, taken: {took}", if on { "on" } else { "off" }));
        }
        let heads = axes[1][0].atan2(axes[1][1]);
        let rate = at.heads.replace(heads).filter(|_| dt > 0.001 && speed > 1.0).map_or(0.0, |was| {
            let by = heads - was;
            (by - std::f32::consts::TAU * (by / std::f32::consts::TAU).round()) / dt
        });
        // The keys' taps are told by the thread, a pad's by its button. The phone
        // and the title's menus go by the same keys: only when it played a picture
        // ago as well.
        let played = std::mem::replace(&mut at.played, on_pad) && on_pad;
        let hears = listens();
        let told = std::mem::take(&mut *SIDED.lock().unwrap_or_else(|e| e.into_inner()));
        for (i, since) in at.sided.iter_mut().enumerate() {
            *since = if crate::poll::down(SIDES[i].0) || told.iter().any(|t| t.0 == i) { 0.0 } else { *since + dt };
        }
        for i in sides(told, clock(), played && hears) {
            at.signal.press(i);
            if at.switched < 24 {
                at.switched += 1;
                log(&format!("car: a tap for the {}: {}", ["left", "right"][i], match at.signal.side { None => "out", Some(0) => "left blinks", _ => "right blinks" }));
            }
        }
        let pads: [bool; 2] = std::array::from_fn(|i| by_pads(hears, crate::poll::down(SIDES[i].0), crate::deck::aim::pressed(SIDES[i].1), at.sided[i]));
        at.signal.step(pads, on_pad, rate, dt);
        if at.frame.is_multiple_of(8) {
            // SAFETY: as above; a question that changes nothing.
            let lamps = LAMPS.map(|l| unsafe { self.aim_yes(LAMP_ON, &[guid[0], guid[1], u64::from(l)]) });
            if lamps != at.said && at.told < 24 {
                at.told += 1;
                log(&format!("car: lamps on: head {}, full {}, left {}, right {}, all four {}", lamps[0], lamps[1], lamps[2], lamps[3], lamps[4]));
            }
            at.said = lamps;
            if lamps[0] || lamps[1] {
                KNOWN.store(true, Ordering::Relaxed);
            }
            // What the player chose stays, whoever else switches.
            if let Some(on) = at.mode.filter(|on| *on != lamps[0]) {
                at.undone += 1;
                if at.undone <= 3 {
                    log(&format!("car: the title has the headlights {} again", if on { "off" } else { "on" }));
                }
                // As long as the title never says that they are on there is no
                // telling: now and then is enough.
                if KNOWN.load(Ordering::Relaxed) || at.frame.is_multiple_of(128) {
                    // SAFETY: as above.
                    let _ = unsafe { self.native(SWITCH, &[guid[0], guid[1], if on { 2 } else { 1 }, 0, 0]) };
                }
            }
            if at.signal.used {
                for (i, on) in at.signal.blinks([false; 2]).into_iter().enumerate().filter(|(i, on)| lamps[2 + i] != *on) {
                    // SAFETY: as above.
                    let took = unsafe { self.native(ONE_LAMP, &[guid[0], guid[1], u64::from(LAMPS[2 + i]), u64::from(on), 0, 0]) }.is_ok();
                    if at.switched < 12 {
                        at.switched += 1;
                        log(&format!("car: the {} indicator switched {}, taken: {took}", ["left", "right"][i], if on { "on" } else { "off" }));
                    }
                }
            }
            at.lit = shows(at.mode, &lamps, KNOWN.load(Ordering::Relaxed), self.clock().map(|(hour, ..)| hour));
        }
        // Every step while it flies: the landing burn goes by it.
        at.high = if at.air {
            // SAFETY: as above; a look, straight down, past the car.
            unsafe { self.sbx_probe_past(place, [place[0], place[1], place[2] - DEEP], guid) }.map(|(end, _)| (place[2] - end[2] - 0.5).max(0.0))
        } else {
            None
        };
        // On a wall: whether there is road under its wheels, whichever way that
        // is. Its middle is less than half a metre above it.
        let road = axes[2][2] < car::STEEP && {
            let from = |k: f32| -> V { std::array::from_fn(|i| place[i] + axes[2][i] * k) };
            // SAFETY: as above.
            unsafe { self.sbx_probe_past(from(0.2), from(-UNDER), guid) }.is_some()
        };
        // At speed the title calls it flying for a third of a second at a time while
        // its wheels are on the road: the boost and its fire went out each time and
        // gave but half of what it should, and a tap then was no jump. With road right
        // under its wheels it stands.
        // Coming down from a real flight it flies until the title says it stands: half
        // a metre up the landing burn went out, and it fell the rest.
        let comes = at.flight.time > 0.6 && v[2] < -1.0;
        let near = at.air && !comes && {
            let from = |k: f32| -> V { std::array::from_fn(|i| place[i] + axes[2][i] * k) };
            // SAFETY: as above.
            axes[2][2] > 0.5 && unsafe { self.sbx_probe_past(from(0.2), from(-NEAR), guid) }.is_some()
        };
        at.frame = at.frame.wrapping_add(1);
        let (air, lit, high, said, signal) = (at.air && !near, at.lit, at.high, at.said, at.signal);
        let one = |down: bool| if down { 1.0 } else { 0.0 };
        let gas = key(OVER);
        at.anew = air && (at.anew || !gas);
        let turns = [one(key(TURNS[0])) - one(key(TURNS[1]) || gas && at.anew) - stick[1], one(key(TURNS[3])) - one(key(TURNS[2])) + stick[0]].map(|t| t.clamp(-1.0, 1.0));
        // The keys' presses are told by the thread, a pad's are seen here.
        let mut heard: Vec<Heard> = {
            let all = std::mem::take(&mut *HEARD.lock().unwrap_or_else(|e| e.into_inner()));
            all.into_iter().filter(|(_, at)| may && clock().saturating_sub(*at) < STALE).map(|(h, _)| h).collect()
        };
        if by_key || by_pad {
            at.keyed = by_key;
        }
        let keyed = at.keyed && hears;
        let alone = by_pad || by_key && !hears;
        if !std::mem::replace(&mut at.padded, alone) && alone && !(by_key && hears) {
            heard.push(Heard::Down);
        }
        // The way the keys are held when the button goes down, the gas too.
        let meant = means([key(TURNS[0]), key(TURNS[1]), key(TURNS[2]), key(TURNS[3]), gas]).map(f32::from);
        let meant = if meant == [0.0; 2] && stick.iter().any(|s| s.abs() > 0.4) { straight([-stick[1], stick[0]]) } else { meant };
        // The stick all the way out is a press as well, once until it comes back.
        let far = stick[0].abs().max(stick[1].abs());
        let tilts = far >= car::FULL && !at.tilted;
        at.tilted = far >= car::FULL || at.tilted && far > 0.4;
        let aired = &mut at.aired;
        let stands = axes[2][2] > 0.5 || road;
        let done = car::ride(mine, |r| {
            r.endless = FUEL_KEEP.load(Ordering::Relaxed);
            r.light(lit, dt);
            r.blink(signal.blinks([said[2] || said[4], said[3] || said[4]]), dt);
            let button = r.button(by_key || by_pad, dt);
            if button.0 && !keyed {
                heard.push(Heard::Tap);
            }
            let flies = air || r.leaves();
            let (jumps, mut press) = answer(&heard, flies, meant, aired);
            if tilts && flies {
                press.way = Some(straight([-stick[1], stick[0]]));
            }
            // In the air the boosters never push it on.
            r.roll(missile::dot(v, axes[1]), dt);
            let push = r.go(speed, button.1 && r.may_push(air) && (by_key || crate::deck::aim::gas() > 0.2), key(FOOT) && !air, dt);
            let up = r.leap(jumps, air, stands, v[2], dt);
            let flown = r.fly(axes, v, turns, press, high, road, dt);
            (push, up, flown, r.fire(), r.says(), near && button.1, r.lands())
        });
        let Some((push, up, (more, turn), (main, corners), said, lifted, lands)) = done else { return };
        at.lifts += u32::from(lifted);
        if let Some(said) = said.filter(|_| at.flips < 200) {
            at.flips += 1;
            log(&format!("car: {}, {:.1} m up, {:.1} m/s", match said {
                car::Said::Flips(i, way, left, pop) => format!("a flip {} with {left:.1} s to the ground, thrown up by {pop:.0} m/s", [["forwards", "backwards"], ["to the left", "to the right"]][i][usize::from(way)]),
                car::Said::Again => "held on: once more round".to_owned(),
                car::Said::Late(left) => format!("too late for a flip, {left:.1} s to the ground"),
                car::Said::Lies => "a tap, but it is not on its wheels: nothing up there to push it".to_owned(),
            }, high.unwrap_or(0.0), v[2]));
        }
        if let Some(f) = at.flight.step(air, place[2], v[2], axes[2][2], lands, dt).filter(|_| at.flips < 200) {
            at.flips += 1;
            log(&format!("car: landed after {:.1} s, {:.1} m high, {:.1} m/s down, its up at {:.2}, landing burn {:.1} s", f.time, f.top - f.from, f.falls, f.up, f.burn));
        }
        let by: V = std::array::from_fn(|i| axes[1][i] * push + more[i] + if i == 2 { up } else { 0.0 });
        if by != [0.0; 3] {
            // SAFETY: as above.
            unsafe { self.sbx_push(guid, by[0], by[1], by[2]) };
        }
        // Up at the nose, down at the tail; down on the right, up on the left.
        for (push, end) in [([0.0, 0.0, turn[0]], [0.0, car::ENDS, 0.0]), ([0.0, 0.0, -turn[1]], [car::SIDES, 0.0, 0.0]), ([turn[2], 0.0, 0.0], [0.0, car::ENDS, 0.0])] {
            if push != [0.0; 3] {
                // SAFETY: as above.
                unsafe { self.push_pair(guid, axes, push, end) };
            }
        }
        // Fire, out of the nozzles that do the work and no others. Each is a
        // thing of its own for the game, by its number.
        if at.blasts.is_none() || at.frame.is_multiple_of(64) {
            let file = crate::deck::home::dir().join("aircraft").join("roadster.fire.txt");
            let now = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            if at.blasts.is_none() || now != at.changed {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let list = blasts(&text);
                if now.is_some() {
                    log(&format!("car: the fire's file: {}", list.as_ref().map_or("a line is not understood".to_owned(), |l| format!("{l:?}"))));
                }
                at.blasts = Some(list.or(at.blasts.take()).or_else(|| blasts("")).unwrap());
                (at.changed, at.blows) = (now, vec![true; at.blasts.as_ref().map_or(0, Vec::len)]);
                // A line can change the effect or its direction without changing its key.
                at.fire.live = vec![None; at.blows.len() * 16];
            }
            let file = crate::deck::home::dir().join("aircraft").join("roadster.tune.txt");
            let now = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            if now != at.tuned {
                at.tuned = now;
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                log(&format!("car: the numbers to try: {}", if car::tune(&text) { text.split_whitespace().collect::<Vec<_>>().join(" ") } else { "a line is not understood".to_owned() }));
            }
        }
        let fire = &mut at.fire;
        fire.plan(main, corners);
        let out = &fire.out;
        if let Some((with, without)) = at.pace.step(!out.is_empty(), dt).filter(|_| at.paced < 60) {
            at.paced += 1;
            // Steps of the script's, not the game's pictures: those are in vodka's
            // own log, and there are more of them.
            log(&format!("car: the boosters burnt: {with:.0} steps a second with their fire, {without:.0} before; called flying on the road for {} steps; reused {}/{} effects, peak script FX {:.2} ms", std::mem::take(&mut at.lifts), fire.reused, fire.requests, fire.peak_ms));
        }
        // What the game had no room for a moment ago it may have for the next burn.
        if out.is_empty() {
            at.blows.fill(true);
            if fire.requests != 0 {
                car::keep(&mut fire.kept);
                fire.live.fill(None);
                (fire.reused, fire.requests, fire.peak_ms) = (0, 0, 0.0);
            }
            return;
        }
        let (_, fixes, reuse) = known(base);
        let start = std::time::Instant::now();
        let Some(owner) = mem::read_u32(mine + 0x9C) else {
            car::keep(&mut fire.kept);
            return;
        };
        let phase = clock() as f32 * 0.043;
        for &(kind, nozzle, from, way, share) in out.iter() {
            for (i, b) in at.blasts.iter().flatten().enumerate().filter(|(_, b)| b.at == kind && b.what != "none") {
                if !at.blows.get(i).copied().unwrap_or(false) {
                    continue;
                }
                let slot = i * 16 + nozzle;
                let key = [0x1_FFFF, 0x5644_0001 | u64::from(owner) << 32, slot as u64 + 1];
                let size = b.size * share * (1.0 + 0.08 * (phase + nozzle as f32 * 1.9).sin());
                let throttle = share.clamp(0.0, 1.0);
                fire.requests += 1;
                if reuse && let Some(last) = fire.live[slot].take() {
                    // SAFETY: checked resolver, call site and control on the script
                    // thread. Only use the handle for this car, layer and nozzle.
                    let resolve = |handle| unsafe {
                        let f: unsafe extern "win64" fn(u32) -> usize = std::mem::transmute(base + RESOLVE.0);
                        f(handle)
                    };
                    let control = |effect, value| unsafe {
                        let f: unsafe extern "win64" fn(usize, u32, f32) = std::mem::transmute(base + CONTROL.0);
                        f(effect, joaat("throttle"), value);
                    };
                    if let Some(live) = last.update(at.frame, key, size, throttle, resolve, control) {
                        fire.reused += 1;
                        fire.live[slot] = Some(live);
                        fire.kept.push(live.note);
                        continue;
                    }
                }
                let lies = if fixes { blows(from, way, b.back, [0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]) } else { blows(from, way, b.back, place, axes) };
                // SAFETY: on the script thread, as the missiles' own; the car the
                // player sits in.
                match unsafe { jet(base, mine, &b.what, key, lies, size, share) } {
                    Some(Some(note)) => {
                        fire.live[slot] = Some(Live { note, frame: at.frame, throttle });
                        fire.kept.push(note);
                    }
                    Some(None) => {}
                    None => {
                        if at.missed < 12 {
                            at.missed += 1;
                            log(&format!("car: the game does not have {} now", b.what));
                        }
                        at.blows[i] = false;
                    }
                }
            }
        }
        car::keep(&mut fire.kept);
        fire.peak_ms = fire.peak_ms.max(start.elapsed().as_secs_f32() * 1000.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_fire_keeps_every_layer_and_distinct_nozzle_keys() {
        let mut fire = Fire::NEW;
        let lift = [1., 1., 1., 1., 0., 0., 0., 0.];
        for (main, corners, expected) in [
            (true, [0.; 8], [4, 0, 1, 0, 8]),
            (false, lift, [0, 4, 0, 4, 4]),
            (false, [1., 0., 1., 0., 0., 0., 0., 0.], [0, 2, 0, 0, 0]),
            (true, [1.; 8], [4, 8, 1, 4, 12]),
            (false, [0.; 8], [0; 5]),
        ] {
            fire.plan(main, corners);
            let mut counts = [0; 5];
            let mut keys = std::collections::HashSet::new();
            for &(kind, nozzle, _, _, _) in &fire.out {
                counts[kind] += 1;
                assert!(nozzle < 16 && keys.insert(kind * 16 + nozzle));
            }
            assert_eq!(counts, expected);
        }
    }

    #[test]
    fn jet_stores_preserve_mount_and_world_layouts() {
        let mut storage = [0u128; 65];
        let ptr = storage.as_mut_ptr() as usize;
        let mount = [[1.25; 4]; 4];
        let world = [[2.75; 4]; 4];
        assert!(set_jet(ptr, 2.4, Some(&mount), true));
        assert!(set_jet(ptr, 1.1, None, true));
        assert_eq!(mem::read_u32(ptr + SIZE), Some(1.1f32.to_bits()));
        assert_eq!(mem::read_u32(ptr + FREE), Some(0));
        assert!(set_jet(ptr, 2.8, Some(&world), false));
        assert_eq!(mem::read_u32(ptr + FREE), Some(2));
        for i in 0..16 {
            assert_eq!(mem::read_u32(ptr + LIES + 4 * i), Some(2.75f32.to_bits()));
            assert_eq!(mem::read_u32(ptr + 0x1d0 + 4 * i), Some(1.25f32.to_bits()));
        }
    }

    #[test]
    fn live_fire_updates_size_and_thrust_but_rejects_recycled_notes() {
        let key = [0x1_FFFF, 0x5644_0001, 3];
        let mut bytes = [key[0], key[1], key[2], 0x1_0007u64];
        let at = bytes.as_mut_ptr() as usize;
        let note = car::Kept::new(at, key).unwrap();
        let live = Live { note, frame: 7, throttle: 1.0 };
        let mut storage = [0u128; 64];
        let ptr = storage.as_mut_ptr() as usize;
        let resolve = |handle| { assert_eq!(handle, 0x1_0007); ptr };
        let unchanged = |_, _| panic!("unchanged throttle");
        let skip = |_| panic!("must not resolve a stale handle");
        let live = live.update(8, key, 2.5, 1.0, resolve, unchanged).unwrap();
        assert_eq!(mem::read_u32(ptr + SIZE), Some(2.5f32.to_bits()));
        assert_eq!(mem::read_u32(at + 28), Some(1));
        let mut change = None;
        let live = live.update(9, key, 1.4, 0.5, resolve, |p, v| change = Some((p, v))).unwrap();
        assert_eq!(change, Some((ptr, 0.5)));
        assert!(live.update(11, key, 0., 0., skip, unchanged).is_none());
        assert!(live.update(10, [0; 3], 0., 0., skip, unchanged).is_none());
        assert!(live.update(10, key, 0., 0., |_| 0, unchanged).is_none());
        assert!(mem::write(at + 24, &0x2_0007u64.to_le_bytes()));
        assert!(live.update(10, key, 0., 0., skip, unchanged).is_none());
        assert_eq!(mem::read_u32(at + 28), Some(0));
        assert_eq!(mem::read_u32(ptr + SIZE), Some(1.4f32.to_bits()));
    }

    #[test]
    fn a_key_the_port_makes_a_stick_of_is_no_stick() {
        assert_eq!(held([0.0, 1.0], |k| k == 0x10), [0.0; 2]);
        assert_eq!(held([-1.0, -1.0], |k| k == b'A' || k == 0x11), [0.0; 2]);
        assert_eq!(held([0.3, -0.8], |_| false), [0.3, -0.8]);
        assert_eq!(held([0.3, -0.8], |k| k == b'W'), [0.3, -0.8]);
    }

    #[test]
    fn the_panels_go_by_the_switch_then_the_lamps_then_the_hour() {
        let dark = [false; 5];
        assert!(shows(Some(true), &dark, true, Some(12)) && !shows(Some(false), &[true; 5], true, Some(23)));
        assert!(shows(None, &[true, false, false, false, false], true, Some(12)) && shows(None, &[false, true, false, false, false], false, Some(12)));
        assert!(shows(None, &dark, false, Some(22)) && shows(None, &dark, false, Some(3)));
        assert!(!shows(None, &dark, true, Some(22)) && !shows(None, &[false, false, true, true, true], false, Some(12)) && !shows(None, &dark, false, None));
    }

    #[test]
    fn a_press_means_what_is_held_at_it() {
        let none = [false; 5];
        let with = |i: usize| std::array::from_fn(|k| k == i);
        assert_eq!([means(none), means(with(0)), means(with(1)), means(with(2)), means(with(3)), means(with(4))], [[0, 0], [1, 0], [-1, 0], [0, -1], [0, 1], [-1, 0]]);
        // The gas is held as ever while A or D says where it goes.
        assert_eq!(means([false, false, false, true, true]), [0, 1]);
        for i in 0..5 {
            assert_eq!(means(with(i)).map(f32::from), way(i), "a key pressed and a key held mean the same");
        }
        assert_eq!((straight([0.9, -0.3]), straight([0.2, -0.7])), ([1.0, 0.0], [0.0, -1.0]));
    }

    /// Every press is heard once, however short; what was down before counts anew
    /// only when it was let go.
    #[test]
    fn no_press_falls_between_two_pictures() {
        let mut t = Taps { since: None, ways: [true; 5] };
        let mut all = Vec::new();
        let mut now = 0.0;
        let mut look = |t: &mut Taps, down: bool, way: Option<usize>, long: f32| {
            for _ in 0..(long / 0.004).ceil() as usize {
                now += 0.004;
                t.look(down, std::array::from_fn(|i| Some(i) == way), now, |h| all.push(h));
            }
        };
        look(&mut t, false, Some(4), 0.1);
        look(&mut t, true, None, 0.012);
        look(&mut t, false, Some(0), 0.01);
        look(&mut t, true, Some(0), 0.28);
        look(&mut t, false, None, 0.1);
        look(&mut t, true, None, 0.8);
        look(&mut t, false, Some(4), 0.02);
        use Heard::*;
        assert_eq!(all, [Down, Way(0), Tap, Down, Tap, Down, Way(4)].map(|h| h), "held long is no tap");
    }

    /// On the ground a tap jumps; in the air every press of the button is a flip and
    /// never a jump, even if it is let go after the landing.
    #[test]
    fn a_press_is_a_jump_or_a_flip_and_never_both() {
        use Heard::*;
        let press = |way: Option<[f32; 2]>, button: bool| car::Press { way, button };
        let mut aired = false;
        // Two short taps within one long picture, and a direction.
        assert_eq!(answer(&[Down, Tap], false, [0.0; 2], &mut aired), (true, press(None, false)));
        assert_eq!(answer(&[Down, Tap, Down, Tap, Way(2)], false, [0.0; 2], &mut aired), (true, press(Some([0.0, -1.0]), true)));
        assert_eq!(answer(&[Down], true, [-1.0, 0.0], &mut aired), (false, press(Some([-1.0, 0.0]), true)));
        assert!(aired);
        assert_eq!(answer(&[Tap], false, [0.0; 2], &mut aired), (false, press(None, false)), "let go after the landing");
        assert_eq!(answer(&[Way(1)], false, [0.0; 2], &mut aired), (false, press(None, false)), "on the ground a key is a key");
        assert_eq!(answer(&[Way(3)], true, [0.0; 2], &mut aired), (false, press(Some([0.0, 1.0]), false)));
        assert_eq!(answer(&[Down, Tap], false, [0.0; 2], &mut aired), (true, press(None, false)), "and the next one jumps again");
    }

    #[test]
    fn a_flight_is_told_when_it_ends() {
        let mut f = Flight::NEW;
        assert!(f.step(false, 10.0, 0.0, 1.0, false, 0.05).is_none());
        for i in 0..40 {
            assert!(f.step(true, 10.0 + if i < 20 { i } else { 40 - i } as f32 * 0.5, if i < 20 { 10.0 } else { -3.0 }, 0.9, i > 30, 0.05).is_none());
        }
        let told = f.step(false, 10.0, 0.0, 0.98, false, 0.05).unwrap();
        assert!((told.time - 2.0).abs() < 0.01 && told.top - told.from == 10.0 && told.falls == 3.0 && told.up == 0.98 && (told.burn - 0.45).abs() < 0.01, "{told:?}");
        assert!(f.step(false, 10.0, 0.0, 1.0, false, 0.05).is_none());
        // A hop is not worth a line.
        (0..5).for_each(|_| assert!(f.step(true, 10.2, 1.0, 1.0, false, 0.05).is_none()));
        assert!(f.step(false, 10.0, 0.0, 1.0, false, 0.05).is_none());
    }

    /// Seen on 27 December: left, then right within one long picture, and it
    /// blinked on to the left.
    #[test]
    fn no_tap_for_the_indicators_is_lost() {
        let mut s = Signal::NEW;
        sides(vec![(0, 1000), (1, 1200)], 1300, true).into_iter().for_each(|i| s.press(i));
        assert_eq!(s.blinks([true; 2]), [false, true]);
        sides(vec![(1, 2000)], 2050, true).into_iter().for_each(|i| s.press(i));
        assert_eq!(s.blinks([true; 2]), [false; 2]);
        // In the phone, or from before the game stood still.
        assert!(sides(vec![(0, 2000)], 2050, false).is_empty() && sides(vec![(0, 2000)], 9000, true).is_empty());
        let mut since = None;
        assert!(!sided(&mut since, false, 1.0) && !sided(&mut since, true, 1.0) && !sided(&mut since, true, 1.1));
        assert!(sided(&mut since, false, 1.104) && !sided(&mut since, false, 1.108), "once");
        assert!(!sided(&mut since, true, 2.0) && !sided(&mut since, false, 2.6), "held it is the title's menu");
        // The port's own press for the key is not a second tap; a pad's is one.
        assert!(!by_pads(true, true, true, 0.0) && !by_pads(true, false, true, 0.1) && by_pads(true, false, true, 9.0));
        assert!(by_pads(false, true, false, 0.0));
    }

    #[test]
    fn a_press_in_the_phone_switches_nothing() {
        let mut held = 0.0;
        // Begun in the phone, let go when it is shut.
        assert!(!tap(&mut held, true, false, 0.02) && !tap(&mut held, true, true, 0.02) && !tap(&mut held, false, true, 0.02));
        // Begun in the game, and a menu came up.
        assert!(!tap(&mut held, true, true, 0.02) && !tap(&mut held, true, false, 0.02) && !tap(&mut held, false, true, 0.02));
        // The next one counts; one held for long does not.
        assert!(!tap(&mut held, true, true, 0.02) && tap(&mut held, false, true, 0.02) && !tap(&mut held, false, true, 0.02));
        (0..30).for_each(|_| assert!(!tap(&mut held, true, true, 0.02)));
        assert!(!tap(&mut held, false, true, 0.02));
    }

    /// Left, then right: it changes over and never blinks on both sides; the same
    /// side again ends it; held it is the title's menu; after the turn it goes out.
    #[test]
    fn the_indicators_change_over_and_go_out_after_the_turn() {
        for fps in [30.0f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let mut s = Signal::NEW;
            assert_eq!(s.blinks([true, false]), [true, false], "until it is used the title's count");
            let tap = |s: &mut Signal, i: usize, secs: f32| {
                (0..(secs * fps).round().max(1.0) as usize).for_each(|_| { s.step([i == 0, i == 1], true, 0.0, dt); });
                s.step([false; 2], true, 0.0, dt);
                s.blinks([true; 2])
            };
            assert_eq!(tap(&mut s, 0, 0.12), [true, false]);
            assert_eq!(tap(&mut s, 1, 0.12), [false, true]);
            assert_eq!(tap(&mut s, 1, 0.12), [false, false]);
            assert_eq!(tap(&mut s, 0, 0.8), [false, false]);
            assert_eq!(tap(&mut s, 0, 0.12), [true, false]);
            let go = |s: &mut Signal, rate: f32, secs: f32| (0..(secs * fps) as usize).for_each(|_| { s.step([false; 2], true, rate, dt); });
            // A bend to the other side and a small one to this do not end it.
            go(&mut s, 0.5, 2.0);
            go(&mut s, -0.3, 1.0);
            go(&mut s, 0.0, 3.0);
            assert_eq!(s.side, Some(0));
            // Round the corner it burns on until the car goes straight.
            go(&mut s, -0.9, 1.5);
            assert_eq!(s.side, Some(0));
            go(&mut s, 0.0, 0.6);
            assert_eq!((s.side, s.blinks([true; 2])), (None, [false; 2]));
        }
    }

    /// Out of the back, downwards and to the sides, wherever the car lies, and
    /// what says how it lies are three lines at right angles, the right way round.
    #[test]
    fn everything_blows_away_from_the_car() {
        // Nose up: ahead is the world's up, its up looks back.
        let axes = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
        let main = blows(MAIN[0], [0.0, -1.0, 0.0], true, [10.0, 20.0, 30.0], axes);
        assert!(main[1][..3] == [0.0, 0.0, 1.0] && (main[3][2] - 27.87).abs() < 1e-4, "fire against its second line: {main:?}");
        let gas = blows(CORNERS[0].0, CORNERS[0].1, false, [10.0, 20.0, 30.0], axes);
        assert!(gas[0][1] == 1.0 && (gas[3][0] - 9.177).abs() < 1e-4);
        let ways = MAIN.iter().map(|m| (*m, [0.0, -1.0, 0.0])).chain(CORNERS);
        for (from, way) in ways {
            // Each leaves on the side of the car it blows to.
            assert!(missile::dot(from, way) > 0.0);
            for back in [false, true] {
                let m = blows(from, way, back, [0.0; 3], axes);
                let line = |i: usize| -> V { [m[i][0], m[i][1], m[i][2]] };
                let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                assert!(missile::dot(cross(line(0), line(1)), line(2)) > 0.999 && missile::dot(line(0), line(1)).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_fires_file_is_read() {
        let usual = blasts("").unwrap();
        assert_eq!(usual.iter().map(|b| b.at).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert!(usual.iter().all(|b| b.back) && usual[2].what == "proj_trail_rocket");
        // The line that lies in his folder since 1.67.
        assert_eq!(blasts("main veh_exhaust_nitrous 2.4 back"), Some(usual.clone()));
        let own = blasts("# to try\n main veh_x 3 along\n\ncorner none\nmain veh_y\n").unwrap();
        assert_eq!(own[0], Blast { at: 0, what: "veh_x".into(), size: 3.0, back: false });
        assert_eq!(own.iter().map(|b| (b.at, b.what.as_str())).collect::<Vec<_>>(), [(0, "veh_x"), (1, "none"), (0, "veh_y"), (2, "proj_trail_rocket"), (3, "proj_trail_rocket"), (4, "veh_exhaust_nitrous")]);
        assert!(blasts("ring none").unwrap().iter().any(|b| b.at == 4 && b.what == "none"));
        for wrong in ["main", "tail veh_x", "main veh_x 0", "main veh_x 1 up", "main ../x 1", "main veh_x NaN", "main a\nmain b\nmain c\nmain d"] {
            assert!(blasts(wrong).is_none(), "{wrong}");
        }
    }

    /// The title's routines that fix a flame to the car are where they are thought
    /// to be.
    #[test]
    #[ignore = "needs the player's own game"]
    fn the_fires_routines_fit_the_build() {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        for (at, bytes) in [(FIX.0, &FIX.1[..]), (NOTE.0, &NOTE.1[..]), (CONTROL.0, &CONTROL.1[..]), (EFFECT.0, &EFFECT.1[..]), (BEGIN.0, &BEGIN.1[..]), (HANDLE_LOOKUP.0, &HANDLE_LOOKUP.1[..]), (RESOLVE.0, &RESOLVE.1[..])] {
            let mut b = vec![0; bytes.len()];
            f.seek(SeekFrom::Start(at as u64)).unwrap();
            f.read_exact(&mut b).unwrap();
            assert_eq!(b, bytes, "{at:x}");
        }
    }

    #[test]
    fn the_pace_is_told_once_after_each_burn() {
        let mut p = Pace { without: 0.0, count: 0.0, time: 0.0 };
        (0..100).for_each(|_| assert!(p.step(false, 0.02).is_none()));
        (0..30).for_each(|_| assert!(p.step(true, 0.04).is_none()));
        let (with, without) = p.step(false, 0.02).unwrap();
        assert!((with - 25.0).abs() < 0.1 && (without - 50.0).abs() < 0.1, "{with} {without}");
        assert!(p.step(false, 0.02).is_none());
        // Too short to say anything, or no time at all.
        (0..3).for_each(|_| assert!(p.step(true, 0.02).is_none()));
        assert!(p.step(false, 0.02).is_none() && p.step(false, 0.0).is_none() && p.without.is_finite());
    }
}
