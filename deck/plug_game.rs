// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//
// How a tile gets onto the phone's home screen and a picture into the game,
// the addresses and object layouts included, was worked out by VISE
// (https://github.com/letilav0/VISE, Copyright (c) 2026 letilav0, MIT); how a
// page gets onto the handset by phone-kit (https://github.com/dazacode/phone-kit,
// MIT OR Apache-2.0), vise-trailer and Palmshift.
//! Plug on the game's own phone: its icon among the apps, and its pages on
//! the handset's glass while it is open. A child module of the trainer's
//! `actions`. Everything here fits build 1.0.2.1 alone: unless every address
//! holds the bytes it should, nothing is touched.

use super::*;
use crate::deck::{helper, pad, plug, plug::Press, store};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

// The title's functions that are called.
const LOCK: usize = 0x4B40;
const UNLOCK: usize = 0x4D9_DAB0;
/// The lock the scripts' own interface commands take.
const UI_LOCK: usize = 0xAAD_44E0;
const NEW: usize = 0x7C_D470;
const ARRAY_STORE: usize = 0x3DF_DBB0;
const TELL_FIELD: usize = 0x151_7F10;
const TELL_APPENDED: usize = 0x44D_1310;
const ALLOCATE: usize = 0x4F9_7130;
const MAKE_TEXTURE: usize = 0x34_BEB0;
const MAKE_BOOK: usize = 0x1D5_A370;
const BOOK_ADD: usize = 0x5C0_61F0;
const SHELVE: usize = 0x1D5_A3E0;
const SHELVED: usize = 0x1D5_A310;
const LET_TEXTURE: usize = 0x4FB_0380;
const SHELF: usize = 0xAB4_2E88;
const SHELF_VTABLE: usize = 0x61C_F7C0;
const FROM_SHELF: usize = 0x1A2_FED0;
/// What a native makes of an entity's reference: the entity.
const ENTITY_OF: usize = 0x35_0170;
/// The glass each entity was given, by the hash of its handle: how many
/// buckets, and where they are.
const GLASSES: usize = 0x766_1238;
/// The handler of _DRAW_SCRIPT_SPRITE_WITH_UV (0x9F47B86CD5A28148): the search
/// that finds the other natives does not find this one.
const SPRITE: usize = 0x3C0_7B10;
// The ones that are listened to.
const REGISTER: usize = 0x44C_CEE0;
const UNREGISTER: usize = 0x44C_E460;
const CLEARED: usize = 0x44C_C860;
const TEXT_MADE: usize = 0x375_89B0;
const EVENT: usize = 0x44D_1130;
const WORDS: usize = 0x375_80D0;
const ASSET: usize = 0x403_7A10;
const ASSET_READY: usize = 0x13B_8A20;
const ASSET_SIZE: usize = 0x15B_E960;

/// What must stand at each address.
const CHECKS: [(usize, &str); 26] = [
    (ENTITY_OF, "56 48 83 EC 20 E8 56 71 0E 00 48 85 C0 74 1E 48"),
    (SPRITE, "56 57 48 81 EC B8 00 00 00 C5 78 29 84 24 A0 00"),
    (LOCK, "41 57 41 56 56 57 55 53 48 83 EC 28 8B 69 1C"),
    (UNLOCK, "48 8B 01 FF 49 10 75 2A 49 B8 00 00 00 00 FF FF"),
    (NEW, "56 57 53 48 83 EC 30 48 8D 5C 24 28 48 89 CE 48 89 D7"),
    (ARRAY_STORE, "4C 8B 49 20 48 89 C8 45 8B 51 6C 41 F6 C2 1C 74 50"),
    (TELL_FIELD, "56 57 53 48 83 EC 30 48 89 CE E8"),
    (TELL_APPENDED, "56 57 53 48 83 EC 60 48 8D 54 24 20 48 C7 02 00 00 00 00 E8"),
    (ALLOCATE, "BA 10 00 00 00 E9"),
    (MAKE_TEXTURE, "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 68"),
    (MAKE_BOOK, "56 48 83 EC 20 48 89 CE E8"),
    (BOOK_ADD, "56 57 53 48 83 EC 30 48 89 CF 89 54 24 24 4C 89 C6 48 83 C1 20 31 DB 0F B7 47 28"),
    (SHELVE, "41 57 41 56 56 57 55 53 48 83 EC 28 48 89 CF 48 8B 09"),
    (SHELVED, "44 8B 91 98 00 00 00 49 89 D0 48 89 D0 31 D2"),
    (LET_TEXTURE, "56 48 83 EC 20 66 B8 FF FF 66 F0 0F C1 41 46"),
    (FROM_SHELF, "41 56 56 57 55 53 48 83 EC 60"),
    (MAKE_BOOK + 0x2E, "48 89 46 20 89 46 28 48 89 46 30 89 46 38"),
    (REGISTER, "56 48 83 EC 30 83 79 10 00 48 89 CE 0F 88 89 00 00 00"),
    (UNREGISTER, "56 48 83 EC 30 83 79 10 00 48 89 CE 78 7F"),
    (CLEARED, "56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 28"),
    (TEXT_MADE, "56 57 53 48 83 EC 30 83 79 10 00 48 89 CE 78 44"),
    (EVENT, "56 57 48 83 EC 28 48 85 D2 74 1D"),
    (WORDS, "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 78"),
    (ASSET, "41 56 56 57 53 48 83 EC 58 48 89 CF 4C 89 C1"),
    (ASSET_READY, "41 57 41 56 41 55 41 54 56 57 53 48 83 EC 30"),
    (ASSET_SIZE, "56 48 83 EC 20 48 C7 01 00 00 00 00 48 85 D2"),
];

// The scripts' own functions.
const PHONE_MODEL: u64 = 0xC9C4_698B_3094_82AE;
const IN_RIGHT_HAND: u64 = 0x562E_4C2A_72A2_0A2F;
const IN_LEFT_HAND: u64 = 0xECDA_45FE_2912_BC38;
const PUT_GLASS: u64 = 0x8322_B519_6D98_C143; // _UPDATE_RENDER_TARGET_ON_ENTITY
const MAKE_GLASS: u64 = 0x1C97_BB4B_5767_1734; // _ALLOCATE_RENDER_TARGET
const FREE_GLASS: u64 = 0xB349_B422_3936_5CDF; // _DEALLOCATE_RENDER_TARGET
const DRAW_ONTO: u64 = 0xD72A_98A8_1AAF_321E; // SET_TEXT_RENDER_ID
const NO_CONTROL: u64 = 0xF863_0943_0166_4992; // DISABLE_CONTROL_ACTION
const ALL_NATIVES: [u64; 8] = [PHONE_MODEL, IN_RIGHT_HAND, IN_LEFT_HAND, PUT_GLASS, MAKE_GLASS, FREE_GLASS, DRAW_ONTO, NO_CONTROL];

/// What the phone's own pages and the player react to: taken from the game
/// while Plug is open.
const PHONE_CONTROLS: [u32; 25] = [
    0x911C_B09E, 0x0DC1_5ADD, 0x6319_DB71, 0x4403_F97F, 0xB1DA_5574, 0x05CA_7C52, 0xAD7F_CC5B, 0x1AF8_1D9E, 0xA65E_BAB4,
    0x65F9_EC5B, 0x82A9_B758, 0xDEB3_4313, 0x43DB_F61F, 0x3793_3367, 0xC7B5_340A, 0x3085_88E6, 0x22A3_B800, 0x156F_7119,
    0xD596_CFB0, 0x771D_6E13, 0x7C01_62C0, 0x4CF8_71D0, 0xFBD7_B3E6, 0xA4DB_0458, 0x6DB8_C62F,
];

