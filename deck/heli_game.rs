// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The Apache's gun, its rockets and its quicker tail rotor, the half inside
//! the game. The gun looks where the player looks, as the real one follows
//! the pilot's helmet; the rockets go where the nose points.

use super::*;
use crate::deck::gun::{self, Ripple, Shell, Turner, Wounds};
use crate::deck::sound::{self, Sound};
use std::time::Instant;

/// The controller's buttons that turn the nose left and right: Square and
/// Circle, X and B.
const NOSE: [u32; 2] = [0x10, 0x08];
/// The left stick's click: the title's own button for a jet's gear.
const WHEELS: u32 = 0x1000;
/// How far from the middle, to the front and back, its two pushes act.
const ENDS: f32 = 4.5;

struct Heli {
    gun: Ripple,
    pods: Ripple,
    shells: Vec<Shell>,
    turner: Turner,
    /// Shells and rockets so far.
    shots: u32,
    rockets: u32,
    /// Where the gun would hit now, whether it can point there, and where the
    /// rockets go.
    aim: Option<(V, missile::Gun)>,
    /// Who the player means: their numbers, where they were hit last, and for
    /// how many pictures more that holds.
    on: Option<([u64; 2], V, u32)>,
    looks: u32,
    wounds: Wounds,
    nose: Option<V>,
    seen: Option<Instant>,
    /// The keys that turn the nose left and right, looked up now and then.
    keys: (Option<Instant>, [Vec<u8>; 3]),
    /// The gear key is down.
    geared: bool,
    /// Whose seat it was when it was not the player's: told once.
    denied: Option<u64>,
    /// Since when it is wanted to turn and does not, and whether that is told.
    stuck: (f32, bool),
    air: bool,
    pilot: bool,
    told: Option<Instant>,
    /// The fastest it turned in this flight, by key and leaning, radians a
    /// second.
    most: [f32; 2],
}

static HELI: Mutex<Heli> = Mutex::new(Heli {
    gun: Ripple::NEW,
    pods: Ripple::NEW,
    shells: Vec::new(),
    turner: Turner::NEW,
    shots: 0,
    rockets: 0,
    aim: None,
    on: None,
    looks: 0,
    wounds: Wounds::NEW,
    nose: None,
    seen: None,
    keys: (None, [Vec::new(), Vec::new(), Vec::new()]),
    geared: false,
    denied: None,
    stuck: (0.0, false),
    air: false,
    pilot: false,
    told: None,
    most: [0.0; 2],
});

/// The fastest the helicopter flown last turned, by key and leaning; it is
/// forgotten with that.
pub(super) fn most() -> [f32; 2] {
    std::mem::take(&mut HELI.lock().unwrap_or_else(|e| e.into_inner()).most)
}

fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}

fn far(a: V, d: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + d[i] * k)
}

/// The streaks, and the two marks on the picture: the gun's and the nose's.
pub(super) fn marks(spot: &dyn Fn(V) -> Option<missile::Spot>, into: &mut Marks) -> bool {
    let Ok(h) = HELI.try_lock() else { return false };
    if h.seen.is_none_or(|t| t.elapsed().as_secs_f32() > 0.4) {
        return false;
    }
    into.streaks = h.shells.iter().filter_map(Shell::streak).filter_map(|(a, b)| Some((spot(a)?, spot(b)?))).collect();
    into.gun = h.aim.and_then(|(at, there)| Some((spot(at)?, there)));
    into.nose = h.nose.and_then(spot);
    !into.streaks.is_empty() || into.gun.is_some() || into.nose.is_some()
}

