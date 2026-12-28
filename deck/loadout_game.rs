// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The game's side of [`crate::deck::loadout`]: what is on the player's body,
//! and putting a weapon back on it. A child module of the trainer's `actions`.
//!
//! How the title keeps weapons (read in build 1.0.2.1): each of the two leads
//! has a weapon container. A weapon of theirs lies in its slot for owned ones
//! and says who holds it; one given or picked up lies in a slot for unowned
//! ones, and is deleted as soon as it leaves the body. Which of the two a new
//! one becomes is up to the request's source: the player's own inventory makes
//! it owned, and the title saves it with the others. Nothing is written to the
//! title's memory here: all of it is the title's own transactions.

use super::*;
use crate::deck::loadout::{self, Answer, Hands, Keeper, Kept, News, Sight};
use crate::deck::store;
use std::time::Instant;

const SAVING: u64 = 0xF5B0_5E48_C919_637E; // _IS_SAVE_IN_PROGRESS
const LOADING_SCREEN: u64 = 0x6F9A_64F3_8E2B_40A7; // GET_IS_LOADING_SCREEN_ACTIVE
const AMMO_KIND: u64 = 0xCD94_608B_8015_2C74; // GET_PED_AMMO_TYPE_FROM_WEAPON
const AMMO_COUNT: u64 = 0xAA86_B93E_C62D_DFCE; // GET_PED_AMMO_BY_TYPE
#[cfg(test)]
pub(super) const USED: [u64; 15] = [
    SAVING, LOADING_SCREEN, AMMO_KIND, AMMO_COUNT, HAS_PED_GOT_WEAPON, GET_CURRENT_PED_WEAPON, SET_CURRENT_PED_WEAPON,
    GET_DEFAULT_UNARMED_WEAPON, IS_PLAYER_SWITCH_IN_PROGRESS, CHARACTER_IS_SWITCHING, IS_CUTSCENE_PLAYING,
    IS_SCREEN_FADED_OUT, IS_PED_IN_ANY_VEHICLE, IS_PED_DEAD_OR_DYING, REFILL_AMMO_IN_CURRENT_PED_WEAPON,
];

const PED_OF: usize = 0x526_E340; // entity* (16-byte ped reference*)
const INVENTORY_OF: usize = 0x4D_D470; // inventory* (u32 handle)
/// Whether there is room on the body: u8 (weapons*, weapon kind*, 16-byte
/// record id*, u8). It throws nothing out.
const ROOM: usize = 0x161_4B50;
/// A stored weapon onto the body: void (weapons*, u32* transaction, record*,
/// u64 how, u32 reason). Called with these arguments by the title at 0x2EC7DC0.
const TAKE: usize = 0x179_4CB0;
const TAKE_REASON: u32 = 0x7F13_EB4A;
/// The request the trainer's own weapon rows file.
const REQUEST: usize = 0x2EE_4C60;
/// The lock every native takes around its work.
const LOCK: usize = 0x4B40;
const UNLOCK: usize = 0x4D9_DAB0;
const THE_LOCK: usize = 0xAAD_44E0;
/// SET_MISSION_FLAG's one line, and the byte it sets.
const SETS_MISSION: usize = 0x3E9_5DD0;
const MISSION: usize = 0x98F_84A8;
const NO_TRANSACTION: usize = 0xAB3_CD80;
/// The local player's own entity; none while the world is not there.
const PLAYER: usize = 0xAB5_6E38;
/// Which of an inventory's containers holds the weapons.
const CONTAINER: usize = 0x8EF_ED94;

const CHECKS: [(usize, &str); 10] = [
    (PED_OF, "56 48 83 EC 20 E8 86 8F 1C FB 48 85"),
    (INVENTORY_OF, "48 83 EC 28 E8 17 00 00 00 48 85 C0"),
    (ROOM, "41 57 41 56 56 57 55 53 48 81 EC F8"),
    (TAKE, "41 56 56 57 55 53 48 83 EC 50 8B 84"),
    (REQUEST, "41 57 41 56 41 55 41 54 56 57 55 53"),
    (LOCK, "41 57 41 56 56 57 55 53 48 83 EC 28 8B 69 1C"),
    (UNLOCK, "48 8B 01 FF 49 10 75 2A 49 B8 00 00 00 00 FF FF"),
    (SETS_MISSION, "88 0D D2 26 A6 05 C3"),
    // A new weapon is owned when its source is the inventory it goes into,
    // and then gets an owned slot.
    (0x181_A392, "39 C7 48 8D BC 24 18 01 00 00 4D 89 E0 41 0F 94 C1"),
    (0x2EB_DCA5, "40 84 ED 74 0F"),
];

