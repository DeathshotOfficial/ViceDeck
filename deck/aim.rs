// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Aim assist, the half that knows no game: its settings, what the player
//! holds, and how far to turn at each look. Finding the target and reaching
//! the camera are `aim_game`'s.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use super::store;

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub on: bool,
    /// A shot counts however the weapon scatters: 0 no, 1 with the crosshair
    /// on the body, 2 always while locked on.
    pub hits: usize,
    /// The view stays where it is while the weapon kicks.
    pub steady: bool,
    /// 0 chest, 1 head.
    pub part: usize,
    /// 0 everyone, 1 only who fights you and the police.
    pub who: usize,
    /// How far from the crosshair a target is looked for, degrees.
    pub zone: f64,
    /// The furthest away a target may be, metres.
    pub range: f64,
    pub strength: f64,
    /// After a kill: 0 on to the next one, 1 not until aim is pressed again.
    pub next: usize,
    /// Of those within reach: 0 the one by the crosshair, 1 the nearest to the
    /// player, 2 the furthest away.
    pub pick: usize,
}

/// Whoever flies is picked from this many times as far as others: from the
/// ground they are never near.
pub const FLYING: f32 = 5.0;
/// This close to the crosshair, a pilot goes before anybody on the ground.
const MEANT: f32 = 3.0;

impl Prefs {
    /// The furthest away a target may be.
    pub fn reach(&self, flies: bool) -> f32 {
        self.range as f32 * if flies { FLYING } else { 1.0 }
    }

    /// `score` for somebody in the air: whoever points at the sky means them,
    /// not the ones who stand nearer below it.
    pub fn score_flying(&self, off: f32, far: f32, danger: bool) -> f32 {
        if off < MEANT { off - 500.0 } else { self.score(off, far, danger) }
    }

    /// The lowest is picked: somebody whose body is `off` degrees beside the
    /// crosshair (0 when it is on them) and `far` metres away. Whoever is a
    /// danger goes first, but never before the one pointed at.
    pub fn score(&self, off: f32, far: f32, danger: bool) -> f32 {
        let score = match self.pick {
            1 => far + off * 0.2,
            2 => (self.range as f32 - far).max(0.0) + off * 0.2,
            // Two in a row under the crosshair: the one in front.
            _ if off <= 0.0 => return far - 1000.0,
            _ => off + far * 0.02,
        };
        if danger { score * 0.6 } else { score }
    }
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { on: false, hits: 1, steady: true, part: 0, who: 0, zone: 14.0, range: 100.0, strength: 100.0, next: 0, pick: 0 }
    }
}

/// GameInput's bits of the two shoulder buttons.
const LB: u32 = 0x0400;
const RB: u32 = 0x0800;

