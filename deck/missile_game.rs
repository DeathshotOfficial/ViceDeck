// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Missiles that follow a plane or helicopter, the half inside the game. The
//! missile itself is ViceDeck's own: flown and drawn here, and only what it
//! does when it arrives is the game's.

use super::*;
use crate::deck::aim::Motion;
use crate::deck::keys::Mode;
use crate::deck::missile::{self, Flight, Marks, Missile, Smoke, V};
use crate::deck::sound::{self, Sound};
use crate::deck::store;

#[path = "fall_game.rs"]
mod fall;
#[path = "push_game.rs"]
mod push;
#[path = "heli_game.rs"]
mod heli;
#[path = "car_game.rs"]
mod car;

/// Whether the engine runs (called on a script thread, as all here).
const ENGINE_RUNNING: u64 = 0xD336_13CF_E552_CF8A;

/// The title's look for an effect by its key, which makes it when there is
/// none (`aircraft_game` says more about it), and what sets a new one going.
/// The title does the same for the effects its scripts put into the world.
const EFFECT: (usize, [u8; 16]) =
    (0x5_8310, [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x60, 0x48, 0x89]);
const BEGIN: (usize, [u8; 16]) =
    (0xB6_C9D0, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x48, 0xB2, 0x01, 0x48, 0x89, 0xCE, 0xE8, 0xC0, 0xA9, 0x53, 0x04]);
/// In an effect: how it lies in the world (three rows and a place), and that
/// it hangs on nothing.
const LIES: usize = 0x190;
const FREE: usize = 0x400;
// 118025F and 118026C set both before BEGIN. B6CA98 reads the time
// multiplier once. 51217F reads the size on each update.
const SIZE: usize = 0x35C;
const RATE: usize = 0x364;
const TIME_SCALE: (usize, [u8; 16]) =
    (0xB6_CA98, [0xc5, 0xea, 0x59, 0x86, 0x64, 3, 0, 0, 0xc5, 0xfa, 0x11, 0x86, 0x60, 3, 0, 0]);
/// How far an effect is to be taken to have moved, metres: by that the title
/// counts what it leaves behind. Less than nought, as it begins: by how far it
/// did. And where the title reads it.
const COUNTED: usize = 0x398;
const COUNTS: (usize, [u8; 16]) =
    (0x67_35CA, [0xc5, 0xfa, 0x10, 0xa3, 0x98, 0x03, 0, 0, 0xc5, 0xe8, 0x54, 0xdb, 0xc5, 0xe8, 0x57, 0xd2]);

struct Shot {
    m: Missile,
    /// A number no other shot has.
    number: u64,
    /// Whom it follows: the entity, the game's reference to it, its movement.
    after: Option<(usize, [u64; 2], Motion)>,
}

struct State {
    clock: u32,
    /// What is being locked on to, for how long, last seen past walls.
    lock: Option<(usize, [u64; 2], f32, u64)>,
    shots: Vec<Shot>,
    down: bool,
    fired: Option<std::time::Instant>,
    /// The aircraft flown, and whether it has weapons.
    craft: (usize, bool),
    /// Whether its engine runs, and how it moves.
    runs: bool,
    own: Motion,
    /// How fast it flies, metres a second, and which way.
    speed: f32,
    v: V,
    /// How many were fired.
    count: u64,
    /// How its smoke is laid, read anew with every shot.
    smoke: Smoke,
    /// The last picture anything was here to be drawn.
    drawn: Option<std::time::Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    clock: 0,
    lock: None,
    shots: Vec::new(),
    down: false,
    fired: None,
    craft: (0, false),
    runs: false,
    own: Motion::NEW,
    speed: 0.0,
    v: [0.0; 3],
    count: 0,
    smoke: Smoke::USUAL,
    drawn: None,
});

/// The hash of the model it is.
fn kind(craft: usize) -> Option<u32> {
    mem::read_u64(craft + 0x20).and_then(|m| mem::read_u32(m as usize + 0x68))
}

/// Where the arms of one of our helicopters are; none: it is another aircraft.
pub(super) fn arms(craft: usize) -> Option<&'static crate::deck::gun::Arms> {
    let kind = if craft == 0 { None } else { kind(craft) }?;
    crate::deck::gun::ARMED.iter().find(|a| joaat(a.0) == kind).map(|a| a.1)
}