// Slots, named by the title: joaat of the names behind them.
const SLOT_WEAPONS: u32 = 0x5FF9_15FB; // slotid_weapon_container
const OWNED: u32 = 0x7A78_C04D; // slotid_owned_weapons_0
const UNOWNED: [u32; 2] = [0x1D27_57A5, 0x2AE8_F328]; // slotid_unowned_weapons_0, _1
const FISTS: u32 = 0x5595_784F;
/// Lucia's and Jason's own, as his log shows them.
const LEADS: [u32; 2] = [0xC000_0002, 0xC000_0003];
/// The leads' own inventories; the three after them are a mission's.
const MISSION_OWN: std::ops::RangeInclusive<u32> = 0xC000_0006..=0xC000_0008;

/// A weapon in the container.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stored {
    record: usize,
    weapon: u32,
    slot: u32,
    /// The number of the inventory that has it on the body, 0 for none.
    holder: u32,
}

#[derive(Clone, Copy)]
struct Inventory {
    at: usize,
    id: u32,
}

fn pointer(at: usize) -> Option<usize> {
    mem::read_u64(at).map(|p| p as usize).filter(|p| mem::plausible_ptr(*p))
}

/// The weapons in the inventory at `inv`, those in the slots that count.
/// `which` is the container's place. None: not laid out as expected.
fn stored(inv: usize, which: usize) -> Option<Vec<Stored>> {
    let container = pointer(inv + 0x70 + which * 8)?;
    let count = usize::from(u16::from_le_bytes(mem::read_vec(container + 0x10, 2)?.try_into().ok()?));
    if mem::read_u32(container + 0x40)? != SLOT_WEAPONS || count > 400 {
        return None;
    }
    if count == 0 {
        return Some(Vec::new());
    }
    let list = pointer(container + 8)?;
    let mut all = Vec::new();
    for i in 0..count {
        let record = pointer(list + i * 8)?;
        if pointer(record + 0x30)? != container {
            return None;
        }
        let slot = mem::read_u32(record + 0x40)?;
        let weapon = mem::read_u32(pointer(record + 0x38)? + 8)?;
        if (slot == OWNED || UNOWNED.contains(&slot)) && weapon != FISTS {
            all.push(Stored { record, weapon, slot, holder: mem::read_u32(record + 0x58)? });
        }
    }
    Some(all)
}

struct State {
    keeper: Keeper,
    start: Instant,
    looked: Instant,
    /// Whether the first free look after a load was told of.
    told: bool,
    /// Why nothing is done just now, as last logged.
    waits: &'static str,
    /// What was in the hand before anything was handed back.
    hand: Option<u32>,
    /// The body each of the two was last seen in.
    bodies: [Option<[u64; 2]>; 2],
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Given for good from the menu since the game was started.
static GIVEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// Taken out of storage for the menu, and since when: it still wants rounds.
static TO_FILL: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
/// The world was gone since the last look.
static AWAY: AtomicBool = AtomicBool::new(false);

/// From the title's own update, scripts or not: whether the player is there.
/// During a load nobody is, for longer than any switch takes, or the update
/// itself stands still. Taken for a load once too often does no harm: then
/// nothing is missing.
pub(super) fn watch(base: usize) {
    /// When it was last called, and since when nobody is there.
    static SEEN: Mutex<Option<(Instant, Option<Instant>)>> = Mutex::new(None);
    let now = Instant::now();
    let there = mem::read_u64(base + PLAYER) != Some(0);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let (last, since) = seen.unwrap_or((now, None));
    let since = if there { None } else { since.or(Some(now)) };
    *seen = Some((now, since));
    let long = |t: Instant, s: f32| now.duration_since(t).as_secs_f32() > s;
    if long(last, 3.0) || since.is_some_and(|t| long(t, 1.0)) {
        AWAY.store(true, Ordering::Relaxed);
    }
}

/// The title's functions are where they are expected; looked at once.
fn fits(base: usize) -> bool {
    static FITS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FITS.get_or_init(|| {
        let ok = CHECKS.iter().all(|(rva, want)| {
            let want: Vec<u8> = want.split(' ').filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
            mem::read_vec(base + rva, want.len()).is_some_and(|b| b == want)
        });
        log(if ok { "loadout: ready" } else { "loadout: this version of the game keeps its weapons differently, so nothing is done" });
        ok
    })
}

struct Body<'a> {
    game: &'a Game,
    base: usize,
    me: [u64; 2],
    inv: Inventory,
    which: usize,
    hand: &'a mut Option<u32>,
}

