// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Bringing the player's car: made on a road nearby where nobody looks, with
//! a valet at the wheel who drives it over, gets out and walks off. A child
//! module of the trainer's `actions`.

use super::*;
use crate::deck::garage::{Progress, say};
use crate::knobs::show_notice;
use std::time::Instant;

const ROAD_NEAR: u64 = 0x34DB_CCAB_DC30_02B3; // GET_CLOSEST_VEHICLE_NODE_WITH_HEADING
const SEEN: u64 = 0x05D6_7639_D16B_E4A0; // IS_SPHERE_VISIBLE
const LEAVE: u64 = 0xC090_DDB8_AFB2_AB20; // TASK_LEAVE_ANY_VEHICLE
const WANDER: u64 = 0xD8B0_95E4_4463_1F88; // TASK_WANDER_STANDARD
const NOT_NEEDED: u64 = 0xC9AB_631C_DA6A_22BD; // SET_PED_AS_NO_LONGER_NEEDED
const ENGINE: u64 = 0x3465_D187_49B3_05EB; // SET_VEHICLE_ENGINE_ON
const FACE: u64 = 0xBA3B_9AE4_30D4_63F9; // SET_ENTITY_HEADING
const LET_GO: u64 = 0xE9D4_698B_B68E_2D07; // SET_ENTITY_AS_NO_LONGER_NEEDED
const READY_TO_SHOW: u64 = 0x2730_14C3_5F43_7051; // IS_PED_READY_TO_RENDER
const IS_SEEN: u64 = 0x805B_FB35_0036_9134; // IS_ENTITY_VISIBLE
const MOVE_HIM: u64 = 0xEDB7_D5E5_DDF7_BC7F; // FORCE_PED_AI_AND_ANIMATION_UPDATE
const TEAM: u64 = 0x7D62_226D_37F5_8B53; // SET_PED_RELATIONSHIP_GROUP_HASH
const OWNED: u64 = 0x12C6_863A_44A5_C057; // SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER
const IS_STOLEN: u64 = 0x14E9_193C_DDCC_A2CF; // IS_VEHICLE_STOLEN
const WANTED_CAR: u64 = 0x61DE_A2C9_752A_9062; // SET_VEHICLE_IS_WANTED
const HOTWIRE: u64 = 0xE645_C633_8528_5F13; // SET_VEHICLE_NEEDS_TO_BE_HOTWIRED
const STOLEN: u64 = 0x200D_A365_93CD_037E; // SET_VEHICLE_IS_STOLEN
const ADD_ICON: u64 = 0x2591_839E_DC08_B3D0; // BLIP_ADD_FOR_ENTITY
const ICON_PICTURE: u64 = 0xF812_ADA3_8B08_B2CD; // SET_BLIP_SPRITE
/// The game's own look for the player's vehicle on the map, and its car.
const ICON_STYLE: u64 = 0xD528_7ECC; // blip_style_personal_vehicle
/// That one hides while somebody else drives. This is the game's look for a
/// car that is being brought.
const ICON_COMING: u64 = 0x5F7B_CB15; // blip_style_fence_summon
const ICON_CAR: u64 = 0x6825_49AA; // blip_car
/// Which of an entity's icons it is; the title takes none without a name it
/// knows.
const ICON_SLOT: u64 = 0xEA2B_E367; // script_default
const VALET: &str = "s_m_x_aa_valet_00";
/// Goes round the traffic, does not wait at lights, stays on roads.
const MANNERS: u64 = 0x000C_0024;

/// Every native named above, for the check against the title's image.
#[cfg(test)]
pub(super) const USED: [u64; 19] = [IS_STOLEN, WANTED_CAR, HOTWIRE, TEAM, OWNED, STOLEN, ROAD_NEAR, SEEN, LEAVE, WANDER, NOT_NEEDED, ENGINE, FACE, LET_GO, READY_TO_SHOW, IS_SEEN, MOVE_HIM, ADD_ICON, ICON_PICTURE];

/// The jobs' numbers in the trainer's own creation queues.
pub(super) const CAR_KIND: u8 = 9;
pub(super) const PED_KIND: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The models are being fetched.
    Load,
    Car,
    Ped,
    /// He is there, but the game is still putting him together.
    Dress,
    Drive,
    /// He is getting out.
    Out,
}

