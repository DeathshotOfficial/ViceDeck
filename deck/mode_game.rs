// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the player is doing: walking, or at the wheel of what. Read the way
//! VODKA's `vehicle.rs` does (GPL-3.0-or-later, github.com/skuza-oss/vodka),
//! but only ever through checked reads.

use super::*;
use crate::deck::keys::Mode;

const LOCAL_PLAYER: usize = 0x0AB5_6E38;
/// What people are made of: how many parts, the table, the pools.
const PED_PARTS: [usize; 3] = [0x0ABB_EECC, 0x0ABB_EED8, 0x0ABB_EEE8];
const PEOPLE: [usize; 2] = [0x0ABB_6918, 0x0ABB_E7D8];
const PART_KINDS: usize = 0x0ABB_F3B0;
const PART_KIND: usize = 0x238;
const NOBODY: u32 = 0x1_FFFF;

fn ptr(at: usize) -> Option<usize> {
    mem::read_u64(at).map(|v| v as usize).filter(|p| mem::plausible_ptr(*p))
}
fn byte(at: usize) -> Option<u8> {
    let mut b = [0u8; 1];
    mem::read(at, &mut b).then_some(b[0])
}
fn short(at: usize) -> Option<u16> {
    let mut b = [0u8; 2];
    mem::read(at, &mut b).then(|| u16::from_le_bytes(b))
}

/// Part `which` of thing `index`, from the tables at these places.
pub(super) fn part(index: usize, parts: usize, table: usize, pools: usize, which: usize) -> Option<usize> {
    if index >= 0x1_0000 || parts == 0 || parts > 0x400 || which >= parts {
        return None;
    }
    // The table holds two-byte numbers: it need not sit on a multiple of four.
    let slot = short(table.checked_add((index * parts + which) * 2)?)?;
    if slot == 0xFFFF {
        return None;
    }
    let pool = ptr(pools + which * 16)?;
    let size = mem::read_u64(pools + which * 16 + 8)? as usize;
    (1..=0x4_0000).contains(&size).then(|| pool + usize::from(slot) * size)
}

pub(super) fn ped_part(base: usize, handle: u32, which: usize) -> Option<usize> {
    if handle & 0x003E_0000 != 0x0006_0000 {
        return None;
    }
    let parts = mem::read_u32(base + PED_PARTS[0])? as usize;
    let table = mem::read_u64(base + PED_PARTS[1])? as usize;
    part((handle & NOBODY) as usize, parts, table, ptr(base + PED_PARTS[2])?, which)
}

pub(super) fn vehicle_of(base: usize, player: usize) -> Option<usize> {
    let handle = mem::read_u32(player + 0x9C)?;
    let vehicle = |at: usize| ptr(at).filter(|v| byte(v + 0x30) == Some(2));
    if let Some(p) = ped_part(base, handle, 0x47)
        && mem::read_u32(p + 0x10).is_some_and(|f| f & 0x20 != 0)
        && let Some(v) = vehicle(p + 0x898)
    {
        return Some(v);
    }
    let p = ped_part(base, handle, 0x46)?;
    if byte(p + 0xDB2)? & 1 == 0 {
        return None;
    }
    vehicle(p + 0xDA0)
}

fn drives(base: usize, vehicle: usize, player: usize) -> Option<bool> {
    let handle = mem::read_u32(vehicle + 0x9C)?;
    if handle & 0x003E_0000 != 0x0004_0000 {
        return None;
    }
    let kind = base + PART_KINDS + ((handle >> 17) & 0x1F) as usize * PART_KIND;
    let which = usize::from(byte(kind + 0x77)?);
    let parts = mem::read_u32(kind + 0x14)? as usize;
    let table = mem::read_u64(kind + 0x20)? as usize;
    let seats = part((handle & NOBODY) as usize, parts, table, ptr(kind + 0x30)?, which)? + 0x40;
    let seat = usize::from(byte(seats)?);
    if seat > 0x0F {
        return None;
    }
    let who = mem::read_u32(seats + 0x44 + seat * 4)?;
    if who & NOBODY == NOBODY {
        return Some(false);
    }
    let pool = PEOPLE.iter().find_map(|p| ptr(base + p))?;
    let size = mem::read_u32(pool + 8)? as usize;
    Some(ptr(pool)? + (who & NOBODY) as usize * size == player)
}