impl Body<'_> {
    /// `f` with the lock held that the title's natives hold.
    ///
    /// # Safety
    /// On a script thread, the addresses checked.
    unsafe fn locked<R>(&self, f: impl FnOnce() -> R) -> R {
        use super::super::vehguard::guarded4;
        // SAFETY: the caller's contract; the lock is the title's own.
        unsafe { guarded4(self.base + LOCK, (self.base + THE_LOCK) as u64, 0, 0, 0) };
        let r = f();
        unsafe { guarded4(self.base + UNLOCK, (self.base + THE_LOCK) as u64, 0, 0, 0) };
        r
    }

    /// Takes the player's own out of storage.
    ///
    /// # Safety
    /// As [`Self::locked`]; `w` was just read.
    unsafe fn take(&self, w: &Stored) -> Answer {
        use super::super::vehguard::{guarded4, guarded6};
        let (weapons, none) = (self.inv.at + 0x190, mem::read_u32(self.base + NO_TRANSACTION));
        let (Some(kind), Some(none)) = (pointer(w.record + 0x78), none) else { return Answer::NotNow };
        // SAFETY: checked functions with the arguments the title itself
        // passes (0x2EC7DC0); the number lives through the call.
        unsafe {
            self.locked(|| {
                if guarded4(self.base + ROOM, weapons as u64, kind as u64, (w.record + 0x20) as u64, 0) & 0xFF == 0 {
                    return Answer::NoRoom;
                }
                let mut transaction = none;
                let out = std::ptr::from_mut(&mut transaction) as u64;
                guarded6(self.base + TAKE, weapons as u64, out, w.record as u64, 0, u64::from(TAKE_REASON), 0);
                // The title writes it behind the compiler's back.
                if std::ptr::read_volatile(&raw const transaction) == none { Answer::NotNow } else { Answer::Asked }
            })
        }
    }

    /// Asks for a new one with `rounds`: as the trainer's weapon rows always
    /// did, a borrowed one, or with `own` one that belongs to the player.
    ///
    /// # Safety
    /// As [`Self::locked`].
    unsafe fn ask(&self, weapon: u32, rounds: u32, own: bool) -> Answer {
        let Some(none) = mem::read_u32(self.base + NO_TRANSACTION) else { return Answer::NotNow };
        let mut request = WeaponInventoryRequest {
            reserved: [0; 0x28],
            inventory_slot_override: 1 << 32 | 1,
            context: [0; 0x34],
            weapon,
            source_context: 0,
            // Theirs is what comes out of their own inventory: the title's
            // pickups say it the same way (0x2DC96EA).
            source_inventory: if own { self.inv.id } else { 0 },
            reason: 0xE519_1663,
            ammo_quantity: rounds,
            slot_key: 0xA121_2100,
            reserved_after_slot: 0,
            flags: [0; 8],
        };
        let mut callback = WeaponCallbacks { slots: [0; 13] };
        let mut transaction = none;
        // SAFETY: the same call `submit_weapon_acquisition` makes; all three
        // live through it.
        unsafe {
            self.locked(|| {
                super::super::vehguard::guarded4(
                    self.base + REQUEST,
                    (self.inv.at + 0x190) as u64,
                    std::ptr::from_mut(&mut transaction) as u64,
                    std::ptr::from_mut(&mut request) as u64,
                    callback.slots.as_mut_ptr() as u64,
                )
            });
            // It refuses at once when the places for this kind are taken, or
            // when nobody can own such a thing.
            if std::ptr::read_volatile(&raw const transaction) == none { Answer::NoRoom } else { Answer::Asked }
        }
    }
}