/// What the pad's reader saw last: LB, the left trigger, the right stick.
static BUTTONS: AtomicU32 = AtomicU32::new(0);
static TRIGGER: AtomicU32 = AtomicU32::new(0);
static STICK: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// The game reads its pad: `buttons`, then `axes` (triggers, left stick,
/// right stick). Called for every reading, so it stays a few stores.
pub fn pad(buttons: u32, axes: &[f32; 6]) {
    BUTTONS.store(buttons, Ordering::Relaxed);
    TRIGGER.store(axes[0].to_bits(), Ordering::Relaxed);
    for (a, v) in STICK.iter().zip([axes[4], axes[5]]) {
        a.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// The player drives the car with boosters: set by `car_game.rs`.
pub static BOOSTERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static GAS: AtomicU32 = AtomicU32::new(0);
static BOOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const LS: u32 = 0x1000;
/// The left stick, right and up, for the car's boosters in the air.
static LEFT: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// How the left stick is pushed, right and up, -1 to 1.
pub fn left() -> [f32; 2] {
    [get(&LEFT[0]), get(&LEFT[1])]
}

/// How far the gas is pressed on the pad, 0 to 1.
pub fn gas() -> f32 {
    get(&GAS)
}

/// The left stick pressed in is the button of that car's boosters: a tap jumps,
/// held with the gas it boosts, as the title's own nitrous does. The title
/// would sound the horn for it: in that car it does not get that press. `axes`
/// as for [`pad`]. Returns the buttons the title is to have.
///
/// The port presses that button for the horn's key too: from the keyboard it
/// stays the horn, or somebody who honks would jump.
pub fn boost(buttons: u32, axes: &[f32; 6]) -> u32 {
    take(buttons, axes, crate::poll::any_key)
}

fn take(buttons: u32, axes: &[f32; 6], keyed: impl FnOnce() -> bool) -> u32 {
    let ours = BOOSTERS.load(Ordering::Relaxed) && crate::trainer_enabled() && buttons & LS != 0 && !keyed();
    GAS.store(axes[1].to_bits(), Ordering::Relaxed);
    BOOST.store(ours && buttons & LS != 0, Ordering::Relaxed);
    for (a, v) in LEFT.iter().zip([axes[2], axes[3]]) {
        a.store(v.to_bits(), Ordering::Relaxed);
    }
    if ours { buttons & !LS } else { buttons }
}

/// Whether the boosters are asked for on the pad.
pub fn boosts() -> bool {
    BOOST.load(Ordering::Relaxed)
}

/// Whether one of these buttons is down on the pad, by GameInput's bits.
pub fn pressed(bits: u32) -> bool {
    BUTTONS.load(Ordering::Relaxed) & bits != 0
}

/// The mouse's own turning as the camera took it, radians a second.
static MOUSE: AtomicU32 = AtomicU32::new(0);

/// How much of the assist is left while the player turns the view: theirs
/// always wins. `mouse` is how fast the mouse turns it, `along` whether they
/// turn it the way the target moves (1) or away from it (-1): somebody who
/// follows the target is not letting go of it.
pub fn leave(mouse: f32, along: f32) -> f32 {
    MOUSE.store(mouse.to_bits(), Ordering::Relaxed);
    let own = get(&STICK[0]).hypot(get(&STICK[1]));
    let left = if own > 0.2 { 1.0 - (own - 0.2) * 1.8 } else { 1.0 - (mouse - 0.5).max(0.0) * 0.7 }.clamp(0.0, 1.0);
    if along > 0.6 && left > 0.0 { 1.0 } else { left }
}

/// Whether two turns go the same way: 1 the same, -1 the opposite, 0 when
/// either is next to nothing.
pub fn along(a: [f32; 2], b: [f32; 2]) -> f32 {
    let long = a[0].hypot(a[1]) * b[0].hypot(b[1]);
    if long < 1e-6 { 0.0 } else { (a[0] * b[0] + a[1] * b[1]) / long }
}

/// How fast somebody moves, from where they are at each picture.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    last: Option<([f32; 3], u32)>,
    v: Option<[f32; 3]>,
}

impl Motion {
    pub const NEW: Motion = Motion { last: None, v: None };

    /// They are at `at` when the game's clock says `clock` (milliseconds).
    /// Metres per second.
    pub fn see(&mut self, at: [f32; 3], clock: u32) -> [f32; 3] {
        let was = self.last;
        if was.is_some_and(|(_, c)| c == clock) {
            return self.v.unwrap_or_default();
        }
        self.last = Some((at, clock));
        let Some((from, before)) = was else { return [0.0; 3] };
        let dt = clock.wrapping_sub(before) as f32 / 1000.0;
        let now: [f32; 3] = std::array::from_fn(|i| (at[i] - from[i]) / dt);
        // Put somewhere else, or not looked at for a while.
        if dt > 0.3 || now.iter().any(|c| c.abs() > 400.0) {
            self.v = None;
            return [0.0; 3];
        }
        let share = 1.0 - (-dt / 0.06).exp();
        let v = self.v.map_or(now, |v| std::array::from_fn(|i| v[i] + (now[i] - v[i]) * share));
        self.v = Some(v);
        v
    }
}

/// How long until a shot aimed now meets somebody `off` away from the player
/// who moves at `v`, seconds: `bullet` metres per second to where they are by
/// then. The game moves bullets picture by picture, `dt` seconds each, and the
/// first stretch at once: a shot leaves in the picture it was aimed in and
/// goes where the crosshair is. Measured: with no lead the bullets passed
/// within 0.1 m of drivers going by, with one picture's lead 0.4 to 0.7 m
/// ahead of them, with two 1.1 m.
pub fn ahead(off: [f32; 3], v: [f32; 3], dt: f32, bullet: Option<f32>) -> f32 {
    let Some(bullet) = bullet else { return 0.0 };
    let there = |n: usize| {
        let p: [f32; 3] = std::array::from_fn(|i| off[i] + v[i] * n as f32 * dt);
        p.iter().map(|c| c * c).sum::<f32>().sqrt() <= (n + 1) as f32 * bullet * dt
    };
    // Nobody is aimed at whom a bullet takes longer than this to reach: a
    // pilot far off is the longest.
    let most = (2.5 / dt) as usize;
    (0..most).find(|n| there(*n)).unwrap_or(most) as f32 * dt
}

/// How the player is aiming now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Pad,
    Mouse,
}