pub(super) fn kind_of(vehicle: usize) -> Option<Mode> {
    let model = ptr(vehicle + 0x20)?;
    if byte(model + 0x99)? & 7 != 5 {
        return None;
    }
    Some(match mem::read_u32(model + 0x1DC)? {
        1 | 5 | 6 => Mode::Air,
        7 | 8 => Mode::Bike,
        9..=11 => Mode::Boat,
        0..=31 => Mode::Car,
        _ => return None,
    })
}

/// How many parts a vehicle has, the table, the pools; which one drives it.
const CAR_PARTS: [usize; 3] = [0x0ABB_DFE4, 0x0ABB_DFF0, 0x0ABB_E000];
const CAR_MIND: usize = 0x2C;
/// The game's kinds of driving: the player's own, the auto drive inside it,
/// and the one that does its work.
const PLAYER_DRIVES: u32 = 0x224;
const AUTO_DRIVE: u32 = 0x1DA;
const CRUISE: u32 = 0x1CE;

/// The two below CRUISE: the last one has the speed for the road, the corner
/// and the traffic ahead, and the spot it steers for.
const FOLLOW: u32 = 0x204;
const STEER: u32 = 0x203;
/// Instead of FOLLOW at the end of the route: it pulls up.
const PULL_UP: u32 = 0x20D;
const TASK_SPEED: usize = 0x1D4;
const TASK_POINT: usize = 0x210;
/// The player's own page: its place among a person's parts, then in there.
const PLAYER_PART: usize = 0x33;
const PLAYER_PAGE: usize = 0x10A0;
/// On that page: the auto drive's orders, and what road this is.
const ORDERS: usize = 0x46D0;
const ROAD: usize = 0x3B58;

fn float(at: usize) -> Option<f32> {
    mem::read_u32(at).map(f32::from_bits).filter(|v| v.is_finite())
}

fn page() -> Option<usize> {
    let base = super::deck_aim::base()?;
    let player = ptr(base + LOCAL_PLAYER)?;
    ptr(ped_part(base, mem::read_u32(player + 0x9C)?, PLAYER_PART)? + PLAYER_PAGE)
}

/// Whom the game itself has locked the player's weapon on. Its bullets then
/// follow that one's movement by themselves.
pub(super) fn locked_on() -> Option<usize> {
    let base = super::deck_aim::base()?;
    let player = ptr(base + LOCAL_PLAYER)?;
    ptr(ptr(ped_part(base, mem::read_u32(player + 0x9C)?, PLAYER_PART)? + 0x10B0)? + 0xF80)
}

/// Where the auto drive's orders are: a speed, then two bytes of switches.
pub(super) fn orders() -> Option<usize> {
    page().map(|p| p + ORDERS)
}

/// Whether the game lets its auto drive start here. Its own condition.
pub(super) fn on_a_road() -> bool {
    page().and_then(|p| mem::read_u32(p + ROAD)).is_some_and(road)
}

fn road(v: u32) -> bool {
    v & 0xC00 != 0 && v & 0x200 == 0 && v & 0x0800_0004 != 4
}

/// What the car's driver is up to right now.
#[derive(Clone, Copy, Debug)]
pub(super) struct Driver {
    /// Metres per second it wants.
    pub speed: f32,
    /// Where it steers to, where the car is and faces.
    pub point: [f32; 2],
    pub at: [f32; 2],
    pub ahead: [f32; 2],
    /// The car's height, its climb, and how far its bumper is from its middle.
    pub high: f32,
    pub climb: f32,
    pub front: f32,
    /// It is pulling up at the end of the route.
    pub ends: bool,
}