impl Hands for Body<'_> {
    fn give(&mut self, w: &Kept) -> Answer {
        // SAFETY (all natives here): made in `loadout_tick` only, on a script
        // thread, with the player's own reference.
        if unsafe { self.game.native(SAVING, &[]) }.map_or(true, |r| r[0] & 0xFF != 0) {
            return Answer::NotNow;
        }
        let Some(all) = stored(self.inv.at, self.which) else { return Answer::NotNow };
        if self.hand.is_none() {
            *self.hand = Some(unsafe { self.game.loadout_in_hand(self.me) });
        }
        let own = all.iter().find(|s| s.weapon == w.weapon && s.slot == OWNED);
        // Bought since it was borrowed: then it is that one.
        let answer = match own {
            Some(s) => unsafe { self.take(s) },
            None if w.owned && !w.given => Answer::NotTheirs,
            None => unsafe {
                let there = self.game.loadout_rounds(self.me, w.weapon);
                self.ask(w.weapon, (w.ammo - there).clamp(0, 9999) as u32, w.owned)
            },
        };
        let how = match (own.is_some(), w.owned) {
            (true, _) => "own",
            (_, true) => "given again",
            _ => "borrowed",
        };
        log(&format!("loadout: {} ({how}): {answer:?}", loadout::name(w.weapon)));
        answer
    }
}

impl Game {
    /// Rounds the player has for `weapon`.
    ///
    /// # Safety
    /// On a script thread; `me` is the player's reference.
    unsafe fn loadout_rounds(&self, me: [u64; 2], weapon: u32) -> i32 {
        // SAFETY: forwarded; the kind is the one the title just named.
        let kind = unsafe { self.native(AMMO_KIND, &[me[0], me[1], u64::from(weapon)]) }.map_or(0, |r| r[0] as u32);
        if kind == 0 {
            return 0;
        }
        unsafe { self.native(AMMO_COUNT, &[me[0], me[1], u64::from(kind)]) }.map_or(0, |r| (r[0] as i32).clamp(0, 9999))
    }

    /// The weapon in the player's hand, 0 when it cannot be told.
    ///
    /// # Safety
    /// On a script thread; `me` is the player's reference.
    unsafe fn loadout_in_hand(&self, me: [u64; 2]) -> u32 {
        static OUT: AtomicU64 = AtomicU64::new(0);
        OUT.store(0, Ordering::Relaxed);
        // SAFETY: forwarded; the title writes the number into OUT.
        let _ = unsafe { self.native(GET_CURRENT_PED_WEAPON, &[me[0], me[1], OUT.as_ptr() as u64, 0, 1]) };
        OUT.load(Ordering::Relaxed) as u32
    }