/// What the player does that aims a weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub hand: Hand,
    /// It was done in a vehicle.
    pub driving: bool,
}

/// On foot the left trigger aims, or the right mouse button. In a vehicle the
/// triggers are the brake and the accelerator and never count: there it is
/// either shoulder button, the right one being what shoots, or having `fired`
/// a moment ago, whatever button that was. The left trigger only keeps a hold
/// that is there already (`locked`): it aims there too, but never begins.
pub fn aiming(driving: bool, right_button: bool, fired: bool, locked: bool) -> Option<Held> {
    let trigger = get(&TRIGGER) > 0.3;
    let shoulder = BUTTONS.load(Ordering::Relaxed) & (LB | RB) != 0;
    if right_button {
        Some(Held { hand: Hand::Mouse, driving })
    } else if driving {
        (shoulder || fired || (locked && trigger)).then_some(Held { hand: Hand::Pad, driving: true })
    } else {
        trigger.then_some(Held { hand: Hand::Pad, driving: false })
    }
}

/// The player pushes the stick far, or throws the mouse: another target is
/// wanted.
pub fn flicked(hand: Hand) -> bool {
    match hand {
        Hand::Pad => get(&STICK[0]).hypot(get(&STICK[1])) > 0.75,
        Hand::Mouse => get(&MOUSE) > 2.0,
    }
}

/// How much of the way one look goes at `strength`: all of it at full.
pub fn share(strength: f32, dt: f32) -> f32 {
    let calm = 0.24 * (1.0 - strength.clamp(0.0, 1.0));
    if calm < 0.001 { 1.0 } else { 1.0 - (-dt.clamp(0.002, 0.12) / calm).exp() }
}

/// Whether turning does what it should. Each look must find the view where the
/// last turn left it; when it keeps not being there, the assist turns less and
/// less instead of swinging the view round. Where the target went says nothing
/// about that: judging by it let go of everybody who ran or drove.
#[derive(Clone, Copy, Debug)]
pub struct Trust {
    /// How much of a turn is made, 1 for all.
    share: f32,
    /// Where the last turn should have left the view, and how long it was.
    left: Option<([f32; 2], f32)>,
    bad: u8,
}

impl Trust {
    pub const NEW: Trust = Trust { share: 1.0, left: None, bad: 0 };

    pub fn now(&self) -> f32 {
        self.share
    }

    /// The view is at `view` now: how much of the way to turn.
    pub fn look(&mut self, view: [f32; 2]) -> f32 {
        if let Some((left, turned)) = self.left.take() {
            let astray = wrap(view[0] - left[0]).hypot(view[1] - left[1]);
            // A degree or so for views that sway.
            if astray > 0.02 + turned * 0.4 {
                self.bad += 1;
                if self.bad >= 2 {
                    self.bad = 0;
                    self.share = (self.share * 0.5).max(0.06);
                }
            } else {
                self.bad = 0;
                self.share = (self.share * 1.015).min(1.0);
            }
        }
        self.share
    }

    pub fn sent(&mut self, view: [f32; 2], turn: [f32; 2]) {
        self.left = Some(([view[0] + turn[0], view[1] + turn[1]], turn[0].hypot(turn[1])));
    }
}