impl Game {
    /// # Safety
    /// On a script thread, once a frame, after the missiles'.
    pub(super) unsafe fn heli_tick(&self, s: &mut State, base: usize, dt: f32, frame: u64) {
        let mut h = HELI.lock().unwrap_or_else(|e| e.into_inner());
        let h = &mut *h;
        // What is on its way arrives, whoever sits where.
        let mut there: Vec<(V, [u64; 2])> = Vec::new();
        h.wounds.go(dt);
        h.shells.retain_mut(|x| {
            let done = x.fly(dt);
            there.extend(x.hits.filter(|_| done).map(|at| (at, x.who)));
            !done
        });
        for (at, who) in there {
            // SAFETY (this block): forwarded from this function's contract;
            // whoever is gone meanwhile the title does not find.
            unsafe {
                self.goes_off(at, 2, 1.0, 0.15);
                if who[0] != 0 && self.aim_yes(IS_ENTITY_A_VEHICLE, &who) && !self.aim_yes(IS_ENTITY_DEAD, &who) && h.wounds.hit(who) {
                    let done = self.native(EXPLODE_VEHICLE, &[who[0], who[1], 1, 0, 0, 0]);
                    log(&format!("heli: the gun blew up a vehicle: {}", done.is_ok()));
                }
            }
        }
        let craft = s.craft.0;
        let Some(arms) = arms(craft).filter(|_| s.craft.1 && s.runs) else {
            (h.aim, h.nose, h.turner, h.pilot) = (None, None, Turner::NEW, false);
            return;
        };
        let (Some(at), Some(axes)) = (deck_aim::place(craft), axes(craft)) else { return };
        // SAFETY (all natives below): forwarded from this function's
        // contract; every reference is one the title just gave.
        let own = unsafe { self.entity_guid(craft) };
        if frame.is_multiple_of(15) || !h.pilot {
            let me = mem::read_u64(base + LOCAL_PED_RVA).map_or([0; 2], |me| unsafe { self.entity_guid(me as usize) });
            let who = unsafe { self.native(GET_PED_IN_VEHICLE_SEAT, &[own[0], own[1], (-1i64) as u64]) }.map_or(0, |r| r[0]);
            // Whether the player is at the controls, as the pilot's glass and the
            // keys know it: in two flights of 25 December, in which nothing here
            // worked, the glass was there. The title's answer about the seat was
            // another then; it is only told.
            h.pilot = me[0] != 0 && (who == me[0] || deck_mode::doing() == Some(Mode::Air));
            if who != me[0] && h.denied != Some(own[0] ^ who) {
                h.denied = Some(own[0] ^ who);
                log(&format!("heli: the pilot's seat holds {who:x}, the player is {:x}", me[0]));
            }
            h.air = unsafe { self.aim_yes(IS_ENTITY_IN_AIR, &own) };
        }
        let open = crate::is_open() || !crate::poll::focused();
        if open {
            (h.aim, h.nose, h.turner) = (None, None, h.turner.anew());
            return;
        }
        // Gun and rockets are the player's in either seat (in 1.55 they asked for
        // the pilot's, and in two helicopters of one evening they stayed silent);
        // the gear and the turning are the pilot's.
        if h.keys.0.is_none_or(|t| t.elapsed().as_secs() > 2) {
            let p = crate::deck::keys::active();
            h.keys = (Some(Instant::now()), ["AircraftYawLeft", "AircraftYawRight", "AircraftGear"].map(|e| p.keys(Mode::Air, e).to_vec()));
        }
        // The Ka-52's gear. On the ground it stands on it, so there it only
        // comes out: somebody landed with it folded.
        let folded = || super::super::super::aircraft_game::nozzle::wheels(craft).is_some_and(|out| out < 0.5);
        let was = std::mem::replace(&mut h.geared, h.keys.1[2].iter().any(|k| crate::poll::down(*k)) || (crate::deck::aim::pressed(WHEELS) && plays()));
        if h.geared && !was && h.pilot && (h.air || folded()) && let Some(folds) = super::super::super::aircraft_game::nozzle::fold(craft) {
            log(&format!("heli: the landing gear {}", if folds { "folds" } else { "comes out" }));
        }
        let prefs = store::get();
        if !h.pilot {
            h.turner = h.turner.anew();
        } else if prefs.heli_turn {
            // SAFETY: as above.
            unsafe { self.heli_turns(h, own, axes, s.v, dt) };
        }
        let Some(view) = deck_aim::view_at(base) else { return };
        // On the phone and in the weapon wheel the button is theirs.
        let held = |key: u8, bit: u32| crate::poll::down(key) || (crate::deck::aim::pressed(bit) && plays());
        let fires = held(gun::GUN_CODES[prefs.gun_key % gun::GUN_CODES.len()], gun::GUN_BITS[prefs.gun_button % gun::GUN_BITS.len()]);
        let ripples = held(gun::ROCKET_CODES[prefs.rocket_key % gun::ROCKET_CODES.len()], gun::ROCKET_BITS[prefs.rocket_button % gun::ROCKET_BITS.len()]);

        // Where the player looks: the gun turns there.
        let muzzle = add(at, gun::out(axes, arms.muzzle));
        if h.aim.is_none() || fires || frame.is_multiple_of(5) {
            // SAFETY: as above.
            let (seen, on) = unsafe { self.heli_looks(h, &view, own) };
            let off = missile::sub(seen, muzzle);
            let (dir, there) = gun::reach(off, axes, arms.turns);
            let says = if !there { missile::Gun::Past } else if on { missile::Gun::On } else { missile::Gun::Free };
            h.aim = Some((if there { seen } else { far(muzzle, dir, missile::long(off).clamp(200.0, 800.0)) }, says));
        }
        h.nose = Some(far(at, axes[1], 700.0));
        h.seen = Some(Instant::now());
        let aim = h.aim.map_or(far(muzzle, axes[1], 800.0), |a| a.0);
        for _ in 0..h.gun.due(fires, gun::GUN_RATE, dt) {
            h.shots = h.shots.wrapping_add(1);
            let (dir, _) = gun::reach(missile::sub(aim, muzzle), axes, arms.turns);
            let dir = gun::scatter(dir, axes, h.shots, 0.0035);
            // SAFETY: as above.
            let hit = unsafe { self.sbx_probe_past(far(muzzle, dir, 1.0), far(muzzle, dir, gun::RANGE), own) };
            if h.shells.len() < 60 {
                h.shells.push(Shell::new(muzzle, dir, hit));
            }
            sound::play(Sound::Gun, 0.62, 0.0, 0.96 + 0.08 * (h.shots % 5) as f32 / 4.0);
        }
        for _ in 0..h.pods.due(ripples, gun::ROCKET_RATE, dt) {
            if s.shots.iter().filter(|x| x.m.small && !x.m.over).count() >= 24 {
                break;
            }
            h.rockets = h.rockets.wrapping_add(1);
            let left = h.rockets.is_multiple_of(2);
            let from = missile::leaves(at, axes, arms.pods, left);
            // The pods turn a little with the eyes: near the nose's line they
            // go to what the player looks at.
            let to = missile::sub(aim, from);
            let near = missile::dot(to, axes[1]) > 0.985 * missile::long(to);
            let dir = gun::scatter(if near { to.map(|c| c / missile::long(to).max(1.0)) } else { axes[1] }, axes, h.rockets, 0.006);
            s.count += 1;
            s.shots.push(Shot { m: Missile::rocket(from, dir, s.speed), number: s.count, after: None });
            sound::play(Sound::Rocket, 0.8, if left { -0.7 } else { 0.7 }, 0.94 + 0.12 * (h.rockets % 7) as f32 / 6.0);
        }
        // For the log, once a while: what the first shots of a flight were.
        if (fires || ripples) && h.told.is_none_or(|t| t.elapsed().as_secs() > 20) {
            h.told = Some(Instant::now());
            log(&format!("heli: fires, gun {fires}, rockets {ripples}, sound: {}", sound::says().unwrap_or("not yet")));
        }
    }