/// Whether the aircraft flown has a gun and rockets of ours, whether it can
/// fire our missiles, and whether it is one of ours whose wheels do not fold;
/// none while that is not known.
pub fn armament() -> Option<(bool, bool, bool)> {
    let craft = STATE.try_lock().ok()?.craft;
    let ours = arms(craft.0).is_some();
    let fixed = ours && super::super::aircraft_game::nozzle::wheels(craft.0).is_none();
    Some((ours && craft.1, craft.0 != 0 && craft.1 && store::get().missiles, fixed))
}

pub(super) fn armed(base: usize, craft: usize) -> bool {
    // An aircraft with weapons has joints they are fired from.
    let joints = ["weapon_1a", "weapon_1b", "weapon_2a", "weapon_3a", "weapon_4a", "turret_1base"];
    if deck_aim::skeleton_of(base, craft).is_some_and(|s| joints.iter().any(|j| deck_aim::bone(s, j).is_some())) {
        return true;
    }
    // The Buzzard's are named otherwise.
    arms(craft).is_some() || kind(craft).is_some_and(|k| ["buzzard", "hunter", "savage", "annihilator", "valkyrie", "hydra"].iter().any(|n| joaat(n) == k))
}

/// The game's own fire and smoke of a missile, at `m`'s tail for this picture:
/// what is not asked for again goes out by itself, and its smoke drifts off.
/// `false` when the game does not have it now.
///
/// # Safety
/// On a script thread.
unsafe fn trail(base: usize, number: u64, m: &Missile, smoke: Smoke) -> bool {
    static KNOWN: OnceLock<(bool, bool, bool)> = OnceLock::new();
    let same = |p: &(usize, [u8; 16])| mem::read_vec(base + p.0, 16).as_deref() == Some(&p.1[..]);
    let &(known, tune, counts) = KNOWN.get_or_init(|| (same(&EFFECT) && same(&BEGIN), same(&TIME_SCALE), same(&COUNTS)));
    if !known {
        return false;
    }
    #[repr(align(16))]
    struct Key([u64; 4]);
    // No entity; an owner's mark of ours; the shot.
    let key = Key([0x1_FFFF, 0x5644_0000, number, 0]);
    let mut new = 0u8;
    // SAFETY: the bytes both begin with are the ones known; the arguments are
    // those the title gives for an effect of a script's, on the same thread.
    unsafe {
        let look: unsafe extern "win64" fn(*const u64, u32, *mut u8, u32, u8, u32) -> usize = std::mem::transmute(base + EFFECT.0);
        let effect = look(key.0.as_ptr(), joaat("proj_trail_missile"), &raw mut new, 0, 0, 0);
        if !mem::plausible_ptr(effect) || !effect.is_multiple_of(16) {
            return false;
        }
        let mut lies = [0u8; 64];
        for (to, v) in lies.chunks_exact_mut(4).zip(m.frame().as_flattened()) {
            to.copy_from_slice(&v.to_le_bytes());
        }
        if !mem::write(effect + LIES, &lies) || !mem::write(effect + FREE, &[2]) {
            return false;
        }
        // One persistent effect per missile. Its own distance rate fills
        // the space between frames. Leave stock settings on unknown code.
        if tune {
            mem::write(effect + SIZE, &smoke.size(m.gone()).to_le_bytes());
            if new == 1 {
                mem::write(effect + RATE, &smoke.time.to_le_bytes());
            }
        }
        if counts {
            mem::write(effect + COUNTED, &(m.went * smoke.puffs).to_le_bytes());
        }
        if new == 1 {
            let begin: unsafe extern "win64" fn(usize) = std::mem::transmute(base + BEGIN.0);
            begin(effect);
        }
    }
    true
}

/// How an entity lies: right, ahead and up.
pub(super) fn axes(entity: usize) -> Option<[V; 3]> {
    let b = mem::read_vec(entity + 0x40, 48)?;
    let at = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let rows: [V; 3] = std::array::from_fn(|r| std::array::from_fn(|c| at(r * 16 + c * 4)));
    rows.iter().all(|r| (missile::long(*r) - 1.0).abs() < 0.05).then_some(rows)
}

