// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Autopilot, the half inside the game. The game's own driver does the
//! driving; this gives it the task, its speed and its manners, watches the
//! trip and hands the wheel back. A child module of the trainer's `actions`.

use super::*;
use crate::deck::drive::{Crawl, GPS_ROUTE, Nudge, Prefs, Room, Step, Trip, behind, bend, sight};
use crate::deck::keys::Mode;
use std::time::Instant;

const TASK_VEHICLE_DRIVE_WANDER: u64 = 0x62CC_82FF_B7FE_BD6A;
const SET_DRIVE_TASK_CRUISE_SPEED: u64 = 0x82CE_26F7_A364_7B42;
const SET_DRIVE_TASK_DRIVING_STYLE: u64 = 0x8277_5098_2531_E41C;
const SET_DRIVER_ABILITY: u64 = 0xFBD0_3A3C_4E6A_0057;
const SET_DRIVER_AGGRESSIVENESS: u64 = 0x35EF_B1C3_58CE_09F7;

/// The game's own auto drive without its cinematic camera: on, and off. The
/// car drives, the player keeps their hands free to shoot.
const FORCE_AUTO_DRIVE: u64 = 0x6BE7_70A9_89A0_3770;
const RELEASE_AUTO_DRIVE: u64 = 0xCC6B_9B7C_4603_EBF7;
/// Where a driving task keeps its manners and its speed.
const MANNERS: usize = 0x140;
const SPEED: usize = 0x1D4;
/// The auto drive's orders: a speed of our own (four bytes), then two bytes
/// of switches. The game's own speed is each road's, some 50 km/h in town.
const HIDE: usize = 4;
/// Neither its "leave" nor its "faster, slower" on the screen.
const NO_PROMPTS: u8 = 0x02 | 0x08;
const USE: usize = 5;
/// The speed counts, and as it is, not on top of the road's.
const OWN_SPEED: u8 = 0x01 | 0x08;

/// Who has the wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The game's auto drive.
    Free,
    /// A task for the player, who can do nothing else meanwhile.
    Task,
}

enum Phase {
    /// The task is to be given.
    Give,
    Drive,
    BackUp(Instant),
    Brake(Instant),
}

struct Run {
    trip: Trip,
    z: f32,
    car: [u64; 2],
    phase: Phase,
    /// Of the wheels, so that the GPS route is for it.
    road: bool,
    way: Way,
    /// Seconds without the auto drive having started.
    waited: f32,
    /// Seconds on a road, and until the next try after it did not start.
    ready: f32,
    rest: f32,
    /// The player holds a driving task of ours.
    held: bool,
    /// The two bytes of switches as they were found.
    found: Option<[u8; 2]>,
    /// Metres to go, for the speed between two looks.
    left: f32,
    /// The speed last ordered, and since when the driver has said none.
    goal: f32,
    mute: Option<Instant>,
    crawl: Crawl,
    /// The game's driver has pulled up at the end of its route.
    ended: bool,
    tuned: Instant,
    prefs: Prefs,
    cruise: f32,
    looked: Instant,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn flat(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn vector(out: [u64; 4]) -> Option<[f32; 3]> {
    let v = [out[0] as u32, (out[0] >> 32) as u32, out[1] as u32].map(f32::from_bits);
    v.iter().all(|c| c.is_finite() && c.abs() < 1.0e6).then_some(v)
}

impl Game {
    /// The map's waypoint; Ok(None) when there is none.
    ///
    /// # Safety
    /// On the title's thread or a script's.
    unsafe fn waypoint(&self) -> Result<Option<[f32; 3]>, String> {
        // SAFETY: forwarded from this function's contract; neither takes arguments.
        if unsafe { self.native(IS_WAYPOINT_ACTIVE, &[]) }?[0] & 0xFF == 0 {
            return Ok(None);
        }
        let out = unsafe { self.native(GET_ACTIVE_WAYPOINT_COORDS, &[]) }?;
        vector(out).map(Some).ok_or_else(|| "the waypoint's place does not read".into())
    }

    /// The vehicle `me` is at the wheel of.
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn at_the_wheel(&self, me: [u64; 2]) -> Option<[u64; 2]> {
        // SAFETY: forwarded; the references are the title's own.
        let car = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }.ok().filter(|r| r[0] != 0)?;
        let who = unsafe { self.native(GET_PED_IN_VEHICLE_SEAT, &[car[0], car[1], (-1i64) as u64]) }.ok()?;
        (who[0] == me[0]).then_some([car[0], car[1]])
    }

    /// Starts a trip; the task itself is given by the next [`Self::drive_tick`].
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    pub(super) unsafe fn drive_start(&self) -> Result<String, String> {
        // SAFETY: forwarded.
        let done = unsafe { self.drive_begin() };
        // Said on the screen too: the key works without the menu.
        crate::knobs::show_notice(match &done {
            Ok(_) => "Autopilot on.".to_owned(),
            Err(why) => format!("Autopilot: {why}."),
        });
        done
    }

    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn drive_begin(&self) -> Result<String, String> {
        // SAFETY (all of these): forwarded.
        let me = unsafe { self.native(PLAYER_PED_ID, &[]) }?;
        if me[0] == 0 {
            return Err("no player reference".into());
        }
        let car = unsafe { self.at_the_wheel([me[0], me[1]]) }.ok_or("get in the driver's seat first")?;
        let to = unsafe { self.waypoint() }?.ok_or("no waypoint is set on the map")?;
        let here = unsafe { self.native(GET_ENTITY_COORDS, &[car[0], car[1], 0]) }?;
        let here = vector(here).ok_or("the car's place does not read")?;
        let to2 = [to[0], to[1]];
        let left = flat([here[0], here[1]], to2);
        let road = !matches!(doing(), Some(Mode::Boat | Mode::Air));
        let prefs = crate::deck::store::get().drive;
        *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Run {
            trip: Trip::new(to2, left, road),
            z: to[2],
            car,
            phase: Phase::Give,
            road,
            // The auto drive only starts on a road: until then the other way.
            way: if road && super::deck_mode::on_a_road() { Way::Free } else { Way::Task },
            waited: 0.0,
            ready: 0.0,
            rest: 0.0,
            held: false,
            found: None,
            left,
            goal: 0.0,
            mute: None,
            crawl: Crawl::default(),
            ended: false,
            tuned: Instant::now(),
            prefs,
            cruise: 0.0,
            looked: Instant::now(),
        });
        AUTOPILOT.store(true, Ordering::Relaxed);
        Ok(format!("Driving you to the waypoint ({:.0}, {:.0}), {left:.0} m, {prefs:?}.", to[0], to[1]))
    }