// The home screen as the phone's script keeps it.
const HOME_NAME: u32 = 0x5AF9_E133;
const HOME_CLASS: u32 = 0x910D_6A0F;
const WRAPPER_CLASS: u32 = 0x3300_F2B0;
const TILE_CLASS: u32 = 0x5E56_4F80;
const APPS: usize = 0x28;
const INPUTS_ON: usize = 0x40;
const LABEL_AT: usize = 0x44;
const SPOKEN_AT: usize = 0x48;
const LABEL_SHOWN: usize = 0x90;
const SELECT_ON: usize = 0x98;
/// "No Notifications", "1 Notification", "~1~ Notifications": the first text
/// made after the apps are in.
const AFTER_APPS: [u32; 3] = [0xCC80_8DDD, 0xB779_D600, 0xA785_3678];
const PHONE_EVENTS: u32 = 0xC44A_10D7;
const FOCUSED: u32 = 0x9847_50E7;
const FOCUS_LOST: u32 = 0xDA4D_50F6;
const SELECTED: u32 = 0xB841_988C;
const LAUNCH: u32 = 0xE15D_E0A1;
const LEAVE_HOME: u32 = 0xDE4D_21CB;

/// Plug's own numbers: its app, its label's text, its pictures.
const APP: u32 = 0x5644_1001;
const LABEL: u32 = 0x5644_4B01;
const ICON_KEY: u64 = 0x5644_506C_7567_0001;
const ICON_HASH: u32 = 0x5644_0010;
const PAGE_KEYS: [u64; 3] = [0x5644_506C_7567_0011, 0x5644_506C_7567_0012, 0x5644_506C_7567_0013];
const PAGE_HASH: u32 = 0x5644_0020;
const ANY_TABLE: u64 = 0xFFFF_FFFE_A5B6_7FD4;

static BASE: AtomicUsize = AtomicUsize::new(0);
/// The listeners are in, and the icon's picture is in the game.
static READY: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);
/// The first tile is about to be made; whether that was said already.
static RISKY: AtomicBool = AtomicBool::new(false);
static TRIED: AtomicBool = AtomicBool::new(false);
/// The home screen's fields, while the phone is out.
static HOME: AtomicUsize = AtomicUsize::new(0);
static FILLING: AtomicBool = AtomicBool::new(false);
static ON_HOME: AtomicBool = AtomicBool::new(false);

/// The phone is in the player's hand, as far as Plug sees it.
pub(super) fn phone_out() -> bool {
    HOME.load(Ordering::Acquire) != 0
}
static LAUNCHES: AtomicU32 = AtomicU32::new(0);
static ICON_SIZE: AtomicU32 = AtomicU32::new(0);

fn at(rva: usize) -> usize {
    BASE.load(Ordering::Relaxed) + rva
}

/// A function of the title with up to four plain arguments.
///
/// # Safety
/// `rva` is one of the checked addresses, its arguments what it takes.
unsafe fn call(rva: usize, a: u64, b: u64, c: u64) -> u64 {
    // SAFETY: the caller's contract.
    let f: unsafe extern "win64" fn(u64, u64, u64) -> u64 = unsafe { std::mem::transmute(at(rva)) };
    unsafe { f(a, b, c) }
}

/// Runs `f` under the interface's lock. The title takes it again itself where
/// it needs to: it counts.
///
/// # Safety
/// On one of the title's threads.
unsafe fn locked<R>(f: impl FnOnce() -> R) -> R {
    unsafe { call(LOCK, at(UI_LOCK) as u64, 0, 0) };
    let r = f();
    unsafe { call(UNLOCK, at(UI_LOCK) as u64, 0, 0) };
    r
}

fn byte(address: usize) -> Option<u8> {
    let mut b = [0u8];
    mem::read(address, &mut b).then_some(b[0])
}

fn pointer(address: usize) -> Option<usize> {
    mem::read_u64(address).map(|p| p as usize).filter(|p| mem::plausible_ptr(*p))
}

/// The name of the class an object of the scripts belongs to.
fn class_of(object: usize) -> Option<(usize, u32)> {
    let class = pointer(object)?;
    Some((class, mem::read_u32(class + 0x18)?))
}

// ------------------------------------------------------------------ the tile

#[derive(Clone, Copy)]
struct Grid {
    list: usize,
    storage: usize,
    length: u32,
    count: u32,
    changes: u32,
    room: u32,
    wrapper_class: usize,
    tile_class: usize,
    /// A tile of the game's own to take after.
    tile: usize,
    word: u64,
}

fn grid(home: usize) -> Option<Grid> {
    let list = pointer(home + APPS)?;
    let storage = pointer(list + 8)?;
    let (count, changes) = (mem::read_u32(list + 0x10)?, mem::read_u32(list + 0x14)?);
    let (length, room) = (mem::read_u32(storage + 8)?, mem::read_u32(storage + 0xC)?);
    if count == 0 || count > room || room > 64 || length < count || length > 64 {
        return None;
    }
    let mut found = None;
    for i in (0..count as usize).rev() {
        let one = (|| {
            let wrapper = pointer(storage + 0x28 + i * 8)?;
            let (wrapper_class, name) = class_of(wrapper)?;
            // Flags that would have a new one made among the old objects.
            let flags = mem::read_u32(wrapper_class + 0x6C)?;
            let tile = pointer(wrapper + 8)?;
            let (tile_class, tile_name) = class_of(tile)?;
            if name != WRAPPER_CLASS || flags & 0x405C != 0 || tile_name != TILE_CLASS {
                return None;
            }
            let word = mem::read_u64(wrapper + 0x10)?;
            let icon = mem::read_u64(tile + 8 + 8)?;
            Some((Grid { list, storage, length, count, changes, room, wrapper_class, tile_class, tile, word }, icon))
        })();
        let Some((g, icon)) = one else { continue };
        if icon != 0 {
            return Some(g);
        }
        found.get_or_insert(g);
    }
    found
}

/// A new object of the scripts' of `class`.
///
/// # Safety
/// Inside the moment the script fills its grid, on its thread.
unsafe fn object(class: usize) -> Option<usize> {
    let mut made = 0u64;
    unsafe { call(NEW, &raw mut made as u64, class as u64, 0) };
    Some(made as usize).filter(|p| mem::plausible_ptr(*p))
}