struct Call {
    model: String,
    step: Step,
    since: Instant,
    looked: Instant,
    place: [f32; 3],
    heading: f32,
    car: Option<[u64; 2]>,
    ped: Option<[u64; 2]>,
    /// Where he was last told to go, and since when he stands.
    to: [f32; 3],
    still: Option<Instant>,
    again: bool,
    /// He was looked at once he came close.
    close: bool,
}

static CALL: Mutex<Option<Call>> = Mutex::new(None);
/// The car that is out, and which model it is.
static OUT: Mutex<Option<(String, [u64; 2])>> = Mutex::new(None);
/// The car's icon on the map: whose it is, whether it is still being
/// brought, and its number.
static ICON: Mutex<Option<([u64; 2], bool, u64)>> = Mutex::new(None);
/// Cars whose anti-theft tracker still has to come out: since when, and when
/// it was last tried. A car's parts may come a while after the car.
static TRACKERS: Mutex<Vec<([u64; 2], Instant, Instant)>> = Mutex::new(Vec::new());

fn no_tracker(car: [u64; 2]) {
    let mut all = TRACKERS.lock().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|t| t.0 == car) {
        let now = Instant::now();
        all.push((car, now, now));
    }
}
/// The valet has got out of it, or was never sent.
static ARRIVED: AtomicBool = AtomicBool::new(true);
/// Valets on their way home, since when.
static LEAVING: Mutex<Vec<([u64; 2], Instant)>> = Mutex::new(Vec::new());
/// Asked from the menu or by the key.
static ASKED: AtomicBool = AtomicBool::new(false);
/// "Add the car I'm in", asked from the menu.
static TAKE: AtomicBool = AtomicBool::new(false);

pub fn ask() {
    ASKED.store(true, Ordering::Relaxed);
}

pub fn ask_take() {
    TAKE.store(true, Ordering::Relaxed);
}

/// What the trainer's queues made for a call: the car, the valet. A lock of
/// its own: they hold theirs when they say so, and a call asks them for more
/// while it holds its.
static MADE: Mutex<[Option<[u64; 2]>; 2]> = Mutex::new([None; 2]);

pub(super) fn car_made(car: [u64; 2]) {
    no_tracker(car);
    MADE.lock().unwrap_or_else(|e| e.into_inner())[0] = Some(car);
}