    /// Why the player is not simply playing right now, and if it is a mission.
    ///
    /// # Safety
    /// On a script thread; `me` is the player's reference.
    unsafe fn loadout_busy(&self, base: usize, me: [u64; 2]) -> Option<(&'static str, bool)> {
        // SAFETY: forwarded; each takes nothing or the player's reference.
        let yes = |id: u64, args: &[u64]| unsafe { self.native(id, args) }.map_or(true, |r| r[0] & 0xFF != 0);
        let mission = mem::read_vec(base + MISSION, 1).is_none_or(|b| b[0] != 0);
        let why = if mission {
            "in a mission"
        } else if yes(LOADING_SCREEN, &[]) || yes(IS_SCREEN_FADED_OUT, &[]) || yes(IS_CUTSCENE_PLAYING, &[]) {
            "loading or a cutscene"
        } else if yes(IS_PLAYER_SWITCH_IN_PROGRESS, &[]) || yes(CHARACTER_IS_SWITCHING, &[]) {
            "changing over"
        } else if yes(IS_PED_DEAD_OR_DYING, &[me[0], me[1], 1]) {
            "dead"
        } else if yes(IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0]) {
            "in a vehicle"
        } else if !plays_on() {
            "in a menu"
        } else {
            return None;
        };
        Some((why, mission))
    }

    /// The played one's inventory, while it is their own and not a mission's.
    ///
    /// # Safety
    /// On a script thread, the addresses checked; `me` is the player's reference.
    unsafe fn loadout_inventory(&self, base: usize, me: [u64; 2]) -> Option<Inventory> {
        use super::super::vehguard::guarded4;
        // SAFETY: checked functions; the reference lives through the call.
        let ped = unsafe { guarded4(base + PED_OF, me.as_ptr() as u64, 0, 0, 0) } as usize;
        let handle = mem::read_u32(Some(ped).filter(|p| mem::plausible_ptr(*p))? + 0x9C)?;
        let at = unsafe { guarded4(base + INVENTORY_OF, u64::from(handle), 0, 0, 0) } as usize;
        let id = mem::read_u32(Some(at).filter(|p| mem::plausible_ptr(*p))? + 8)?;
        // Its weapons know which inventory they belong to.
        let back = pointer(at + 0x198)?;
        (back == at && id & 0xFF00_0000 == 0xC000_0000 && !MISSION_OWN.contains(&id)).then_some(Inventory { at, id })
    }

    /// A weapon from the menu, the player's own from then on: out of storage
    /// when it lies there, a new one otherwise. Whether the title took the
    /// order. None: it cannot be theirs just now (a mission, another body, a
    /// thing nobody owns), so it is only lent.
    ///
    /// # Safety
    /// On one of the title's threads; `me` is the player's reference.
    pub(super) unsafe fn loadout_give(&self, me: [u64; 2], weapon: u32) -> Option<bool> {
        let base = super::deck_aim::base().filter(|b| fits(*b))?;
        if mem::read_vec(base + MISSION, 1).is_none_or(|b| b[0] != 0) {
            return None;
        }
        // SAFETY: forwarded; the addresses are checked.
        let inv = unsafe { self.loadout_inventory(base, me) }.filter(|i| LEADS.contains(&i.id))?;
        let which = mem::read_vec(base + CONTAINER, 1).map(|b| usize::from(b[0])).filter(|w| *w < 8)?;
        let all = stored(inv.at, which)?;
        let body = Body { game: self, base, me, inv, which, hand: &mut None };
        // The save as it was, once a session: this stays in it.
        static COPIED: AtomicBool = AtomicBool::new(false);
        if !COPIED.swap(true, Ordering::Relaxed) {
            drop(crate::deck::shop::copy_once());
        }
        let name = loadout::name(weapon);
        if let Some(s) = all.iter().find(|s| s.weapon == weapon && s.slot == OWNED) {
            // SAFETY: as above; the record was just read.
            let answer = unsafe { body.take(s) };
            log(&format!("loadout: menu: {name} out of storage: {answer:?}"));
            if answer == Answer::Asked {
                *TO_FILL.lock().unwrap_or_else(|e| e.into_inner()) = Some((weapon, Instant::now()));
            }
            // Never a second one beside it. "Not now" is asked again by the
            // trainer, without anything having to make way.
            return Some(answer != Answer::NoRoom);
        }
        // SAFETY: as above.
        let answer = unsafe { body.ask(weapon, 9999, true) };
        log(&format!("loadout: menu: {name} for good: {answer:?}"));
        if answer != Answer::Asked {
            return None;
        }
        let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
        if !given.contains(&weapon) {
            given.push(weapon);
        }
        Some(true)
    }

    /// Draws what the menu took out of storage and fills it up: from there it
    /// comes with the rounds it was put away with, which may be none.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn loadout_fill(&self) {
        let mut lock = TO_FILL.lock().unwrap_or_else(|e| e.into_inner());
        let Some((weapon, since)) = *lock else { return };
        // SAFETY (all of these): forwarded; the player's own reference.
        let me = unsafe { self.native(PLAYER_PED_ID, &[]) }.ok().filter(|m| m[0] != 0).map(|m| [m[0], m[1]]);
        let Some(me) = me.filter(|_| since.elapsed().as_secs_f32() < 6.0) else {
            *lock = None;
            return;
        };
        if !unsafe { self.owns_weapon(me, weapon) } {
            return;
        }
        if unsafe { self.loadout_in_hand(me) } == weapon {
            let _ = unsafe { self.native(REFILL_AMMO_IN_CURRENT_PED_WEAPON, &[me[0], me[1]]) };
            *lock = None;
        } else {
            let _ = unsafe { self.native(SET_CURRENT_PED_WEAPON, &[me[0], me[1], u64::from(weapon), 1, 0, 0, 0, 0]) };
        }
    }

    /// Every frame; it looks twice a second.
    ///
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn loadout_tick(&self) {
        let now = Instant::now();
        let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let new = || State { keeper: Keeper::default(), start: now, looked: now, told: false, waits: "", hand: None, bodies: [None; 2] };
        let st = lock.get_or_insert_with(new);
        if now.duration_since(st.looked).as_secs_f32() < 0.5 {
            return;
        }
        st.looked = now;
        // SAFETY: forwarded.
        unsafe { self.loadout_fill() };
        let mut away = AWAY.swap(false, Ordering::Relaxed);
        let p = store::get();
        if !p.keep_weapons {
            // Switched on again, what is carried then is what counts.
            (st.keeper, st.told, st.hand) = (Keeper::begun(), true, None);
            return;
        }
        let Some(base) = super::deck_aim::base().filter(|b| fits(*b)) else { return };
        // SAFETY (all of these): forwarded from this function's contract.
        let Some(me) = unsafe { self.native(PLAYER_PED_ID, &[]) }.ok().filter(|m| m[0] != 0).map(|m| [m[0], m[1]]) else {
            // Looked at again with the player there.
            if away {
                AWAY.store(true, Ordering::Relaxed);
            }
            return;
        };
        let which = mem::read_vec(base + CONTAINER, 1).map_or(1, |b| usize::from(b[0]));
        let mut seen = None;
        let sight = match unsafe { self.loadout_busy(base, me) } {
            Some((why, mission)) => (Sight::Busy { mission }, why),
            None => {
                let who = unsafe { self.bodyshape_who(me) };
                let inv = unsafe { self.loadout_inventory(base, me) };
                match (usize::try_from(who).ok().filter(|w| *w < 2), inv, inv.filter(|_| which < 8).and_then(|i| stored(i.at, which))) {
                    (Some(who), Some(inv), Some(all)) => {
                        let has = unsafe { self.loadout_carried(me, inv, &all, &p.weapons[who]) };
                        seen = Some((inv, all));
                        (Sight::Free { who, has }, "")
                    }
                    (None, ..) => (Sight::Busy { mission: false }, "somebody else is played"),
                    _ => (Sight::Busy { mission: false }, "the weapons cannot be read"),
                }
            }
        };
        let (sight, why) = sight;
        // The same one in a new body: made again by a load. (Missions make
        // new ones as they like.)
        match &sight {
            Sight::Free { who, .. } => away |= st.bodies[*who].replace(me).is_some_and(|b| b != me),
            Sight::Busy { mission: true } => st.bodies = [None; 2],
            Sight::Busy { .. } => {}
        }
        if away {
            (st.told, st.hand) = (false, None);
        }
        // Told while a load is not dealt with yet, not on every menu.
        if !st.told && st.waits != why {
            st.waits = why;
            if !why.is_empty() {
                log(&format!("loadout: waiting, {why}"));
            }
        }
        if let (Sight::Free { who, has }, Some((inv, all)), false) = (&sight, &seen, st.told) {
            st.told = true;
            let list = |k: &[Kept]| k.iter().map(|k| format!("{} ({})", loadout::name(k.weapon), k.text())).collect::<Vec<_>>().join(", ");
            log(&format!("loadout: after loading {} has: {}", loadout::WHO[*who], list(has)));
            log(&format!("loadout: written down: {}", list(&p.weapons[*who])));
            for k in p.weapons[*who].iter().filter(|k| k.given) {
                let there = all.iter().any(|s| s.weapon == k.weapon && s.slot == OWNED);
                log(&format!("loadout: {} from the menu: the game {}", loadout::name(k.weapon), if there { "kept it" } else { "did NOT keep it" }));
            }
            let there: Vec<String> = all.iter().map(|s| format!("{} {:08X}/{:08X}", loadout::name(s.weapon), s.slot, s.holder)).collect();
            log(&format!("loadout: stored for inventory {:08X}: {}", inv.id, there.join(", ")));
        }
        // Without an inventory the keeper only rests: nothing is asked of it.
        let inv = seen.as_ref().map_or(Inventory { at: 0, id: 0 }, |s| s.0);
        let mut hand = st.hand.take();
        let mut body = Body { game: self, base, me, inv, which, hand: &mut hand };
        let news = st.keeper.step(now.duration_since(st.start).as_secs_f64(), away, &sight, &p.weapons, &mut body);
        st.hand = hand;
        for n in news {
            match n {
                News::Remember(who, what) => {
                    if what.iter().map(|k| k.weapon).ne(p.weapons[who].iter().map(|k| k.weapon)) {
                        let all: Vec<u32> = what.iter().map(|k| k.weapon).collect();
                        log(&format!("loadout: {} carries: {}", loadout::WHO[who], loadout::names(&all)));
                    }
                    store::change(|p| p.weapons[who] = what);
                }
                News::Done { who, back, lost } => {
                    log(&format!("loadout: {}: back: {}; not: {}", loadout::WHO[who], loadout::names(&back), loadout::names(&lost)));
                    unsafe { self.loadout_put_away(me, &back, st.hand.take()) };
                    let mut said = Vec::new();
                    if !back.is_empty() {
                        said.push(format!("Your weapons are back: {}.", loadout::names(&back)));
                    }
                    if !lost.is_empty() {
                        said.push(format!("Not put back: {}.", loadout::names(&lost)));
                    }
                    crate::knobs::show_notice(said.join(" "));
                }
            }
        }
    }

    /// What is on the body out of `all`; `memory` knows which of them came
    /// from the menu.
    ///
    /// # Safety
    /// On a script thread; `me` is the player's reference.
    unsafe fn loadout_carried(&self, me: [u64; 2], inv: Inventory, all: &[Stored], memory: &[Kept]) -> Vec<Kept> {
        let menu = GIVEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let from_menu = |w: u32| menu.contains(&w) || memory.iter().any(|k| k.weapon == w && k.given);
        let mut has: Vec<Kept> = Vec::new();
        for s in all {
            if has.iter().any(|h| h.weapon == s.weapon) {
                continue;
            }
            // SAFETY: forwarded; the trainer's own question.
            if unsafe { self.owns_weapon(me, s.weapon) } {
                // With one in storage and a borrowed one too: the one held.
                let same = || all.iter().filter(|o| o.weapon == s.weapon);
                let held = same().find(|o| o.holder == inv.id).unwrap_or(s);
                let owned = held.slot == OWNED;
                has.push(Kept { weapon: s.weapon, owned, given: owned && from_menu(s.weapon), ammo: unsafe { self.loadout_rounds(me, s.weapon) } });
            }
        }
        has
    }

    /// The game draws what it is given: back to what was in the hand before.
    ///
    /// # Safety
    /// On a script thread; `me` is the player's reference.
    unsafe fn loadout_put_away(&self, me: [u64; 2], back: &[u32], before: Option<u32>) {
        // SAFETY: forwarded; the numbers are the title's own.
        let now = unsafe { self.loadout_in_hand(me) };
        let Some(before) = before.filter(|b| *b != now && back.contains(&now)) else { return };
        let to = if before != 0 {
            u64::from(before)
        } else {
            unsafe { self.native(GET_DEFAULT_UNARMED_WEAPON, &[me[0], me[1]]) }.map_or(0, |r| r[0] & 0xFFFF_FFFF)
        };
        if to != 0 {
            let _ = unsafe { self.native(SET_CURRENT_PED_WEAPON, &[me[0], me[1], to, 1, 0, 0, 0, 0]) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An inventory as the title lays it out, in memory of our own.
    struct Fake {
        inv: Box<[u64; 64]>,
        container: Box<[u64; 16]>,
        list: Box<[u64; 8]>,
        records: Vec<Box<[u64; 16]>>,
        kinds: Vec<Box<[u32; 4]>>,
    }

    fn at<T>(b: &T) -> u64 {
        std::ptr::from_ref(b) as u64
    }

    fn fake(all: &[(u32, u32, u32)]) -> Fake {
        let mut f = Fake {
            inv: Box::new([0; 64]), container: Box::new([0; 16]), list: Box::new([0; 8]), records: vec![], kinds: vec![],
        };
        for (i, (weapon, slot, holder)) in all.iter().enumerate() {
            f.kinds.push(Box::new([0, 0, *weapon, 0]));
            let mut r = Box::new([0u64; 16]);
            r[0x30 / 8] = at(&*f.container);
            r[0x38 / 8] = at(&*f.kinds[i]);
            r[0x40 / 8] = u64::from(*slot);
            r[0x58 / 8] = u64::from(*holder);
            f.list[i] = at(&*r);
            f.records.push(r);
        }
        f.container[1] = at(&*f.list);
        // The room it has stands behind the count.
        f.container[2] = all.len() as u64 | 32 << 16;
        f.container[0x40 / 8] = u64::from(SLOT_WEAPONS);
        f.inv[(0x70 + 8) / 8] = at(&*f.container);
        f
    }

    #[test]
    fn stored_weapons_are_read_as_the_title_keeps_them() {
        let f = fake(&[(0x5DD5_E66D, OWNED, 0), (0x3DB0_3763, UNOWNED[0], 0xC000_0003), (FISTS, OWNED, 0), (0x1FEF_3CBD, 0xB0D7_7466, 0)]);
        let all = stored(at(&*f.inv) as usize, 1).unwrap();
        assert_eq!(all.iter().map(|s| (s.weapon, s.slot, s.holder)).collect::<Vec<_>>(), [
            (0x5DD5_E66D, OWNED, 0),
            (0x3DB0_3763, UNOWNED[0], 0xC000_0003),
        ]);
        assert_eq!(all[0].record as u64, at(&*f.records[0]));
        assert_eq!(stored(at(&*fake(&[]).inv) as usize, 1), Some(vec![]));
    }

    #[test]
    fn anything_else_is_not_taken_for_weapons() {
        let mut f = fake(&[(0x5DD5_E66D, OWNED, 0)]);
        assert_eq!(stored(at(&*f.inv) as usize, 0), None, "no container there");
        f.records[0][0x30 / 8] = at(&*f.inv);
        assert_eq!(stored(at(&*f.inv) as usize, 1), None, "a record of another");
        let mut f = fake(&[(0x5DD5_E66D, OWNED, 0)]);
        f.container[0x40 / 8] = 1;
        assert_eq!(stored(at(&*f.inv) as usize, 1), None, "another container");
    }

    /// The names behind the numbers, spread as the title spreads them.
    #[test]
    fn slots_are_the_ones_named() {
        let joaat = |s: &str| {
            let h = s.bytes().fold(0u32, |h, c| {
                let h = h.wrapping_add(u32::from(c));
                let h = h.wrapping_add(h << 10);
                h ^ h >> 6
            });
            let h = h.wrapping_add(h << 3);
            let h = h ^ h >> 11;
            h.wrapping_add(h << 15)
        };
        assert_eq!(joaat("slotid_weapon_container"), SLOT_WEAPONS);
        assert_eq!(joaat("slotid_owned_weapons_0"), OWNED);
        assert_eq!(["slotid_unowned_weapons_0", "slotid_unowned_weapons_1"].map(joaat), UNOWNED);
    }

    /// The title reads the source at +0x6C and the weapon at +0x64.
    #[test]
    fn a_request_is_laid_out_as_the_title_reads_it() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<WeaponInventoryRequest>(), 0x90);
        assert_eq!(offset_of!(WeaponInventoryRequest, weapon), 0x64);
        assert_eq!(offset_of!(WeaponInventoryRequest, source_inventory), 0x6C);
        assert_eq!(offset_of!(WeaponInventoryRequest, ammo_quantity), 0x74);
        assert_eq!(offset_of!(WeaponInventoryRequest, slot_key), 0x78);
    }

    /// With the title's image as it lies in memory: VICEDECK_IMAGE.
    #[test]
    #[ignore = "needs the title's image"]
    fn every_address_fits_the_build() {
        let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        for (rva, want) in CHECKS {
            let want: Vec<u8> = want.split(' ').map(|b| u8::from_str_radix(b, 16).unwrap()).collect();
            assert_eq!(&image[rva..rva + want.len()], &want[..], "{rva:#x}");
        }
        // The one line sets the byte that is read.
        let to = i32::from_le_bytes(image[SETS_MISSION + 2..SETS_MISSION + 6].try_into().unwrap());
        assert_eq!((SETS_MISSION + 6).wrapping_add_signed(to as isize), MISSION);
        // Taken while he played: no mission, and the second container.
        assert_eq!((image[MISSION], image[CONTAINER]), (0, 1));
        let u32_at = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().unwrap()) as usize;
        let pe = u32_at(0x3C);
        let (count, optional) = (u32_at(pe + 6) & 0xFFFF, u32_at(pe + 20) & 0xFFFF);
        let code: Vec<(usize, &[u8])> = (0..count)
            .map(|i| pe + 24 + optional + i * 40)
            .filter(|h| u32_at(h + 36) & 0x2000_0000 != 0)
            .map(|h| (u32_at(h + 12), &image[u32_at(h + 12)..(u32_at(h + 12) + u32_at(h + 8)).min(image.len())]))
            .collect();
        let table = pe + 24 + 112 + 3 * 8;
        let pdata = &image[u32_at(table)..u32_at(table) + u32_at(table + 4)];
        let natives = crate::game::natives::scan(&code, &crate::game::natives::functions_of(pdata));
        let at = [0x446_00C0, 0x3CC_E040, 0x4A8_4FB0, 0x4A8_4F50, 0x4A8_81D0, 0x4A8_2950, 0x4A8_ECA0, 0x4A8_2C80];
        for (n, want) in USED.into_iter().zip(at) {
            assert_eq!(natives.find(n), Some(want), "{n:#x}");
        }
        for n in USED {
            assert!(natives.find(n).is_some(), "{n:#x}");
        }
    }
}