/// Puts Plug's tile behind the others. Every address is read anew after each
/// new object: making one may move the others.
///
/// # Safety
/// As [`object`].
unsafe fn add_tile(home: usize) -> Result<(u32, u32), &'static str> {
    let fits = |g: &Grid, n: u32| g.count == n && g.count < g.room;
    let g = grid(home).ok_or("the grid does not read")?;
    let n = g.count;
    if !fits(&g, n) {
        return Err("no free place on the home screen");
    }
    let slot = |g: &Grid| g.storage + 0x28 + n as usize * 8;
    // The wrapper first, parked behind the last one where nothing looks yet.
    let wrapper = unsafe { object(g.wrapper_class) }.ok_or("no wrapper")?;
    let g = grid(home).filter(|g| fits(g, n)).ok_or("the grid changed (1)")?;
    unsafe { call(ARRAY_STORE, g.storage as u64, n.into(), wrapper as u64) };
    // What the scripts' collector looks through ends at the length.
    if !mem::write(g.storage + 8, &g.length.max(n + 1).to_le_bytes()) {
        return Err("the length does not write");
    }
    let tile = unsafe { object(g.tile_class) }.ok_or("no tile")?;
    let g = grid(home).filter(|g| fits(g, n)).ok_or("the grid changed (2)")?;
    let wrapper = pointer(slot(&g)).ok_or("the wrapper is gone")?;
    let mut fields = [0u8; 0x20];
    if !mem::read(g.tile + 8, &mut fields) {
        return Err("no tile to take after");
    }
    fields[0..4].copy_from_slice(&APP.to_le_bytes());
    fields[4..8].copy_from_slice(&LABEL.to_le_bytes());
    fields[8..16].copy_from_slice(&ICON_KEY.to_le_bytes());
    // No dot, enabled, not pulsing.
    (fields[0x10], fields[0x11], fields[0x12]) = (0, 1, 0);
    let field = tile + 8;
    if !mem::write(field, &fields)
        || !mem::write(wrapper + 8, &(tile as u64).to_le_bytes())
        || !mem::write(wrapper + 0x10, &g.word.to_le_bytes())
    {
        return Err("the tile does not write");
    }
    unsafe {
        locked(|| {
            for off in [0u64, 8, 0x10, 4] {
                call(TELL_FIELD, field as u64 + off, 0, 0);
            }
        })
    };
    let g = grid(home).filter(|g| fits(g, n)).ok_or("the grid changed (3)")?;
    let there = pointer(slot(&g)).and_then(|w| pointer(w + 8)).and_then(|t| mem::read_u32(t + 8));
    if there != Some(APP) {
        return Err("the tile is not where it was put");
    }
    if !mem::write(g.storage + 8, &g.length.max(n + 1).to_le_bytes())
        || !mem::write(g.list + 0x10, &(n + 1).to_le_bytes())
        || !mem::write(g.list + 0x14, &g.changes.wrapping_add(1).to_le_bytes())
    {
        return Err("the count does not write");
    }
    unsafe { locked(|| call(TELL_APPENDED, (home + APPS) as u64, 0, 0)) };
    Ok((n + 1, g.room))
}

// ------------------------------------------------------------------ the focus

/// What the home screen said under the icons before Plug had the focus.
#[derive(Clone, Copy)]
struct Focus {
    slot: u32,
    label: u32,
    spoken: u32,
    shown: u8,
    select: u8,
}

static FOCUS: Mutex<Option<Focus>> = Mutex::new(None);
/// The last button press on the tile that was taken: where the script had it
/// copied to, and its number.
static TAKEN: Mutex<Option<(usize, u32)>> = Mutex::new(None);

