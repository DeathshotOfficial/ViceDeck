// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Aim assist, the half inside the game: who is near the crosshair, who can
//! be seen, and where they are now. A child module of the trainer's
//! `actions`, so it reads the game with the trainer's own checked readers
//! without that file changing.

use super::*;
use crate::deck::aim::{self, Motion, Prefs, Trust, Turn};
use crate::deck::look;

/// A person's places on their live skeleton. The title poses fewer bones the
/// further away somebody is and changes that as it goes, so this is looked up
/// anew every frame.
#[derive(Clone, Copy)]
struct Bones {
    skeleton: usize,
    /// How many bones it had then: another number, another skeleton.
    all: usize,
    head: Option<usize>,
    neck: Option<usize>,
    spine: Option<usize>,
    chest: Option<usize>,
}

/// Where the middle of the head is, seen from the topmost bone of the spine:
/// along it, and a little to its front.
const HEAD_FROM_SPINE: [f32; 3] = [0.385, 0.105, 0.0];

/// `v` turned by the rotation `q` (x, y, z, w).
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross(u, v).map(|c| c * 2.0);
    let c = cross(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + c[i])
}

struct Target {
    entity: usize,
    guid: [u64; 2],
    bones: Option<Bones>,
    /// Last seen past walls, in frames.
    seen: u64,
}

struct Aim {
    target: Option<Target>,
    looked: u64,
    fired: u64,
    /// The last one fell, and aim is still held since.
    done: bool,
    /// The weapon in hand, as last asked, and how fast its bullets fly.
    armed: Option<u32>,
    bullet: Option<f32>,
    /// The last shot from a vehicle.
    shot: Option<std::time::Instant>,
}

/// What the camera is to turn to, left by the script's thread for the
/// camera's own.
struct Goal {
    entity: usize,
    /// What carries them: they themselves, or their vehicle.
    mover: usize,
    /// How fast the shot flies, unless the game leads it.
    bullet: Option<f32>,
    bones: Option<Bones>,
    part: usize,
    strength: f32,
    until: std::time::Instant,
}

static GOAL: Mutex<Option<Goal>> = Mutex::new(None);
/// The weapon's kick is held back until then.
static STEADY: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// One camera's look. The aiming camera and the one it takes over from are
/// both turned while they blend, each from where it is itself.
#[derive(Clone, Copy)]
struct Cam {
    block: usize,
    clock: u32,
    entity: usize,
    /// The kick that is turned away already.
    held: [f32; 2],
    /// Eases off when turning does not bring the view closer.
    trust: Trust,
    turn: [f32; 2],
}

impl Cam {
    const NEW: Cam = Cam { block: 0, clock: 0, entity: 0, held: [0.0; 2], trust: Trust::NEW, turn: [0.0; 2] };
}

struct Turning {
    /// For a camera whose inside is not known.
    turn: Turn,
    entity: usize,
    facing: Option<[f32; 3]>,
    at: Option<std::time::Instant>,
    /// The game's clock, the camera and the turn of the last look: a second
    /// camera blending in at the same moment turns the same.
    last: (u32, usize, [f32; 2]),
    /// The moment being looked at: the clock, how long since the one before,
    /// where the player stands and stood then.
    moment: (u32, f32, Option<[f32; 3]>, Option<[f32; 3]>),
    /// How who is aimed at moves: who, their movement, metres per second, and
    /// how far that takes them until the next look and until the shot is there.
    motion: (usize, Motion),
    speed: [f32; 3],
    step: [f32; 3],
    lead: [f32; 3],
    /// Whom the last look was at, and the spot it aimed for.
    aimed: Option<(usize, [f32; 3], std::time::Instant)>,
    cams: [Cam; 4],
    /// For the log: the shown camera's trust.
    trust: f32,
    /// For the log: how far off before the turn, the turn, the kick.
    said: [[f32; 2]; 3],
}

static TURNING: Mutex<Turning> = Mutex::new(Turning {
    turn: Turn::NONE,
    entity: 0,
    facing: None,
    at: None,
    last: (0, 0, [0.0; 2]),
    moment: (0, 1.0, None, None),
    motion: (0, Motion::NEW),
    speed: [0.0; 3],
    step: [0.0; 3],
    lead: [0.0; 3],
    aimed: None,
    cams: [Cam::NEW; 4],
    trust: 1.0,
    said: [[0.0; 2]; 3],
});

/// The function that fills each camera's look with the stick's turn, and the
/// game's clock beside it, as the port's own mouse aim knows them.
const LOOK_RVA: usize = 0x00E4_E3D0;
pub(super) const CLOCK_RVA: usize = 0x0ABB_EF40;
/// The camera's aiming part that the look lies in, and the table that tells
/// it from others.
const LOOK_IN_RIG: usize = 0xA70;
const RIG_TABLE_RVA: usize = 0x065B_8C00;
/// The middle of the swing, above the player's own middle.
const PIVOT: f32 = 0.42;

/// The aiming part of the camera, read once a look.
struct Rig {
    b: Vec<u8>,
    /// Where the last look ended.
    was: [f32; 2],
}