    /// What the player looks at, and whether that is somebody: a vehicle or a
    /// person right there or a little beside, who is then kept while they stay
    /// near. Two looks a picture.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn heli_looks(&self, h: &mut Heli, view: &deck_aim::View, own: [u64; 2]) -> (V, bool) {
        let end = far(view.pos, view.ahead, gun::RANGE);
        // SAFETY (all natives below): as the caller's; every reference is one the
        // title just gave.
        let look = |dir: V| unsafe { self.sbx_probe_past(view.pos, far(view.pos, dir, gun::RANGE), own) };
        let somebody = |who: &[u64; 2]| who[0] != 0 && unsafe { (self.aim_yes(IS_ENTITY_A_VEHICLE, who) || self.aim_yes(IS_ENTITY_A_PED, who)) && !self.aim_yes(IS_ENTITY_DEAD, who) };
        let straight = look(view.ahead);
        if let Some((at, who)) = straight.filter(|s| somebody(&s.1)) {
            h.on = Some((who, at, 12));
            return (at, true);
        }
        // The one meant a moment ago first, then round about.
        let last = h.on.map(|(who, at, more)| (who, missile::sub(at, view.pos), more));
        let dir = match last {
            Some((_, to, _)) if missile::dot(to, view.ahead) > gun::MEANT.to_radians().cos() * missile::long(to) => to.map(|c| c / missile::long(to).max(1.0)),
            _ => {
                h.looks = h.looks.wrapping_add(1);
                gun::beside([view.right, view.ahead, view.up], h.looks)
            }
        };
        if let Some((at, who)) = look(dir).filter(|s| somebody(&s.1)) {
            h.on = Some((who, at, 12));
            return (at, true);
        }
        h.on = h.on.and_then(|(who, at, more)| more.checked_sub(1).filter(|m| *m > 0).map(|m| (who, at, m)));
        (straight.map_or(end, |s| s.0), false)
    }

    /// An explosion that is nobody's: its kind, how strong, how much it shakes.
    ///
    /// # Safety
    /// On a script thread.
    pub(super) unsafe fn goes_off(&self, at: V, kind: u64, strong: f32, shake: f32) {
        let xy = u64::from(at[0].to_bits()) | u64::from(at[1].to_bits()) << 32;
        // SAFETY: as the caller's; the slots the sandbox gives it: place, kind,
        // strength, audible, not invisible, shake.
        let _ = unsafe { self.native(ADD_EXPLOSION, &[xy, u64::from(at[2].to_bits()), kind, u64::from(strong.to_bits()), 1, 0, u64::from(shake.to_bits())]) };
    }

    /// Turns it faster than the helicopter it is made after: by its keys, and
    /// at speed the way it leans, its flight coming round with the nose.
    unsafe fn heli_turns(&self, h: &mut Heli, own: [u64; 2], axes: [V; 3], v: V, dt: f32) {
        let speed = missile::long(v);
        let wants = |side: usize| h.keys.1[side].iter().any(|k| crate::poll::down(*k)) || (crate::deck::aim::pressed(NOSE[side]) && plays());
        // To the left 1, to the right -1; both at once is neither.
        let asked = f32::from(wants(0)) - f32::from(wants(1));
        let turn = match asked {
            _ if !h.air => 0.0,
            0.0 => gun::lean(axes[0], axes[1], missile::dot(v, axes[1])),
            _ => asked,
        };
        let turns = turn != 0.0;
        let (was, best) = (h.turner.gain, h.turner.best);
        let push = h.turner.go(axes[1], turn, speed, dt);
        if turns {
            let most = &mut h.most[usize::from(asked == 0.0)];
            *most = most.max(h.turner.rate * turn.signum());
        }
        // For the log: a key that is held and turns nothing.
        h.stuck.0 = if asked != 0.0 && h.turner.rate * asked < 0.15 { h.stuck.0 + dt } else { 0.0 };
        if asked == 0.0 {
            h.stuck.1 = false;
        } else if h.stuck.0 > 1.0 && !h.stuck.1 {
            h.stuck.1 = true;
            log(&format!("heli: does not turn {} for a second, in the air: {}, turns {:.0} degrees a second, push {was:.1}", if asked > 0.0 { "left" } else { "right" }, h.air, h.turner.rate.to_degrees()));
        }
        if push != 0.0 {
            // To the left at the nose, to the right at the tail: a turn, and
            // no drift.
            // SAFETY: as the caller's.
            unsafe { self.push_pair(own, axes, [-push, 0.0, 0.0], [0.0, ENDS, 0.0]) };
        } else if !turns && best > 0.2 {
            h.turner.best = 0.0;
            log(&format!("heli: turned {:.0} degrees a second at most, push {was:.1}", best.to_degrees()));
        }
        let p = gun::follow(v, axes[1], turn, dt);
        if p != [0.0; 3] {
            // SAFETY: as the caller's.
            unsafe { self.sbx_push(own, p[0], p[1], p[2]) };
        }
    }
}