fn focus() -> Option<Focus> {
    *FOCUS.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_focus(f: Option<Focus>) {
    *FOCUS.lock().unwrap_or_else(|e| e.into_inner()) = f;
}

fn take_press(now: Option<(usize, u32)>) -> bool {
    let mut t = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    let new = now.is_some() && *t != now;
    *t = now;
    new
}

/// Gives the words under the icons back.
///
/// # Safety
/// Under the interface's lock.
unsafe fn unfocus(home: usize) {
    let Some(f) = focus() else { return };
    set_focus(None);
    let tell = |off: usize| {
        unsafe { call(TELL_FIELD, (home + off) as u64, 0, 0) };
    };
    for (off, was) in [(LABEL_AT, f.label), (SPOKEN_AT, f.spoken)] {
        // The script's own words since then stay.
        if mem::read_u32(home + off) == Some(LABEL) && mem::write(home + off, &was.to_le_bytes()) {
            tell(off);
        }
    }
    for (off, was) in [(LABEL_SHOWN, f.shown), (SELECT_ON, f.select)] {
        if byte(home + off) == Some(1) && was != 1 && mem::write(home + off, &[was]) {
            tell(off);
        }
    }
}

/// An event of the phone's, as the script is about to see it. What is for
/// Plug's tile is taken out: with no type the script drops it itself.
///
/// # Safety
/// Under the interface's lock; `event` is the script's own copy.
unsafe fn on_event(event: usize) {
    let home = HOME.load(Ordering::Acquire);
    let (Some(kind), Some(index), Some(what)) = (mem::read_u32(event), mem::read_u32(event + 4), mem::read_u32(event + 8)) else {
        return;
    };
    if home == 0 {
        return;
    }
    let drop_it = || {
        mem::write(event, &0u32.to_le_bytes());
    };
    if byte(home + INPUTS_ON) != Some(1) || what == LEAVE_HOME {
        take_press(None);
        unsafe { unfocus(home) };
        return;
    }
    match kind {
        SELECTED if what == LAUNCH => {
            if focus().is_some() {
                drop_it();
                if take_press(Some((event, index))) {
                    LAUNCHES.fetch_add(1, Ordering::AcqRel);
                }
            }
        }
        FOCUS_LOST => {
            if focus().is_some_and(|f| f.slot == index) && what == APP {
                unsafe { unfocus(home) };
            }
        }
        FOCUSED => {
            if what != APP {
                take_press(None);
                unsafe { unfocus(home) };
                return;
            }
            if focus().is_none() {
                let was = (|| {
                    Some(Focus {
                        slot: index,
                        label: mem::read_u32(home + LABEL_AT)?,
                        spoken: mem::read_u32(home + SPOKEN_AT)?,
                        shown: byte(home + LABEL_SHOWN)?,
                        select: byte(home + SELECT_ON)?,
                    })
                })();
                let Some(was) = was else { return };
                set_focus(Some(was));
            }
            let ok = mem::write(home + LABEL_AT, &LABEL.to_le_bytes())
                && mem::write(home + SPOKEN_AT, &LABEL.to_le_bytes())
                && mem::write(home + LABEL_SHOWN, &[1])
                && mem::write(home + SELECT_ON, &[1]);
            if ok {
                for off in [LABEL_AT, SPOKEN_AT, LABEL_SHOWN, SELECT_ON] {
                    unsafe { call(TELL_FIELD, (home + off) as u64, 0, 0) };
                }
                drop_it();
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ listening

/// Where a function goes on behind the listener.
static BACK: [AtomicUsize; 9] = [const { AtomicUsize::new(0) }; 9];

thread_local! {
    /// Telling the interface something may bring its events round again.
    static DEEP: Cell<bool> = const { Cell::new(false) };
}

/// A panic must not run into the title's frames.
fn calm(f: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(f)).is_err() {
        READY.store(false, Ordering::Release);
        log("plug: stopped by an error");
    }
}

/// The arguments of a script's call: a context whose first word leads to them.
///
/// # Safety
/// `cell` is the context a native's handler was given.
unsafe fn arguments<const N: usize>(cell: *const *const u64) -> [u64; N] {
    let args = unsafe { *cell };
    std::array::from_fn(|i| unsafe { *args.add(i) })
}

/// # Safety
/// As [`arguments`].
unsafe fn forward(which: usize, cell: *const *const u64) {
    let f: unsafe extern "win64" fn(*const *const u64) = unsafe { std::mem::transmute(BACK[which].load(Ordering::Acquire)) };
    unsafe { f(cell) };
}

unsafe extern "win64" fn on_register(cell: *const *const u64) {
    // SAFETY (all of the listeners): called by the title as the function each
    // stands in for, with that function's arguments.
    unsafe { forward(0, cell) };
    let [name, object] = unsafe { arguments::<2>(cell) };
    if name as u32 != HOME_NAME || !READY.load(Ordering::Acquire) {
        return;
    }
    calm(|| {
        let object = object as usize;
        if class_of(object).is_some_and(|c| c.1 == HOME_CLASS) && HOME.swap(object + 8, Ordering::AcqRel) != object + 8 {
            ON_HOME.store(false, Ordering::Release);
            set_focus(None);
            take_press(None);
        }
    });
}

unsafe extern "win64" fn on_unregister(cell: *const *const u64) {
    let [object] = unsafe { arguments::<1>(cell) };
    unsafe { forward(1, cell) };
    let home = HOME.load(Ordering::Acquire);
    if home != 0 && object as usize + 8 == home {
        HOME.store(0, Ordering::Release);
        FILLING.store(false, Ordering::Release);
        ON_HOME.store(false, Ordering::Release);
        LAUNCHES.store(0, Ordering::Release);
        set_focus(None);
        take_press(None);
    }
}

unsafe extern "win64" fn on_cleared(cell: *const *const u64) {
    unsafe { forward(2, cell) };
    let [field] = unsafe { arguments::<1>(cell) };
    let home = HOME.load(Ordering::Acquire);
    if home != 0 && field as usize == home + APPS && READY.load(Ordering::Acquire) {
        if WANTED.load(Ordering::Acquire) && !TRIED.swap(true, Ordering::AcqRel) {
            let _ = std::fs::write(mark(), "tile");
            RISKY.store(true, Ordering::Release);
        }
        FILLING.store(true, Ordering::Release);
        ON_HOME.store(false, Ordering::Release);
        set_focus(None);
        take_press(None);
    }
}

unsafe extern "win64" fn on_text(cell: *const *const u64) {
    if !FILLING.load(Ordering::Acquire) {
        unsafe { forward(3, cell) };
        return;
    }
    // Before it is made: the answer may be put over the first argument.
    let args = unsafe { arguments::<3>(cell) };
    unsafe { forward(3, cell) };
    if !args.iter().any(|a| AFTER_APPS.contains(&(*a as u32))) || !FILLING.swap(false, Ordering::AcqRel) {
        return;
    }
    let home = HOME.load(Ordering::Acquire);
    if home == 0 || !WANTED.load(Ordering::Acquire) || !READY.load(Ordering::Acquire) {
        return;
    }
    calm(|| match unsafe { add_tile(home) } {
        Ok((n, room)) => {
            ON_HOME.store(true, Ordering::Release);
            log_once(&format!("plug: on the phone, {n} of {room} places taken"));
        }
        Err(why) => log_once(&format!("plug: not on the phone: {why}")),
    });
}

unsafe extern "win64" fn on_events(channel: u32, event: usize) -> u8 {
    let f: unsafe extern "win64" fn(u32, usize) -> u8 = unsafe { std::mem::transmute(BACK[4].load(Ordering::Acquire)) };
    let there = unsafe { f(channel, event) };
    if channel == PHONE_EVENTS && ON_HOME.load(Ordering::Acquire) {
        if there == 0 {
            take_press(None);
        } else if event != 0 && !DEEP.replace(true) {
            calm(|| unsafe { on_event(event) });
            DEEP.set(false);
        }
    }
    there
}

/// The app's name as the title keeps a text: a table of functions, of which
/// it calls the second to be told where the words are.
#[repr(C)]
struct Words {
    functions: *const [usize; 6],
    text: *const u8,
}
// SAFETY: never changed.
unsafe impl Sync for Words {}
// SAFETY: as above.
unsafe impl Send for Words {}

unsafe extern "win64" fn words_none(_: *const Words, _: i32, _: *mut u8) -> bool {
    false
}

unsafe extern "win64" fn words_get(me: *const Words, _: i32, out: *mut u8) -> bool {
    if me.is_null() || out.is_null() {
        return false;
    }
    // SAFETY: the title's record, whose text pointer stands at +0x18.
    unsafe { out.add(0x18).cast::<*const u8>().write_unaligned((*me).text) };
    true
}

fn words() -> *const Words {
    static TABLE: std::sync::OnceLock<[usize; 6]> = std::sync::OnceLock::new();
    static TEXT: &[u8] = b"Plug\0";
    static WORDS_OF: std::sync::OnceLock<Words> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let (none, get) = (words_none as unsafe extern "win64" fn(_, _, _) -> _ as usize, words_get as unsafe extern "win64" fn(_, _, _) -> _ as usize);
        [none, get, none, none, none, none]
    });
    WORDS_OF.get_or_init(|| Words { functions: table, text: TEXT.as_ptr() })
}

unsafe extern "win64" fn on_words(table: *mut u64, hash: u32, exact: u64, found: *mut u64) -> usize {
    if hash == LABEL {
        for p in [table, found] {
            if !p.is_null() {
                unsafe { p.write_unaligned(ANY_TABLE) };
            }
        }
        return words() as usize;
    }
    let f: unsafe extern "win64" fn(*mut u64, u32, u64, *mut u64) -> usize = unsafe { std::mem::transmute(BACK[5].load(Ordering::Acquire)) };
    unsafe { f(table, hash, exact, found) }
}

#[repr(C, align(16))]
struct Place([f32; 4]);

unsafe extern "win64" fn on_asset(context: usize, data: usize, key: u64, place: *const f32) -> usize {
    if key == ICON_KEY && context != 0 && data != 0 && !place.is_null() && ICON_SIZE.load(Ordering::Acquire) != 0 {
        let renderer = unsafe { *((context + 0x18) as *const usize) };
        let flags = unsafe { *((data + 0x10) as *const u32) };
        let at_ = Place(std::array::from_fn(|i| unsafe { place.add(i).read_unaligned() }));
        if renderer != 0 {
            let f: unsafe extern "win64" fn(usize, u32, u64, u32, *const Place) -> usize = unsafe { std::mem::transmute(at(FROM_SHELF)) };
            let got = unsafe { f(renderer, flags, ICON_KEY, ICON_HASH, &at_) };
            if got != 0 {
                return got;
            }
        }
    }
    let f: unsafe extern "win64" fn(usize, usize, u64, *const f32) -> usize = unsafe { std::mem::transmute(BACK[6].load(Ordering::Acquire)) };
    unsafe { f(context, data, key, place) }
}

unsafe extern "win64" fn on_asset_ready(reference: *const u64) -> u8 {
    if !reference.is_null() && unsafe { *reference.add(1) } == ICON_KEY && ICON_SIZE.load(Ordering::Acquire) != 0 {
        return 1;
    }
    let f: unsafe extern "win64" fn(*const u64) -> u8 = unsafe { std::mem::transmute(BACK[7].load(Ordering::Acquire)) };
    unsafe { f(reference) }
}

unsafe extern "win64" fn on_asset_size(out: *mut f32, key: u64) {
    let size = ICON_SIZE.load(Ordering::Acquire);
    if key == ICON_KEY && !out.is_null() && size != 0 {
        unsafe {
            out.write_unaligned(size as f32);
            out.add(1).write_unaligned(size as f32);
        }
        return;
    }
    let f: unsafe extern "win64" fn(*mut f32, u64) = unsafe { std::mem::transmute(BACK[8].load(Ordering::Acquire)) };
    unsafe { f(out, key) };
}

/// Where each listener goes, and how many whole instructions' bytes it takes
/// the place of: none of them points at anything relative to itself.
fn listeners() -> [(usize, usize, usize); 9] {
    [
        (REGISTER, 5, on_register as unsafe extern "win64" fn(_) as usize),
        (UNREGISTER, 5, on_unregister as unsafe extern "win64" fn(_) as usize),
        (CLEARED, 6, on_cleared as unsafe extern "win64" fn(_) as usize),
        (TEXT_MADE, 7, on_text as unsafe extern "win64" fn(_) as usize),
        (EVENT, 6, on_events as unsafe extern "win64" fn(_, _) -> _ as usize),
        (WORDS, 8, on_words as unsafe extern "win64" fn(_, _, _, _) -> _ as usize),
        (ASSET, 5, on_asset as unsafe extern "win64" fn(_, _, _, _) -> _ as usize),
        (ASSET_READY, 6, on_asset_ready as unsafe extern "win64" fn(_) -> _ as usize),
        (ASSET_SIZE, 5, on_asset_size as unsafe extern "win64" fn(_, _) as usize),
    ]
}

/// What stood at each place, for the way out.
static WERE: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());

/// `take` bytes of a function and the way back into it; behind them, 0x40
/// further, the way to the listener.
fn detour(first: &[u8], back: usize, to: usize) -> Vec<u8> {
    let jump = |to: usize| [&[0xFF, 0x25, 0, 0, 0, 0][..], &(to as u64).to_le_bytes()].concat();
    let mut page = [first, &jump(back)].concat();
    page.resize(0x40, 0xCC);
    page.extend(jump(to));
    page
}

/// The eight bytes that lead from `site` to `page` + 0x40.
fn lead(site: usize, page: usize, was: u64, take: usize) -> Option<u64> {
    let far = i32::try_from((page + 0x40) as i64 - (site as i64 + 5)).ok()?;
    let mut b = was.to_le_bytes();
    b[0] = 0xE9;
    b[1..5].copy_from_slice(&far.to_le_bytes());
    b[5..take.min(8)].fill(0x90);
    Some(u64::from_le_bytes(b))
}

/// Whether a held thread stands in the middle of bytes about to change.
#[cfg(windows)]
fn in_the_way(held: &crate::game::HeldThreads, sites: &[(usize, usize)]) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, GetThreadContext};
    use windows_sys::Win32::System::Threading::{OpenThread, THREAD_GET_CONTEXT};
    #[repr(align(16))]
    struct Aligned(CONTEXT);
    held.ids().iter().any(|id| {
        // SAFETY: a thread of this process, held; the context is whole and
        // aligned as it must be.
        unsafe {
            let t = OpenThread(THREAD_GET_CONTEXT, 0, *id);
            if t.is_null() {
                return false;
            }
            let mut c: Aligned = std::mem::zeroed();
            c.0.ContextFlags = CONTEXT_CONTROL_AMD64;
            let ok = GetThreadContext(t, &mut c.0) != 0;
            CloseHandle(t);
            let rip = c.0.Rip as usize;
            ok && sites.iter().any(|(at, take)| rip > *at && rip < at + take)
        }
    })
}