impl Rig {
    fn read(base: usize, block: usize) -> Option<Rig> {
        let rig = block.checked_sub(LOOK_IN_RIG)?;
        if mem::read_u64(rig)? as usize != base + RIG_TABLE_RVA {
            return None;
        }
        let end = mem::read_vec(rig + 0x1C70, 8)?;
        let r = Rig { b: mem::read_vec(rig, 0x530)?, was: [float(&end, 0), float(&end, 4)] };
        r.was.iter().chain(&r.climb()).chain(&r.kick()).all(|v| v.is_finite() && v.abs() < 10.0).then_some(r)
    }

    fn at(&self, o: usize) -> f32 {
        float(&self.b, o)
    }

    /// What the weapon's shots add to the view for good, a look.
    fn climb(&self) -> [f32; 2] {
        [self.at(0x50) * self.at(0x4C), self.at(0x1F0) * self.at(0x1EC)]
    }

    /// The kick of the last shots, gone again a moment later.
    fn kick(&self) -> [f32; 2] {
        [self.at(0x390) * self.at(0x38C), self.at(0x528) * self.at(0x524)]
    }
}

fn float(b: &[u8], o: usize) -> f32 {
    b.get(o..o + 4).map_or(f32::NAN, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// After the game worked out a camera's turn: ours on top.
unsafe fn turned_look(block: usize) {
    // Never waits: a look missed is one frame.
    let Ok(goal) = GOAL.try_lock() else { return };
    let now = std::time::Instant::now();
    let goal = goal.as_ref().filter(|g| g.until > now);
    let steady = STEADY.try_lock().is_ok_and(|s| s.is_some_and(|t| t > now));
    let Ok(mut t) = TURNING.try_lock() else { return };
    // Nothing to do, and no kick left to give back.
    if goal.is_none() && !steady && t.cams.iter().all(|c| c.held == [0.0; 2]) {
        return;
    }
    let base = BASE.load(Ordering::Relaxed);
    let read = |at: usize| mem::read_u32(block + at).map(f32::from_bits).unwrap_or(0.0);
    // The game switched this camera's look off (a scene, a lock being
    // picked): it is not moved then.
    if mem::read_u32(block + 0x34C).unwrap_or(0) == 0
        || (read(0x20) == 0.0 && read(0x24) == 0.0)
        || (read(0x30) == 0.0 && read(0x34) == 0.0)
    {
        return;
    }
    let sane = |v: f32| if v.is_finite() { v } else { 0.0 };
    // What the stick or the mouse asks for: heading grows to the left, pitch
    // upwards.
    let own = [sane(read(0)), sane(read(4))];
    let clock = mem::read_u32(base + CLOCK_RVA).unwrap_or(0);
    if t.moment.0 != clock || clock == 0 {
        let dt = t.at.replace(now).map_or(1.0, |a| now.duration_since(a).as_secs_f32());
        let me = mem::read_u64(base + LOCAL_PED_RVA).and_then(|p| place(p as usize));
        (t.speed, t.step, t.lead) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        if let Some(g) = goal
            && let Some(at) = place(g.mover)
        {
            if t.motion.0 != g.mover {
                t.motion = (g.mover, Motion::NEW);
            }
            let picture = (clock.wrapping_sub(t.moment.0) as f32 / 1000.0).clamp(0.004, 0.15);
            let v = t.motion.1.see(at, clock);
            let wait = aim::ahead(me.map_or([0.0; 3], |me| sub3(at, me)), v, picture, g.bullet);
            (t.speed, t.step, t.lead) = (v, v.map(|c| c * picture), v.map(|c| c * wait));
        }
        t.moment = (clock, dt, me, t.moment.2.filter(|_| dt < 0.3).or(me));
    }
    let (_, dt, me, before) = t.moment;
    let rig = Rig::read(base, block);
    let turn = if rig.is_none() && t.last.0 == clock && t.last.1 != block && clock != 0 {
        t.last.2
    } else {
        let mouse = own[0].hypot(own[1]) / dt.max(0.004);
        let (lead, step) = (t.lead, t.step);
        let point = goal.and_then(|g| point_of(g.entity, g.bones, g.part).map(|p| (g, add3(p, lead))));
        if let Some((g, p)) = point {
            t.aimed = Some((g.entity, p, now));
        }
        let turn = match (rig, point) {
            (Some(rig), point) => {
                // This camera's own slot, or the one unused the longest.
                let slot = t.cams.iter().position(|c| c.block == block).unwrap_or_else(|| {
                    let old = (0..t.cams.len()).max_by_key(|i| clock.wrapping_sub(t.cams[*i].clock)).unwrap_or(0);
                    t.cams[old] = Cam { block, ..Cam::NEW };
                    old
                });
                let mut cam = t.cams[slot];
                if cam.clock == clock && clock != 0 {
                    // Asked twice in one moment: one answer.
                    cam.turn
                } else {
                    let kick = rig.kick();
                    // The view goes on from where the last look ended. The
                    // rig's own heading and pitch are no use here: they are
                    // brought up to that only after this, so they still lack
                    // the last turn, and steering by them turns twice and
                    // swings ever wider.
                    let climb = rig.climb();
                    let from = [rig.was[0] + climb[0], rig.was[1] + climb[1]];
                    let mut turn = own;
                    let onto = point.and_then(|(g, to)| {
                        let (me, before, view) = (me?, before?, view_at(base)?);
                        let up = |p: [f32; 3]| [p[0], p[1], p[2] + PIVOT];
                        // The picture's own direction: this camera may not be
                        // the one that is shown.
                        let shown = [(-view.ahead[0]).atan2(view.ahead[1]), view.ahead[2].clamp(-1.0, 1.0).asin()];
                        let arm = aim::arm(view.pos, up(before), shown);
                        // Further out than any shoulder: the view is not on
                        // the player at all.
                        (dot3(arm, arm) < 12.0 * 12.0).then(|| {
                            let want = aim::view_onto(to, up(me), arm, shown);
                            // How far the target's own movement turns it.
                            let was = aim::view_onto(sub3(to, step), up(me), arm, shown);
                            (g, want, [aim::wrap(want[0] - was[0]), want[1] - was[1]], shown)
                        })
                    });
                    if let Some((g, want, drift, shown)) = onto {
                        let off = [aim::wrap(want[0] - from[0]), want[1] - from[1]];
                        if cam.entity != g.entity || dt > 0.3 {
                            (cam.entity, cam.trust) = (g.entity, Trust::NEW);
                        }
                        let k = aim::share(g.strength, dt) * cam.trust.look(rig.was);
                        let leave = aim::leave(mouse, aim::along(own, drift));
                        // The player's own hand first, the rest is the
                        // assist's: along with them, and closer by `k`.
                        turn = std::array::from_fn(|i| {
                            own[i] * (1.0 - leave) + (drift[i] + (off[i] - drift[i]) * k) * leave
                        });
                        cam.trust.sent(from, turn);
                        cam.held = kick;
                        if aim::wrap(shown[0] - rig.was[0]).hypot(shown[1] - rig.was[1]) < 0.06 {
                            (t.said, t.trust) = ([off, turn, kick], cam.trust.now());
                        }
                    } else if steady || cam.held != [0.0; 2] {
                        let climb = if steady { climb } else { [0.0; 2] };
                        let held = if steady { kick } else { kick.map(|v| if v.abs() < 1e-4 { 0.0 } else { v }) };
                        turn = std::array::from_fn(|i| own[i] - climb[i] - (kick[i] - cam.held[i]));
                        cam.held = held;
                    }
                    (cam.clock, cam.turn) = (clock, turn);
                    t.cams[slot] = cam;
                    turn
                }
            }
            // Another kind of camera: judged by the picture it gave last.
            (None, Some((g, to))) => {
                let Some(view) = view_at(base) else { return };
                let Some((x, y, _)) = view.off(to) else { return };
                let came = t.facing.replace(view.ahead).map_or([0.0; 2], |was| {
                    // Where the last look lies now: the camera went the
                    // other way.
                    let z = dot3(was, view.ahead).max(0.01);
                    [-dot3(was, view.right).atan2(z), -dot3(was, view.up).atan2(z)]
                });
                if t.entity != g.entity || dt > 0.3 {
                    t.entity = g.entity;
                    t.turn.next_target();
                }
                let leave = aim::leave(mouse, 0.0);
                let turn = t.turn.step([x, y], came, dt, g.strength).map(|v| v * leave);
                t.said = [[-x, y], [-turn[0], turn[1]], [0.0; 2]];
                [own[0] - turn[0], own[1] + turn[1]]
            }
            (None, None) => return,
        };
        t.last = (clock, block, turn);
        turn
    };
    if !turn.iter().all(|v| v.is_finite() && v.abs() < 7.0) || turn == own {
        return;
    }
    // Then the marks a moved stick leaves, so the camera does not drift back
    // to its own middle.
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&turn[0].to_le_bytes());
    out[4..].copy_from_slice(&turn[1].to_le_bytes());
    mem::write(block, &out);
    mem::write(block + 0x8C, &1.0f32.to_le_bytes());
    mem::write(block + 0x90, &clock.to_le_bytes());
    mem::write(block + 0x94, &[1]);
}

/// The game's image, for the camera's thread.
static BASE: AtomicUsize = AtomicUsize::new(0);

static AIM: Mutex<Option<Aim>> = Mutex::new(None);

pub(super) struct View {
    pub(super) pos: [f32; 3],
    pub(super) right: [f32; 3],
    pub(super) ahead: [f32; 3],
    pub(super) up: [f32; 3],
}

impl View {
    /// How far off the middle `p` is, degrees, and how far away: the same all
    /// around, as the circle that shows the reach.
    pub(super) fn wide(&self, p: [f32; 3]) -> Option<(f32, f32)> {
        let d = sub3(p, self.pos);
        let far = dot3(d, d).sqrt();
        (far > 0.3).then(|| ((dot3(d, self.ahead) / far).clamp(-1.0, 1.0).acos().to_degrees(), far))
    }

    /// How far right and up of the middle `p` is, radians, and how far away.
    fn off(&self, p: [f32; 3]) -> Option<(f32, f32, f32)> {
        let d = sub3(p, self.pos);
        let (x, y, z) = (dot3(d, self.right), dot3(d, self.up), dot3(d, self.ahead));
        (z > 0.3).then(|| (x.atan2(z), y.atan2(z.hypot(x)), dot3(d, d).sqrt()))
    }
}

/// The game's image, once the script has run in it.
pub fn base() -> Option<usize> {
    Some(BASE.load(Ordering::Relaxed)).filter(|b| *b != 0)
}

/// How much the picture shows from top to bottom, degrees.
pub fn view_height() -> Option<f32> {
    let base = BASE.load(Ordering::Relaxed);
    let b = (base != 0).then(|| mem::read_vec(base + ESP_CAMERA_RVA + 0x50, 4)).flatten()?;
    Some(float(&b, 0)).filter(|v| (5.0..150.0).contains(v))
}

/// The camera as the title draws with it.
pub(super) fn view_at(base: usize) -> Option<View> {
    let b = mem::read_vec(base + ESP_CAMERA_RVA, 0x54)?;
    let v = View { right: f3(&b, 0), ahead: f3(&b, 0x10), up: f3(&b, 0x20), pos: unpack_pos(&b, 0x30) };
    // Three unit vectors, or this build keeps its camera elsewhere.
    [v.right, v.ahead, v.up].iter().all(|a| (dot3(*a, *a) - 1.0).abs() < 0.02).then_some(v)
}

/// Where something stands: its root, a person's middle.
pub(super) fn place(entity: usize) -> Option<[f32; 3]> {
    let at = unpack_pos(&mem::read_vec(entity + 0x70, 16)?, 0);
    valid_pos(at).then_some(at)
}

fn pointer(at: usize) -> Option<usize> {
    mem::read_u64(at).map(|p| p as usize).filter(|p| mem::plausible_ptr(*p))
}

/// The tables every person's parts are kept in, by kind and number.
const PARTS_RVA: usize = 0x0ABB_F3B0;

/// A person's live skeleton, found the way the title's own
/// `GET_PED_BONE_INDEX` finds it.
pub(super) fn skeleton_of(base: usize, entity: usize) -> Option<usize> {
    let c = mem::read_u32(entity + 0x9C)? as usize;
    let kind = base + PARTS_RVA + (c >> 17 & 31) * 0x238;
    let kinds = mem::read_u32(kind + 0x14)? as usize;
    let column = mem::read_vec(kind + 0x61, 1)?[0] as usize;
    if kinds == 0 || column == 0xFF {
        return None;
    }
    let row = mem::read_vec(pointer(kind + 0x20)? + ((c & 0x1FFFF) * kinds + column) * 2, 2)?;
    let row = u16::from_le_bytes([row[0], row[1]]) as usize;
    if row == 0xFFFF {
        return None;
    }
    let table = pointer(kind + 0x30)? + column * 16;
    let part = pointer(table)? + row * mem::read_u64(table + 8)? as usize;
    let body = pointer(part + 0x18)?;
    pointer(body + 0x170)
        .and_then(|p| pointer(pointer(p + 0x100)? + 0x1A0))
        .or_else(|| pointer(body + 0x1A0))
}

/// The number of the bone called `name` in the skeleton.
pub(super) fn bone(skeleton: usize, name: &str) -> Option<usize> {
    let tag = joaat(name);
    let groups = mem::read_u32(skeleton + 0x14)?.min(16) as usize;
    let mut first = 0;
    for g in 0..groups {
        let group = pointer(skeleton + 0x18 + 8 * g)?;
        let b = mem::read_vec(group + 0x18, 0x58)?;
        let word = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let (size, filled) = (word(0) as usize, word(4));
        if filled != 0 && size.is_power_of_two() && size <= 4096 {
            let table = mem::read_vec(pointer(group + 0x20)?, size * 8)?;
            let mut i = tag as usize & (size - 1);
            for _ in 0..size {
                let at = |o: usize| u32::from_le_bytes(table[i * 8 + o..i * 8 + o + 4].try_into().unwrap());
                if at(0) == u32::MAX {
                    break;
                }
                if at(0) == tag {
                    return Some(first + at(4) as usize);
                }
                i = (i + 1) & (size - 1);
            }
        }
        first += usize::from(u16::from_le_bytes([b[0x54], b[0x55]]));
    }
    None
}

pub(super) fn chest_z(base: usize, entity: usize) -> Option<f32> {
    let b = Bones::lookup(base, entity, true)?;
    Some(b.at(b.chest, [0.; 3])?[2])
}

impl Bones {
    fn of(base: usize, entity: usize) -> Option<Bones> {
        Self::lookup(base, entity, false)
    }

    fn lookup(base: usize, entity: usize, chest_only: bool) -> Option<Bones> {
        let skeleton = skeleton_of(base, entity)?;
        let poses = pointer(skeleton)?;
        let all = mem::read_u32(skeleton + 0x1D8)? as usize;
        if all > 4096 {
            return None;
        }
        // A bone's pose lies where the skeleton's own list says; below zero
        // it is not posed now.
        let slot = |name: &str| {
            let b = bone(skeleton, name).filter(|b| *b < all)?;
            let i = mem::read_vec(poses + 0x30 + all * 96 + b * 2, 2)?;
            usize::try_from(i16::from_le_bytes([i[0], i[1]])).ok()
        };
        let head = if chest_only { None } else { slot("SKEL_Head") };
        Some(Bones {
            skeleton,
            all,
            head,
            neck: head.and_then(|_| slot("SKEL_Neck0")),
            spine: if !chest_only && head.is_none() { slot("SKEL_Spine4") } else { None },
            chest: slot("SKEL_Spine3"),
        })
    }

    /// The place in the world of `from`, seen from the bone in `slot`.
    fn at(&self, slot: Option<usize>, from: [f32; 3]) -> Option<[f32; 3]> {
        let poses = pointer(self.skeleton)?;
        if mem::read_u32(self.skeleton + 0x1D8)? as usize != self.all {
            return None;
        }
        let b = mem::read_vec(poses + 0x30 + (self.all + slot?) * 48, 28)?;
        let q = [float(&b, 0), float(&b, 4), float(&b, 8), float(&b, 12)];
        let (p, d) = (f3(&b, 16), turned(q, from));
        let p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let m = mem::read_vec(pointer(self.skeleton + 8)?, 64)?;
        let (x, y, z, o) = (f3(&m, 0), f3(&m, 16), f3(&m, 32), unpack_pos(&m, 48));
        let at: [f32; 3] = std::array::from_fn(|i| o[i] + x[i] * p[0] + y[i] * p[1] + z[i] * p[2]);
        // On the body, or it is not what it was taken for.
        (valid_pos(at) && dot3(p, p) < 9.0).then_some(at)
    }

    /// The middle of the head: its bone is where the neck ends.
    fn head(&self) -> Option<[f32; 3]> {
        let Some(head) = self.at(self.head, [0.0; 3]) else { return self.at(self.spine, HEAD_FROM_SPINE) };
        Some(match self.at(self.neck, [0.0; 3]) {
            Some(neck) => std::array::from_fn(|i| head[i] + (head[i] - neck[i]) * 0.6),
            None => [head[0], head[1], head[2] + 0.07],
        })
    }
}

/// Where to aim at a person: 1 the head, else the chest, both as they are
/// held right now. Without a skeleton, by their height.
fn point_of(entity: usize, bones: Option<Bones>, part: usize) -> Option<[f32; 3]> {
    if let Some(at) = bones.and_then(|b| if part == 1 { b.head() } else { b.at(b.chest, [0.0; 3]) }) {
        return Some(at);
    }
    let at = place(entity)?;
    let top = mem::read_u64(entity + 0x20)
        .and_then(|model| mem::read_vec(model as usize + 0x30, 0x1c))
        .map(|b| f3(&b, 0x10)[2])
        .filter(|z| (0.1..1.6).contains(z))
        .unwrap_or(0.94);
    Some([at[0], at[1], at[2] + top * if part == 1 { 0.71 } else { 0.25 }])
}

/// How far beside somebody's body the crosshair is, degrees: 0 on it. The
/// body is a row of balls from the feet to the head; `held` are the places
/// known better, from the skeleton.
fn beside(view: &View, entity: usize, held: &[[f32; 3]]) -> Option<f32> {
    let at = place(entity)?;
    [-0.85, -0.5, -0.15, 0.2, 0.45, 0.67]
        .iter()
        .map(|z| [at[0], at[1], at[2] + z])
        .chain(held.iter().copied())
        .filter_map(|p| view.wide(p))
        .map(|(off, far)| (off - (0.27 / far.max(0.3)).atan().to_degrees()).max(0.0))
        .min_by(f32::total_cmp)
}

fn let_go() {
    *GOAL.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

/// The list of every weapon and thing carried, and where its entries lie.
const ITEMS_RVA: usize = 0x0A92_2FC0;
const ITEMS_AT_RVA: usize = 0x0AB8_3EC0;

/// How fast the bullets of `weapon` leave it, metres per second: from the
/// weapon's own data, the way the title's shot reads it.
fn bullet_speed(base: usize, weapon: u32) -> Option<f32> {
    let list = pointer(base + ITEMS_RVA)?;
    let count = mem::read_u32(list + 0x14).filter(|n| *n <= 0x4000)? as usize;
    let places = mem::read_vec(pointer(list + 0x18)?, count * 4)?;
    let from = mem::read_u64(base + ITEMS_AT_RVA)? as usize;
    let item = places
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .filter(|o| *o != 0)
        .filter_map(|o| from.checked_add(o))
        .find(|item| mem::read_u32(item + 0x20) == Some(weapon))?;
    let speed = mem::read_u32(pointer(pointer(item + 0x28)? + 0x10)? + 0x12C).map(f32::from_bits)?;
    (30.0..3000.0).contains(&speed).then_some(speed)
}

/// The aircraft somebody sits in.
fn flies(base: usize, entity: usize) -> Option<usize> {
    super::deck_mode::vehicle_of(base, entity).filter(|v| super::deck_mode::kind_of(*v) == Some(crate::deck::keys::Mode::Air))
}

/// The title's own mark of a person aiming a weapon.
fn aims(entity: usize) -> bool {
    mem::read_vec(entity + 0xCA, 1).is_some_and(|b| b[0] & 0x10 != 0)
}

impl Game {
    /// # Safety
    /// On a script thread, once a frame, as the sandbox's ticks.
    pub(super) unsafe fn aim_tick(&self, frame: u64) {
        // The places used here and by the HUD are this version of the game's.
        // After an update of the game they would be anything: then nothing
        // of it runs, and the menu says why.
        static KNOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*KNOWN.get_or_init(|| {
            let known = super::super::vehmods::image_valid(self.base);
            if !known {
                aim::set_trouble(Some("the game was updated, ViceDeck needs an update too"));
                log("aim: not the version of the game this was made for; left off");
            }
            known
        }) {
            return;
        }
        BASE.store(self.base, Ordering::Relaxed);
        let p = aim::prefs();
        let mut lock = AIM.lock().unwrap_or_else(|e| e.into_inner());
        if !p.on || crate::is_open() || !crate::poll::focused() {
            if lock.take().is_some() {
                let_go();
            }
            return;
        }
        let a = lock.get_or_insert_with(|| {
            // SAFETY: the title's own function; `install` changes nothing
            // unless its first bytes are the ones known.
            let put = unsafe { look::install(self.base + LOOK_RVA, super::super::scriptthread::alloc_near, turned_look) };
            aim::set_trouble(put.err());
            log(&format!("aim: the camera's turn: {put:?}"));
            Aim { target: None, looked: 0, fired: 0, done: false, armed: None, bullet: None, shot: None }
        });
        // SAFETY (this and the natives below): forwarded from this
        // function's contract; every reference is one the title just gave.
        let Some((me, mine)) = (unsafe { self.sbx_me() }) else { return };
        let car = unsafe { self.native(GET_VEHICLE_PED_IS_IN, &[me[0], me[1], 0]) }
            .ok()
            .filter(|r| r[0] != 0)
            .map(|r| [r[0], r[1]]);
        if frame.is_multiple_of(4) {
            let armed = unsafe { self.aim_armed(me) };
            if armed != a.armed {
                a.armed = armed;
                a.bullet = armed.and_then(|w| bullet_speed(self.base, w));
                if armed.is_some() {
                    log(&format!("aim: weapon {armed:x?}, its bullets fly {:?} m/s", a.bullet));
                }
            }
        }
        let raised = mem::read_u64(self.base + LOCAL_PED_RVA).is_some_and(|p| aims(p as usize));
        if car.is_some() && unsafe { self.aim_yes(IS_PED_SHOOTING, &[me[0], me[1]]) } {
            a.shot = Some(std::time::Instant::now());
        }
        let fired = a.shot.is_some_and(|t| t.elapsed().as_secs_f32() < 1.5);
        let held = aim::aiming(car.is_some(), crate::poll::down(0x02), fired, a.target.is_some());
        // A weapon in hand, or seen raised, or just heard: never bare hands,
        // and never the brake.
        let hand = held.filter(|h| a.armed.is_some() || if h.driving { fired || a.target.is_some() } else { raised }).map(|h| h.hand);
        if hand.is_none() && held.is_some() && aim::say_now() {
            log(&format!(
                "aim: a button is held, no weapon aimed: weapon {}, raised {raised}, {}",
                a.armed.is_some(),
                if car.is_some() { "in a vehicle" } else { "on foot" },
            ));
        }
        let (Some(hand), Some(view)) = (hand, view_at(self.base)) else {
            (a.target, a.done) = (None, false);
            let_go();
            return;
        };
        if p.steady {
            *STEADY.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(200));
        }
        let mut p = p;
        if aim::flicked(hand) {
            (a.target, a.done) = (None, false);
            // Whoever is steered at now, not the nearest once more.
            p.pick = 0;
        }

        // The one in hand: still there, alive, in reach, not long hidden.
        if let Some(t) = &a.target {
            let dead = unsafe { self.aim_yes(IS_PED_DEAD_OR_DYING, &[t.guid[0], t.guid[1], 1]) };
            let keep = !dead
                && point_of(t.entity, t.bones, p.part)
                    .and_then(|at| view.wide(at))
                    .is_some_and(|(off, far)| off < p.zone as f32 * 1.6 + 6.0 && far < p.reach(flies(self.base, t.entity).is_some()) * 1.15 + 3.0)
                && unsafe { self.entity_guid(t.entity) } == t.guid
                && frame < t.seen + 30;
            if !keep {
                a.done = dead && p.next == 1;
                a.target = None;
            }
        }
        if a.target.is_none() && !a.done && frame > a.looked {
            // Again at once after a kill, else every other frame.
            a.looked = frame + 1;
            a.target = unsafe { self.aim_find(&p, &view, me, mine, car, frame) };
        }
        let Some(t) = &mut a.target else {
            let_go();
            return;
        };
        t.bones = Bones::of(self.base, t.entity);
        let Some(at) = point_of(t.entity, t.bones, p.part) else { return };
        if frame.is_multiple_of(6) && unsafe { self.aim_sees(view.pos, at, t.guid, flies(self.base, t.entity)) } {
            t.seen = frame;
        }
        let mover = super::deck_mode::vehicle_of(self.base, t.entity).unwrap_or(t.entity);
        let theirs = super::deck_mode::locked_on().is_some_and(|e| e == t.entity || e == mover);
        *GOAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Goal {
            entity: t.entity,
            mover,
            bullet: a.bullet.filter(|_| !theirs),
            bones: t.bones,
            part: p.part,
            strength: p.strength as f32 / 100.0,
            until: std::time::Instant::now() + std::time::Duration::from_millis(200),
        });
        let Some((off, far)) = view.wide(at) else { return };
        let long = |v: [f32; 3]| dot3(v, v).sqrt();
        let (said, trust, pace, lead, aimed) = TURNING
            .try_lock()
            .map(|t| (t.said, t.trust, long(t.speed), long(t.lead), t.aimed))
            .unwrap_or_default();
        if aim::say_now() {
            let two = |v: [f32; 2]| format!("{:.2}/{:.2}", v[0].to_degrees(), v[1].to_degrees());
            log(&format!(
                "aim: {far:.0} m away, {off:.2} degrees off the last picture, {hand:?}, {}, raised {raised}, skeleton {}; before the turn {}, turned {}, kick {}, trust {:.2}; they go {pace:.1} m/s{}, aimed {lead:.2} m ahead (the game leads: {theirs})",
                if car.is_some() { "driving" } else { "on foot" },
                t.bones.is_some(), two(said[0]), two(said[1]), two(said[2]), trust,
                if mover != t.entity { " in a vehicle" } else { "" },
            ));
        }
        // 1: only when the line through the middle of the picture passes
        // through the body. 2: whenever somebody is locked on.
        if p.hits > 0
            && frame < t.seen + 12
            && frame >= a.fired + 3
            && unsafe { self.aim_yes(IS_PED_SHOOTING, &[me[0], me[1]]) }
        {
            let head = point_of(t.entity, t.bones, 1);
            let chest = point_of(t.entity, t.bones, 0);
            if let (Some(head), Some(chest), Some(hips)) = (head, chest, place(t.entity)) {
                // The picture was aimed at where they will be: the body is
                // looked for there.
                let shift = aimed
                    .filter(|(who, _, when)| *who == t.entity && when.elapsed().as_secs_f32() < 0.25)
                    .map_or([0.0; 3], |(_, spot, _)| sub3(spot, at));
                let onto = |a, b| aim::miss(view.pos, view.ahead, add3(a, shift), add3(b, shift));
                // Half as wide as the body it is about.
                // A pilot far off is smaller than a dot of the picture: there
                // the dot counts, up to a metre.
                let dot = if mover != t.entity { (far * 0.0012).min(1.0) } else { 0.0 };
                let (skull, trunk) = (onto(head, head) < dot.max(0.17), onto(head, chest).min(onto(chest, hips)) < dot.max(0.27));
                if skull || trunk || p.hits == 2 {
                    a.fired = frame;
                    let guid = t.guid;
                    let deadly = skull || (p.hits == 2 && p.part == 1);
                    unsafe { self.aim_hit(me, guid, if deadly { 1.0 } else { 0.34 }) };
                }
            }
        }
    }

    /// The weapon in hand: fists are none.
    unsafe fn aim_armed(&self, me: [u64; 2]) -> Option<u32> {
        static OUT: AtomicU64 = AtomicU64::new(0);
        OUT.store(0, Ordering::Relaxed);
        // SAFETY: forwarded from the caller; the slots the damage option
        // gives it too, the weapon lands in OUT.
        let any = unsafe {
            self.native(GET_CURRENT_PED_WEAPON, &[me[0], me[1], &OUT as *const AtomicU64 as usize as u64, 0, 1])
        }
        .is_ok_and(|r| r[0] & 0xFF != 0);
        let weapon = OUT.load(Ordering::Relaxed) as u32;
        // SAFETY: as above.
        let fists = unsafe { self.native(GET_DEFAULT_UNARMED_WEAPON, &[me[0], me[1]]) }.map_or(0, |r| r[0] as u32);
        (any && weapon != 0 && weapon != fists).then_some(weapon)
    }

    pub(super) unsafe fn aim_yes(&self, hash: u64, args: &[u64]) -> bool {
        // SAFETY: forwarded from the caller.
        unsafe { self.native(hash, args) }.is_ok_and(|r| r[0] & 0xFF != 0)
    }

    /// Nothing solid between the camera and `at` but the target, or the car
    /// around them. Of an aircraft (`craft`) any part will do: its pilot sits
    /// metres behind the first of it that is met.
    unsafe fn aim_sees(&self, from: [f32; 3], at: [f32; 3], guid: [u64; 2], craft: Option<usize>) -> bool {
        // SAFETY: forwarded from the caller.
        match unsafe { self.sbx_probe(from, at) } {
            None => true,
            Some((end, hit)) => {
                let d = sub3(end, at);
                // SAFETY: as above.
                hit == guid || dot3(d, d) < 1.7 * 1.7 || craft.is_some_and(|c| unsafe { self.entity_guid(c) } == hit)
            }
        }
    }

    unsafe fn aim_find(
        &self,
        p: &Prefs,
        view: &View,
        me: [u64; 2],
        mine: [f32; 3],
        car: Option<[u64; 2]>,
        frame: u64,
    ) -> Option<Target> {
        let own = mem::read_u64(self.base + LOCAL_PED_RVA)? as usize;
        let (storage, stride, slots, capacity) = self.pool_at(PED_POOL_RVA)?;
        // By place first: reading is cheap, asking the title is not.
        let mut near: Vec<(f32, usize, [f32; 3])> = Vec::new();
        for (i, &slot) in self.pool_slots(capacity, slots)?.iter().enumerate() {
            if slot & 0x1FFFF != 0x1FFFF {
                continue;
            }
            let entity = storage + i * stride as usize;
            // Never the other of the two leads, whatever the game says they
            // feel: only the player plays the one who is `own`.
            if entity == own || ped_model_key(entity).is_some_and(is_protagonist_model) {
                continue;
            }
            // By height only here; the ten nearest get a proper look.
            let Some(at) = point_of(entity, None, p.part) else { continue };
            let d = sub3(at, mine);
            let Some((off, far)) = view.wide(at) else { continue };
            if far < p.reach(true) && dot3(d, d) > 1.0 && off < p.zone as f32 + 60.0 / far.max(1.0) {
                let up = flies(self.base, entity).is_some();
                if far >= p.reach(up) {
                    continue;
                }
                let off = beside(view, entity, &[]).unwrap_or(off);
                near.push((if up { p.score_flying(off, far, false) } else { p.score(off, far, false) }, entity, at));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let guards = GUARDS_LIST.try_lock().map(|g| g.clone()).unwrap_or_default();
        let mut found: Vec<(f32, usize, [f32; 3], [u64; 2], Option<Bones>)> = Vec::new();
        for (_, entity, _) in near.into_iter().take(10) {
            let bones = Bones::of(self.base, entity);
            let Some(at) = point_of(entity, bones, p.part) else { continue };
            let Some((_, far)) = view.wide(at) else { continue };
            // Beside the person, not beside the spot that would be hit: up
            // close the head is far from a crosshair on the belly.
            let head = bones.and_then(|b| b.head());
            let held: Vec<[f32; 3]> = [Some(at), head].into_iter().flatten().collect();
            let off = beside(view, entity, &held).unwrap_or(0.0);
            let up = flies(self.base, entity).is_some();
            if off > p.zone as f32 || far > p.reach(up) {
                continue;
            }
            // SAFETY (all below): forwarded from the caller; `h` is the
            // title's own reference to a live pool entity.
            let h = unsafe { self.entity_guid(entity) };
            let yes = |hash: u64, args: &[u64]| unsafe { self.aim_yes(hash, args) };
            if h[0] == 0
                || h == me
                || guards.contains(&h)
                || yes(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1])
                || yes(IS_PED_A_PLAYER, &[h[0], h[1]])
                || car.is_some_and(|c| yes(IS_PED_IN_VEHICLE, &[h[0], h[1], c[0], c[1], 0, 0, 0]))
            {
                continue;
            }
            let feels = unsafe { self.native(GET_RELATIONSHIP_BETWEEN_PEDS, &[h[0], h[1], me[0], me[1]]) }
                .map_or(u32::MAX, |r| r[0] as u32);
            let threat = feels == 5 || yes(IS_PED_IN_COMBAT, &[h[0], h[1], me[0], me[1]]);
            // The story's own friends are never aimed at.
            if !threat && feels <= 1 && yes(IS_ENTITY_A_MISSION_ENTITY, &[h[0], h[1]]) {
                continue;
            }
            let danger = threat || yes(IS_PED_A_COP, &[h[0], h[1]]);
            if p.who == 1 && !danger {
                continue;
            }
            found.push((if up { p.score_flying(off, far, danger) } else { p.score(off, far, danger) }, entity, at, h, bones));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().find_map(|(_, entity, at, guid, bones)| {
            unsafe { self.aim_sees(view.pos, at, guid, flies(self.base, entity)) }.then(|| {
                static LAST: AtomicUsize = AtomicUsize::new(0);
                if LAST.swap(entity, Ordering::Relaxed) != entity {
                    let feels = unsafe { self.native(GET_RELATIONSHIP_BETWEEN_PEDS, &[guid[0], guid[1], me[0], me[1]]) };
                    let story = unsafe { self.aim_yes(IS_ENTITY_A_MISSION_ENTITY, &guid) };
                    let feels = feels.map_or(-1, |r| r[0] as i32);
                    log(&format!("aim: on {:x?}, feels {feels}, of the story {story}, flying {}", ped_model_key(entity), flies(self.base, entity).is_some()));
                }
                Target { entity, guid, bones, seen: frame }
            })
        })
    }

    /// `share` of their health for the shot, on the player's account.
    unsafe fn aim_hit(&self, me: [u64; 2], t: [u64; 2], share: f32) {
        // SAFETY: forwarded from the caller; the health's seven slots.
        let read = |hash: u64, a: &[u64]| unsafe { self.native(hash, a) }.map_or(0, |r| r[0] as u32 as i32);
        let now = read(GET_ENTITY_HEALTH, &[t[0], t[1]]);
        let most = read(GET_ENTITY_MAX_HEALTH, &[t[0], t[1], 0]);
        if now <= 0 {
            return;
        }
        let left = (now - (most.clamp(1, 5000) as f32 * share).ceil() as i32).max(0);
        let _ = unsafe { self.native(SET_ENTITY_HEALTH, &[t[0], t[1], left as u64, me[0], me[1], 0, 0]) };
        if left == 0 {
            log("aim: target down");
        }
    }
}
