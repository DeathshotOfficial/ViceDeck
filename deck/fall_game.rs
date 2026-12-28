// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What becomes of one of the added aircraft when its pilot leaves it in the
//! air: it falls, and blows up where it hits. With the vehicle god mode on the
//! trainer marks whatever the player sits in as not to be hurt, and nobody
//! took those marks off again: an empty helicopter fell like a brick and lay
//! there whole.

use super::*;

/// Nobody waits for longer than this for one to come down, seconds.
const PATIENCE: f32 = 90.0;
/// Slower than this, metres a second, it is set down, not crashed.
const HARD: f32 = 9.0;
/// The two stretches of time whose speeds are compared, seconds back.
const LATELY: f32 = 0.12;
const BEFORE: f32 = 0.45;

/// The way of a falling aircraft: when it was where.
#[derive(Clone, Debug, Default)]
pub(super) struct Fall {
    age: f32,
    way: Vec<(f32, V)>,
}

impl Fall {
    /// Where it is now, `dt` seconds later. How fast it came, once it has hit
    /// something: over a few pictures, for a single one's place and time do
    /// not fit exactly.
    pub(super) fn see(&mut self, at: V, dt: f32) -> Option<f32> {
        self.age += dt;
        // Put somewhere else, not flown there.
        if self.way.last().is_some_and(|w| missile::long(missile::sub(at, w.1)) > 60.0 + 400.0 * dt) {
            self.way.clear();
        }
        self.way.push((self.age, at));
        let now = self.age;
        self.way.retain(|w| now - w.0 <= BEFORE + 0.2);
        let back = |t: f32| self.way.iter().rposition(|w| now - w.0 >= t);
        let (first, middle) = (back(BEFORE)?, back(LATELY)?);
        let speed = |a: usize, b: usize| {
            let ((t, p), (u, q)) = (self.way[a], self.way[b]);
            missile::long(missile::sub(q, p)) / (u - t).max(1e-3)
        };
        if first >= middle || middle + 1 > self.way.len() - 1 {
            return None;
        }
        let (came, goes) = (speed(first, middle), speed(middle, self.way.len() - 1));
        (came >= HARD && goes < 0.45 * came).then_some(came)
    }
}

#[derive(Debug)]
struct Left {
    craft: usize,
    guid: [u64; 2],
    fall: Fall,
}

#[derive(Debug)]
struct Watch {
    /// The added aircraft the player sits in, and the one they left.
    sits: Option<(usize, [u64; 2])>,
    left: Option<Left>,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch { sits: None, left: None });

/// The added jets; the helicopters are the ones with arms of ours.
const JETS: [&str; 5] = ["vdf22", "vdsu57", "vdsu57v", "vdsu57c", "vdsu57n"];

/// Whether it is one of the added aircraft.
pub(super) fn ours(craft: usize) -> bool {
    arms(craft).is_some() || kind(craft).is_some_and(|k| JETS.iter().any(|n| joaat(n) == k))
}

impl Game {
    /// What the god mode put on a vehicle goes off again: it was meant for the
    /// player's, and this one is nobody's now.
    ///
    /// # Safety
    /// On a script thread, with a vehicle the title has in hand.
    unsafe fn can_be_hurt(&self, guid: [u64; 2]) {
        for (hash, arg) in [
            (SET_ENTITY_INVINCIBLE, 0u64),
            (SET_VEHICLE_DAMAGE_ENABLED, 1),
            (SET_VEHICLE_ENGINE_CAN_DEGRADE, 1),
            (SET_VEHICLE_PARTS_DAMAGE_ENABLED, 1),
            (SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE, 0),
        ] {
            // SAFETY: as the caller's; its two slots, then on or off.
            let _ = unsafe { self.native(hash, &[guid[0], guid[1], arg]) };
        }
    }