/// Puts the listeners in, all or none.
fn listen() -> Result<(), String> {
    let base = BASE.load(Ordering::Relaxed);
    let mut changes = Vec::with_capacity(9);
    for (i, (rva, take, to)) in listeners().into_iter().enumerate() {
        let site = base + rva;
        let was = mem::read_u64(site).ok_or("a place does not read")?;
        let page = scriptthread::alloc_near(site).ok_or("no memory near enough")?;
        let code = detour(&was.to_le_bytes()[..take], site + take, to);
        // SAFETY: a fresh page of 0x1000 bytes.
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len()) };
        BACK[i].store(page, Ordering::Release);
        changes.push((site, was, lead(site, page, was, take).ok_or("too far apart")?));
    }
    let sites: Vec<(usize, usize)> = listeners().iter().map(|l| (base + l.0, l.1)).collect();
    for _ in 0..20 {
        let done = {
            // Nothing in here asks for memory or writes a line: a held
            // thread may sit on the lock for it.
            let held = crate::game::hold_threads();
            !in_the_way(&held, &sites) && {
                // SAFETY: the bytes were just read there and checked before.
                let ok = changes.iter().all(|(at, _, new)| unsafe { scriptthread::store_code(*at, *new) });
                if !ok {
                    for (at, was, _) in &changes {
                        // SAFETY: as above.
                        unsafe { scriptthread::store_code(*at, *was) };
                    }
                }
                ok
            }
        };
        if done {
            *WERE.lock().unwrap_or_else(|e| e.into_inner()) = changes.iter().map(|c| (c.0, c.1)).collect();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("the game's code could not be changed".into())
}

/// The way out, before this module goes.
pub(in crate::game) fn uninstall() {
    READY.store(false, Ordering::Release);
    plug::close();
    let were = std::mem::take(&mut *WERE.lock().unwrap_or_else(|e| e.into_inner()));
    if were.is_empty() {
        return;
    }
    {
        let _held = crate::game::hold_threads();
        for (at, was) in &were {
            // SAFETY: the title's own bytes back where they stood.
            unsafe { scriptthread::store_code(*at, *was) };
        }
    }
    // Whoever is still inside a listener leaves it.
    std::thread::sleep(Duration::from_millis(80));
}

// ------------------------------------------------------------------ pictures

#[repr(C, align(16))]
#[derive(Default)]
struct TextureKind {
    w: u16,
    h: u16,
    mips: u16,
    one: u8,
    /// DXGI_FORMAT_R8G8B8A8_UNORM.
    format: u8,
    all: u8,
    nine: u8,
    ten: u8,
    rest: [u8; 5],
}

#[repr(C)]
struct TextureFrom {
    pixels: *const u8,
    size: u64,
    rest: [u64; 3],
}

/// A picture the game holds: a book with one texture on its shelf.
#[derive(Clone, Copy)]
struct Picture {
    book: usize,
    texture: usize,
}

/// Gives the game `px` under `key`; into the book it is in already, if any.
///
/// # Safety
/// On a script thread; `key` and `hash` are Plug's own.
unsafe fn show_picture(key: u64, hash: u32, (w, h): (u32, u32), px: &[u8], old: Option<Picture>) -> Result<Picture, &'static str> {
    if px.len() != (w * h * 4) as usize {
        return Err("not all of the picture is there");
    }
    let shelf = at(SHELF);
    if mem::read_u64(shelf) != Some(at(SHELF_VTABLE) as u64) {
        return Err("the game's shelf for pictures is not there");
    }
    // The cell of the book's one page, if it still is as it was left.
    let cell = |p: Picture| {
        let (hashes, pages) = (pointer(p.book + 0x20)?, pointer(p.book + 0x30)?);
        let one = |off| mem::read_u32(p.book + off).map(|n| n & 0xFFFF) == Some(1);
        (one(0x28) && one(0x38) && mem::read_u32(hashes) == Some(hash) && mem::read_u64(pages) == Some(p.texture as u64)).then_some(pages)
    };
    // SAFETY: the checked functions with the arguments the title gives them;
    // what they are handed lives through the calls.
    unsafe {
        locked(|| {
            let there = call(SHELVED, shelf as u64, key, 0) & 0xFF != 0;
            let page = match (old, there) {
                (Some(p), true) => Some(cell(p).ok_or("the picture's book changed")?),
                (None, false) => None,
                _ => return Err("the picture's key does not fit"),
            };
            let kind = TextureKind { w: w as u16, h: h as u16, mips: 1, one: 1, format: 0x1C, all: 0xFF, ten: 1, ..TextureKind::default() };
            let from = TextureFrom { pixels: px.as_ptr(), size: px.len() as u64, rest: [0; 3] };
            let mut extra = [0u64; 6];
            type Make = unsafe extern "win64" fn(u64, *const TextureKind, u32, u32, *const TextureFrom, u32, u8, *mut u64, u64, *const c_void) -> usize;
            let make: Make = std::mem::transmute(at(MAKE_TEXTURE));
            let texture = make(0, &kind, 0, 2, &from, 8, 0, extra.as_mut_ptr(), 0, std::ptr::null());
            if texture == 0 {
                return Err("the game made no texture");
            }
            if let (Some(page), Some(p)) = (page, old) {
                (page as *mut usize).write(texture);
                call(LET_TEXTURE, p.texture as u64, 0, 0);
                return Ok(Picture { book: p.book, texture });
            }
            let book = call(ALLOCATE, 0x40, 0, 0) as usize;
            if book == 0 {
                call(LET_TEXTURE, texture as u64, 0, 0);
                return Err("no memory for a book");
            }
            call(MAKE_BOOK, book as u64, 0, 0);
            if call(BOOK_ADD, book as u64, hash.into(), texture as u64) & 0xFF == 0 {
                call(LET_TEXTURE, texture as u64, 0, 0);
                return Err("the book took no page");
            }
            let (mut on, mut slot) = (shelf as u64, 0x3F_FFFFu32);
            let shelve: unsafe extern "win64" fn(*mut u64, *mut u32, u64, usize) = std::mem::transmute(at(SHELVE));
            shelve(&mut on, &mut slot, key, book);
            if slot == 0x3F_FFFF { Err("no place on the shelf") } else { Ok(Picture { book, texture }) }
        })
    }
}

