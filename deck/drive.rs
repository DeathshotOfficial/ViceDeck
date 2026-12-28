// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Autopilot, the half that decides: how fast to go, when it has arrived,
//! when it is stuck. Following the game's GPS route with its cruise task
//! (`GPS_ROUTE`) and the driving styles were found by Kerosene's authors
//! (MIT, github.com/ACDevkit/Kerosene).

pub const STYLES: [&str; 3] = ["Careful", "Fast", "Rush"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub style: usize,
    /// Kilometres per hour.
    pub speed: f64,
    /// Which of KEYS switches it.
    pub key: usize,
    /// Holding the brake takes the wheel back.
    pub brake: bool,
}

/// Keys neither the game's port, the menu nor the emotes use.
pub const KEYS: [&str; 7] = ["F3", "Home", "End", "Delete", "Page Up", "Page Down", "None"];
const KEY_VKS: [u8; 7] = [0x72, 0x24, 0x23, 0x2E, 0x21, 0x22, 0];

pub fn key(i: usize) -> Option<u8> {
    KEY_VKS.get(i).copied().filter(|k| *k != 0)
}

/// What the player's keys ask of the autopilot and the garage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Autopilot(bool),
    CallCar,
}

#[derive(Default)]
pub struct Keys {
    was: [bool; 2],
    braked: f32,
}

impl Keys {
    /// `dt` seconds later; `down` says whether a key is held, `free` that the
    /// keys are the game's now, `on` whether the autopilot drives.
    pub fn look(&mut self, dt: f32, p: &Prefs, call: usize, free: bool, on: bool, down: impl Fn(u8) -> bool) -> Option<Press> {
        let now = [key(p.key), key(call)].map(|k| free && k.is_some_and(&down));
        let was = std::mem::replace(&mut self.was, now);
        // S, the brake. A touch is not enough.
        self.braked = if free && on && p.brake && down(0x53) { self.braked + dt } else { 0.0 };
        if now[0] && !was[0] {
            return Some(Press::Autopilot(!on));
        }
        if self.braked > 0.4 {
            self.braked = 0.0;
            return Some(Press::Autopilot(false));
        }
        (now[1] && !was[1]).then_some(Press::CallCar)
    }
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { style: 1, speed: 160.0, key: 0, brake: true }
    }
}

/// The cruise task then drives along the player's GPS route.
pub const GPS_ROUTE: u32 = 0x0400_0000;
/// "Keep to each road's own speed": what held the first autopilot back,
/// whatever its limit was. No style may have it.
#[cfg(test)]
const ROAD_SPEED: u32 = 0x4000;

impl Prefs {
    pub fn flags(&self) -> u32 {
        match self.style {
            // Stops at lights and stop signs (0x80, 0x100000) and behind
            // others.
            0 => 0x001C_00AB,
            // Round the traffic, through the lights.
            1 => 0x000C_0024,
            // Also over the kerb and into oncoming traffic. Never 1 with it,
            // which is to stay behind the car in front.
            _ => 0x400C_0024 | 0x0020_0300,
        }
    }

    pub fn aggression(&self) -> f32 {
        [0.0, 0.5, 1.0][self.style.min(2)]
    }

    /// Metres per second with `left` metres to go: the chosen speed, less
    /// near the end so that the car can still stop there.
    pub fn cruise(&self, left: f32) -> f32 {
        let brake = 8.0 + (10.0 * (left - ARRIVED).max(0.0)).sqrt();
        (self.speed as f32 / 3.6).min(brake)
    }
}

/// The fastest a car at `at`, facing `ahead`, can turn towards `point`, the
/// spot its driver steers for: a circle through it at a firm 1.2 g. The first
/// two degrees are steering on a straight road.
pub fn bend(at: [f32; 2], ahead: [f32; 2], point: [f32; 2]) -> f32 {
    let d = [point[0] - at[0], point[1] - at[1]];
    let far = d[0].hypot(d[1]);
    if !(2.0..150.0).contains(&far) {
        return f32::INFINITY;
    }
    let turn = (ahead[0] * d[1] - ahead[1] * d[0]).atan2(ahead[0] * d[0] + ahead[1] * d[1]).abs() - 0.035;
    if turn <= 0.0 {
        return f32::INFINITY;
    }
    (12.0 * far / (2.0 * turn.min(1.57).sin())).sqrt().max(5.0)
}