    /// # Safety
    /// On a script thread, once a frame.
    pub(super) unsafe fn fall_tick(&self, base: usize, dt: f32) {
        let Ok(mut w) = WATCH.try_lock() else { return };
        let w = &mut *w;
        let now = mem::read_u64(base + LOCAL_PED_RVA).and_then(|me| deck_mode::vehicle_of(base, me as usize));
        if let Some(craft) = now {
            if w.sits.is_none_or(|s| s.0 != craft) {
                // SAFETY (all natives and references here): forwarded from
                // this function's contract; a vehicle the title has in hand.
                w.sits = ours(craft).then(|| (craft, unsafe { self.entity_guid(craft) }));
            }
            if w.left.as_ref().is_some_and(|l| l.craft == craft) {
                w.left = None;
            }
        } else if let Some((craft, guid)) = w.sits.take() {
            // SAFETY: as above.
            if guid[0] != 0 && unsafe { self.entity_guid(craft) } == guid {
                // SAFETY: as above.
                unsafe { self.can_be_hurt(guid) };
                // SAFETY: as above.
                let air = unsafe { self.aim_yes(IS_ENTITY_IN_AIR, &guid) };
                log(&format!("aircraft: left, in the air: {air}"));
                w.left = air.then(|| Left { craft, guid, fall: Fall::default() });
            }
        }
        let Some(l) = w.left.as_mut() else { return };
        // SAFETY: as above.
        let there = unsafe { self.entity_guid(l.craft) } == l.guid && !unsafe { self.aim_yes(IS_ENTITY_DEAD, &l.guid) };
        let Some(at) = deck_aim::place(l.craft).filter(|_| there && l.fall.age < PATIENCE) else {
            w.left = None;
            return;
        };
        if let Some(came) = l.fall.see(at, dt) {
            // Once more: near it the god mode may have marked it again.
            // SAFETY: as above; audible, not invisible, nobody's doing.
            unsafe { self.can_be_hurt(l.guid) };
            // SAFETY: as above.
            let done = unsafe { self.native(EXPLODE_VEHICLE, &[l.guid[0], l.guid[1], 1, 0, 0, 0]) };
            log(&format!("aircraft: came down after {:.1} s at {came:.0} metres a second, the game's explosion: {}", l.fall.age, done.is_ok()));
            w.left = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flies along `at` for `secs`; when it is said to have hit, and how fast.
    fn fly(fps: f32, secs: f32, uneven: f32, at: impl Fn(f32) -> V) -> Option<(f32, f32)> {
        let (mut f, mut t) = (Fall::default(), 0.0);
        for i in 0..(secs * fps) as usize {
            t += 1.0 / fps;
            // The clock and the place are not of quite the same moment.
            let off = uneven / fps * [0.0, 0.5, -0.4, 0.3, -0.5][i % 5];
            if let Some(came) = f.see(at(t + off), 1.0 / fps) {
                return Some((t, came));
            }
        }
        None
    }

    #[test]
    fn it_goes_off_where_it_hits() {
        for fps in [12.0f32, 14.0, 30.0, 60.0, 144.0] {
            // From forty metres: 2.9 seconds, 28 metres a second.
            let drop = |t: f32| [t * 3.0, 0.0, (40.0 - 4.9 * t * t).max(0.0)];
            let (when, came) = fly(fps, 8.0, 0.6, drop).expect("it hit");
            assert!((2.8..3.4).contains(&when) && (18.0..32.0).contains(&came), "{fps}: {when} {came}");
            // A jet into the ground, sliding on.
            let jet = |t: f32| if t < 3.0 { [0.0, 90.0 * t, 60.0 - 20.0 * t] } else { [0.0, 270.0 + 20.0 * (t - 3.0), 0.0] };
            assert!(fly(fps, 8.0, 0.6, jet).is_some_and(|(when, _)| (3.0..3.5).contains(&when)), "{fps}");
        }
    }

    #[test]
    fn it_does_not_go_off_in_the_air_or_set_down() {
        for fps in [12.0f32, 14.0, 30.0, 60.0, 144.0] {
            // On and on, falling faster; turning; gliding to a gentle stop.
            assert_eq!(fly(fps, 20.0, 0.8, |t| [t * 40.0, 0.0, 900.0 - t * t]), None, "{fps}");
            assert_eq!(fly(fps, 20.0, 0.8, |t| [60.0 * (t * 0.8).cos(), 60.0 * (t * 0.8).sin(), 300.0 - 5.0 * t]), None, "{fps}");
            assert_eq!(fly(fps, 20.0, 0.8, |t| [30.0 * (1.0 - (-t * 0.8f32).exp()), 0.0, 0.0]), None, "{fps}");
            // Left a metre above the ground.
            assert_eq!(fly(fps, 5.0, 0.6, |t| [0.0, 0.0, (1.0 - 4.9 * t * t).max(0.0)]), None, "{fps}");
            // Put somewhere else, and then it stands.
            assert_eq!(fly(fps, 5.0, 0.0, |t| if t < 2.0 { [t * 20.0, 0.0, 50.0] } else { [2000.0, 0.0, 0.0] }), None, "{fps}");
        }
    }
}