/// What to draw on a picture `wide` units wide.
pub fn missile_marks(wide: f32) -> Option<Marks> {
    let base = deck_aim::base()?;
    let s = STATE.try_lock().ok()?;
    let view = deck_aim::view_at(base)?;
    let height = deck_aim::view_height()?;
    let spot = |p: V| missile::spot(p, view.pos, [view.right, view.ahead, view.up], height, wide);
    let target = s.lock.as_ref().and_then(|l| Some((spot(deck_aim::place(l.0)?)?, (l.2 / missile::LOCK).min(1.0))));
    // The game stands still, or its script does: nothing left hanging.
    let mine = s.drawn.is_some_and(|t| t.elapsed().as_secs_f32() < 0.4);
    let mut marks = Marks::default();
    if mine {
        (marks.target, marks.shots) = (target, s.shots.iter().map(|m| m.m.seen(&spot)).collect());
    }
    (heli::marks(&spot, &mut marks) || mine).then_some(marks)
}

impl Game {
    /// # Safety
    /// On a script thread, once a frame, as the aim assist's.
    pub(super) unsafe fn missile_tick(&self, frame: u64) {
        // Set once this is known to be the game it was made for.
        let Some(base) = deck_aim::base() else { return };
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let s = &mut *s;
        let clock = mem::read_u32(base + deck_aim::CLOCK_RVA).unwrap_or(0);
        let dt = clock.wrapping_sub(std::mem::replace(&mut s.clock, clock)) as f32 / 1000.0;
        if dt > 0.0 && dt <= 1.0 {
            // SAFETY: forwarded from this function's contract.
            unsafe { self.fall_tick(base, dt) };
        }
        let prefs = store::get();
        if dt > 1.0 {
            (s.lock, s.drawn) = (None, None);
            s.shots.clear();
            return;
        }
        if dt <= 0.0 {
            return;
        }
        // SAFETY (this and the natives below): forwarded from this
        // function's contract; every reference is one the title just gave.
        unsafe {
            self.missiles_fly(s, clock, dt);
            self.missile_aim(s, base, dt, frame, prefs.missile_key, prefs.missile_button);
            self.heli_tick(s, base, dt, frame);
            self.push_tick(s, base, dt, frame);
            self.car_tick(s, base, dt);
            // Include the launch position. Count the newest three only
            // after removing hits and adding this frame's new shot.
            for (i, shot) in s.shots.iter_mut().rev().filter(|x| x.m.burns()).enumerate() {
                if i >= missile::BURNING {
                    // Suppress new overlay puffs too, letting existing ones fade.
                    shot.m.lit = true;
                    continue;
                }
                let lit = trail(base, shot.number, &shot.m, s.smoke);
                if !shot.m.small && (shot.m.age == 0.0 || shot.m.lit != lit) {
                    log(&format!("missile: the game's own fire and smoke: {lit}"));
                }
                shot.m.trail_available(lit);
            }
        }
        s.drawn = (s.lock.is_some() || !s.shots.is_empty()).then(std::time::Instant::now);
    }

    unsafe fn missiles_fly(&self, s: &mut State, clock: u32, dt: f32) {
        let own = s.craft.0;
        let shots = std::mem::take(&mut s.shots);
        for mut shot in shots {
            if shot.m.over {
                shot.m.fly(dt, None);
                if !shot.m.smoke.is_empty() {
                    s.shots.push(shot);
                }
                continue;
            }
            // SAFETY: as the caller's.
            let same = shot.after.as_ref().is_some_and(|a| unsafe { self.entity_guid(a.0) } == a.1);
            if !same {
                shot.after = None;
            }
            let target = shot.after.as_mut().and_then(|a| {
                let at = deck_aim::place(a.0)?;
                Some((at, a.2.see(at, clock)))
            });
            let from = shot.m.at;
            let flight = shot.m.fly(dt, target);
            if flight == Flight::Hit {
                if let Some((_, g, _)) = shot.after {
                    // SAFETY: as the caller's; vehicle, audible, invisible,
                    // nobody's doing.
                    let done = unsafe { self.native(EXPLODE_VEHICLE, &[g[0], g[1], 1, 0, 0, 0]) };
                    log(&format!("missile: hit after {:.1} s, the game's explosion: {}", shot.m.age, done.is_ok()));
                }
                shot.m.over = true;
                s.shots.push(shot);
                continue;
            }
            // Something in the way: not the one who fired it.
            // SAFETY: as the caller's.
            let mine = if own == 0 { [0; 2] } else { unsafe { self.entity_guid(own) } };
            let wall = unsafe { self.sbx_probe_past(from, shot.m.at, mine) };
            if wall.is_some() || flight == Flight::Spent {
                let at = wall.map_or(shot.m.at, |w| w.0);
                // SAFETY: as the caller's; a rocket's kind of explosion.
                unsafe { self.goes_off(at, 38, 1.0, if shot.m.small { 0.35 } else { 1.0 }) };
                if !shot.m.small {
                    log(&format!("missile: ended after {:.1} s, {}", shot.m.age, if wall.is_some() { "it met something" } else { "burnt out" }));
                }
                shot.m.over = true;
                s.shots.push(shot);
                continue;
            }
            s.shots.push(shot);
        }
    }