pub(super) fn ped_made(ped: [u64; 2]) {
    MADE.lock().unwrap_or_else(|e| e.into_inner())[1] = Some(ped);
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn two(p: [f32; 3]) -> [u64; 2] {
    [f(p[0]) | f(p[1]) << 32, f(p[2])]
}

fn unpack(o: &[u64]) -> Option<[f32; 3]> {
    let v = [o[0] as u32, (o[0] >> 32) as u32, o[1] as u32].map(f32::from_bits);
    (valid_pos(v) && v != [0.0; 3]).then_some(v)
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Of the two ways along a road, the one that leads to the player. The
/// heading grows to the left from north.
fn towards(road: f32, from: [f32; 3], to: [f32; 3]) -> f32 {
    use std::f32::consts::{PI, TAU};
    // Degrees, should this build answer in them.
    let road = if road.abs() > TAU + 0.1 { road.to_radians() } else { road };
    let want = (from[0] - to[0]).atan2(to[1] - from[1]);
    let off = (road - want + PI).rem_euclid(TAU) - PI;
    if off.abs() > PI / 2.0 { road + PI } else { road }
}

/// The valet is bringing this one right now.
pub fn coming(model: &str) -> bool {
    CALL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|c| c.model == model)
}

impl Game {
    /// It is not the player's any more: off the map, and the title may clear
    /// it away. Whoever sits in it may drive on.
    ///
    /// # Safety
    /// On a script thread.
    pub(super) unsafe fn garage_sold(&self, model: &str) {
        let out = OUT.lock().unwrap_or_else(|e| e.into_inner()).take_if(|o| o.0 == model);
        if let Some((_, car)) = out
            && unsafe { self.there(car) }.is_some()
        {
            let mut car = Out(car);
            // SAFETY: written through the pointer while it lives.
            let _ = unsafe { self.native(LET_GO, &[car.0.as_mut_ptr() as u64]) };
        }
    }

    /// # Safety
    /// On a script thread.
    unsafe fn there(&self, e: [u64; 2]) -> Option<[f32; 3]> {
        // SAFETY (both): forwarded; the title checks the reference itself.
        let is = unsafe { self.native(DOES_ENTITY_EXIST, &[e[0], e[1]]) }.is_ok_and(|r| r[0] & 0xFF != 0);
        if !is {
            return None;
        }
        unpack(&unsafe { self.native(GET_ENTITY_COORDS, &[e[0], e[1], 0]) }.ok()?)
    }

    /// A place on a road between `near` and `far` metres from `me` that is
    /// not on the screen, and the heading there towards the player.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn hidden_road(&self, me: [f32; 3], near: f32, far: f32) -> Option<([f32; 3], f32)> {
        for r in [near + 10.0, (near + far) / 2.0, far - 10.0] {
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.0 + r;
                let p = two([me[0] + r * a.cos(), me[1] + r * a.sin(), me[2]]);
                let (mut place, mut heading) = (Out([0u64; 4]), Out([0u64; 2]));
                // SAFETY: both buffers live through the call, larger than
                // what the native writes; the rest is forwarded.
                let ok = unsafe {
                    self.native(
                        ROAD_NEAR,
                        &[p[0], p[1], place.0.as_mut_ptr() as u64, heading.0.as_mut_ptr() as u64, 1, f(3.0), 0],
                    )
                }
                .is_ok_and(|r| r[0] & 0xFF != 0);
                let Some(at) = unpack(&place.0).filter(|_| ok) else { continue };
                let road = f32::from_bits(heading.0[0] as u32);
                if !(near * 0.8..far * 1.3).contains(&flat(at, me)) || (at[2] - me[2]).abs() > 25.0 || !road.is_finite() {
                    continue;
                }
                let c = two([at[0], at[1], at[2] + 1.0]);
                if unsafe { self.native(SEEN, &[c[0], c[1], f(4.0)]) }.is_ok_and(|r| r[0] & 0xFF != 0) {
                    continue;
                }
                return Some((at, towards(road, at, me)));
            }
        }
        None
    }

    /// # Safety
    /// On a script thread; both are alive.
    unsafe fn send(&self, ped: [u64; 2], car: [u64; 2], to: [f32; 3]) {
        let p = two(to);
        // SAFETY: forwarded; the list the autopilot gives it too.
        let _ = unsafe {
            self.native(
                TASK_VEHICLE_DRIVE_TO_DESTINATION,
                &[ped[0], ped[1], car[0], car[1], p[0], p[1], f(17.0), MANNERS, 1, f(5.0), f(6.0), 0, 0],
            )
        };
        let _ = unsafe { self.native(SET_PED_KEEP_TASK, &[ped[0], ped[1], 1]) };
    }

    /// Every frame; it looks a few times a second.
    ///
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn garage_tick(&self, frame: u64) {
        let now = Instant::now();
        // SAFETY: forwarded.
        unsafe { self.garage_icon(now) };
        // SAFETY: forwarded.
        unsafe { self.garage_goodbyes(now) };
        let asked = ASKED.swap(false, Ordering::Relaxed);
        let take = TAKE.swap(false, Ordering::Relaxed);
        let mut lock = CALL.lock().unwrap_or_else(|e| e.into_inner());
        if !asked && !take && lock.as_ref().is_none_or(|c| now.duration_since(c.looked).as_secs_f32() < 0.25) {
            return;
        }
        // SAFETY (every native below): forwarded; each reference is one the
        // title just gave or checks itself.
        let Some((me, at)) = (unsafe { self.sbx_me() }) else { return };
        if take {
            drop(lock);
            show_notice(unsafe { self.garage_take(me) }.unwrap_or_else(|e| e));
            return;
        }
        if asked {
            if lock.is_some() {
                show_notice("Your car is already on its way.");
                return;
            }
            match unsafe { self.garage_call(me, at) } {
                Ok(Some(c)) => {
                    show_notice("Your car is on its way.");
                    say(Progress::Ready);
                    *lock = Some(c);
                }
                Ok(None) => {}
                Err(why) => {
                    say(Progress::Failed(why.clone()));
                    show_notice(why);
                }
            }
            return;
        }
        let Some(c) = lock.as_mut() else { return };
        c.looked = now;
        let made = std::mem::take(&mut *MADE.lock().unwrap_or_else(|e| e.into_inner()));
        (c.car, c.ped) = (made[0].or(c.car), made[1].or(c.ped));
        let age = now.duration_since(c.since).as_secs_f32();
        let next = |c: &mut Call, s: Step| (c.step, c.since) = (s, now);
        let mut over = None;
        match c.step {
            Step::Load => {
                let keys = [model_key(&c.model), model_key(VALET)];
                let ready = keys.iter().all(|k| {
                    let _ = unsafe { self.native(REQUEST_MODEL, &[*k]) };
                    unsafe { self.native(HAS_MODEL_LOADED, &[*k]) }.is_ok_and(|r| r[0] & 0xFF != 0)
                });
                if ready || age > 6.0 {
                    if c.car.is_none() {
                        self.post_vehicle_spawn(keys[0], c.place, c.heading, frame, CAR_KIND, [0.0; 3], 0.0);
                    }
                    next(c, Step::Car);
                }
            }
            Step::Car => {
                if let Some(car) = c.car {
                    let _ = unsafe { self.native(SET_ON_GROUND_PROPERLY, &[car[0], car[1], 0, 0, 0]) };
                    // Beside the driver's door, not inside the car.
                    let (side, out) = (c.heading.sin_cos(), -2.6);
                    let p = [c.place[0] + out * side.1, c.place[1] + out * side.0, c.place[2] + 1.0];
                    Self::post_ped_spawn_at(model_key(VALET), 0, p, frame, PED_KIND, false, true);
                    next(c, Step::Ped);
                } else if age > 15.0 {
                    over = Some("The game could not bring your car just now. Try again somewhere else.".to_owned());
                }
            }
            Step::Ped => {
                if let Some(ped) = c.ped {
                    let _ = unsafe { self.native(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[ped[0], ped[1], 1]) };
                    let _ = unsafe { self.native(SET_ENTITY_AS_MISSION_ENTITY, &[ped[0], ped[1], 1, 1]) };
                    let _ = unsafe { self.native(SET_ENTITY_VISIBLE, &[ped[0], ped[1], 1]) };
                    // On the player's side: he does not mind who drives off.
                    let _ = unsafe { self.native(TEAM, &[ped[0], ped[1], u64::from(joaat("rel_player_ally"))]) };
                    next(c, Step::Dress);
                } else if age > 15.0 {
                    over = Some("No valet was free. Your car waits on a road nearby.".to_owned());
                }
            }
            Step::Dress => 'dress: {
                let (Some(car), Some(ped)) = (c.car, c.ped) else { break 'dress };
                // Put into the car before that, nobody is seen in it.
                let ready = unsafe { self.native(READY_TO_SHOW, &ped) }.is_ok_and(|r| r[0] & 0xFF != 0);
                if ready && age > 0.7 || age > 7.0 {
                    log(&format!("garage: the valet is {} after {age:.1} s", if ready { "dressed" } else { "not dressed" }));
                    let _ = unsafe { self.native(SET_PED_INTO_VEHICLE, &[ped[0], ped[1], car[0], car[1], (-1i64) as u64]) };
                    let _ = unsafe { self.native(MOVE_HIM, &[ped[0], ped[1], 0, 0]) };
                    let _ = unsafe { self.native(ENGINE, &[car[0], car[1], 1, 1, 0]) };
                    unsafe { self.send(ped, car, at) };
                    c.to = at;
                    *MY_CAR.lock().unwrap_or_else(|e| e.into_inner()) = Some(car);
                    let was = OUT.lock().unwrap_or_else(|e| e.into_inner()).replace((c.model.clone(), car));
                    // Another one that was out goes back to the title.
                    if let Some((_, old)) = was.filter(|(_, old)| *old != car)
                        && unsafe { self.there(old) }.is_some()
                    {
                        let mut old = Out(old);
                        // SAFETY: written through the pointer while it lives.
                        let _ = unsafe { self.native(LET_GO, &[old.0.as_mut_ptr() as u64]) };
                    }
                    log(&format!("garage: {} starts {:.0} m away", c.model, flat(c.place, at)));
                    ARRIVED.store(false, Ordering::Relaxed);
                    next(c, Step::Drive);
                }
            }
            Step::Drive => 'drive: {
                let (Some(car), Some(ped)) = (c.car, c.ped) else { break 'drive };
                let Some(here) = (unsafe { self.there(car) }) else {
                    over = Some("Your car did not make it. Call it again.".to_owned());
                    break 'drive;
                };
                let pace = unsafe { self.native(GET_ENTITY_SPEED, &[car[0], car[1]]) }.map_or(0.0, |r| f32::from_bits(r[0] as u32));
                let far = flat(here, at);
                // In steps of ten metres: each one is a new picture for Plug.
                say(Progress::Driving((far / 10.0).ceil() * 10.0));
                if pace > 0.7 {
                    c.still = None;
                }
                if far < 45.0 && !c.close {
                    c.close = true;
                    let is = |n: u64| unsafe { self.native(n, &ped) }.is_ok_and(|r| r[0] & 0xFF != 0);
                    log(&format!("garage: {far:.0} m away, the valet is dressed {}, seen {}", is(READY_TO_SHOW), is(IS_SEEN)));
                    let _ = unsafe { self.native(SET_ENTITY_VISIBLE, &[ped[0], ped[1], 1]) };
                }
                let stands = c.still.get_or_insert(now).elapsed().as_secs_f32();
                if far < 9.0 && pace < 6.0 || stands > 2.5 && far < 30.0 {
                    let _ = unsafe { self.native(LEAVE, &[ped[0], ped[1], 0, 0]) };
                    unsafe { self.garage_yours(car) };
                    show_notice("Your car is here.");
                    say(Progress::Here);
                    next(c, Step::Out);
                } else if (stands > 12.0 || age > 80.0) && !c.again {
                    // Lost on the way: once more from closer by.
                    c.again = true;
                    c.since = now;
                    c.still = None;
                    if let Some((p, h)) = unsafe { self.hidden_road(at, 45.0, 100.0) } {
                        unsafe { self.garage_put(car, p, h) };
                        log(&format!("garage: stuck {far:.0} m away, once more from {:.0} m", flat(p, at)));
                    }
                    unsafe { self.send(ped, car, at) };
                } else if stands > 12.0 || age > 80.0 {
                    let _ = unsafe { self.native(LEAVE, &[ped[0], ped[1], 0, 0]) };
                    unsafe { self.garage_yours(car) };
                    let said = format!("Your car could not get closer. It waits {far:.0} m away.");
                    say(Progress::Failed(said.clone()));
                    show_notice(said);
                    next(c, Step::Out);
                } else if flat(c.to, at) > 12.0 {
                    unsafe { self.send(ped, car, at) };
                    c.to = at;
                }
            }
            Step::Out => {
                if age > 3.5
                    && let Some(ped) = c.ped
                {
                    let _ = unsafe { self.native(WANDER, &[ped[0], ped[1], f(10.0), 10]) };
                    // Still ours: let go here, he would take the player for
                    // a car thief.
                    LEAVING.lock().unwrap_or_else(|e| e.into_inner()).push((ped, now));
                    if let Some(car) = c.car {
                        unsafe { self.garage_yours(car) };
                    }
                    over = Some(String::new());
                }
            }
        }
        if let Some(said) = over {
            *lock = None;
            ARRIVED.store(true, Ordering::Relaxed);
            if !said.is_empty() {
                log(&format!("garage: {said}"));
                say(Progress::Failed(said.clone()));
                show_notice(said);
            }
        }
    }

    /// The car is the player's, not one he takes from its driver.
    ///
    /// # Safety
    /// On a script thread; the car is alive.
    unsafe fn garage_yours(&self, car: [u64; 2]) {
        // SAFETY (both): forwarded.
        let _ = unsafe { self.native(OWNED, &[car[0], car[1], 1]) };
        let _ = unsafe { self.native(STOLEN, &[car[0], car[1], 0]) };
        let _ = unsafe { self.native(WANTED_CAR, &[car[0], car[1], 0]) };
        let _ = unsafe { self.native(SET_VEHICLE_INFLUENCES_WANTED_LEVEL, &[car[0], car[1], 0]) };
        let _ = unsafe { self.native(HOTWIRE, &[car[0], car[1], 0]) };
    }

    /// The tracker comes out where the trainer's own row for it works, in the
    /// frame's update.
    ///
    /// # Safety
    /// On the title's thread, from the frame's update.
    pub(super) unsafe fn garage_strip(&self) {
        let Ok(mut all) = TRACKERS.try_lock() else { return };
        let now = Instant::now();
        all.retain_mut(|(car, since, tried)| {
            if now.duration_since(*tried).as_secs_f32() < 1.0 {
                return true;
            }
            *tried = now;
            // SAFETY: forwarded; the title checks the reference.
            let Some(at) = (unsafe { self.entity_at(*car) }) else { return false };
            match unsafe { self.strip_tracker(at) } {
                Ok(n) => log(&format!("garage: {n} anti-theft trackers taken out")),
                Err(_) if now.duration_since(*since).as_secs() < 20 => return true,
                Err(why) => log(&format!("garage: the tracker: {why}")),
            }
            false
        });
    }

    /// Valets who are far enough away go back to the title.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn garage_goodbyes(&self, now: Instant) {
        let mut all = LEAVING.lock().unwrap_or_else(|e| e.into_inner());
        if all.is_empty() {
            return;
        }
        // SAFETY (all): forwarded; each reference is checked by the title.
        let Some((_, me)) = (unsafe { self.sbx_me() }) else { return };
        all.retain(|(ped, since)| {
            let Some(at) = (unsafe { self.there(*ped) }) else { return false };
            let age = now.duration_since(*since).as_secs();
            if age < 8 || flat(at, me) < 70.0 && age < 180 {
                return true;
            }
            let mut gone = Out(*ped);
            // SAFETY: the reference is written through the pointer while it
            // lives.
            let _ = unsafe { self.native(NOT_NEEDED, &[gone.0.as_mut_ptr() as u64]) };
            false
        });
    }

    /// Keeps the car that is out on the map, except while the player sits in
    /// it.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn garage_icon(&self, now: Instant) {
        static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
        let mut looked = LOOKED.lock().unwrap_or_else(|e| e.into_inner());
        if looked.is_some_and(|t| now.duration_since(t).as_secs_f32() < 0.5) {
            return;
        }
        *looked = Some(now);
        let car = OUT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|o| o.1);
        let mut icon = ICON.lock().unwrap_or_else(|e| e.into_inner());
        if car.is_none() && icon.is_none() {
            return;
        }
        // An icon is written into the running script's record. Without one
        // the title falls over.
        // SAFETY (every native below): forwarded; each reference is checked
        // by the title itself.
        if unsafe { self.script_here() } != Some(true) {
            return;
        }
        let Some((me, _)) = (unsafe { self.sbx_me() }) else { return };
        let there = car.filter(|c| unsafe { self.there(*c) }.is_some());
        let sits_in = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }.map_or([0; 2], |r| [r[0], r[1]]);
        if there == Some(sits_in) {
            // Whoever gets in takes it, the title thinks each time anew.
            if unsafe { self.native(IS_STOLEN, &sits_in) }.is_ok_and(|r| r[0] & 0xFF != 0) {
                static SAID: Mutex<[u64; 2]> = Mutex::new([0; 2]);
                let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
                if *said != sits_in {
                    *said = sits_in;
                    log("garage: the title calls the car stolen; it is not");
                    no_tracker(sits_in);
                }
            }
            unsafe { self.garage_yours(sits_in) };
        }
        let coming = !ARRIVED.load(Ordering::Relaxed);
        let want = there.filter(|c| *c != sits_in).map(|c| (c, coming));
        if icon.map(|i| (i.0, i.1)) == want {
            return;
        }
        if let Some((_, _, number)) = icon.take() {
            let mut number = Out([number]);
            // SAFETY: the number is read and cleared through the pointer
            // while it lives.
            let _ = unsafe { self.native(REMOVE_BLIP, &[number.0.as_mut_ptr() as u64]) };
        }
        if let Some((c, coming)) = want {
            let style = if coming { ICON_COMING } else { ICON_STYLE };
            let number = unsafe { self.native(ADD_ICON, &[style, c[0], c[1], ICON_SLOT, 0, 0, 0, 0]) }.map_or(0, |r| r[0] & 0xFFFF_FFFF);
            if number != 0 {
                let _ = unsafe { self.native(ICON_PICTURE, &[number, ICON_CAR, 1]) };
            }
            log(&format!("garage: the car's icon on the map is {number:#x}, coming {coming}"));
            // Kept even when there is none: it is not tried twice a second.
            *icon = Some((c, coming, number));
        }
    }

    /// # Safety
    /// On a script thread; the car is alive.
    unsafe fn garage_put(&self, car: [u64; 2], at: [f32; 3], heading: f32) {
        let p = two([at[0], at[1], at[2] + 0.5]);
        // SAFETY (all): forwarded; the nine cells the teleports use.
        let _ = unsafe { self.native(SET_ENTITY_COORDS, &[car[0], car[1], p[0], p[1], 0, 0, 0, 1, 0]) };
        let _ = unsafe { self.native(FACE, &[car[0], car[1], f(heading)]) };
        let _ = unsafe { self.native(SET_ON_GROUND_PROPERLY, &[car[0], car[1], 0, 0, 0]) };
    }

    /// Ok(None): nothing to bring, and it has been said.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn garage_call(&self, me: [u64; 2], at: [f32; 3]) -> Result<Option<Call>, String> {
        let model = crate::deck::garage::chosen()
            .ok_or("Your garage is empty. Get a car under Vehicle, My garage.")?;
        if crate::deck::shop::selling(&model) {
            return Err("It is being sold right now.".into());
        }
        // SAFETY (all of these): forwarded.
        let mine = OUT.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(m, _)| *m == model).map(|(_, c)| c);
        // The same one again, with whatever was done to it, while it exists.
        let car = mine.and_then(|c| unsafe { self.there(c) }.map(|p| (c, p)));
        if let Some((c, p)) = car {
            let in_it = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }.is_ok_and(|r| [r[0], r[1]] == c);
            if in_it || flat(p, at) < 25.0 {
                show_notice("Your car is right here.");
                say(Progress::Here);
                return Ok(None);
            }
        }
        let (place, heading) =
            unsafe { self.hidden_road(at, 90.0, 190.0) }.ok_or("No road near enough. Go closer to a street and call again.")?;
        if let Some((c, _)) = car {
            unsafe { self.garage_put(c, place, heading) };
        }
        *MADE.lock().unwrap_or_else(|e| e.into_inner()) = [None; 2];
        let now = Instant::now();
        Ok(Some(Call {
            model,
            step: Step::Load,
            since: now,
            looked: now,
            place,
            heading,
            car: car.map(|c| c.0),
            ped: None,
            to: at,
            still: None,
            again: false,
            close: false,
        }))
    }

    /// Puts the model the player sits in into the garage.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn garage_take(&self, me: [u64; 2]) -> Result<String, String> {
        // SAFETY: forwarded.
        let car = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }?;
        let entity = mem::read_u64(self.base + LOCAL_PED_RVA)
            .and_then(|p| super::deck_mode::vehicle_of(self.base, p as usize))
            .filter(|_| car[0] != 0)
            .ok_or("Get into the car first.")?;
        let key = ped_model_key(entity).ok_or("This car's model does not read.")?;
        let v = crate::vehicles::find(key).ok_or("ViceDeck does not know this model.")?;
        if !crate::deck::garage::KINDS.contains(&v.kind) {
            return Err("Only what drives on roads can be brought to you.".into());
        }
        let said = crate::deck::garage::add(v.model)?;
        *OUT.lock().unwrap_or_else(|e| e.into_inner()) = Some((v.model.to_owned(), [car[0], car[1]]));
        // Or the title clears it away once the player has walked off.
        let _ = unsafe { self.native(SET_ENTITY_AS_MISSION_ENTITY, &[car[0], car[1], 1, 1]) };
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_starts_out_towards_the_player() {
        use std::f32::consts::PI;
        // The player is north of it: heading 0, whichever way the road says.
        let near = |a: f32, b: f32| ((a - b + PI).rem_euclid(2.0 * PI) - PI).abs() < 0.3;
        let (from, north, west) = ([0.0, 0.0, 0.0], [0.0, 100.0, 0.0], [-100.0, 0.0, 0.0]);
        for road in [0.1, PI + 0.1, 185.0] {
            assert!(near(super::towards(road, from, north), 0.0), "{road}");
        }
        assert!(near(super::towards(PI / 2.0, from, west), PI / 2.0));
        assert!(near(super::towards(-PI / 2.0, from, west), PI / 2.0));
    }
}