    /// Hands the wheel back.
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    pub(super) unsafe fn drive_stop(&self) {
        let mut was = RUN.lock().unwrap_or_else(|e| e.into_inner()).take();
        AUTOPILOT.store(false, Ordering::Relaxed);
        // SAFETY: forwarded.
        unsafe { self.drive_let_go(was.as_mut()) };
        // SAFETY: forwarded.
        if let Ok(me) = unsafe { self.native(PLAYER_PED_ID, &[]) }
            && me[0] != 0
            && was.is_none_or(|r| r.held)
        {
            let _ = unsafe { self.native(CLEAR_PED_TASKS, &[me[0], me[1], 1, 0]) };
        }
    }

    /// Ends the game's auto drive and puts its switches back.
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn drive_let_go(&self, run: Option<&mut Run>) {
        // SAFETY: forwarded; it takes nothing.
        let _ = unsafe { self.native(RELEASE_AUTO_DRIVE, &[]) };
        let Some(found) = run.and_then(|r| r.found.take()) else { return };
        let Some(orders) = super::deck_mode::orders() else { return };
        let mut now = [0u8; 2];
        if mem::read(orders + HIDE, &mut now) {
            let back = [now[0] & !NO_PROMPTS | found[0] & NO_PROMPTS, now[1] & !OWN_SPEED | found[1] & OWN_SPEED];
            mem::write(orders + HIDE, &back);
        }
    }