/// An angle brought back between half a turn left and half a turn right.
pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// Which way (`heading`, `pitch`) points, as the game counts them: heading
/// from north, growing to the left.
fn axes(v: [f32; 2]) -> [[f32; 3]; 3] {
    let ((sh, ch), (sp, cp)) = (v[0].sin_cos(), v[1].sin_cos());
    [[ch, sh, 0.0], [-sh * cp, ch * cp, sp], [sh * sp, -ch * sp, cp]]
}

/// The camera hangs on an arm behind the shoulder and swings round the
/// player as it turns: this much right, ahead and up of the pivot.
pub fn arm(camera: [f32; 3], pivot: [f32; 3], view: [f32; 2]) -> [f32; 3] {
    let d = [camera[0] - pivot[0], camera[1] - pivot[1], camera[2] - pivot[2]];
    axes(view).map(|a| a[0] * d[0] + a[1] * d[1] + a[2] * d[2])
}

/// The view (heading, pitch) that has `target` in its very middle, with the
/// camera on that arm: found from `view` in a few rounds, since turning moves
/// the camera too.
pub fn view_onto(target: [f32; 3], pivot: [f32; 3], arm: [f32; 3], view: [f32; 2]) -> [f32; 2] {
    let mut v = view;
    for _ in 0..6 {
        let a = axes(v);
        let d: [f32; 3] =
            std::array::from_fn(|i| target[i] - pivot[i] - (a[0][i] * arm[0] + a[1][i] * arm[1] + a[2][i] * arm[2]));
        let flat = d[0].hypot(d[1]);
        if flat < 0.05 {
            break;
        }
        v = [(-d[0]).atan2(d[1]), d[2].atan2(flat)];
    }
    v
}

/// How far the line from `eye` along `ahead` passes from the body whose
/// middle line runs from `a` to `b`, metres.
pub fn miss(eye: [f32; 3], ahead: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let dot = |x: [f32; 3], y: [f32; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let mut best = f32::INFINITY;
    // A body is short: a place every few centimetres along it does.
    for i in 0..=32 {
        let k = i as f32 / 32.0;
        let p: [f32; 3] = std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k - eye[n]);
        let far = dot(p, ahead);
        if far > 0.0 {
            best = best.min((dot(p, p) - far * far).max(0.0).sqrt());
        }
    }
    best
}

pub fn prefs() -> Prefs {
    store::get().aim
}

/// How far to turn at each look at the target, in radians, right and up. The
/// camera takes it exactly; what is not known is whether the picture it is
/// judged by shows the last turn already.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    /// Sent, and not seen in the picture yet.
    under_way: [f32; 2],
    /// For how many looks none of it has shown.
    unseen: [u8; 2],
    off: Option<[f32; 2]>,
    /// How fast the target moves across the view.
    drift: [f32; 2],
}

impl Turn {
    pub const NONE: Turn = Turn { under_way: [0.0; 2], unseen: [0; 2], off: None, drift: [0.0; 2] };

    pub fn next_target(&mut self) {
        (self.off, self.drift) = (None, [0.0; 2]);
    }

    /// `off`: how far the target is from the middle; `turned`: how far the
    /// camera came since the last look, `dt` seconds ago; `by` the player's
    /// own hand among it.
    pub fn step(&mut self, off: [f32; 2], turned: [f32; 2], dt: f32, strength: f32) -> [f32; 2] {
        let dt = dt.clamp(0.002, 0.12);
        let calm = 0.24 - 0.225 * strength.clamp(0.0, 1.0);
        let share = (1.0 - (-dt / calm).exp()).min(0.85);
        std::array::from_fn(|i| {
            // What has shown is not under way any more; what never shows (a
            // camera that would not go there) is forgotten.
            let sent = self.under_way[i];
            let shown = if turned[i] * sent > 0.0 { turned[i].abs().min(sent.abs()) * sent.signum() } else { 0.0 };
            self.unseen[i] = if shown != 0.0 || sent.abs() < 1e-4 { 0 } else { self.unseen[i] + 1 };
            let left = if self.unseen[i] > 4 {
                self.unseen[i] = 0;
                0.0
            } else {
                sent - shown
            };
            if let Some(was) = self.off {
                let moved = ((off[i] - was[i] + turned[i]) / dt).clamp(-3.0, 3.0);
                self.drift[i] += (moved - self.drift[i]) * 0.4;
            }
            let turn = (off[i] - left) * share + self.drift[i] * dt;
            self.under_way[i] = left + turn;
            if i == 1 {
                self.off = Some(off);
            }
            turn
        })
    }
}