// ------------------------------------------------------------------ the glass

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Shut,
    Open,
    Closing,
}

struct Show {
    set_up: bool,
    stage: Stage,
    since: Instant,
    /// Plug's own glass, and how many pictures were drawn onto it.
    glass: i32,
    drawn: u32,
    /// The handset it is on, and the glass that one had.
    handset: [u64; 2],
    own: i32,
    on: bool,
    /// How often the game put another glass there.
    taken: u32,
    lost: Option<Instant>,
    /// When the handset had its own glass again.
    back: Option<Instant>,
    block: Option<Instant>,
    pages: [Option<Picture>; 3],
    newest: Option<usize>,
    held: [Option<Instant>; 6],
    /// Since when the way back is held.
    back_since: Option<Instant>,
    /// Since when something new is being tried.
    risk: Option<Instant>,
    survived: bool,
}

static SHOW: Mutex<Option<Show>> = Mutex::new(None);

/// While this file is there something was tried for the first time and the
/// game did not live to see the end of it.
fn mark() -> std::path::PathBuf {
    crate::deck::home::dir().join("plug-trying")
}

fn log_once(s: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *l != s {
        log(s);
        s.clone_into(&mut l);
    }
}

/// How the title spreads a handle over its tables.
fn spread(handle: u32) -> u32 {
    let h = (handle ^ handle >> 16).wrapping_mul(0x85EB_CA6B);
    let h = (h ^ h >> 13).wrapping_mul(0xC2B2_AE35);
    h ^ h >> 16
}

/// The glass a table of `buckets` at `table` holds for `key`: buckets of
/// sixteen marks (0x80 and up is empty) and sixteen pairs.
fn given(table: usize, buckets: u32, key: u32) -> Option<i32> {
    (0..buckets.min(1024) as usize).find_map(|b| {
        let one = mem::read_vec(table + b * 0x110, 0x110)?;
        (0..16).filter(|i| one[*i] < 0x80).find_map(|i| {
            let at = 0x10 + i * 16;
            let k = u64::from_le_bytes(one[at..at + 8].try_into().ok()?);
            (k == u64::from(key)).then(|| i32::from_le_bytes([one[at + 8], one[at + 9], one[at + 10], one[at + 11]]))
        })
    })
}