    /// The auto drive's speed, its own prompts out of the way.
    fn drive_order(&self, run: &mut Run, speed: f32) {
        let Some(orders) = super::deck_mode::orders() else { return };
        let mut now = [0u8; 2];
        if !mem::read(orders + HIDE, &mut now) {
            return;
        }
        run.found.get_or_insert(now);
        run.goal = speed;
        mem::write(orders, &speed.to_bits().to_le_bytes());
        let want = [now[0] | NO_PROMPTS, now[USE - HIDE] | OWN_SPEED];
        if want != now {
            mem::write(orders + HIDE, &want);
        }
    }

    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn drive_task(&self, me: [u64; 2], run: &mut Run, left: f32) {
        let p = run.prefs;
        let speed = p.cruise(left);
        run.cruise = speed;
        let call = |hash: u64, args: &[u64]| {
            // SAFETY: forwarded; the arguments are laid out as the handlers read them.
            if let Err(why) = unsafe { self.native(hash, args) } {
                log(&format!("autopilot: {why}"));
            }
        };
        if run.way == Way::Free {
            if std::mem::take(&mut run.held) {
                call(CLEAR_PED_TASKS, &[me[0], me[1], 1, 0]);
            }
            (run.waited, run.ready) = (0.0, 0.0);
            self.drive_order(run, speed.min(10.0));
            call(FORCE_AUTO_DRIVE, &[]);
            log(&format!("autopilot: hands free, {:.0} km/h, {left:.0} m to go", speed * 3.6));
            return;
        }
        // SAFETY: forwarded.
        unsafe { self.drive_let_go(Some(run)) };
        run.held = true;
        call(SET_DRIVER_ABILITY, &[me[0], me[1], f(1.0)]);
        call(SET_DRIVER_AGGRESSIVENESS, &[me[0], me[1], f(p.aggression())]);
        let mut flags = u64::from(p.flags());
        if run.trip.route {
            flags |= u64::from(GPS_ROUTE);
            call(TASK_VEHICLE_DRIVE_WANDER, &[me[0], me[1], run.car[0], run.car[1], f(speed), flags, 1]);
        } else {
            let [x, y] = run.trip.to.map(f32::to_bits);
            let xy = u64::from(x) | u64::from(y) << 32;
            // CptnMath's argument list.
            call(
                TASK_VEHICLE_DRIVE_TO_DESTINATION,
                &[me[0], me[1], run.car[0], run.car[1], xy, f(run.z), f(speed), flags, 1, f(4.0), f(5.0), 0, 0],
            );
        }
        call(SET_DRIVE_TASK_DRIVING_STYLE, &[me[0], me[1], flags]);
        call(SET_DRIVE_TASK_CRUISE_SPEED, &[me[0], me[1], f(speed)]);
        log(&format!(
            "autopilot: {} at {:.0} km/h, {} ({flags:#x}), {left:.0} m to go",
            if run.trip.route { "along the GPS route" } else { "to the point" },
            speed * 3.6,
            crate::deck::drive::STYLES[p.style.min(2)],
        ));
    }

    /// What is in front of the car: the next vehicle, or a wall it stands at.
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn drive_room(&self, car: [u64; 2], d: &super::deck_mode::Driver, pace: f32) -> Option<Room> {
        let along = |far: f32| [d.at[0] + d.ahead[0] * far, d.at[1] + d.ahead[1] * far, d.high + d.climb * far + 0.2];
        // From behind the bumper: one may be touching it.
        let from = along(d.front - 0.4);
        // SAFETY (all of these): forwarded; the references are the title's.
        let (end, hit) = unsafe { self.sbx_probe_past(from, along(d.front + sight(pace)), car) }?;
        let gap = sub3(end, from);
        let gap = (dot3(gap, gap).sqrt() - 0.4).max(0.0);
        if hit[0] != 0 && unsafe { self.aim_yes(IS_ENTITY_A_VEHICLE, &[hit[0], hit[1]]) } {
            let speed = unsafe { self.native(GET_ENTITY_SPEED, &[hit[0], hit[1]]) }.ok()?;
            return Some(Room { gap, speed: f32::from_bits(speed[0] as u32) }).filter(|r| r.speed.is_finite());
        }
        // Further away it may be the next hill.
        (gap < 2.0).then_some(Room { gap, speed: 0.0 })
    }