/// Why the camera cannot be turned in this version of the game, if so.
static TROUBLE: Mutex<Option<&'static str>> = Mutex::new(None);

pub fn set_trouble(why: Option<&'static str>) {
    *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = why;
}

pub fn trouble() -> Option<&'static str> {
    *TROUBLE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A line for the log at most every other second.
pub fn say_now() -> bool {
    static AT: Mutex<Option<Instant>> = Mutex::new(None);
    let mut at = AT.lock().unwrap_or_else(|e| e.into_inner());
    let due = at.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
    if due {
        *at = Some(Instant::now());
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The horn stays the horn in every other car, on foot and without gas.
    #[test]
    fn only_gas_and_the_stick_in_that_car_boost() {
        let gas = |g: f32| [0.0, g, 0.0, 0.0, 0.0, 0.0];
        let boost = |b: u32, a: &[f32; 6]| take(b, a, || false);
        assert_eq!((boost(LS | LB, &gas(1.0)), boosts()), (LS | LB, false));
        BOOSTERS.store(true, Ordering::Relaxed);
        assert_eq!((boost(LS | LB, &gas(1.0)), boosts()), (LB, true));
        assert_eq!((boost(LS, &gas(0.0)), boosts()), (0, true));
        assert_eq!((boost(LB, &gas(1.0)), boosts()), (LB, false));
        // The horn's key.
        assert_eq!((take(LS, &gas(1.0), || true), boosts()), (LS, false));
        BOOSTERS.store(false, Ordering::Relaxed);
        assert_eq!((boost(LS, &gas(1.0)), boosts()), (LS, false));
    }

    /// Turns towards someone `drift` radians a second fast, the picture `late`
    /// frames behind the camera. The worst it is off after `secs`, degrees.
    fn chase(fps: f32, late: usize, drift: f32, strength: f32, secs: f32) -> f32 {
        let dt = 1.0 / fps;
        let (mut cam, mut target, mut t) = (0.0f32, 0.45f32, Turn::default());
        let mut seen = vec![0.0f32; late + 1];
        let (mut last, mut worst) = (0.0, 0.0f32);
        let n = (secs * fps) as usize;
        for i in 0..n {
            target += drift * dt;
            let shows = seen[0];
            cam += t.step([target - shows, 0.0], [shows - last, 0.0], dt, strength)[0];
            last = shows;
            seen.remove(0);
            seen.push(cam);
            if i > n / 2 {
                worst = worst.max((target - cam).abs());
            }
        }
        worst.to_degrees()
    }

    #[test]
    fn it_lands_on_the_target_and_stays() {
        for fps in [18.0, 30.0, 60.0, 144.0] {
            for late in [0, 1, 2] {
                for strength in [0.4, 0.7, 1.0] {
                    let off = chase(fps, late, 0.0, strength, 2.4);
                    assert!(off < 0.3, "{fps} fps, {late} late, {strength}: {off:.2} degrees off");
                }
            }
        }
    }

    #[test]
    fn it_stays_with_someone_running_past() {
        for fps in [19.0, 60.0] {
            for late in [0, 1] {
                let off = chase(fps, late, 0.4, 1.0, 3.0);
                assert!(off < 2.0, "{fps} fps, {late} late: {off:.2} degrees behind");
            }
        }
    }

    /// A camera at its limit (looking straight up) takes nothing: the assist
    /// must not save it all up and swing away once it is free.
    #[test]
    fn a_camera_that_will_not_move_is_not_pushed_ever_harder() {
        let mut t = Turn::NONE;
        for _ in 0..200 {
            let turn = t.step([0.3, 0.3], [0.0; 2], 0.03, 1.0);
            assert!(turn.iter().all(|v| v.abs() < 0.32), "{turn:?}");
            assert!(t.under_way.iter().all(|v| v.abs() < 1.4), "{t:?}");
        }
    }

    /// The camera on its arm (as measured in the game: half a metre right,
    /// 1.4 m back) turns onto a head in a single look, wherever it is.
    #[test]
    fn one_look_is_enough() {
        let pivot = [100.0, 50.0, 18.0];
        let arm_was = [0.49, -1.38, 0.0];
        for (dx, dy, dz) in [(20.0, 3.0, 0.6), (-8.0, 15.0, -2.0), (0.5, 4.0, 0.2), (-30.0, -90.0, 6.0), (2.0, 1.5, 0.1)] {
            let head = [pivot[0] + dx, pivot[1] + dy, pivot[2] + dz];
            for from in [[0.3f32, -0.1f32], [-2.6, 0.2], [3.1, 0.0]] {
                let v = view_onto(head, pivot, arm_was, from);
                let a = axes(v);
                let eye: [f32; 3] =
                    std::array::from_fn(|i| pivot[i] + a[0][i] * arm_was[0] + a[1][i] * arm_was[1] + a[2][i] * arm_was[2]);
                let off = miss(eye, a[1], head, head);
                assert!(off < 0.02, "{off} m beside the head at {dx} {dy} {dz} from {from:?}");
                let back = arm(eye, pivot, v);
                assert!((0..3).all(|i| (back[i] - arm_was[i]).abs() < 1e-3), "{back:?}");
            }
        }
    }

    #[test]
    fn full_strength_goes_all_the_way_at_any_frame_rate() {
        for dt in [0.004, 0.016, 0.07] {
            assert_eq!(share(1.0, dt), 1.0);
            assert!(share(0.7, dt) < 0.7 && share(0.1, dt) > 0.01);
        }
    }

    #[test]
    fn only_a_line_through_the_body_touches_it() {
        let (feet, head) = ([20.0, 0.0, -0.9], [20.0, 0.0, 0.7]);
        let along = |x: f32, y: f32| {
            let l = (1.0 + x * x + y * y).sqrt();
            [1.0 / l, x / l, y / l]
        };
        assert!(miss([0.0; 3], along(0.0, 0.0), feet, head) < 0.06);
        assert!(miss([0.0; 3], along(0.0, 0.03), feet, head) < 0.06);
        // A degree and a half beside: half a metre at twenty.
        assert!(miss([0.0; 3], along(0.026, 0.0), feet, head) > 0.45);
        // Over the head, and behind the player.
        assert!(miss([0.0; 3], along(0.0, 0.06), feet, head) > 0.4);
        assert_eq!(miss([0.0; 3], [-1.0, 0.0, 0.0], feet, head), f32::INFINITY);
    }

    /// Turns onto someone 25 degrees aside with a camera whose place is known
    /// `late` looks late. Returns how far off it is at the end, and the most
    /// it ever swung past, degrees.
    fn swing(late: usize, strength: f32, wander: f32) -> (f32, f32) {
        let (dt, target) = (0.066, [0.44f32, -0.1f32]);
        let mut past = vec![[0.0f32; 2]; late + 1];
        let (mut t, mut worst, mut end) = (Trust::NEW, 0.0f32, 0.0f32);
        for i in 0..150 {
            let aim = [target[0] + wander * i as f32 * dt, target[1]];
            let seen = past[0];
            let off = [aim[0] - seen[0], aim[1] - seen[1]];
            let k = share(strength, dt) * t.look(seen);
            let turn = off.map(|o| o * k);
            t.sent(seen, turn);
            let is = *past.last().unwrap();
            past.remove(0);
            past.push([is[0] + turn[0], is[1] + turn[1]]);
            let now = *past.last().unwrap();
            worst = worst.max(now[0] - aim[0]);
            end = (now[0] - aim[0]).hypot(now[1] - aim[1]);
        }
        (end.to_degrees(), worst.to_degrees())
    }

    #[test]
    fn the_view_never_goes_round_and_round() {
        for strength in [0.4, 0.8, 1.0] {
            // As the camera is: there in a moment, and never past.
            let (end, past) = swing(0, strength, 0.0);
            assert!(end < 0.01 && past < 0.01, "{strength}: {end:.2} off, {past:.2} past");
            // Told of its place too late, as in version 1.4: it must calm down.
            for late in [1, 2, 3] {
                let (end, past) = swing(late, strength, 0.0);
                assert!(end < 1.5 && past < 60.0, "{late} late, {strength}: {end:.2} off, {past:.2} past");
            }
        }
        // Neither somebody running past costs trust, nor a car close by.
        for wander in [0.3, 1.0, 2.5] {
            let (end, _) = swing(0, 1.0, wander);
            assert!(end < 0.1, "{wander} rad/s: {end:.2}");
        }
    }

    /// Shoots at somebody going past at `v`, nearest at `far` metres. The
    /// share of shots that meet them in the body.
    fn shoot(v: [f32; 3], far: f32, bullet: f32, dt_ms: u32) -> f32 {
        let dt = dt_ms as f32 / 1000.0;
        let at = |i: usize| {
            let t = (i as f32 - 60.0) * dt;
            [far + v[0] * t, v[1] * t, 1.0 + v[2] * t]
        };
        let long = |p: [f32; 3]| p[0].hypot(p[1]).hypot(p[2]);
        let (mut m, mut met) = (Motion::NEW, 0);
        for i in 0..120 {
            let p = at(i);
            let v = m.see(p, 5000 + i as u32 * dt_ms);
            let lead = ahead(p, v, dt, Some(bullet));
            let aimed: [f32; 3] = std::array::from_fn(|n| p[n] + v[n] * lead);
            // The game: the bullet goes as far as one picture takes it at once.
            let mut k = i;
            while (k - i + 1) as f32 * bullet * dt < long(aimed) {
                k += 1;
            }
            let there = at(k);
            met += usize::from(long(std::array::from_fn(|n| aimed[n] - there[n])) < 0.2);
        }
        met as f32 / 120.0
    }

    #[test]
    fn shots_meet_people_who_run_and_drive() {
        for dt in [66, 33, 16] {
            // Running past, a car across, a car coming closer, a helicopter.
            for v in [[0.0, 6.0, 0.0], [0.0, 25.0, 0.0], [-20.0, 8.0, 0.0], [5.0, 30.0, 6.0]] {
                for (far, bullet) in [(12.0, 700.0), (30.0, 2000.0), (40.0, 350.0), (150.0, 700.0), (150.0, 900.0)] {
                    // Not all: now and then somebody crosses the spot
                    // between two pictures of the bullet's.
                    let met = shoot(v, far, bullet, dt);
                    assert!(met > 0.85, "{dt} ms, {v:?}, {far} m at {bullet} m/s: {met:.2}");
                }
            }
        }
        // What arrives in the picture it was fired in is never led.
        assert_eq!(ahead([30.0, 0.0, 0.0], [0.0, 25.0, 0.0], 0.066, Some(2000.0)), 0.0);
    }

    #[test]
    fn who_is_picked() {
        // Beside the crosshair and close, on it and half way, off it and far.
        let people = [(8.0, 12.0), (0.5, 40.0), (5.0, 90.0)];
        let first = |pick: usize| {
            let p = Prefs { pick, ..Prefs::default() };
            let score = |i: &usize| p.score(people[*i].0, people[*i].1, false);
            (0..3).min_by(|a, b| score(a).total_cmp(&score(b))).unwrap()
        };
        assert_eq!([first(0), first(1), first(2)], [1, 0, 2]);
        assert!(Prefs::default().score(3.0, 40.0, true) < Prefs::default().score(2.0, 40.0, false));
        // Whoever is pointed at wins over a danger beside them, and over the
        // one who stands behind them.
        let p = Prefs::default();
        assert!(p.score(0.0, 80.0, false) < p.score(0.3, 5.0, true));
        assert!(p.score(0.0, 10.0, false) < p.score(0.0, 25.0, true));
    }

    #[test]
    fn pilots_are_reached() {
        let p = Prefs { pick: 1, range: 300.0, ..Prefs::default() };
        assert_eq!((p.reach(false), p.reach(true)), (300.0, 1500.0));
        // Near the crosshair before somebody close by; else like anybody.
        assert!(p.score_flying(2.0, 1200.0, false) < p.score(3.0, 20.0, true));
        assert!(p.score_flying(9.0, 1200.0, false) > p.score(3.0, 20.0, false));
        // The one pointed at stays first, where the crosshair decides.
        let p = Prefs { pick: 0, ..p };
        assert!(p.score(0.0, 20.0, false) < p.score_flying(2.0, 1200.0, false));
        // An airliner and a jet, led all the way.
        for dt in [66, 33, 16] {
            for (v, far) in [([0.0, 90.0, 0.0], 900.0), ([0.0, 200.0, 0.0], 600.0), ([30.0, 60.0, 5.0], 1200.0)] {
                let met = shoot(v, far, 900.0, dt);
                assert!(met > 0.8, "{dt} ms, {v:?} at {far} m: {met:.2}");
            }
        }
    }

    #[test]
    fn motion_is_not_fooled() {
        let mut m = Motion::NEW;
        assert_eq!(m.see([0.0; 3], 100), [0.0; 3]);
        assert!((m.see([0.4, 0.0, 0.0], 166)[0] - 6.06).abs() < 0.01);
        // The same picture asked twice, then put somewhere else.
        assert!((m.see([0.9, 0.0, 0.0], 166)[0] - 6.06).abs() < 0.01);
        assert_eq!(m.see([500.0, 0.0, 0.0], 232), [0.0; 3]);
        assert_eq!(m.see([500.0, 0.0, 0.0], 9000), [0.0; 3]);
    }

    /// One test for all that touches the pad: they run side by side.
    #[test]
    fn the_brake_never_aims_and_following_by_hand_keeps_the_assist() {
        let press = |buttons: u32, trigger: f32| pad(buttons, &[trigger, 0.0, 0.0, 0.0, 0.0, 0.0]);
        press(0, 1.0);
        assert_eq!(aiming(true, false, false, false), None);
        // But it keeps somebody the shoulder button has locked on.
        assert_eq!(aiming(true, false, false, true), Some(Held { hand: Hand::Pad, driving: true }));
        // On foot the same trigger aims, if a weapon is raised.
        assert_eq!(aiming(false, false, false, false), Some(Held { hand: Hand::Pad, driving: false }));
        for shoulder in [LB, RB] {
            press(shoulder, 0.0);
            assert_eq!(aiming(true, false, false, false), Some(Held { hand: Hand::Pad, driving: true }));
            assert_eq!(aiming(false, false, false, false), None);
        }
        press(0, 0.0);
        assert_eq!(aiming(true, false, true, false), Some(Held { hand: Hand::Pad, driving: true }));
        assert_eq!(aiming(true, true, false, false), Some(Held { hand: Hand::Mouse, driving: true }));
        let stick = |x: f32| pad(0, &[1.0, 0.0, 0.0, 0.0, x, 0.0]);
        stick(0.5);
        assert!(leave(0.0, 0.0) < 0.5 && leave(0.0, -1.0) < 0.5);
        assert_eq!(leave(0.0, 1.0), 1.0);
        // All the way over is asking for somebody else, whichever way.
        stick(1.0);
        assert_eq!(leave(0.0, 1.0), 0.0);
        stick(0.0);
        assert!(along([0.1, 0.0], [0.2, 0.01]) > 0.9 && along([0.1, 0.0], [-0.2, 0.0]) < -0.9);
        assert_eq!(along([0.0; 2], [0.2, 0.0]), 0.0);
    }

    #[test]
    fn angles_come_back_round() {
        assert!((wrap(6.2) - (6.2 - std::f32::consts::TAU)).abs() < 1e-5);
        assert!((wrap(-3.5) - (std::f32::consts::TAU - 3.5)).abs() < 1e-5);
        assert_eq!(wrap(0.0), 0.0);
    }
}