/// What the styles that do not stop still drive on a clear, straight road.
/// At a stop sign the game's driver creeps to the line at walking pace, with
/// no switch of its own against that.
const ROLL: f32 = 10.0;
/// Nearer than this to what is in front, the car cannot get past it.
const CLOSE: f32 = 5.5;

/// What is in front of the car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Metres from the bumper.
    pub gap: f32,
    /// Metres per second.
    pub speed: f32,
}

impl Room {
    pub fn close(&self) -> bool {
        self.gap < CLOSE
    }
}

impl Prefs {
    /// How fast to go where the way is free: no more than `most`, than the
    /// driver's `wish` for the road and than the corner (`bend`) allows. Where
    /// the route `ends` it may stop.
    pub fn free(&self, most: f32, wish: f32, bend: f32, ends: bool) -> f32 {
        let wish = if self.style > 0 && !ends { wish.max(ROLL) } else { wish.max(0.0) };
        most.min(wish).min(bend)
    }
}

/// How far ahead to look at `pace`: as far as braking takes, and some.
pub fn sight(pace: f32) -> f32 {
    (pace * pace / 12.0 + 15.0).min(170.0)
}

/// `free`, or slower so that the car does not run into what is in front. The
/// auto drive steers round it but never brakes for it by itself.
pub fn behind(free: f32, room: Option<Room>) -> f32 {
    let Some(r) = room else { return free };
    // By how much faster than they are it may still come closer: traffic that
    // moves is overtaken, not followed.
    let brake = r.speed + (12.0 * (r.gap - 4.0).max(0.0)).sqrt();
    // Slow enough to steer round it, never standing far behind it.
    free.min(if r.close() { brake } else { brake.max(4.0) })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nudge {
    No,
    /// The road is free and the car still crawls: push it to this speed.
    Push(f32),
    /// Something is in the way: back off and go round it.
    Around,
}

/// Notices a car that crawls where it should drive.
#[derive(Clone, Debug, Default)]
pub struct Crawl {
    /// Seconds of it.
    slow: f32,
    pushing: bool,
}

impl Crawl {
    /// `dt` seconds later, at `pace`, where it could go `free` fast.
    pub fn look(&mut self, dt: f32, pace: f32, free: f32, room: Option<Room>) -> Nudge {
        let blocked = room.is_some_and(|r| r.close());
        if self.pushing && !blocked && pace < free.min(12.0) - 1.0 {
            return Nudge::Push(pace + 6.0 * dt);
        }
        self.pushing = false;
        if pace > 4.0 || free - pace < 3.0 {
            self.slow = self.slow.min(0.0);
            return Nudge::No;
        }
        self.slow += dt;
        // Slow traffic is waited for, only what stands is gone round.
        if blocked && self.slow > 3.0 && room.is_some_and(|r| r.speed < 1.0) {
            // Time to get going again before the next.
            self.slow = -4.0;
            return Nudge::Around;
        }
        self.pushing = !blocked && self.slow > 1.0;
        Nudge::No
    }
}

/// Metres from the waypoint that count as there.
const ARRIVED: f32 = 15.0;
/// The game takes a waypoint away once it is reached: nearer than this,
/// that is an arrival.
const TAKEN: f32 = 150.0;
pub const NEAR: f32 = 80.0;
/// This much further than the closest it came: past the end of the route.
const PAST: f32 = 40.0;
/// Seconds of driving without coming `STEP` metres closer, along the route
/// and without it. Long, as a bridge can lead far round.
const LOST: [f32; 2] = [90.0, 180.0];
const STEP: f32 = 25.0;
const TRIES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Go,
    Arrived,
    /// The GPS route does not lead there: straight to the point instead.
    NoRoute,
    /// Standing still for too long: the task again, backing up first or not.
    Again { back: bool },
    Stop(&'static str),
}

/// One trip to one waypoint.
#[derive(Clone, Debug)]
pub struct Trip {
    pub to: [f32; 2],
    pub route: bool,
    closest: f32,
    mark: f32,
    astray: f32,
    still: f32,
    tries: u32,
    /// How often it went a long way round.
    long: u32,
}

impl Trip {
    pub fn new(to: [f32; 2], left: f32, route: bool) -> Trip {
        Trip { to, route, closest: left, mark: left, astray: 0.0, still: 0.0, tries: 0, long: 0 }
    }

    /// `dt` seconds later: `left` metres to go at `speed`. `waypoint` is
    /// where it is now, None once it is gone.
    pub fn step(&mut self, dt: f32, left: f32, speed: f32, waypoint: Option<[f32; 2]>, careful: bool) -> Step {
        if left < ARRIVED {
            return Step::Arrived;
        }
        if waypoint.is_none() {
            return if left < TAKEN { Step::Arrived } else { Step::Stop("the waypoint was removed") };
        }
        self.closest = self.closest.min(left);
        if left < self.mark - STEP {
            (self.mark, self.astray) = (left, 0.0);
        } else if speed >= 3.0 {
            self.astray += dt;
        }
        let past = self.closest < NEAR && left > self.closest + PAST;
        if past || self.astray >= LOST[usize::from(!self.route)] {
            if self.route && !past && self.long < 4 {
                // A road that leads far round is still the way there.
                self.long += 1;
                (self.mark, self.astray) = (left, 0.0);
                return Step::Go;
            }
            if self.route {
                *self = Trip { tries: self.tries, ..Trip::new(self.to, left, false) };
                return Step::NoRoute;
            }
            // As near as the roads go.
            return if past { Step::Arrived } else { Step::Stop("no road leads closer to the waypoint") };
        }
        if speed >= 0.5 {
            self.still = 0.0;
            if speed > 5.0 {
                self.tries = 0;
            }
            return Step::Go;
        }
        self.still += dt;
        // Careful waits at red lights.
        if self.still < if careful { 25.0 } else { 8.0 } {
            return Step::Go;
        }
        self.still = 0.0;
        self.tries += 1;
        if self.tries > TRIES {
            return Step::Stop("the car is stuck");
        }
        Step::Again { back: self.tries > 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WP: Option<[f32; 2]> = Some([0.0, 0.0]);

    #[test]
    fn no_style_keeps_to_the_roads_own_speed() {
        for style in 0..STYLES.len() {
            assert_eq!(Prefs { style, speed: 100.0, ..Prefs::default() }.flags() & (ROAD_SPEED | GPS_ROUTE), 0);
        }
        assert_ne!(0x0010_4017 & ROAD_SPEED, 0, "the first autopilot's did");
    }

    #[test]
    fn only_careful_stays_behind_others() {
        let flags = |style| Prefs { style, ..Prefs::default() }.flags();
        assert_eq!([0, 1, 2].map(|s| flags(s) & 1), [1, 0, 0]);
        assert!(flags(2) & 0x200 != 0, "Rush may use the other lane");
    }

    #[test]
    fn keys_switch_once_and_the_brake_takes_over() {
        let p = Prefs::default();
        let mut k = Keys::default();
        let f3 = |v: u8| v == 0x72;
        assert_eq!(k.look(0.05, &p, 1, true, false, f3), Some(Press::Autopilot(true)));
        assert_eq!(k.look(0.05, &p, 1, true, true, f3), None);
        assert_eq!(k.look(0.05, &p, 1, true, true, |_| false), None);
        assert_eq!(k.look(0.05, &p, 1, true, true, f3), Some(Press::Autopilot(false)));
        assert_eq!(k.look(0.05, &p, 1, true, true, |v| v == 0x24), Some(Press::CallCar));
        // Held for a moment, not touched; and nothing while the menu is open.
        let s = |v: u8| v == 0x53;
        let seen: Vec<_> = (0..12).filter_map(|_| k.look(0.05, &p, 1, true, true, s)).collect();
        assert_eq!(seen, [Press::Autopilot(false)]);
        assert!((0..40).all(|_| k.look(0.05, &p, 1, false, true, s).is_none()));
        assert!((0..40).all(|_| k.look(0.05, &p, 1, true, false, s).is_none()));
        assert!(key(6).is_none());
    }

    #[test]
    fn it_brakes_in_time_and_never_beats_the_chosen_speed() {
        let p = Prefs { style: 1, speed: 252.0, ..Prefs::default() };
        assert_eq!(p.cruise(2000.0), 70.0);
        // From any point the next one is reached with 5 m/s2 or less, give or take the last metres.
        for left in 16..600 {
            let (a, b) = (p.cruise(left as f32 + 1.0), p.cruise(left as f32));
            assert!(b <= a && b >= 8.0);
            assert!(left < 40 || (a * a - b * b) / 2.0 < 8.0, "{left}");
        }
        assert_eq!(Prefs { style: 1, speed: 36.0, ..Prefs::default() }.cruise(300.0), 10.0);
    }

    #[test]
    fn corners_are_slow_and_straights_are_not() {
        let to = |far: f32, degrees: f32| {
            let a = degrees.to_radians();
            bend([100.0, 50.0], [0.0, 1.0], [100.0 + far * a.sin(), 50.0 + far * a.cos()])
        };
        assert_eq!(to(30.0, 0.0), f32::INFINITY);
        assert_eq!(to(30.0, -1.5), f32::INFINITY);
        assert!(to(40.0, 4.0) > 60.0);
        // A street corner: some 40 to 60 km/h, the same both ways.
        assert!((11.0..17.0).contains(&to(15.0, 45.0)), "{}", to(15.0, 45.0));
        assert!((to(15.0, 45.0) - to(15.0, -45.0)).abs() < 0.01);
        assert!(to(8.0, 170.0) >= 5.0 && to(8.0, 170.0) < 9.0);
        assert_eq!(to(0.5, 90.0), f32::INFINITY);
    }

    /// Speeds the game's driver wanted at two empty stop lines, as logged.
    #[test]
    fn a_stop_sign_is_driven_through() {
        let fast = Prefs { style: 1, speed: 210.0, ..Prefs::default() };
        for wish in [24.3, 13.9, 0.5, 2.1, 8.4, 3.2, 0.9, 0.5] {
            assert!(fast.free(58.0, wish, f32::INFINITY, false) >= ROLL);
            assert_eq!(fast.free(58.0, wish, f32::INFINITY, true), wish);
            // Careful still stops, and nobody beats the corner or the limit.
            assert_eq!(Prefs { style: 0, speed: 210.0, ..Prefs::default() }.free(58.0, wish, f32::INFINITY, false), wish);
            assert!(fast.free(58.0, wish, 6.0, false) <= 6.0);
            assert!(fast.free(8.0, wish, f32::INFINITY, false) <= 8.0);
        }
    }

    #[test]
    fn it_never_runs_into_the_car_in_front() {
        for (their, from) in [(0.0f32, 40.0f32), (0.0, 28.0), (8.0, 30.0)] {
            let (mut gap, mut pace) = (sight(from), from);
            for _ in 0..1200 {
                let goal = behind(from, Some(Room { gap, speed: their }));
                // Fifteen pictures a second, brakes of 8 m/s2.
                pace = if goal < pace { (pace - 8.0 / 15.0).max(goal) } else { (pace + 4.0 / 15.0).min(goal) };
                gap += (their - pace) / 15.0;
                assert!(gap > 1.0, "{from} m/s behind {their}: {gap:.1} m");
            }
            assert!(gap < 9.0, "it stays {gap:.1} m behind");
        }
        assert_eq!(behind(30.0, None), 30.0);
        // Twelve metres behind somebody at 50 km/h there is still room to pass.
        assert!(behind(30.0, Some(Room { gap: 12.0, speed: 14.0 })) > 23.0);
    }

    #[test]
    fn a_crawl_on_a_free_road_ends() {
        // As logged: 1.35 m/s for 26 seconds where 20 were ordered.
        let (mut c, mut pace, mut pushed) = (Crawl::default(), 1.35f32, 0);
        for i in 0..60 {
            match c.look(1.0 / 15.0, pace, 20.0, None) {
                Nudge::Push(to) => {
                    assert!(i >= 14 && to > pace && to < pace + 0.5);
                    pace = to;
                    pushed += 1;
                }
                n => assert_eq!(n, Nudge::No),
            }
        }
        assert!(pushed > 10 && pace > 10.0, "{pace}");
        // Pulling away by itself, or meant to be slow: left alone.
        let mut c = Crawl::default();
        assert!((0..60).all(|i| c.look(1.0 / 15.0, i as f32 * 0.3, 20.0, None) == Nudge::No));
        assert!((0..60).all(|_| c.look(1.0 / 15.0, 1.0, 2.0, None) == Nudge::No));
    }

    #[test]
    fn behind_a_car_it_backs_off_now_and_then() {
        let mut c = Crawl::default();
        let room = Some(Room { gap: 2.0, speed: 0.0 });
        let seen: Vec<_> = (0..300).filter(|_| c.look(1.0 / 15.0, 0.0, 20.0, room) != Nudge::No).collect();
        assert_eq!(seen.len(), 3, "{seen:?}");
        // As logged: 3.3 m/s behind somebody at 3.3 m/s is no reason to.
        let (mut c, room) = (Crawl::default(), Some(Room { gap: 4.0, speed: 3.3 }));
        assert!((0..300).all(|_| c.look(1.0 / 15.0, 3.3, 10.0, room) == Nudge::No));
    }

    #[test]
    fn arriving() {
        let mut t = Trip::new([0.0; 2], 900.0, true);
        assert_eq!(t.step(0.25, 880.0, 40.0, WP, false), Step::Go);
        assert_eq!(t.clone().step(0.25, 14.0, 8.0, WP, false), Step::Arrived);
        assert_eq!(t.clone().step(0.25, 60.0, 8.0, None, false), Step::Arrived);
        assert!(matches!(t.step(0.25, 700.0, 40.0, None, false), Step::Stop(_)));
    }

    #[test]
    fn past_the_end_tries_the_point_once_then_is_there() {
        let mut t = Trip::new([0.0; 2], 60.0, true);
        assert_eq!(t.step(0.25, 50.0, 10.0, WP, false), Step::Go);
        assert_eq!(t.step(0.25, 95.0, 10.0, WP, false), Step::NoRoute);
        assert_eq!(t.step(0.25, 50.0, 10.0, WP, false), Step::Go);
        assert_eq!(t.step(0.25, 95.0, 10.0, WP, false), Step::Arrived);
    }

    #[test]
    fn a_detour_is_allowed_circling_is_not() {
        let mut t = Trip::new([0.0; 2], 1000.0, true);
        for _ in 0..350 {
            assert_eq!(t.step(0.25, 1200.0, 30.0, WP, false), Step::Go);
        }
        assert_eq!(t.step(0.25, 960.0, 30.0, WP, false), Step::Go);
        let mut seen = Vec::new();
        for _ in 0..2700 {
            match t.step(0.25, 970.0, 30.0, WP, false) {
                Step::Go => {}
                s => seen.push(s),
            }
        }
        assert_eq!(seen[0], Step::NoRoute);
        assert!(matches!(seen[1], Step::Stop(_)));
    }

    #[test]
    fn stuck_tries_again_then_gives_up() {
        let mut t = Trip::new([0.0; 2], 1000.0, true);
        let seen: Vec<Step> = (0..200).map(|_| t.step(0.25, 1000.0, 0.0, WP, false)).filter(|s| *s != Step::Go).collect();
        assert_eq!(seen[..2], [Step::Again { back: false }, Step::Again { back: true }]);
        assert!(matches!(seen[5], Step::Stop(_)));
        // A red light is no reason to back up.
        let mut t = Trip::new([0.0; 2], 1000.0, true);
        assert!((0..96).all(|_| t.step(0.25, 1000.0, 0.0, WP, true) == Step::Go));
    }
}