    /// Keeps the game's auto drive at the chosen speed and manners: its own
    /// are each road's speed and every red light. Every frame. False: it is
    /// not on.
    ///
    /// # Safety
    /// As [`Self::waypoint`].
    unsafe fn drive_tune(&self, run: &mut Run, speed: f32) -> bool {
        let dt = run.tuned.elapsed().as_secs_f32().min(0.2);
        run.tuned = Instant::now();
        let Some((auto, worker)) = super::deck_mode::auto_drive() else { return false };
        let set = |at: usize, to: u32| match mem::read_u32(at) {
            // Where the game's own natives write them too, and checked.
            Some(now) if now != to => mem::write(at, &to.to_le_bytes()),
            _ => false,
        };
        let mut new = false;
        for task in [Some(auto), worker].into_iter().flatten() {
            if let Some(now) = mem::read_u32(task + MANNERS) {
                new |= set(task + MANNERS, now & GPS_ROUTE | run.prefs.flags());
            }
            set(task + SPEED, speed.to_bits());
        }
        // The ones below take their manners from above when they are made, and
        // that is before ours are there: they went on braking for people, cars,
        // lights and stop signs against the speed ordered here, and the car
        // crawled. Their speeds stay their own.
        for task in worker.into_iter().flat_map(super::deck_mode::hands).flatten() {
            if let Some(now) = mem::read_u32(task + MANNERS)
                && set(task + MANNERS, now & (GPS_ROUTE | 0x0002_0000) | run.prefs.flags())
            {
                // Once for each sort: the game may put them back every frame.
                static LAST: AtomicU32 = AtomicU32::new(0);
                if LAST.swap(now, Ordering::Relaxed) != now {
                    log(&format!("autopilot: the driver kept manners {now:#x}, given ours"));
                }
            }
        }
        run.ended = worker.is_some_and(super::deck_mode::pulled_up);
        if new {
            log(&format!("autopilot: hands free is on, manners {:#x}, worker {}", run.prefs.flags(), worker.is_some()));
        }
        run.cruise = speed;
        // The gas follows one number here: what the driver wants for the road
        // ahead, and no more than the corner allows.
        let driver = worker.and_then(super::deck_mode::driver);
        // SAFETY (all below): forwarded; the car is the one just sat in.
        let car = run.car;
        let pace = unsafe { self.native(GET_ENTITY_SPEED, &[car[0], car[1]]) }.map_or(0.0, |r| f32::from_bits(r[0] as u32));
        let room = driver.and_then(|d| unsafe { self.drive_room(car, &d, pace) });
        let free = match driver {
            Some(d) => {
                run.mute = None;
                run.prefs.free(speed, d.speed, bend(d.at, d.ahead, d.point), d.ends)
            }
            // No word from it: it is about to say, or it wants to stand.
            None if run.mute.get_or_insert_with(Instant::now).elapsed().as_secs_f32() < 0.4 => run.goal.min(speed),
            None => 0.0,
        };
        let goal = behind(free, room);
        self.drive_order(run, goal);
        // With the menu open the game may stand still.
        let nudge = if crate::is_open() || driver.is_none() { Nudge::No } else { run.crawl.look(dt, pace, free, room) };
        match nudge {
            Nudge::Push(to) => {
                let _ = unsafe { self.native(SET_VEHICLE_FORWARD_SPEED, &[car[0], car[1], f(to), 0]) };
            }
            // Careful waits its turn.
            Nudge::Around if run.prefs.style > 0 => {
                log(&format!("autopilot: {room:.1?} in the way, backing off"));
                unsafe { self.drive_let_go(Some(run)) };
                run.phase = Phase::BackUp(Instant::now() + std::time::Duration::from_millis(1200));
            }
            _ => {}
        }
        if crate::deck::aim::say_now() {
            log(&format!(
                "autopilot: {:.0} km/h, ordered {:.0} of {:.0}, {nudge:.1?}, ahead {room:.1?}, {driver:.1?}",
                pace * 3.6,
                goal * 3.6,
                speed * 3.6
            ));
        }
        true
    }

    /// Watches the trip, four times a second.
    ///
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn drive_tick(&self) {
        if !AUTOPILOT.load(Ordering::Relaxed) {
            return;
        }
        let mut lock = RUN.lock().unwrap_or_else(|e| e.into_inner());
        let Some(run) = lock.as_mut() else { return };
        // The speed is looked after every frame, the trip less often.
        let on = matches!(run.phase, Phase::Drive) && run.way == Way::Free && {
            let speed = run.prefs.cruise(run.left);
            // SAFETY: forwarded.
            unsafe { self.drive_tune(run, speed) }
        };
        if on {
            run.waited = 0.0;
        }
        let every = if matches!(run.phase, Phase::Drive) { 0.25 } else { 0.1 };
        let dt = run.looked.elapsed().as_secs_f32();
        if dt < every && !matches!(run.phase, Phase::Give) {
            return;
        }
        run.looked = Instant::now();
        // SAFETY (every native below): forwarded; each reference was just
        // given by the title or is still the car the player sits in.
        let over = unsafe { self.drive_watch(run, dt.min(1.0)) };
        if let Some(why) = over {
            drop(lock);
            log(&format!("autopilot: over, {why}"));
            crate::knobs::show_notice(format!("Autopilot off: {why}."));
            unsafe { self.drive_stop() };
        }
    }