/// The tasks under `worker` that drive: along the route or pulling up, and the
/// one below that works the pedals.
pub(super) fn hands(worker: usize) -> [Option<usize>; 2] {
    let way = inside(worker, FOLLOW).or_else(|| inside(worker, PULL_UP));
    [way, way.and_then(|t| inside(t, STEER))]
}

/// It has pulled up at the end of the route and drives no more.
pub(super) fn pulled_up(worker: usize) -> bool {
    inside(worker, PULL_UP).is_some_and(|t| inside(t, STEER).is_none())
}

pub(super) fn driver(worker: usize) -> Option<Driver> {
    let base = super::deck_aim::base()?;
    let car = vehicle_of(base, ptr(base + LOCAL_PLAYER)?)?;
    let steer = hands(worker)[1]?;
    let two = |at: usize| Some([float(at)?, float(at + 4)?]);
    let (fine, coarse) = (two(car + 0x70)?, mem::read_u32(car + 0x7C)?);
    let cell = |v: u32| f32::from(v as u16 as i16) * 32.0;
    Some(Driver {
        speed: float(steer + TASK_SPEED)?,
        point: two(steer + TASK_POINT)?,
        at: [fine[0] + cell(coarse), fine[1] + cell(coarse >> 16)],
        ahead: two(car + 0x50)?,
        high: float(car + 0x78)?,
        climb: float(car + 0x58)?,
        // The front of the box around its model.
        front: ptr(car + 0x20)
            .and_then(|model| float(model + 0x44))
            .filter(|y| (0.5..15.0).contains(y))
            .unwrap_or(2.6),
        ends: inside(worker, FOLLOW).is_none(),
    })
}

fn kind_of_task(task: usize) -> Option<u32> {
    mem::read_u32(task + 0xD0).map(|v| v & 0x7FF)
}

fn inside(task: usize, kind: u32) -> Option<usize> {
    let n = mem::read_u32(task + 0x68)?.min(8) as usize;
    (0..n).filter_map(|i| ptr(task + 0x20 + i * 8)).find(|t| kind_of_task(*t) == Some(kind))
}

/// The game's auto drive in the car the player drives, and its worker once
/// it has one. None while the player steers.
pub(super) fn auto_drive() -> Option<(usize, Option<usize>)> {
    let base = super::deck_aim::base()?;
    let car = vehicle_of(base, ptr(base + LOCAL_PLAYER)?)?;
    let handle = mem::read_u32(car + 0x9C)?;
    if handle & 0x003E_0000 != 0x0004_0000 {
        return None;
    }
    let parts = mem::read_u32(base + CAR_PARTS[0])? as usize;
    let table = mem::read_u64(base + CAR_PARTS[1])? as usize;
    let mind = part((handle & NOBODY) as usize, parts, table, ptr(base + CAR_PARTS[2])?, CAR_MIND)?;
    let root = ptr(ptr(mind + 0x78)? + 0x20)?;
    if kind_of_task(root)? != PLAYER_DRIVES {
        return None;
    }
    let auto = inside(root, AUTO_DRIVE)?;
    Some((auto, inside(auto, CRUISE)))
}

/// None: not in the world yet, a passenger, or a game this does not know.
pub fn doing() -> Option<Mode> {
    let base = super::deck_aim::base()?;
    let player = ptr(base + LOCAL_PLAYER)?;
    if byte(player + 0x30) != Some(3) {
        return None;
    }
    match vehicle_of(base, player) {
        None => Some(Mode::Foot),
        Some(v) if drives(base, v, player) == Some(true) => kind_of(v),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    /// Values seen in the game: where the auto drive started, and where not.
    #[test]
    fn roads_are_told_from_the_rest() {
        for v in [0x0820_5501, 0x0010_2441, 0x1810_4401, 0x0000_2441] {
            assert!(super::road(v), "{v:x}");
        }
        for v in [0x0010_3445, 0x0000_2241, 0x0011_3845, 0] {
            assert!(!super::road(v), "{v:x}");
        }
    }
}