fn some(r: Result<[u64; 4], String>) -> u64 {
    r.map_or(0, |r| r[0])
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

const HELD: &str = "the way back was held";
/// Also the way back, as on the phone's own pages.
const KEY_R: u8 = 0x52;
const KEYS: [(Press, u8, u16); 6] = [
    (Press::Up, 0x26, 1),
    (Press::Down, 0x28, 2),
    (Press::Left, 0x25, 4),
    (Press::Right, 0x27, 8),
    (Press::Ok, 0x0D, 0x1000),
    (Press::Back, 0x08, 0x2000),
];

impl Game {
    /// Every frame.
    ///
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn plug_tick(&self) {
        let now = Instant::now();
        let wanted = store::get().plug;
        WANTED.store(wanted, Ordering::Release);
        let mut lock = SHOW.lock().unwrap_or_else(|e| e.into_inner());
        let s = lock.get_or_insert_with(|| Show {
            set_up: false,
            stage: Stage::Shut,
            since: now,
            glass: 0,
            drawn: 0,
            handset: [0; 2],
            own: 0,
            on: false,
            taken: 0,
            lost: None,
            back: None,
            block: None,
            pages: [None; 3],
            newest: None,
            held: [None; 6],
            back_since: None,
            risk: None,
            survived: false,
        });
        if !s.set_up {
            // The world gets a few seconds to come to rest first.
            if wanted && now.duration_since(s.since).as_secs() >= 5 {
                s.set_up = true;
                match unsafe { self.plug_set_up() } {
                    Ok(()) => {
                        s.risk = Some(now);
                        log("plug: ready");
                    }
                    Err(why) => log(&format!("plug: stays off: {why}")),
                }
            }
            return;
        }
        let ready = READY.load(Ordering::Acquire);
        if !wanted && !ready {
            // Switched on again later, it is tried again.
            s.set_up = false;
            return;
        }
        if RISKY.swap(false, Ordering::AcqRel) {
            s.risk = Some(now);
        }
        if s.risk.is_some_and(|t| now.duration_since(t).as_secs() >= 4) {
            s.risk = None;
            let _ = std::fs::remove_file(mark());
        }
        let launched = LAUNCHES.swap(0, Ordering::AcqRel) > 0;
        if s.stage == Stage::Shut && launched && ready && wanted && plug::open(helper::in_use()) {
            log("plug: opened");
            if !s.survived {
                s.survived = true;
                s.risk = Some(now);
                let _ = std::fs::write(mark(), "open");
            }
            (s.stage, s.since, s.drawn, s.newest, s.taken) = (Stage::Open, now, 0, None, 0);
            (s.lost, s.back, s.on) = (None, None, false);
            // The button that opened it is still down.
            s.held = [Some(now + Duration::from_secs(3600)); 6];
            s.back_since = None;
        }
        // SAFETY (all below): forwarded.
        let mut blocked = s.block.is_some_and(|t| now < t);
        if blocked && (crate::poll::down(0x08) || crate::poll::down(KEY_R) || pad::sample().buttons & 0x2000 != 0) {
            // The press that closed Plug must not close the phone as well,
            // unless it is held on.
            blocked = s.stage != Stage::Closing || now.duration_since(s.since).as_secs_f32() < 0.5;
            s.block = blocked.then(|| now + Duration::from_millis(200));
        }
        let through = s.stage == Stage::Closing && s.block.is_none();
        if s.stage != Stage::Shut && !through || blocked {
            for c in PHONE_CONTROLS {
                let _ = unsafe { self.native(NO_CONTROL, &[0, c.into(), 0]) };
            }
        }
        if s.stage == Stage::Open {
            let over = if HOME.load(Ordering::Acquire) == 0 {
                Some("the phone was put away".to_owned())
            } else if plug::left() {
                Some("left".to_owned())
            } else if !ready || !wanted {
                Some("switched off".to_owned())
            } else {
                Self::plug_buttons(s, now);
                if s.back_since.is_some_and(|t| now.duration_since(t).as_secs_f32() > 0.5) {
                    Some(HELD.to_owned())
                } else {
                    unsafe { self.plug_draw(s, now) }.err()
                }
            };
            if let Some(why) = over {
                log(&format!("plug: closed, {why}"));
                plug::close();
                (s.stage, s.since, s.back) = (Stage::Closing, now, None);
                // Held on, the button goes to the phone, which is put away
                // with it as well.
                s.block = (why != HELD).then(|| now + Duration::from_millis(400));
            }
        }
        if s.stage == Stage::Closing {
            unsafe { self.plug_give_back(s, now) };
        }
    }

    /// # Safety
    /// On a script thread.
    unsafe fn plug_set_up(&self) -> Result<(), String> {
        if mark().exists() {
            // Once is enough: he can switch it on again.
            let _ = std::fs::remove_file(mark());
            store::change(|p| p.plug = false);
            crate::knobs::show_notice("Plug is off: the game closed while it was starting. You can turn it on again under My garage.");
            return Err("the game did not survive it last time".into());
        }
        for (rva, want) in CHECKS {
            let want: Vec<u8> = want.split(' ').filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
            if mem::read_vec(self.base + rva, want.len()).as_deref() != Some(&want[..]) {
                return Err(format!("this build differs at {rva:#x}"));
            }
        }
        if let Some(n) = ALL_NATIVES.iter().find(|n| self.natives.find(**n).is_none()) {
            return Err(format!("native {n:#018x} is not there"));
        }
        BASE.store(self.base, Ordering::Release);
        let _ = std::fs::write(mark(), "start");
        let (size, px) = plug::icon();
        // SAFETY: a script thread, checked functions.
        unsafe { show_picture(ICON_KEY, ICON_HASH, (size, size), &px, None) }?;
        ICON_SIZE.store(size, Ordering::Release);
        words();
        listen()?;
        READY.store(true, Ordering::Release);
        Ok(())
    }

    fn plug_buttons(s: &mut Show, now: Instant) {
        let here = crate::poll::focused() && !crate::app::is_open();
        // Not the stick: he may walk with it.
        let p = pad::sample();
        let style = helper::in_use();
        for (i, (to, key, bit)) in KEYS.into_iter().enumerate() {
            let down = here && (crate::poll::down(key) || to == Press::Back && crate::poll::down(KEY_R) || p.buttons & bit != 0);
            if to == Press::Back {
                // Not the press that opened it.
                let new = down && s.held[i].is_none_or(|t| t < now + Duration::from_secs(60));
                s.back_since = new.then(|| s.back_since.unwrap_or(now));
            }
            match s.held[i] {
                _ if !down => s.held[i] = None,
                None => {
                    plug::press(to, style);
                    s.held[i] = Some(now + Duration::from_millis(380));
                }
                Some(again) if i < 4 && now >= again => {
                    plug::press(to, style);
                    s.held[i] = Some(now + Duration::from_millis(110));
                }
                _ => {}
            }
        }
    }

    /// The phone in the player's hand.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn plug_handset(&self) -> Option<[u64; 2]> {
        // SAFETY: forwarded.
        let (me, _) = unsafe { self.sbx_me() }?;
        let model = some(unsafe { self.native(PHONE_MODEL, &me) });
        if model == 0 {
            return None;
        }
        [IN_RIGHT_HAND, IN_LEFT_HAND].into_iter().find_map(|hand| {
            let e = unsafe { self.native(hand, &me) }.ok()?;
            let is = e[0] != 0 && some(unsafe { self.native(DOES_ENTITY_EXIST, &e[..2]) }) & 0xFF != 0;
            (is && some(unsafe { self.native(ENTITY_MODEL, &e[..2]) }) == model).then_some([e[0], e[1]])
        })
    }

    /// The glass the handset `e` was given. (_GET_ENTITY_RENDER_TARGET_ID
    /// tells the model's own instead, on which its lock screen is printed.)
    ///
    /// # Safety
    /// On a script thread; `e` exists.
    unsafe fn plug_glass_of(&self, e: [u64; 2]) -> Option<i32> {
        // SAFETY: a checked function, handed a reference that lives through
        // the call.
        let entity = unsafe { call(ENTITY_OF, e.as_ptr() as u64, 0, 0) } as usize;
        let handle = mem::plausible_ptr(entity).then(|| mem::read_u32(entity + 0x9C)).flatten()?;
        given(pointer(at(GLASSES + 8))?, mem::read_u32(at(GLASSES))?, spread(handle)).filter(|g| *g > 0)
    }

    /// The newest page onto the glass, and the glass onto the handset.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn plug_draw(&self, s: &mut Show, now: Instant) -> Result<(), String> {
        if let Some(px) = plug::frame() {
            // Three books by turns: the game may still be drawing the last.
            let i = s.newest.map_or(0, |n| (n + 1) % 3);
            s.pages[i] = Some(unsafe { show_picture(PAGE_KEYS[i], PAGE_HASH, plug::PIXELS, &px, s.pages[i]) }?);
            s.newest = Some(i);
        }
        let Some(newest) = s.newest else {
            // The first page is still being painted.
            return if now.duration_since(s.since).as_secs() < 5 { Ok(()) } else { Err("nothing to show".into()) };
        };
        let Some(e) = (unsafe { self.plug_handset() }) else {
            // It leaves the hand for a moment now and then.
            let since = *s.lost.get_or_insert(now);
            return if now.duration_since(since).as_secs_f32() < 4.0 { Ok(()) } else { Err("no phone in the hand".into()) };
        };
        s.lost = None;
        if s.glass <= 0 {
            let (w, h) = plug::PIXELS;
            s.glass = some(unsafe { self.native(MAKE_GLASS, &[w.into(), h.into(), 28, 0]) }) as i32;
            if s.glass <= 0 {
                return Err("the game gave no glass".into());
            }
        }
        // Drawn on a few times before anyone sees it.
        if s.drawn >= 3 {
            let has = unsafe { self.plug_glass_of(e) }.ok_or("the phone has no glass of its own")?;
            if s.on && s.handset != e {
                s.on = false;
            }
            if has != s.glass {
                s.taken += u32::from(s.on);
                if s.taken > 10 {
                    return Err("the game keeps putting its own glass back".into());
                }
                log(&format!("plug: the phone's glass {has} makes room for {}", s.glass));
                (s.own, s.handset, s.on) = (has, e, true);
                let _ = unsafe { self.native(PUT_GLASS, &[e[0], e[1], 0, s.glass as u64]) };
            } else if !s.on && s.own > 0 && s.handset == e {
                // Left there by a time before: it still has to go back.
                s.on = true;
            }
        }
        let half = f(0.5);
        let _ = unsafe { self.native(DRAW_ONTO, &[s.glass as u64]) };
        let sprite = [PAGE_KEYS[newest], PAGE_HASH.into(), half, half, f(1.0), f(1.0), f(0.0), 255, 255, 255, 255, f(0.0), f(0.0), f(1.0), f(1.0)];
        // SAFETY: a native's handler, its first bytes checked.
        unsafe { call_native(self.base + SPRITE, &sprite) };
        let _ = unsafe { self.native(DRAW_ONTO, &[0]) };
        s.drawn += 1;
        Ok(())
    }

    /// The handset gets its own glass back; Plug's goes a moment later, as
    /// the game draws a picture or two behind.
    ///
    /// # Safety
    /// On a script thread.
    unsafe fn plug_give_back(&self, s: &mut Show, now: Instant) {
        if s.on {
            let e = s.handset;
            let there = some(unsafe { self.native(DOES_ENTITY_EXIST, &e) }) & 0xFF != 0;
            if there && unsafe { self.plug_glass_of(e) } == Some(s.glass) {
                let _ = unsafe { self.native(PUT_GLASS, &[e[0], e[1], 0, s.own as u64]) };
                // Not for ever: a phone that does not answer is let go.
                if now.duration_since(s.since).as_secs_f32() < 2.0 {
                    return;
                }
            }
            s.on = false;
        }
        if now.duration_since(*s.back.get_or_insert(now)).as_secs_f32() < 0.6 {
            return;
        }
        if s.glass > 0 {
            let _ = unsafe { self.native(FREE_GLASS, &[s.glass as u64]) };
        }
        (s.glass, s.stage) = (0, Stage::Shut);
        LAUNCHES.store(0, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detour_keeps_what_it_covers_and_finds_both_ways() {
        let first = [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];
        let page = detour(&first, 0x1122_3344_5566, 0x7788_99AA_BBCC);
        assert_eq!(&page[..6], &first);
        assert_eq!(&page[6..12], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(page[12..20], 0x1122_3344_5566u64.to_le_bytes());
        assert_eq!(page[0x46..0x4E], 0x7788_99AA_BBCCu64.to_le_bytes());
        let was = u64::from_le_bytes([0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x83, 0x79]);
        let b = lead(0x10_0000, 0x5_0000, was, 6).unwrap().to_le_bytes();
        assert_eq!((b[0], b[5], b[6], b[7]), (0xE9, 0x90, 0x83, 0x79), "what is not covered stays");
        let far = i32::from_le_bytes(b[1..5].try_into().unwrap());
        assert_eq!(0x10_0005i64 + i64::from(far), 0x5_0040);
        assert!(lead(0x10_0000, 0x9_0000_0000, was, 6).is_none());
    }

    #[test]
    fn a_listener_is_called_and_the_function_still_works() {
        static ON: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "win64" fn listener(a: u64, b: u64) -> u64 {
            // SAFETY: the page the test made.
            let f: unsafe extern "win64" fn(u64, u64) -> u64 = unsafe { std::mem::transmute(ON.load(Ordering::SeqCst)) };
            unsafe { f(a, b) + 1000 }
        }
        // As the title's functions begin: push rsi, sub rsp 0x20; then
        // rsi = a, a + b, and out again.
        let code: [u8; 18] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x04, 0x16, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3];
        let site = scriptthread::alloc_near(listener as unsafe extern "win64" fn(u64, u64) -> u64 as usize).unwrap();
        // SAFETY: fresh executable pages, filled with whole code.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), site as *mut u8, code.len());
            let f: unsafe extern "win64" fn(u64, u64) -> u64 = std::mem::transmute(site);
            assert_eq!(f(40, 2), 42);
            let page = scriptthread::alloc_near(site).unwrap();
            let way = detour(&code[..5], site + 5, listener as unsafe extern "win64" fn(u64, u64) -> u64 as usize);
            std::ptr::copy_nonoverlapping(way.as_ptr(), page as *mut u8, way.len());
            ON.store(page, Ordering::SeqCst);
            let was = mem::read_u64(site).unwrap();
            assert!(scriptthread::store_code(site, lead(site, page, was, 5).unwrap()));
            assert_eq!(f(40, 2), 1042);
            assert!(scriptthread::store_code(site, was));
            assert_eq!(f(40, 2), 42, "and it can be taken out again");
        }
    }

    #[test]
    fn a_phones_glass_is_found_as_the_title_keeps_it() {
        // As read from his game while the phone was out: handle 0x148007E,
        // glass 35.
        assert_eq!((spread(0x148_007E), spread(0x188_007E)), (0x34DC_DA2E, 0x0857_1EBE));
        let mut table = vec![0u8; 0x220];
        table[..16].fill(0x80);
        table[0x110..0x120].fill(0x80);
        table[0x110 + 5] = 0x2E;
        let at = 0x110 + 0x10 + 5 * 16;
        table[at..at + 8].copy_from_slice(&0x34DC_DA2Eu64.to_le_bytes());
        table[at + 8..at + 12].copy_from_slice(&35i32.to_le_bytes());
        let here = table.as_ptr() as usize;
        assert_eq!(given(here, 2, spread(0x148_007E)), Some(35));
        assert_eq!(given(here, 2, spread(0x188_007E)), None);
        assert_eq!(given(here, 1, spread(0x148_007E)), None);
    }

    #[test]
    fn the_title_reads_the_apps_name() {
        let w = words();
        let mut record = [0u8; 0x40];
        // SAFETY: called as the title does, on a record of its size.
        unsafe {
            let get: unsafe extern "win64" fn(*const Words, i32, *mut u8) -> bool = std::mem::transmute((*(*w).functions)[1]);
            assert!(get(w, 0, record.as_mut_ptr()));
            let p = u64::from_le_bytes(record[0x18..0x20].try_into().unwrap()) as *const std::ffi::c_char;
            assert_eq!(std::ffi::CStr::from_ptr(p).to_bytes(), plug::NAME.as_bytes());
        }
        assert_eq!(std::mem::size_of::<TextureKind>(), 16);
        assert_eq!((std::mem::offset_of!(TextureKind, format), std::mem::offset_of!(TextureKind, ten)), (7, 10));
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
        for (rva, take, _) in listeners() {
            assert!(rva % 16 == 0 && (5..=8).contains(&take), "{rva:#x}");
        }
        // The natives, found as the trainer finds them in the game.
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
        let at = [0x4C1_8300, 0x3C0_9990, 0x3C0_9920, 0x3C1_7F90, 0x3C0_52D0, 0x3C0_6EF0, 0x44C_3F40, 0x4BC_94F0];
        for (n, want) in ALL_NATIVES.into_iter().zip(at) {
            assert_eq!(natives.find(n), Some(want), "{n:#x}");
        }
        let named = image.windows(8).position(|w| w == 0x9F47_B86C_D5A2_8148u64.to_le_bytes()).unwrap();
        assert!((SPRITE..SPRITE + 0x110).contains(&named));
        for n in [DOES_ENTITY_EXIST, ENTITY_MODEL, PLAYER_PED_ID].into_iter().chain(deck_garage::USED).chain(deck_people::USED).chain([APPLY_DAMAGE_TO_PED]).chain(deck_shop::USED) {
            assert!(natives.find(n).is_some(), "{n:#x}");
        }
    }
}