    unsafe fn missile_aim(&self, s: &mut State, base: usize, dt: f32, frame: u64, key: usize, button: usize) {
        let bit = missile::BUTTON_BITS[button % missile::BUTTON_BITS.len()];
        let by_key = crate::poll::down(missile::KEY_CODES[key % missile::KEY_CODES.len()]);
        let down = by_key || crate::deck::aim::pressed(bit);
        let press = missile::pressed(&mut s.down, down);
        let craft = mem::read_u64(base + LOCAL_PED_RVA)
            .and_then(|me| deck_mode::vehicle_of(base, me as usize))
            .filter(|v| deck_mode::kind_of(*v) == Some(Mode::Air));
        let Some(craft) = craft else {
            (s.lock, s.craft) = (None, (0, false));
            return;
        };
        if s.craft.0 != craft {
            s.craft = (craft, armed(base, craft));
            (s.runs, s.own) = (false, Motion::NEW);
            log(&format!("missile: in an aircraft, weapons: {}", s.craft.1));
        }
        s.v = deck_aim::place(craft).map_or([0.0; 3], |at| s.own.see(at, s.clock));
        s.speed = missile::long(s.v);
        // Nothing locks or leaves before the engine runs.
        if !s.runs || frame.is_multiple_of(10) {
            // SAFETY: as the caller's. Without the title's answer: it runs.
            let runs = unsafe { self.native(ENGINE_RUNNING, &self.entity_guid(craft)) }.map_or(true, |r| r[0] & 0xFF != 0);
            if s.runs != runs {
                log(&format!("missile: the engine runs, the game says: {runs}"));
            }
            s.runs = runs;
            super::super::aircraft_game::nozzle::engine(craft, runs);
        }
        // Switched off: no missiles, but guns, speed and steering go on.
        let view = deck_aim::view_at(base).filter(|_| store::get().missiles && s.craft.1 && s.runs && crate::poll::focused() && !crate::is_open());
        let Some(view) = view else {
            s.lock = None;
            return;
        };
        let off = |at: V| view.wide(at).filter(|(_, far)| *far < missile::REACH);
        // Kept a little beyond where it was picked, or it would flicker.
        let keep = s.lock.is_some_and(|l| {
            frame < l.3 + 40
                && deck_aim::place(l.0).and_then(off).is_some_and(|(o, _)| o < missile::CONE * 1.4)
                // SAFETY: as the caller's.
                && unsafe { self.entity_guid(l.0) == l.1 && !self.aim_yes(IS_ENTITY_DEAD, &[l.1[0], l.1[1]]) }
        });
        if !keep {
            s.lock = None;
        }
        if s.lock.is_none() && frame.is_multiple_of(4) {
            // SAFETY: as the caller's.
            s.lock = unsafe { self.missile_find(craft, &off, view.pos) }.map(|(e, g)| (e, g, 0.0, frame));
        }
        if let Some(l) = &mut s.lock {
            let was = l.2;
            l.2 += dt;
            if was < missile::LOCK && l.2 >= missile::LOCK {
                sound::play(Sound::Lock, 1.0, 0.0, 1.0);
            }
            if frame.is_multiple_of(6)
                && let Some(at) = deck_aim::place(l.0)
                // SAFETY: as the caller's.
                && unsafe { self.missile_sees(view.pos, at, l.1, craft) }
            {
                l.3 = frame;
            }
        }
        let ready = s.fired.is_none_or(|t| t.elapsed().as_secs_f32() > 0.6) && s.shots.iter().filter(|x| !x.m.over && !x.m.small).count() < 6;
        // On the phone and in the weapon wheel the button is theirs.
        if press && ready && (by_key || plays())
            && let Some(at) = deck_aim::place(craft)
        {
            s.fired = Some(std::time::Instant::now());
            // SAFETY: as the caller's.
            let says = unsafe { self.native(GET_ENTITY_FORWARD_VECTOR, &self.entity_guid(craft)) }.ok().map(|r| {
                [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
            });
            // How it lies, as long as the game agrees where its nose points.
            let axes = axes(craft)
                .filter(|a| says.is_some_and(|n| missile::dot(a[1], n) > 0.95))
                .unwrap_or([view.right, says.filter(|n| (missile::long(*n) - 1.0).abs() < 0.1).unwrap_or(view.ahead), view.up]);
            let from = missile::leaves(at, axes, arms(craft).map_or(missile::LEAVES, |a| a.racks), s.count % 2 == 1);
            s.count += 1;
            // To try other smoke without a new ViceDeck.
            s.smoke = std::fs::read_to_string(crate::deck::home::dir().join("aircraft").join("missile.smoke.txt"))
                .ok()
                .and_then(|t| Smoke::read(&t))
                .unwrap_or(Smoke::USUAL);
            let after = s.lock.filter(|l| l.2 >= missile::LOCK).map(|l| (l.0, l.1, Motion::NEW));
            log(&format!("missile: fired, {}", if after.is_some() { "locked" } else { "not locked" }));
            s.shots.push(Shot { m: Missile::new(from, axes[1], s.speed), number: s.count, after });
            sound::play(Sound::Launch, 1.0, if s.count % 2 == 0 { -0.35 } else { 0.35 }, 1.0);
            // Whether the game does something with that button as well: for the
            // log, once.
            static TOLD: AtomicBool = AtomicBool::new(false);
            if !by_key && !TOLD.swap(true, Ordering::Relaxed)
                && let Some(table) = crate::game::buttons()
            {
                let place = if bit == 0x04 { crate::deck::padmap::A } else { crate::deck::padmap::RIGHT };
                let also: Vec<String> = table.iter().filter(|(_, b)| **b >> place & 1 != 0).map(|(a, _)| format!("{a:08X}")).collect();
                log(&format!("missile: the game has this button for {} things of its own: {}", also.len(), also.join(" ")));
            }
        }
    }

    unsafe fn missile_sees(&self, from: V, at: V, guid: [u64; 2], craft: usize) -> bool {
        // SAFETY: forwarded from the caller.
        let own = unsafe { self.entity_guid(craft) };
        // SAFETY: as above.
        unsafe { self.sbx_probe_past(from, at, own) }.is_none_or(|(end, hit)| hit == guid || missile::long(missile::sub(end, at)) < 25.0)
    }

    /// The aircraft in the air nearest to the middle of the view.
    unsafe fn missile_find(&self, craft: usize, off: &dyn Fn(V) -> Option<(f32, f32)>, eye: V) -> Option<(usize, [u64; 2])> {
        let (storage, stride, slots, capacity) = self.vehicle_pool()?;
        let mut all: Vec<(f32, usize, V)> = Vec::new();
        for (i, &slot) in self.pool_slots(capacity, slots)?.iter().enumerate() {
            let e = storage + i * stride as usize;
            if slot & 0x1FFFF != 0x1FFFF || e == craft {
                continue;
            }
            let Some(at) = deck_aim::place(e) else { continue };
            let Some((o, _)) = off(at).filter(|(o, far)| *o < missile::CONE && *far > 60.0) else { continue };
            if deck_mode::kind_of(e) == Some(Mode::Air) {
                all.push((o, e, at));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let parked = store::get().missile_parked;
        let near: Vec<_> = all
            .into_iter()
            .take(12)
            .map(|(_, e, at)| {
                // SAFETY: forwarded from the caller; the title's own reference
                // to a live entity.
                let g = unsafe { self.entity_guid(e) };
                // SAFETY: as above.
                (e, at, g, g[0] != 0 && unsafe { self.aim_yes(IS_ENTITY_IN_AIR, &[g[0], g[1]]) })
            })
            .collect();
        // Whoever flies first, then those on the ground.
        let order = near.iter().filter(|n| n.3).chain(near.iter().filter(|n| parked && !n.3));
        order.copied().find_map(|(e, at, g, _)| {
            // SAFETY: as above.
            unsafe {
                (g[0] != 0
                    && !self.aim_yes(IS_ENTITY_DEAD, &[g[0], g[1]])
                    && self.missile_sees(eye, at, g, craft))
                .then_some((e, g))
            }
        })
    }
}

#[test]
#[ignore = "needs the game's image"]
fn missile_effect_addresses_match() {
    let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
    for (at, bytes) in [EFFECT, BEGIN, TIME_SCALE, COUNTS] {
        assert_eq!(image[at..at + bytes.len()], bytes);
    }
    assert_eq!(joaat("proj_trail_missile"), 0xDD6C_D84F);
}