    /// Some: the trip is over, and why.
    ///
    /// # Safety
    /// As [`Self::drive_tick`].
    unsafe fn drive_watch(&self, run: &mut Run, dt: f32) -> Option<&'static str> {
        // SAFETY (all of these): forwarded.
        let me = unsafe { self.native(PLAYER_PED_ID, &[]) }.ok().filter(|m| m[0] != 0)?;
        let me = [me[0], me[1]];
        if unsafe { self.native(IS_PED_DEAD_OR_DYING, &[me[0], me[1], 1]) }.is_ok_and(|r| r[0] & 0xFF != 0) {
            return Some("the player is down");
        }
        if unsafe { self.at_the_wheel(me) } != Some(run.car) {
            return Some("no longer at the wheel");
        }
        let car = run.car;
        let push = |v: f32| {
            let _ = unsafe { self.native(SET_VEHICLE_FORWARD_SPEED, &[car[0], car[1], f(v), 0]) };
        };
        let speed = unsafe { self.native(GET_ENTITY_SPEED, &[car[0], car[1]]) }.ok().map(|r| f32::from_bits(r[0] as u32))?;
        let here = vector(unsafe { self.native(GET_ENTITY_COORDS, &[car[0], car[1], 0]) }.ok()?)?;
        let here = [here[0], here[1]];
        let left = flat(here, run.trip.to);
        run.left = left;
        match run.phase {
            Phase::Brake(until) => {
                if speed < 1.0 || Instant::now() > until {
                    push(0.0);
                    return Some("arrived");
                }
                push(speed * 0.8);
                return None;
            }
            Phase::BackUp(until) => {
                if Instant::now() < until {
                    push(-4.0);
                    return None;
                }
                push(0.0);
                run.phase = Phase::Give;
            }
            _ => {}
        }
        let waypoint = unsafe { self.waypoint() }.ok()?;
        if let Some(w) = waypoint
            && flat([w[0], w[1]], run.trip.to) > 25.0
        {
            // Moved on the map: there instead.
            let to = [w[0], w[1]];
            run.trip = Trip::new(to, flat(here, to), run.road);
            run.z = w[2];
            run.phase = Phase::Give;
            return None;
        }
        let now = crate::deck::store::get().drive;
        if now.style != run.prefs.style && run.way == Way::Task {
            run.phase = Phase::Give;
        }
        run.prefs = now;
        if matches!(run.phase, Phase::Give) {
            unsafe { self.drive_task(me, run, left) };
            run.phase = Phase::Drive;
            return None;
        }
        // As near as the roads go.
        if run.way == Way::Free && run.ended && speed < 1.0 && left < crate::deck::drive::NEAR {
            return Some("arrived");
        }
        // With the menu open the game may stand still: that is not stuck.
        let mut dt = if crate::is_open() { 0.0 } else { dt };
        if run.way == Way::Free {
            run.waited += dt;
            if run.waited > 1.5 {
                log("autopilot: hands free does not start here; the old way until it does");
                (run.way, run.phase, run.rest) = (Way::Task, Phase::Give, 6.0);
                return None;
            }
            if run.waited > dt {
                // It may have stopped for being there: only that is looked at.
                dt = 0.0;
            }
        } else if run.road && run.trip.route {
            run.rest -= dt;
            run.ready = if super::deck_mode::on_a_road() { run.ready + dt } else { 0.0 };
            if run.ready > 0.7 && run.rest <= 0.0 {
                (run.way, run.phase) = (Way::Free, Phase::Give);
                return None;
            }
        }
        match run.trip.step(dt, left, speed, waypoint.map(|w| [w[0], w[1]]), now.style == 0) {
            Step::Go => {
                let want = now.cruise(left);
                if run.way == Way::Task && (want - run.cruise).abs() > 1.0 {
                    run.cruise = want;
                    let _ = unsafe { self.native(SET_DRIVE_TASK_CRUISE_SPEED, &[me[0], me[1], f(want)]) };
                }
            }
            Step::Arrived => {
                unsafe { self.drive_let_go(Some(run)) };
                run.phase = Phase::Brake(Instant::now() + std::time::Duration::from_secs(3));
            }
            Step::NoRoute => {
                log("autopilot: the GPS route leads no closer");
                run.way = Way::Task;
                run.phase = Phase::Give;
            }
            Step::Again { back } => {
                log(&format!("autopilot: standing still, trying again (backing up: {back})"));
                run.phase = if back || run.way == Way::Free {
                    if run.way == Way::Free {
                        unsafe { self.drive_let_go(Some(run)) };
                    } else {
                        let _ = unsafe { self.native(CLEAR_PED_TASKS, &[me[0], me[1], 1, 0]) };
                    }
                    Phase::BackUp(Instant::now() + std::time::Duration::from_millis(1500))
                } else {
                    Phase::Give
                };
            }
            Step::Stop(why) => return Some(why),
        }
        None
    }
}
