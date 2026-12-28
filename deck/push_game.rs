// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Makes the added aircraft as fast as the player set them to be. They fly as
//! the aircraft they are made after; what they get here is a push where their
//! nose points, on top of the engine the title gives them. The jets' nozzles
//! and front panels steer them for real: see thrust.rs. And it writes down how
//! fast each flight was and how fast it turned, for the log.

use super::*;
use crate::deck::gun::{self, Surge};
use crate::deck::thrust::{self, Steer};

struct Flown {
    craft: usize,
    guid: [u64; 2],
    surge: Surge,
    steer: Steer,
    air: bool,
    /// The fastest it turned: nose up or down, about its length, to a side,
    /// radians a second, and whether its nozzles steered it.
    turned: V,
    steered: bool,
    /// For how long it was flown and the fastest it went, metres a second.
    time: f32,
    fast: f32,
    how: usize,
}

impl Flown {
    const fn new(craft: usize, guid: [u64; 2]) -> Flown {
        Flown { craft, guid, surge: Surge::NEW, steer: Steer::NEW, air: false, turned: [0.0; 3], steered: false, time: 0.0, fast: 0.0, how: 0 }
    }

    /// A line for the log when the flight is over.
    fn says(&self) -> String {
        let turns = heli::most();
        let mut line = format!("aircraft: flown for {:.0} s, fastest {:.0} metres a second ({:.0} km/h), speed: {}", self.time, self.fast, self.fast * 3.6, gun::SPEEDS[self.how.min(2)]);
        if turns != [0.0; 2] {
            line += &format!(", turned {:.0} degrees a second at most by key, {:.0} leaning", turns[0].to_degrees(), turns[1].to_degrees());
        }
        if self.turned != [0.0; 3] {
            let [nose, roll, side] = self.turned.map(f32::to_degrees);
            line += &format!(", degrees a second at most: nose {nose:.0}, roll {roll:.0}, side {side:.0}; nozzles steer: {}", self.steered);
        }
        line
    }
}

static FLOWN: Mutex<Flown> = Mutex::new(Flown::new(0, [0; 2]));

impl Game {
    /// # Safety
    /// On a script thread, once a frame, after the helicopters'.
    pub(super) unsafe fn push_tick(&self, s: &State, base: usize, dt: f32, frame: u64) {
        let Ok(mut f) = FLOWN.try_lock() else { return };
        let f = &mut *f;
        let craft = if fall::ours(s.craft.0) { s.craft.0 } else { 0 };
        if craft != f.craft {
            if f.craft != 0 && f.time > 5.0 {
                log(&f.says());
            }
            // SAFETY (all natives and references here): forwarded from this
            // function's contract; the vehicle the player sits in.
            let guid = if craft == 0 { [0; 2] } else { unsafe { self.entity_guid(craft) } };
            *f = Flown::new(craft, guid);
        }
        if craft == 0 || f.guid[0] == 0 {
            return;
        }
        f.time += dt;
        f.fast = f.fast.max(s.speed);
        let prefs = store::get();
        f.how = prefs.craft_speed.min(gun::SPEEDS.len() - 1);
        if !s.runs || crate::is_open() || deck_mode::doing() != Some(Mode::Air) {
            f.steer = f.steer.anew();
            return;
        }
        if frame.is_multiple_of(15) {
            // SAFETY: as above.
            f.air = unsafe { self.aim_yes(IS_ENTITY_IN_AIR, &f.guid) };
        }
        let Some(axes) = axes(craft) else { return };
        let along = missile::dot(s.v, axes[1]);
        let jet = arms(craft).is_none();
        if !f.air {
            // How it stood on the runway is no turn in the air.
            f.steer = f.steer.anew();
        }
        if jet && f.air && let Some((points, front)) = super::super::super::aircraft_game::nozzle::points(craft) {
            let points = if prefs.craft_steer { points } else { thrust::Points::default() };
            let turns = f.steer.go(axes, points, s.speed, dt);
            f.turned = std::array::from_fn(|i| f.turned[i].max(f.steer.rate[i].abs()));
            f.steered |= turns != [0.0; 3];
            // SAFETY: as above.
            unsafe { self.nozzles_push(f.guid, axes, turns) };
            // The front panels are down for landing too; they lift while the
            // pilot pulls.
            let lift = if points.way[0] > 0.1 { thrust::bend(s.v, axes[1], 3.0 * front, dt) } else { [0.0; 3] };
            if lift != [0.0; 3] {
                // SAFETY: as above.
                unsafe { self.sbx_push(f.guid, lift[0], lift[1], lift[2]) };
            }
        }
        if f.how == 0 {
            return;
        }
        let push = if !jet {
            if !f.air { return }
            f.surge.heli(axes[1], along, f.how, dt)
        } else {
            let Some((throttle, _)) = super::super::super::aircraft_game::nozzle::throttle(craft) else { return };
            let gear = super::super::deck_flight::gear(base, craft).is_some_and(|g| g > 0.1);
            f.surge.jet(axes[1], along, throttle, gear, f.how, dt)
        };
        if push != [0.0; 3] {
            // SAFETY: as above.
            unsafe { self.sbx_push(f.guid, push[0], push[1], push[2]) };
        }
    }

    /// Turns it: pairs of pushes against each other at its nose and tail or at
    /// its wings, so that it turns and does not drift. `by` is nose up, roll to
    /// the right, nose to the right, metres a second at one end.
    ///
    /// # Safety
    /// On a script thread, with a vehicle the title has in hand.
    unsafe fn nozzles_push(&self, own: [u64; 2], axes: [V; 3], by: V) {
        // Up at the nose, down at the tail; down at the right wing, up at the
        // left; to the right at the nose, to the left at the tail.
        let pairs = [([0.0, 0.0, by[0]], [0.0, thrust::ENDS, 0.0]), ([0.0, 0.0, -by[1]], [thrust::WINGS, 0.0, 0.0]), ([by[2], 0.0, 0.0], [0.0, thrust::ENDS, 0.0])];
        for (push, end) in pairs.into_iter().filter(|(p, _)| *p != [0.0; 3]) {
            // SAFETY: as the caller's.
            unsafe { self.push_pair(own, axes, push, end) };
        }
    }

    /// Two pushes against each other, `push` and `end` as the aircraft lies.
    ///
    /// # Safety
    /// On a script thread, with a vehicle the title has in hand.
    pub(super) unsafe fn push_pair(&self, own: [u64; 2], axes: [V; 3], push: V, end: V) {
        let two = |x: f32, y: f32| u64::from(x.to_bits()) | u64::from(y.to_bits()) << 32;
        for (p, e) in thrust::pair(axes, push, end) {
            // SAFETY: as the caller's; an impulse, its vector and where it acts
            // in the world's directions, no joint, not as the entity lies, no
            // rag doll, by its weight.
            let _ = unsafe { self.native(APPLY_FORCE_TO_ENTITY, &[own[0], own[1], 1, two(p[0], p[1]), u64::from(p[2].to_bits()), two(e[0], e[1]), u64::from(e[2].to_bits()), 0, 0, 0, 1, 0, 1]) };
        }
    }
}
