// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the story counts, read and kept: the criminal status and the
//! relationship as the game has them, held where the player wants them, and
//! the radio off when a vehicle is entered. A child module of the trainer's
//! `actions`.

use super::*;
use std::time::Instant;

/// As last read: the status in the menu's order (0 none of the four), and the
/// relationship's points, below zero before the first look.
static STATUS: AtomicUsize = AtomicUsize::new(0);
static LOVE: AtomicI64 = AtomicI64::new(-1);
/// What was picked in the menu, when, and whether the game has it by now.
static PICKED: Mutex<Option<(usize, Instant, bool)>> = Mutex::new(None);
/// Only what the player stops on is set, not what they pass on the way:
/// passing Psycho once made somebody one.
const STOPS: f32 = 0.9;
/// The record can be locked where it is, for good: "irredeemable".
const LOCKED: u32 = 3;

pub fn status() -> usize {
    STATUS.load(Ordering::Relaxed)
}

/// Shown at once; the game's own answer comes after it has been written.
pub fn status_picked(i: usize) {
    STATUS.store(i, Ordering::Relaxed);
    *PICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((i, Instant::now(), false));
}

pub fn love() -> Option<f64> {
    Some(LOVE.load(Ordering::Relaxed)).filter(|v| *v >= 0).map(|v| v as f64)
}

/// The game's steps of the record, in the menu's order.
fn of_tier(tier: u32) -> usize {
    match tier {
        2 => 1,
        4 => 2,
        5 => 3,
        7 => 4,
        _ => 0,
    }
}

struct State {
    looked: Instant,
    kept: Instant,
    car: Option<[u64; 2]>,
    got_in: Instant,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

impl Game {
    /// Every frame; it looks a few times a second.
    ///
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn story_tick(&self) {
        let now = Instant::now();
        let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let st = lock.get_or_insert(State { looked: now, kept: now, car: None, got_in: now });
        if now.duration_since(st.looked).as_secs_f32() < 0.3 {
            return;
        }
        st.looked = now;
        // SAFETY (all of these): forwarded from this function's contract.
        let Some(me) = unsafe { self.native(PLAYER_PED_ID, &[]) }.ok().filter(|m| m[0] != 0) else { return };
        let car = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }
            .ok()
            .filter(|r| r[0] != 0)
            .map(|r| [r[0], r[1]]);
        if car != st.car {
            (st.car, st.got_in) = (car, now);
        }
        let p = crate::deck::store::get();
        // For the moment it would start playing; after that it is the
        // player's own to switch on.
        if car.is_some() && p.radio_off && now.duration_since(st.got_in).as_secs_f32() < 3.0 {
            let _ = unsafe { self.native(TURN_PLAYER_RADIO_OFF, &[]) };
        }
        let points = unsafe { self.native(RELATION_GET, &[]) }.map_or(f32::NAN, |r| f32::from_bits(r[0] as u32));
        if (0.0..=1000.0).contains(&points) {
            LOVE.store(points.round() as i64, Ordering::Relaxed);
        }
        let who = unsafe { self.bodyshape_who([me[0], me[1]]) };
        // Two names for each of them; the wrong one answers 6.
        let names = if who == 1 { [2, 3] } else { [0, 1] };
        let tier = names
            .iter()
            .filter_map(|i| unsafe { self.native(CRIMINAL_LEVEL, &[PROTAGONISTS[*i]]) }.ok())
            .map(|r| r[0] as u32)
            .find(|t| *t != 6);
        let mut pick = PICKED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((i, at, done)) = &mut *pick
            && !*done
            && now.duration_since(*at).as_secs_f32() > STOPS
        {
            let said = unsafe { self.set_criminal_status(*i) };
            log(&format!("story: status {i} picked: {said:?}"));
            crate::knobs::show_notice(match said {
                Ok(_) => format!("Criminal status: {}.", crate::deck::rows::STATUSES[(*i).min(4)]),
                Err(why) => format!("The criminal status could not be set: {why}."),
            });
            (*at, *done) = (now, true);
        }
        // The game's answer counts again a moment after it was written.
        let picked = pick.is_some_and(|(_, at, done)| !done || now.duration_since(at).as_secs_f32() < 1.5);
        drop(pick);
        if let Some(t) = tier.filter(|_| !picked) {
            STATUS.store(of_tier(t), Ordering::Relaxed);
        }
        if now.duration_since(st.kept).as_secs_f32() < 5.0 {
            return;
        }
        st.kept = now;
        let s = p.story;
        let locked = s.status > 1
            && names.iter().any(|i| unsafe { self.native(CRIMINAL_STATE, &[PROTAGONISTS[*i]]) }.is_ok_and(|r| r[0] as u32 == LOCKED));
        if s.keep_status && s.status > 0 && tier.is_some_and(|t| of_tier(t) != s.status || locked) {
            let done = unsafe { self.set_criminal_status(s.status) };
            log(&format!("story: the status had moved, put back: {done:?}"));
        }
        if s.keep_love && points.is_finite() && (points - s.love as f32).abs() >= 1.0 {
            let done = unsafe { self.set_relationship(s.love as i32, 0) };
            log(&format!("story: the relationship had moved from {points}, put back: {done:?}"));
        }
    }
}
