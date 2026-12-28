// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The game's side of `aircraft.rs`: nothing here runs without a pack in
//! `%LOCALAPPDATA%\ViceDeck\aircraft`.
//!
//! * The title is given a longer list of files for the archives a pack names,
//!   just as it takes them in at its start (two listeners in its code).
//! * The new files' places lie past the archives' ends. A read there fails
//!   with "end of file" as ever, and only then does ours answer it: no read
//!   the title makes without us is touched.
//! * The port refuses a read past a file's length, so it is told a longer one
//!   for those archives - the second time it asks, for it asks twice when it
//!   opens one, and remembers what it unpacked by the first answer.
//!
//! While this is tried for the first time in a run, `trying` lies beside the
//! packs. A game that dies before anybody plays leaves it there, and the next
//! start goes without them.
//!
//! The two places and what a list's entries need: OpenSix
//! (https://github.com/mybugga/OpenSix, GPL-3.0, plugins/larp).

use super::scriptthread::{alloc_near, store_code};
use super::actions::joaat;
use super::{log, mem};
use crate::deck::aircraft::{self, HEADER, LIST_MARK, List, Pack, Puff};
use std::cell::Cell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Sets up a list the title has read, and says an archive is taken in.
const SET_UP: usize = 0x87_AEC0;
const TAKEN_IN: usize = 0x28C_E230;
/// Where the title comes back to from `SET_UP` when the list is an archive's.
const FROM: [usize; 2] = [0xFC_2680, 0xFA_87FE];
/// The first bytes of both: push rsi; push rdi; sub rsp, 28h.
#[cfg(test)]
const BEGIN: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];
const CHECKS: [(usize, &[u8]); 2] = [
    (SET_UP, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x4D, 0x85, 0xC0, 0x74, 0x25, 0x89, 0x11, 0x4C, 0x89, 0xC2, 0x4C, 0x89, 0xCE, 0x48, 0x89, 0xCF]),
    (TAKEN_IN, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x02, 0x48, 0x89, 0xCE, 0x48, 0x89, 0xD7, 0x48, 0x89, 0xD1, 0x66, 0xBA, 0x03, 0x00]),
];
/// Draws a jet's afterburner, called from one place only: push rsi; push rdi;
/// sub rsp, 58h; then it reads the order it is given. What it is given: the
/// effect's key (+0, 24 bytes, the last eight a number of the effect on its
/// vehicle), the vehicle (+20) and the joint the flame comes from (+28).
const FLAME: (usize, &[u8]) =
    (0x339_3F50, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x58, 0x48, 0x8B, 0x41, 0x10, 0x48, 0x89, 0xCE, 0x8B, 0x51, 0x18, 0x48, 0x8D, 0x4C, 0x24, 0x40]);
const ORDER: usize = 0x38;
/// In the order: the throttle, 0 to 1.
const THROTTLE: usize = 0x2C;
/// Finds an effect that is there already by its key, or makes it: push r15,
/// r14, r12, rsi, rdi, rbp, rbx; sub rsp, 60h. It takes the key, the effect,
/// where to say that it is new, and three switches.
const EFFECT: (usize, &[u8]) =
    (0x5_8310, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x60, 0x48, 0x89, 0xCF]);
/// In an effect: how it lies on its joint (three rows and a place, as the
/// title's own routine for a script's effects writes them), and its size: the
/// flame's order brings one (+30), and it is set when the effect begins.
const LIES: usize = 0x1D0;
const SIZE: usize = 0x35C;
const ORDER_SIZE: usize = 0x30;
// Size behaviour, once per batch. mov r8d,D8F0h / add r8,[rdx+10h] /
// jmp +1. The body fills the worker's scale vector at r8+10h, and sets
// r8+20h for meshes. Check the body as well as the entry before relying on it.
const MODEL_SIZE: (usize, &[u8]) = (0x4EC_7BC0, &[
    0x41, 0xb8, 0xf0, 0xd8, 0, 0, 0x4c, 3, 0x42, 0x10, 0xe9, 1, 0, 0, 0, 0xcc,
    0xc5, 0xf8, 0x57, 0xc0, 0xc4, 0xc1, 0x78, 0x29, 0, 0x41, 0xc6, 0x40, 0x21, 0,
    0x4c, 0x8b, 0x4a, 8, 0x48, 0x8b, 2, 0xc4, 0xc1, 0x7a, 0x10, 0x81, 0x80, 0, 0, 0,
    0xc5, 0xfa, 0x59, 0x80, 0xb4, 2, 0, 0, 0xc4, 0xe2, 0x79, 0x18, 0xc0,
    0xc4, 0xc1, 0x78, 0x29, 0x40, 0x10, 0x8b, 0x81, 8, 1, 0, 0, 0x83, 0xf8, 1,
    0x74, 0x1d, 0x83, 0xf8, 2, 0x74, 0x46, 0x48, 0x8b, 0x42, 8, 0x48, 0x8b, 0x80,
    0x90, 0, 0, 0, 0x80, 0xb8, 0x11, 4, 0, 0, 1, 0x41, 0x0f, 0x94, 0x40, 0x20, 0xc3,
]);
const BURNER: u32 = 0xF9CA_F3EA;
const BURNER_2: u32 = 0xDCF0_FA5F;
const BURNER_3: u32 = 0xE24B_050B;
/// That number for the title's one flame; ours is one nobody else has.
const FIRST_FLAME: u64 = 0xA9;
const SECOND_FLAME: u64 = 0x5644_00A9;
/// Gives a thing to be drawn the colour tables of its model, zero when it has
/// none: push rbp, r15, r14, r13, r12, rsi, rdi, rbx; mov eax, 1038h. Its first
/// two arguments: where they go (+10 the model's entry), and the thing.
const TABLES: (usize, &[u8]) =
    (0x82_C970, &[0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0xB8, 0x38, 0x10, 0x00, 0x00]);
/// The title's list of the tables it has now, and what the list counts from.
const KEPT: usize = 0x8FE_1178;
const KEPT_FROM: usize = 0xAB8_3EC0;
/// The title's archives, and its places for the files of all of them.
const ARCHIVES: usize = 0x98D_4B30;
const PLACES: usize = 0xABC_C598;

const END_OF_FILE: i32 = 0xC000_0011_u32 as i32;

static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
static BASE: AtomicUsize = AtomicUsize::new(0);
static READ_ON: AtomicUsize = AtomicUsize::new(0);
static SET_UP_ON: AtomicUsize = AtomicUsize::new(0);
static TAKEN_IN_ON: AtomicUsize = AtomicUsize::new(0);
static LENGTH_ON: AtomicUsize = AtomicUsize::new(0);
static FLAME_ON: AtomicUsize = AtomicUsize::new(0);
static MODEL_SIZE_ON: AtomicUsize = AtomicUsize::new(0);
static SHAPE_MODELS: AtomicBool = AtomicBool::new(false);
static SHAPED: AtomicBool = AtomicBool::new(false);
// Keep two entries per bucket even when the pool spaces both engines an
// exact multiple of 2048 bytes apart. Never dereference a saved address.
type Nozzles = [Option<(usize, u32, Puff)>; 2];
static JETS: [Mutex<Nozzles>; 64] = [const { Mutex::new([None; 2]) }; 64];
static EFFECT_KNOWN: AtomicBool = AtomicBool::new(false);
/// The flame as a file beside the pack has it, read anew when that changes:
/// so it can be shaped while somebody looks at it.
static PLUME: Mutex<Option<Vec<Puff>>> = Mutex::new(None);
static TABLES_ON: AtomicUsize = AtomicUsize::new(0);
static UNDRAWN: AtomicU32 = AtomicU32::new(0);
static ANSWERED: AtomicU32 = AtomicU32::new(0);
static LONGER: AtomicU32 = AtomicU32::new(0);
/// The lists made here: (their header, the archive, the first new file).
static MADE: Mutex<Vec<(usize, u64, usize)>> = Mutex::new(Vec::new());
/// What stood in a list before its entries were led to the pack: (header,
/// archive, place, bytes). A list that cannot be made longer gets them back: its new
/// entries would name files it does not have, and the title waits for those.
static BEFORE: Mutex<Vec<(usize, u64, usize, Vec<u8>)>> = Mutex::new(Vec::new());
/// Archives whose list is, for now, without the pack's files.
static SHORT: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// What the listeners have to say; the log is written elsewhere, never on the
/// title's own threads while it takes an archive in.
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WANTED: AtomicBool = AtomicBool::new(false);

fn folder() -> PathBuf {
    crate::deck::home::dir().join("aircraft")
}

fn mark() -> PathBuf {
    folder().join("trying")
}

fn say(s: String) {
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.len() < 200 {
        said.push(s);
    }
}

fn tell() {
    for s in std::mem::take(&mut *SAID.lock().unwrap_or_else(|e| e.into_inner())) {
        log(&format!("aircraft: {s}"));
    }
}

fn packs() -> &'static [Pack] {
    PACKS.get().map_or(&[], Vec::as_slice)
}

/// Whether the player left them on, and whether the last try went wrong.
fn state() -> (bool, bool) {
    (!folder().join("off").exists(), mark().exists() && !WANTED.load(Ordering::Relaxed))
}

/// What the menu shows: after a try that went wrong they are off, and
/// switching them on again is what allows the next.
pub(crate) fn on() -> bool {
    state() == (true, false)
}

/// On or off from the next start; on also forgets a try that went wrong.
pub(crate) fn switch(on: bool) {
    let off = folder().join("off");
    if on {
        let _ = std::fs::remove_file(off);
        if !WANTED.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(mark());
        }
    } else if folder().exists() {
        let _ = std::fs::write(off, b"switched off in ViceDeck\n");
    }
}

/// Whether a model's key is one of an aircraft added to the running game.
pub(super) fn added(key: u64) -> bool {
    packs().iter().flat_map(Pack::names).any(|n| crate::peds::model_key(n) == key)
}

/// A row for an aircraft the running game was not given: it would wait for a
/// model that never comes.
pub(super) fn left_out(id: &str) -> bool {
    id.strip_prefix("spawn.model.").is_some_and(|m| {
        let short = || !SHORT.lock().unwrap_or_else(|e| e.into_inner()).is_empty();
        offered().iter().any(|o| o.name == m) && (!(WANTED.load(Ordering::Relaxed) && packs().iter().flat_map(Pack::names).any(|n| n == m)) || short())
    })
}

/// What lies in the folder, for the menu: read once.
pub(crate) fn offered() -> Vec<aircraft::Head> {
    static OFFERED: OnceLock<Vec<aircraft::Head>> = OnceLock::new();
    OFFERED.get_or_init(|| files().iter().take(1).flat_map(|f| aircraft::Head::of(f)).collect()).clone()
}

fn files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "vda"))
        .collect();
    files.sort();
    files
}

/// Looks for packs and, when there are any, waits for the title to add them.
/// Called as early as this module runs: the archives are taken in at once.
pub(super) fn start() {
    let (on, failed) = state();
    let files = files();
    if files.is_empty() {
        return;
    }
    if !on || failed {
        log(if on { "aircraft: the game did not get going with them last time, so it starts without" } else { "aircraft: switched off" });
        return;
    }
    let _ = std::thread::Builder::new().name("ViceDeck-aircraft".into()).spawn(move || run(&files));
}

/// A file as it lies on the disk, for good: Windows fetches what is read of it
/// and may forget that again when memory is short.
fn lying(file: &std::path::Path) -> Option<&'static [u8]> {
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    let file = std::fs::File::open(file).ok()?;
    let len = usize::try_from(file.metadata().ok()?.len()).ok().filter(|&l| l > 0)?;
    // SAFETY: a view of a whole open file, to read only, that is never taken
    // back; while it stands Windows lets nobody make the file shorter.
    unsafe {
        let map = CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        if map.is_null() {
            return None;
        }
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(map);
        (!view.Value.is_null()).then(|| std::slice::from_raw_parts(view.Value as *const u8, len))
    }
}

fn run(files: &[PathBuf]) {
    let mut found: Vec<Pack> = Vec::new();
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // Two packs would want the same new places in the same lists.
        if !found.is_empty() {
            log(&format!("aircraft: {name}: only one pack at a time for now, left out"));
            continue;
        }
        let file = lying(f).map(std::borrow::Cow::Borrowed).or_else(|| std::fs::read(f).ok().map(Into::into)).ok_or("it cannot be read");
        match file.map_err(str::to_string).and_then(Pack::take) {
            Ok(p) => {
                log(&format!("aircraft: {name}: {} ({}), {}", p.title, p.name, p.credit));
                for a in &p.also {
                    log(&format!("aircraft: {name}: {} ({}), {}", a.title, a.name, a.credit));
                }
                found.push(p);
            }
            Err(e) => log(&format!("aircraft: {name}: {e}")),
        }
    }
    if found.is_empty() {
        return;
    }
    let _ = PACKS.set(found);
    let started = Instant::now();
    let base = loop {
        if let Some(base) = super::find_module().filter(|&b| super::vehmods::image_valid(b)) {
            break base;
        }
        if started.elapsed() > Duration::from_secs(3600) {
            log("aircraft: the game this is made for did not show up");
            return;
        }
        // The first start of a new vodka prepares the game for minutes first.
        std::thread::sleep(Duration::from_millis(if started.elapsed() < Duration::from_secs(180) { 15 } else { 100 }));
    };
    for (rva, bytes) in CHECKS {
        if mem::read_vec(base + rva, bytes.len()).as_deref() != Some(bytes) {
            log(&format!("aircraft: the game's code at {rva:#x} is not the one known, nothing is added"));
            return;
        }
    }
    if std::fs::write(mark(), b"ViceDeck adds aircraft; this file goes once somebody plays.\n").is_err() {
        log("aircraft: its folder cannot be written to, nothing is added");
        return;
    }
    if !stay() {
        log("aircraft: ViceDeck cannot keep itself loaded, nothing is added");
        let _ = std::fs::remove_file(mark());
        return;
    }
    WANTED.store(true, Ordering::SeqCst);
    BASE.store(base, Ordering::SeqCst);
    // Reading first: from the moment a list names a new file it may be read.
    // SAFETY: each place was compared with the bytes it must have, and each
    // routine put there has the signature of the one it stands before.
    let put = unsafe {
        listen_to_reads().and_then(|()| {
            longer_files()?;
            hook(base + TAKEN_IN, 6, on_taken_in as *const () as usize, &TAKEN_IN_ON)?;
            hook(base + SET_UP, 6, on_set_up as *const () as usize, &SET_UP_ON)
        })
    };
    match put {
        Ok(()) => {
            log(&format!("aircraft: waiting for the archives, {} ms after the start", started.elapsed().as_millis()));
            if packs().iter().any(|p| p.flames.is_some()) {
                // Without it the jet flies all the same, with one flame.
                let known = mem::read_vec(base + FLAME.0, FLAME.1.len()).as_deref() == Some(FLAME.1);
                // SAFETY: as above: the bytes compared, the signature the same.
                let done = if known { unsafe { hook(base + FLAME.0, 6, on_flame as *const () as usize, &FLAME_ON) } } else { Err("the code is not the one known") };
                log(&format!("aircraft: the second flame: {}", done.err().unwrap_or("ready")));
                let known = mem::read_vec(base + EFFECT.0, EFFECT.1.len()).as_deref() == Some(EFFECT.1);
                EFFECT_KNOWN.store(known, Ordering::SeqCst);
                if known && done.is_ok() && nozzled() {
                    let (rva, bytes) = MODEL_SIZE;
                    let matches = mem::read_vec(base + rva, bytes.len()).as_deref() == Some(bytes);
                    // SAFETY: the first instruction is six bytes, independent of its address.
                    let ready = matches && unsafe {
                        hook(base + rva, 6, on_model_size as *const () as usize, &MODEL_SIZE_ON).is_ok()
                    };
                    SHAPE_MODELS.store(ready, Ordering::Release);
                    log(if ready { "aircraft: nozzle sizing ready" } else { "aircraft: using previous flame sizing" });
                }
                if known {
                    let _ = std::thread::Builder::new().name("deck flame".into()).spawn(watch_plume);
                }
            }
            if nozzled() {
                nozzle::start(base);
            }
            let known = mem::read_vec(base + TABLES.0, TABLES.1.len()).as_deref() == Some(TABLES.1);
            // SAFETY: as above.
            let done = if known { unsafe { hook(base + TABLES.0, 7, on_tables as *const () as usize, &TABLES_ON) } } else { Err("the code is not the one known") };
            log(&format!("aircraft: the guard for parts that come off: {}", done.err().unwrap_or("ready")));
            // SAFETY: as above; what is changed is looked at in there first.
            let done = unsafe { watch_pictures(base) };
            log(&format!("aircraft: the guard for fitted parts: {}", done.err().unwrap_or("ready")));
        }
        Err(e) => {
            log(&format!("aircraft: {e}, nothing is added"));
            let _ = std::fs::remove_file(mark());
            WANTED.store(false, Ordering::SeqCst);
            return;
        }
    }
    // Once somebody has played for a while the game got going with them.
    let mut playing: Option<Instant> = None;
    loop {
        tell();
        if playing.is_none() && super::scriptthread::open() {
            playing = Some(Instant::now());
        }
        if playing.is_some_and(|t| t.elapsed() > Duration::from_secs(20)) {
            let _ = std::fs::remove_file(mark());
            report(base);
            tell();
            return;
        }
        std::thread::sleep(Duration::from_millis(if playing.is_some() { 1000 } else { 200 }));
    }
}

/// Whether a pack brings a jet with nozzles that move, or a helicopter whose
/// second rotor does.
fn nozzled() -> bool {
    packs().iter().flat_map(Pack::names).any(|n| nozzle::known(n) || nozzle::turns(n) || nozzle::car::NAMES.contains(&n))
}

/// The flame of a round nozzle: as wide as it is high.
const ROUND: Puff = Puff { at: [0.0, 0.05, 0.0], size: 0.66, wide: 1.0, high: 1.0, long: 1.9 };

/// Looks once a second whether `<name>.flame.txt` beside the pack changed.
fn watch_plume() {
    let Some(name) = packs().iter().find(|p| p.flames.is_some()).map(|p| p.name.clone()) else { return };
    let file = folder().join(format!("{name}.flame.txt"));
    let mut seen = None;
    let mut reported = false;
    loop {
        if !reported && SHAPED.load(Ordering::Relaxed) {
            log("aircraft: sized a nozzle model on the jet");
            reported = true;
        }
        let now = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if now != seen {
            seen = now;
            let list = std::fs::read_to_string(&file).ok().map(|t| Puff::list(&t));
            log(&format!("aircraft: the flame's file: {}", match &list {
                None => "none".into(),
                Some(None) => "a line is not understood".into(),
                Some(Some(l)) if l.len() > 1 => "using only the first piece per engine".into(),
                Some(Some(l)) => format!("{} pieces", l.len()),
            }));
            // One that is not understood changes nothing.
            if list != Some(None) {
                *PLUME.lock().unwrap_or_else(|e| e.into_inner()) = list.flatten();
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The title and Windows call into this module from now on, so it stays in
/// memory until the game ends, even if ViceDeck itself is taken out before.
fn stay() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    // SAFETY: this function's own address names this module.
    unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, stay as *const () as *const u16, &mut module) != 0 }
}

/// The game's window was closed: whatever comes now, it is no crash.
pub(crate) fn closed() {
    if WANTED.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(mark());
    }
}

/// For the log: what became of it.
fn report(base: usize) {
    let made = MADE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    log(&format!(
        "aircraft: {} lists made longer, {} reads answered, {} lengths given",
        made.len(),
        ANSWERED.load(Ordering::Relaxed),
        LONGER.load(Ordering::Relaxed)
    ));
    let known = known_files(base);
    for change in packs().iter().flat_map(|p| &p.changes).filter(|c| !c.added.is_empty()) {
        let Some(&(_, _, first)) = made.iter().rev().find(|m| m.1 == change.archive) else {
            log(&format!("aircraft: archive {:016X} was never taken in", change.archive));
            continue;
        };
        let Some(number) = archive_number(base, change.archive) else {
            log(&format!("aircraft: archive {:016X} is not among the title's", change.archive));
            continue;
        };
        let missing = (0..change.added.len()).filter(|i| !known.contains(&((number << 16) | (first + i) as u32))).count();
        log(&format!(
            "aircraft: archive {:016X} is number {number}, {} of its {} new files are known to the title",
            change.archive,
            change.added.len() - missing,
            change.added.len()
        ));
    }
}

/// The numbers the title gave to all the files it can load.
fn known_files(base: usize) -> std::collections::HashSet<u32> {
    let list = mem::read_u64(base + PLACES).unwrap_or(0) as usize;
    let count = mem::read_u32(base + PLACES + 0x28).unwrap_or(0) as usize;
    if !mem::plausible_ptr(list) || count > 0x400_0000 {
        return Default::default();
    }
    let bytes = mem::read_vec(list, count * 4).unwrap_or_default();
    bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn archive_number(base: usize, archive: u64) -> Option<u32> {
    let all = mem::read_u64(base + ARCHIVES)? as usize;
    (0..2usize).find_map(|part| {
        let count = mem::read_u32(all + 8 + part * 0x10)?.min(0x1_0000) as usize;
        let list = mem::read_u64(all + 0x10 + part * 0x10)? as usize;
        let objects = mem::read_vec(list, count * 8)?;
        objects.chunks_exact(8).enumerate().find_map(|(i, o)| {
            let object = u64::from_le_bytes(o.try_into().ok()?) as usize;
            let file = Some(object).filter(|&p| mem::plausible_ptr(p)).and_then(|p| mem::read_u64(p + 0x58))? as usize;
            let header = Some(file).filter(|&p| mem::plausible_ptr(p)).and_then(|p| mem::read_u64(p + 0x30))? as usize;
            let head = Some(header).filter(|&p| mem::plausible_ptr(p)).and_then(|p| mem::read_vec(p, 0x18))?;
            (head[..4] == LIST_MARK.to_le_bytes() && head[0x10..] == archive.to_le_bytes()).then_some((part * 1000 + i) as u32)
        })
    })
}

/// Puts `ours` before the function at `entry`, whose first `whole` bytes are
/// whole instructions that work anywhere; `on` gets the way to it as it was.
///
/// # Safety
/// `entry` is such a function, `ours` one of the same signature.
unsafe fn hook(entry: usize, whole: usize, ours: usize, on: &AtomicUsize) -> Result<(), &'static str> {
    let was: [u8; 8] = mem::read_vec(entry, 8).and_then(|b| b.try_into().ok()).ok_or("the code cannot be read")?;
    if !entry.is_multiple_of(8) || !(5..=8).contains(&whole) {
        return Err("the code starts at an odd place");
    }
    let page = alloc_near(entry).ok_or("no room near the code")?;
    let away = |to: usize| [&[0xFF, 0x25, 0, 0, 0, 0][..], &(to as u64).to_le_bytes()].concat();
    let code = [away(ours), vec![0xCC; 2], was[..whole].to_vec(), away(entry + whole)].concat();
    let ahead = i32::try_from(page as i64 - (entry as i64 + 5)).map_err(|_| "no room near the code")?;
    let mut new = was;
    new[0] = 0xE9;
    new[1..5].copy_from_slice(&ahead.to_le_bytes());
    new[5..whole].fill(0x90);
    // SAFETY: a fresh page of ours; then the caller's eight bytes at once, so
    // a thread running into them finds the old or the new ones.
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
        on.store(page + 16, Ordering::SeqCst);
        store_code(entry, u64::from_le_bytes(new)).then_some(()).ok_or("the code cannot be changed")
    }
}

type Read = unsafe extern "system" fn(*mut c_void, *mut c_void, usize, usize, *mut [usize; 2], *mut u8, u32, *const i64, *const u32) -> i32;

/// ntdll's one way to read a file. Its first eight bytes are `mov r10, rcx;
/// mov eax, number` unless somebody else listens there already.
unsafe fn listen_to_reads() -> Result<(), &'static str> {
    let entry = system("ntdll.dll\0", b"NtReadFile\0").ok_or("Windows has no NtReadFile")?;
    let b = mem::read_vec(entry, 8).ok_or("NtReadFile cannot be read")?;
    if b[..4] != [0x4C, 0x8B, 0xD1, 0xB8] || b[6..] != [0, 0] {
        return Err("another program listens to the game's reading");
    }
    // SAFETY: the two instructions just seen; `on_read` has its signature.
    unsafe { hook(entry, 8, on_read as *const () as usize, &READ_ON) }
}

pub(super) fn system(library: &str, name: &[u8]) -> Option<usize> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    let wide: Vec<u16> = library.encode_utf16().collect();
    // SAFETY: both names end in a zero.
    unsafe {
        let module = GetModuleHandleW(wide.as_ptr());
        if module.is_null() { None } else { GetProcAddress(module, name.as_ptr()).map(|f| f as usize) }
    }
}

unsafe extern "system" fn on_read(
    file: *mut c_void,
    event: *mut c_void,
    apc: usize,
    context: usize,
    done: *mut [usize; 2],
    buffer: *mut u8,
    len: u32,
    offset: *const i64,
    key: *const u32,
) -> i32 {
    // SAFETY: stored by `hook` before this can run: the function itself.
    let read: Read = unsafe { std::mem::transmute(READ_ON.load(Ordering::Relaxed)) };
    // SAFETY: the caller's own arguments.
    let status = unsafe { read(file, event, apc, context, done, buffer, len, offset, key) };
    if status != END_OF_FILE || done.is_null() || buffer.is_null() || len == 0 {
        return status;
    }
    use windows_sys::Win32::Storage::FileSystem::{FILE_BEGIN, FILE_CURRENT, SetFilePointerEx};
    use windows_sys::Win32::System::Threading::SetEvent;
    // Without an offset (or with -2) the file's own place counts.
    // SAFETY: the caller's offset; the handle it reads from.
    let at = match unsafe { offset.as_ref() }.copied().filter(|&o| o >= 0) {
        Some(o) => o,
        None => {
            let mut now = 0;
            if unsafe { SetFilePointerEx(file, 0, &mut now, FILE_CURRENT) } == 0 {
                return status;
            }
            now
        }
    };
    let Some(bytes) = packs().iter().find_map(|p| p.at(at as u64, len as usize)) else { return status };
    // SAFETY: the caller's buffer holds `len` bytes and its answer goes where
    // the real one would have; a file read in turn moves on as it does.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, bytes.len());
        *done = [0, bytes.len()];
        if offset.is_null() {
            SetFilePointerEx(file, at + bytes.len() as i64, std::ptr::null_mut(), FILE_BEGIN);
        }
        if !event.is_null() {
            SetEvent(event);
        }
    }
    ANSWERED.fetch_add(1, Ordering::Relaxed);
    0
}

type Length = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;

/// The port's own way to ask for a file's length, in its import table.
unsafe fn longer_files() -> Result<(), &'static str> {
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    let program = crate::deck::runtime::runtime_base();
    let slot = import(program, b"GetFileInformationByHandle").ok_or("the port asks for lengths in another way")?;
    let was = mem::read_u64(slot).filter(|&f| f != 0).ok_or("the port's imports cannot be read")?;
    LENGTH_ON.store(was as usize, Ordering::SeqCst);
    let mut old = 0;
    // SAFETY: one entry of the program's import table, written at once.
    unsafe {
        if VirtualProtect(slot as *const c_void, 8, PAGE_READWRITE, &mut old) == 0 {
            return Err("the port's imports cannot be changed");
        }
        (*(slot as *const AtomicUsize)).store(on_length as *const () as usize, Ordering::SeqCst);
        VirtualProtect(slot as *const c_void, 8, old, &mut old);
    }
    Ok(())
}

/// Where a program keeps the address of a function it imports by name.
fn import(module: usize, name: &[u8]) -> Option<usize> {
    let pe = module + mem::read_u32(module + 0x3C)? as usize;
    let mut table = module + mem::read_u32(pe + 24 + 112 + 8)? as usize;
    for _ in 0..512 {
        let names = mem::read_u32(table)? as usize;
        let slots = mem::read_u32(table + 16)? as usize;
        if slots == 0 {
            return None;
        }
        for i in 0..8192usize {
            let entry = mem::read_u64(module + if names != 0 { names } else { slots } + i * 8)?;
            if entry == 0 {
                break;
            }
            if entry >> 63 == 0 {
                let has = mem::read_vec(module + entry as usize + 2, name.len() + 1);
                if has.is_some_and(|h| h[..name.len()] == *name && h[name.len()] == 0) {
                    return Some(module + slots + i * 8);
                }
            }
        }
        table += 20;
    }
    None
}

thread_local! {
    /// The file this thread asked about last, and whether that was the first
    /// of its two questions.
    static ASKED: Cell<(usize, bool)> = const { Cell::new((0, false)) };
}

/// Which answer this question gets: the true one, or the longer.
fn second(asked: (usize, bool), file: usize) -> (bool, (usize, bool)) {
    let second = asked == (file, true);
    (second, (file, !second))
}

unsafe extern "system" fn on_length(file: *mut c_void, info: *mut u32) -> i32 {
    // SAFETY: stored before the table led here: the function itself, and the
    // caller's own arguments.
    let ok = unsafe { std::mem::transmute::<usize, Length>(LENGTH_ON.load(Ordering::Relaxed))(file, info) };
    if ok == 0 || info.is_null() {
        return ok;
    }
    // BY_HANDLE_FILE_INFORMATION: the length's two halves, high first.
    // SAFETY: the system has just filled the caller's thirteen numbers.
    let (high, low) = unsafe { (*info.add(8), *info.add(9)) };
    let Some(longer) = packs().iter().find_map(|p| p.length(u64::from(high) << 32 | u64::from(low))) else { return ok };
    let (give, asked) = second(ASKED.get(), file as usize);
    ASKED.set(asked);
    if give {
        // SAFETY: as above.
        unsafe {
            *info.add(8) = (longer >> 32) as u32;
            *info.add(9) = longer as u32;
        }
        LONGER.fetch_add(1, Ordering::Relaxed);
    }
    ok
}

/// Leads to `set_up` with the place the title comes back to as a fifth
/// argument.
#[unsafe(naked)]
unsafe extern "win64" fn on_set_up() {
    core::arch::naked_asm!(
        "mov rax, [rsp]",
        "sub rsp, 0x38",
        "mov [rsp + 0x20], rax",
        "call {ours}",
        "add rsp, 0x38",
        "ret",
        ours = sym set_up,
    )
}

unsafe extern "win64" fn set_up(columns: usize, mode: u32, header: usize, extra: usize, back: usize) -> usize {
    // SAFETY: the title's function and arguments.
    let answer = unsafe {
        let f: unsafe extern "win64" fn(usize, u32, usize, usize) -> usize = std::mem::transmute(SET_UP_ON.load(Ordering::Relaxed));
        f(columns, mode, header, extra)
    };
    let _ = std::panic::catch_unwind(|| {
        if archive_of(header).is_some() {
            lead_elsewhere(header);
            if FROM.iter().any(|f| BASE.load(Ordering::Relaxed) + f == back) {
                make_longer(columns.wrapping_sub(0x28));
            }
        }
    });
    answer
}

unsafe extern "win64" fn on_taken_in(archive: usize, object: usize) -> usize {
    // SAFETY: the title's function and arguments.
    let answer = unsafe {
        let f: unsafe extern "win64" fn(usize, usize) -> usize = std::mem::transmute(TAKEN_IN_ON.load(Ordering::Relaxed));
        f(archive, object)
    };
    let _ = std::panic::catch_unwind(|| {
        // Those with nothing to add: led here if they were scrambled before.
        if let Some(header) = mem::plausible_ptr(object).then(|| mem::read_u64(object + 0x30)).flatten() {
            lead_elsewhere(header as usize);
        }
        make_longer(object);
    });
    answer
}

/// A flame for each engine: the title's order twice, at the pack's two joints,
/// the second under a number of its own so both live on.
unsafe extern "win64" fn on_flame(order: usize) -> usize {
    // SAFETY: the title's function and argument.
    let flame = |order: usize| unsafe {
        let f: unsafe extern "win64" fn(usize) -> usize = std::mem::transmute(FLAME_ON.load(Ordering::Relaxed));
        f(order)
    };
    match std::panic::catch_unwind(|| two_flames(order, packs())).ok().flatten() {
        Some([first, second]) => {
            // Where the title says how much throttle the jet has.
            let word = |at: usize| <[u8; 4]>::try_from(&first.0[at..at + 4]).unwrap_or_default();
            let car = u64::from_le_bytes(first.0[0x20..0x28].try_into().unwrap_or_default()) as usize;
            let Some((high, ahead)) = nozzle::heard(car, f32::from_le_bytes(word(THROTTLE))) else { return 0 };
            // Even an old six-line file must never start six complete effects.
            let pack = packs().iter().find(|p| p.flames.is_some());
            let round = nozzle::kind(car) == Some(nozzle::Kind::Round);
            let own = PLUME.try_lock().ok();
            let puff = own.as_deref().and_then(|p| p.as_deref())
                .or_else(|| pack.map(|p| p.plume.as_slice()))
                .and_then(|l| l.first()).copied()
                // The file and the pack speak of the flat ones.
                .filter(|_| !round).or(round.then_some(ROUND)).filter(|_| EFFECT_KNOWN.load(Ordering::Relaxed))
                // As high as the way out of the nozzle is now, a round one as
                // wide too.
                .map(|p| Puff { high: p.high * high, wide: if round { p.wide * high } else { p.wide }, at: [p.at[0], p.at[1] + ahead, p.at[2]], ..p });
            drop(own);
            let mut answer = 0;
            for order in [second, first] {
                answer = flame(order.0.as_ptr() as usize);
                if let Some(puff) = puff {
                    // SAFETY: look up the order just drawn, on the same thread.
                    unsafe { shape(&order, puff) };
                }
            }
            answer
        }
        None => flame(order),
    }
}

fn jet_slot(effect: usize) -> usize {
    (effect >> 5) % JETS.len()
}

fn remember(pair: &mut Nozzles, effect: usize, owner: u32, puff: Puff) {
    if !pair[0].is_some_and(|p| p.0 == effect) {
        pair[1] = pair[0];
    }
    pair[0] = Some((effect, owner, puff));
}

// Three meshes already in one afterburner. The shorter, wider one fills
// the lip. Let the narrower ones project further, without growing upwards.
fn dimensions(layer: u32, puff: Puff) -> Option<[f32; 3]> {
    let [width, length] = match layer {
        BURNER => [1.0, 1.18],
        BURNER_2 => [0.79, 1.42],
        BURNER_3 => [0.57, 1.65],
        _ => return None,
    };
    Some([puff.wide * width, length * puff.long, puff.high])
}

/// Run after the title resets the size vector for this batch, before it is
/// consumed at 4F385B6. Leave the shared rules and the fourth lane alone.
unsafe extern "win64" fn on_model_size(rule: usize, context: *const usize) -> usize {
    // SAFETY: original two-argument leaf. It reads this same three-pointer
    // context and always writes the mesh flag and scale in worker storage.
    let original: unsafe extern "win64" fn(usize, *const usize) -> usize =
        unsafe { std::mem::transmute(MODEL_SIZE_ON.load(Ordering::Acquire)) };
    let result = unsafe { original(rule, context) };
    // SAFETY: these locations were just read/written by the checked routine.
    unsafe {
        let work = *context.add(2) + 0xD8F0;
        if *((work + 0x20) as *const u8) == 1 {
            scale_mesh(*context, *context.add(1), work);
        }
    }
    result
}

fn scale_mesh(effect: usize, emitter: usize, work: usize) -> Option<()> {
    let (_, owner, puff) = JETS[jet_slot(effect)].try_lock().ok()?.iter().flatten()
        .find(|p| p.0 == effect).copied()?;
    if mem::read_u32(effect + 0x424)? != owner {
        return None;
    }
    let rule = mem::read_u64(effect)? as usize;
    let source = mem::read_u64(emitter + 0x88)? as usize;
    if mem::read_u32(rule.checked_add(0x230)?)? != BURNER {
        return None;
    }
    let scale = dimensions(mem::read_u32(source.checked_add(0x1C)?)?, puff)?;
    let mut xyz = [0; 12];
    if !mem::read(work + 0x10, &mut xyz) {
        return None;
    }
    for (bytes, factor) in xyz.chunks_exact_mut(4).zip(scale) {
        let v = f32::from_le_bytes(bytes.try_into().ok()?) * factor;
        if !v.is_finite() {
            return None;
        }
        bytes.copy_from_slice(&v.to_le_bytes());
    }
    if mem::write(work + 0x10, &xyz) {
        SHAPED.store(true, Ordering::Relaxed);
    }
    Some(())
}

/// Puts a piece of the flame in its place on its joint and gives it its size.
///
/// # Safety
/// In `on_flame`, with an order the title has just drawn.
unsafe fn shape(order: &Order, puff: Puff) {
    let base = BASE.load(Ordering::Relaxed);
    let (key, mut new) = (order.clone(), 0u8);
    let what = u32::from_le_bytes([order.0[0x18], order.0[0x19], order.0[0x1A], order.0[0x1B]]);
    // SAFETY: its first bytes are the ones known; the arguments are the ones
    // the title's flame gives it.
    let effect = unsafe {
        let f: unsafe extern "win64" fn(*const u8, u32, *mut u8, u32, u8, u32) -> usize = std::mem::transmute(base + EFFECT.0);
        f(key.0.as_ptr(), what, &raw mut new, 0, 0, 0)
    };
    if !mem::plausible_ptr(effect) || !effect.is_multiple_of(16) {
        return;
    }
    if let Some(size) = sized(order, &puff) {
        mem::write(effect + SIZE, &size.to_le_bytes());
    }
    let models = what == BURNER && SHAPE_MODELS.load(Ordering::Acquire);
    if models {
        if let (Some(owner), Ok(mut slot)) = (mem::read_u32(effect + 0x424), JETS[jet_slot(effect)].try_lock()) {
            remember(&mut slot, effect, owner, puff);
        }
    }
    mem::write(effect + LIES, &lies(&puff, models));
}

/// The title's own size for this flame, times the piece's; within what the
/// title itself allows.
fn sized(order: &Order, puff: &Puff) -> Option<f32> {
    let own = f32::from_le_bytes(order.0[ORDER_SIZE..ORDER_SIZE + 4].try_into().ok()?);
    (own.is_finite() && own > 0.0).then(|| (own * puff.size).min(50.0))
}

fn lies(puff: &Puff, models: bool) -> [u8; 64] {
    let [x, y, z] = puff.at;
    // D7A864 converts the composed basis to a quaternion. Scale belongs
    // on the models, never in that conversion. Keep 1.39 on unknown builds.
    let (w, h) = if models { (1.0, 1.0) } else { (puff.wide, puff.high) };
    let rows = [w, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, h, 0.0, x, y, z, 0.0f32];
    let mut b = [0u8; 64];
    for (to, v) in b.chunks_exact_mut(4).zip(rows) {
        to.copy_from_slice(&v.to_le_bytes());
    }
    b
}

/// Three small routines of the title, one for each picture (colour, relief,
/// shine) a fitted part brings along: `test rcx, rcx; je`; `mov rax, [rcx+10h];
/// mov rdx, r8; mov rcx, [rax+at]; jmp STORES`; and the same from rdx at 30h more
/// for a part without a record of its own. When a piece breaks off a vehicle and
/// takes the fitted parts along (`BREAKS`, from there `ALONG`), such a record can
/// have been given back already: the game ended there on 26 and 27 December,
/// both times while the Roadster was driven. Nothing in place of the picture is
/// an answer the title looks for there: it leaves the picture out.
const PICTURES: [(usize, u8); 3] = [(0xD8_9EF0, 0x10), (0x90_07B0, 0x18), (0xD8_9F40, 0x20)];
/// `mov [rdx], rcx; ret`, where all three end.
const STORES: (usize, &[u8]) = (0x19_8500, &[0x48, 0x89, 0x0A, 0xC3]);
/// The routine that takes the parts along, where it ends, and where in it the
/// three are asked first.
const ALONG: (usize, usize, [usize; 3]) = (0x381_2EC0, 0x381_50A4, [0x381_499C, 0x381_4A77, 0x381_4B52]);
/// What makes the new thing out of a piece: four pushes, then more. The vehicle
/// it breaks off is the third it is given.
const BREAKS: (usize, &[u8]) = (0x38D_8310, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]);
static PICTURES_ON: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
static STORES_AT: AtomicUsize = AtomicUsize::new(0);
static ALONG_AT: AtomicUsize = AtomicUsize::new(0);
static BREAKS_ON: AtomicUsize = AtomicUsize::new(0);
/// The vehicle the last piece broke off: for the log only.
static BROKEN: AtomicUsize = AtomicUsize::new(0);

fn reads_picture(b: &[u8], at: u8) -> bool {
    b.len() == 37
        && b[..17] == [0x48, 0x85, 0xC9, 0x74, 0x10, 0x48, 0x8B, 0x41, 0x10, 0x4C, 0x89, 0xC2, 0x48, 0x8B, 0x48, at, 0xE9]
        && b[21..33] == [0x48, 0x8B, 0x42, 0x10, 0x4C, 0x89, 0xC2, 0x48, 0x8B, 0x48, at + 0x30, 0xE9]
}

/// Everything is compared before anything is changed: all three or none.
///
/// # Safety
/// `base` is where the title's image begins.
unsafe fn watch_pictures(base: usize) -> Result<(), &'static str> {
    let goes = |at: usize| Some(((at + 5) as i64 + i64::from(mem::read_u32(base + at + 1)? as i32)) as usize);
    let known = PICTURES.iter().zip(ALONG.2).all(|(&(rva, at), asks)| {
        mem::read_vec(base + rva, 37).is_some_and(|b| reads_picture(&b, at))
            && goes(rva + 16) == Some(STORES.0)
            && goes(rva + 32) == Some(STORES.0)
            && mem::read_vec(base + asks, 1).as_deref() == Some(&[0xE8])
            && goes(asks) == Some(rva)
    });
    if !known || mem::read_vec(base + STORES.0, STORES.1.len()).as_deref() != Some(STORES.1) {
        return Err("the code is not the one known");
    }
    STORES_AT.store(base + STORES.0, Ordering::SeqCst);
    ALONG_AT.store(base + ALONG.0, Ordering::SeqCst);
    if mem::read_vec(base + BREAKS.0, BREAKS.1.len()).as_deref() == Some(BREAKS.1) {
        // SAFETY: four whole pushes; ours changes nothing and goes on there. Not
        // having it costs a name in the log and no more.
        let _ = unsafe { hook(base + BREAKS.0, 8, on_break as *const () as usize, &BREAKS_ON) };
    }
    let ours = [on_picture::<0x10, 0x40> as *const () as usize, on_picture::<0x18, 0x48> as *const () as usize, on_picture::<0x20, 0x50> as *const () as usize];
    PICTURES.iter().zip(ours).zip(&PICTURES_ON).try_for_each(|((&(rva, _), ours), on)| {
        // SAFETY: the routine compared above; ours does all of what it does, so
        // the way back, which begins with a short jump, is never taken.
        unsafe { hook(base + rva, 5, ours, on) }
    })
}

/// Remembers the vehicle a piece breaks off, and goes on.
#[unsafe(naked)]
unsafe extern "win64" fn on_break() {
    core::arch::naked_asm!(
        "mov qword ptr [rip + {broken}], r8",
        "jmp qword ptr [rip + {on}]",
        broken = sym BROKEN,
        on = sym BREAKS_ON,
    )
}

/// One of the three, as the title has it, `AT` its own place and `USUAL` the one
/// 30h further on. They are asked for many things in every picture as well, and
/// asking Windows whether memory can be read is dear: only the routine that takes
/// parts along gets the careful answer, told by where it goes back to.
#[unsafe(naked)]
unsafe extern "win64" fn on_picture<const AT: usize, const USUAL: usize>(own: usize, usual: usize, out: *mut u64) {
    core::arch::naked_asm!(
        "mov rax, qword ptr [rsp]",
        "sub rax, qword ptr [rip + {along}]",
        "cmp rax, {long}",
        "jb {careful}",
        "test rcx, rcx",
        "je 2f",
        "mov rax, qword ptr [rcx + 0x10]",
        "mov rdx, r8",
        "mov rcx, qword ptr [rax + {at}]",
        "jmp qword ptr [rip + {stores}]",
        "2:",
        "mov rax, qword ptr [rdx + 0x10]",
        "mov rdx, r8",
        "mov rcx, qword ptr [rax + {usual}]",
        "jmp qword ptr [rip + {stores}]",
        along = sym ALONG_AT,
        long = const ALONG.1 - ALONG.0,
        careful = sym careful_picture::<AT, USUAL>,
        at = const AT,
        usual = const USUAL,
        stores = sym STORES_AT,
    )
}

/// The same with every step looked at first.
unsafe extern "win64" fn careful_picture<const AT: usize, const USUAL: usize>(own: usize, usual: usize, out: *mut u64) {
    let found = std::panic::catch_unwind(|| if own != 0 { picture(own, AT) } else { picture(usual, USUAL) }).ok().flatten();
    if found.is_none() {
        static TOLD: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
        if !TOLD[(AT / 8 - 2).min(2)].swap(true, Ordering::Relaxed) {
            let of = std::panic::catch_unwind(|| whose(BROKEN.load(Ordering::Relaxed), packs())).unwrap_or_default();
            say(format!("a piece broke off {of}, and the {} of a part fitted there was gone: left out, the game had ended here", ["colour", "relief", "shine"][(AT / 8 - 2).min(2)]));
            let _ = std::thread::Builder::new().spawn(tell);
        }
    }
    // SAFETY: the title's own last step, with what it would have.
    unsafe {
        let stores: unsafe extern "win64" fn(u64, *mut u64) = std::mem::transmute(STORES_AT.load(Ordering::Relaxed));
        stores(found.unwrap_or(0), out);
    }
}

/// What a part's record holds at `at`; `None` when the memory is not there.
fn picture(part: usize, at: usize) -> Option<u64> {
    let record = mem::read_u64(part.checked_add(0x10)?)? as usize;
    mem::read_u64(Some(record).filter(|p| mem::plausible_ptr(*p))?.checked_add(at)?)
}

/// Whether a vehicle is one of ours, and which, for the log.
fn whose(thing: usize, packs: &[Pack]) -> String {
    let key = || {
        let model = mem::read_u64(thing.checked_add(0x20)?)? as usize;
        mem::read_u32(Some(model).filter(|p| mem::plausible_ptr(*p))?.checked_add(0x68)?)
    };
    match key() {
        None => "something unknown".into(),
        Some(k) => packs.iter().flat_map(Pack::names).find(|n| joaat(n) == k).map_or(format!("one of the title's own ({k:08X})"), |n| format!("ours, {n}")),
    }
}

/// A part that came off an added jet (its canopy, thrown off) names its model's
/// colour tables without asking whether the title still has them, and the game
/// ended there on a second ejection. Without tables it is not drawn.
unsafe extern "win64" fn on_tables(to: usize, thing: usize, how: u32, more: usize) -> usize {
    // Everything that is drawn comes by here, and asking Windows whether memory
    // can be read costs a thousand times what a look does. So first the three
    // looks the title's function begins with itself, at the same places.
    // SAFETY: it reads them unasked, right after this.
    let part = unsafe {
        std::ptr::read_volatile((to + 0x10) as *const usize) != 0 && thing != 0 && std::ptr::read_volatile((thing + 0x30) as *const u8) == 4
    };
    let gone = part.then(|| {
        let base = BASE.load(Ordering::Relaxed);
        std::panic::catch_unwind(|| tables_gone(to, thing, base + KEPT, base + KEPT_FROM, packs())).ok().flatten()
    });
    let gone = gone.flatten();
    if let Some(why) = gone {
        if UNDRAWN.fetch_add(1, Ordering::Relaxed) == 0 {
            say(format!("a part that came off is not drawn: {why}"));
            // Once, and not on the title's thread: nobody else tells by then.
            let _ = std::thread::Builder::new().spawn(tell);
        }
        return 0;
    }
    // SAFETY: the title's function and arguments.
    unsafe {
        let f: unsafe extern "win64" fn(usize, usize, u32, usize) -> usize = std::mem::transmute(TABLES_ON.load(Ordering::Relaxed));
        f(to, thing, how, more)
    }
}

/// Why the title must not read the colour tables of this thing; `None` for
/// everything that is no loose part of a pack's own aircraft.
fn tables_gone(to: usize, thing: usize, kept_at: usize, from_at: usize, packs: &[Pack]) -> Option<&'static str> {
    let byte = |at: usize| mem::read_vec(at, 1).map(|b| b[0]);
    let whole = |at: usize| mem::read_u64(at).map(|v| v as usize);
    if byte(thing.checked_add(0x30)?)? != 4 {
        return None;
    }
    let model = whole(thing + 0x20)?;
    let key = mem::read_u32(model.checked_add(0x68)?)?;
    if !packs.iter().flat_map(Pack::names).any(|n| joaat(n) == key) || byte(model + 0x99)? & 7 != 5 {
        return None;
    }
    let entry = whole(to.checked_add(0x10)?)?;
    if entry == 0 {
        return None;
    }
    let kept = || {
        let list = whole(kept_at)?;
        let (count, places, from) = (mem::read_u32(list + 0x14)? as usize, whole(list + 0x18)?, whole(from_at)?);
        let places = mem::read_vec(places, count.min(1 << 16) * 4)?;
        Some(places.chunks_exact(4).any(|p| from + u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as usize == entry))
    };
    if kept() != Some(true) {
        return Some("the title no longer has its colours");
    }
    let good = || {
        let tables = whole(entry + 0x10)?;
        for (list, step, rows, columns) in [(0x18, 0x40, 0x20, &[0x18, 0x28][..]), (0x28, 0x28, 0x30, &[0x18])] {
            let count = mem::read_u32(tables + rows)? as usize & 0xFFFF;
            let at = whole(tables + list)?;
            if !(1..=0x100).contains(&count) || !mem::plausible_ptr(at) {
                return None;
            }
            for (row, column) in (0..count).flat_map(|r| columns.iter().map(move |c| (r, c))) {
                mem::read_vec(whole(at + row * step + column)?, 0x200)?;
            }
        }
        mem::read_vec(whole(tables + 0x60)?, 0x100).map(|_| ())
    };
    good().is_none().then_some("its colours cannot be read")
}

#[derive(Clone)]
#[repr(align(16))]
struct Order([u8; ORDER]);

fn two_flames(order: usize, packs: &[Pack]) -> Option<[Order; 2]> {
    let mut o = Order([0; ORDER]);
    if !mem::plausible_ptr(order) || !mem::read(order, &mut o.0) {
        return None;
    }
    let number = u64::from_le_bytes(o.0[0x10..0x18].try_into().ok()?);
    let joint = u32::from_le_bytes(o.0[0x28..0x2C].try_into().ok()?);
    let vehicle = u64::from_le_bytes(o.0[0x20..0x28].try_into().ok()?) as usize;
    if number != FIRST_FLAME || !mem::plausible_ptr(vehicle) {
        return None;
    }
    // The vehicle's model, and in it the key of its name.
    let model = mem::read_u64(vehicle + 0x20)? as usize;
    let key = mem::read_u32(model.checked_add(0x68)?)?;
    // A pack's flames are its first jet's, and those of its others that have
    // nozzles of ours: they keep the same joints.
    let one = |p: &&Pack| joaat(&p.name) == key || p.also.iter().any(|h| nozzle::known(&h.name) && joaat(&h.name) == key);
    let (_, joints) = packs.iter().filter(one).find_map(|p| p.flames.filter(|f| f.0 == joint))?;
    let mut both = [o.clone(), o];
    for (o, joint) in both.iter_mut().zip(joints) {
        o.0[0x28..0x2C].copy_from_slice(&joint.to_le_bytes());
    }
    both[1].0[0x10..0x18].copy_from_slice(&SECOND_FLAME.to_le_bytes());
    Some(both)
}

/// The archive whose list starts at `header`, when it is one of a pack's.
fn archive_of(header: usize) -> Option<u64> {
    let mut b = [0u8; 0x18];
    if !mem::plausible_ptr(header) || !mem::read(header, &mut b) || b[..4] != LIST_MARK.to_le_bytes() {
        return None;
    }
    let id = u64::from_le_bytes(b[0x10..].try_into().ok()?);
    packs().iter().flat_map(|p| &p.changes).any(|c| c.archive == id).then_some(id)
}

/// Files of the title's that a pack holds a longer copy of (its lists of
/// vehicles, its texts): their entries now say where that is.
fn lead_elsewhere(header: usize) {
    let Some(id) = archive_of(header) else { return };
    for change in packs().iter().flat_map(|p| &p.changes).filter(|c| c.archive == id) {
        lead(header, change);
    }
}

fn lead(header: usize, change: &aircraft::Change) {
    let id = change.archive;
    let end = header + mem::read_u32(header + 4).unwrap_or(0) as usize;
    for m in &change.moved {
        let (record, row) = (header + HEADER + m.record_at, header + HEADER + m.row_at);
        let Some(now) = mem::read_vec(record, m.record.len()) else { continue };
        if now == m.record || record + m.record.len() > end || row + 8 > end {
            continue;
        }
        let Some(r) = mem::read_vec(row, 8) else { continue };
        let chunks = row + u32::from_le_bytes([r[0], r[1], r[2], r[3]]) as usize;
        // A list still scrambled has no such row.
        if r[6] != 8 || r[7] != m.kind || m.chunks.len() / 8 > usize::from(u16::from_le_bytes([r[4], r[5]])) || chunks + m.chunks.len() > end {
            say(format!("archive {id:016X}: the entry at {:#x} is not laid out as known", m.record_at));
            continue;
        }
        let count = [&r[..4], &((m.chunks.len() / 8) as u16).to_le_bytes(), &r[6..]].concat();
        let Some(was) = mem::read_vec(chunks, m.chunks.len()) else { continue };
        if !change.added.is_empty() {
            let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
            // Another list may have lain at this address before.
            before.retain(|b| b.0 != header || (b.1 == id && ![chunks, record, row].contains(&b.2)));
            before.extend([(header, id, chunks, was), (header, id, record, now), (header, id, row, r)]);
        }
        let ok = mem::write(chunks, &m.chunks) && mem::write(record, &m.record) && mem::write(row, &count);
        say(format!("archive {id:016X}: the entry at {:#x} {}", m.record_at, if ok { "leads to the pack" } else { "could not be changed" }));
    }
}

/// Gives the archive at `file` its list with the pack's files at the end.
fn make_longer(file: usize) {
    if !mem::plausible_ptr(file) {
        return;
    }
    let Some(header) = mem::read_u64(file + 0x30).map(|h| h as usize) else { return };
    let Some(id) = archive_of(header) else { return };
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if made.iter().any(|m| m.0 == header) {
        return;
    }
    let Some(change) = packs().iter().flat_map(|p| &p.changes).find(|c| c.archive == id && !c.added.is_empty()) else { return };
    let done = longer_or_as_it_was(file, header, change);
    let mut short = SHORT.lock().unwrap_or_else(|e| e.into_inner());
    match done {
        Ok(None) => {}
        Ok(Some((new, first))) => {
            made.push((new, id, first));
            short.retain(|&s| s != id);
            say(format!("archive {id:016X}: {} files added after its {first}", change.added.len()));
        }
        Err(e) => {
            if !short.contains(&id) {
                short.push(id);
            }
            say(format!("archive {id:016X}: {e}"));
        }
    }
}

/// All of a pack's changes to a list, or none of them.
fn longer_or_as_it_was(file: usize, header: usize, change: &aircraft::Change) -> Result<Option<(usize, usize)>, String> {
    // Always once more: the first look may have come while the list was still
    // scrambled, and the title reads its vehicles from whatever is led by then.
    // What leads to the pack already is left alone.
    lead(header, change);
    let done = longer_list(file, header, change);
    if matches!(done, Ok(None)) {
        return done;
    }
    let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
    let mine: Vec<_> = before.extract_if(.., |b| b.0 == header && b.1 == change.archive).collect();
    done.map_err(|e| {
        let back = mine.iter().rev().all(|(_, _, at, was)| mem::write(*at, was));
        format!("{e}; {}", if back { "it stays as the title made it" } else { "its entries could not be put back" })
    })
}

/// How many of the `len` bytes at `address` are there in one piece.
fn there(address: usize, len: usize) -> usize {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    let mut at = address;
    while at < address + len {
        // SAFETY: asks about an address, whatever lies there, into a fresh record.
        let (n, m) = unsafe {
            let mut m: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            (VirtualQuery(at as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()), m)
        };
        if n == 0 || m.State != 0x1000 || m.Protect & 0x101 != 0 {
            break;
        }
        at = m.BaseAddress as usize + m.RegionSize;
    }
    at.min(address + len) - address
}

/// `len` bytes at `address`, asked for again for a while: a start in three was
/// seen where a part of a list could not be read for a moment.
fn steady(address: usize, len: usize, what: &str) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    for turn in 0..60 {
        if let Some(b) = mem::read_vec(address, len) {
            if turn > 0 {
                say(format!("{what} could be read after {turn} more tries"));
            }
            return Ok(b);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // For the log: the first stretch of it that is not plain memory.
    let mut at = address;
    while at < address + len {
        // SAFETY: asks about an address, whatever lies there, into a fresh record.
        let (n, m) = unsafe {
            let mut m: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            (VirtualQuery(at as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()), m)
        };
        if n == 0 || m.State != 0x1000 || m.Protect & 0x101 != 0 {
            return Err(format!("{what} cannot be read: {len:#x} bytes, at {:#x} of them state {:#x}, protection {:#x}", at - address, m.State, m.Protect));
        }
        at = m.BaseAddress as usize + m.RegionSize;
    }
    Err(format!("{what} cannot be read: {len:#x} bytes"))
}

/// (the new header, the first new file); `None` while the title is not done
/// with the list yet.
fn longer_list(file: usize, header: usize, change: &aircraft::Change) -> Result<Option<(usize, usize)>, String> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};
    const LOST: &str = "the list cannot be read";
    let at = |n: usize| mem::read_u64(file + n).map(|v| v as usize).ok_or(LOST.to_string());
    let (columns, index, data) = (at(0x48)?, at(0x50)?, at(0x58)?);
    if columns == header {
        return Ok(None);
    }
    let head = steady(header, HEADER, "the list's head")?;
    let (all, here, files, wide) = aircraft::shape(&head).ok_or("the list has a shape not known")?;
    let end = header + u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if !(header..end).contains(&data) || end - data > 0x400_0000 {
        return Err("the list lies in a place not known".into());
    }
    let (columns, index) = (steady(columns, all * 24, "the list's columns")?, steady(index, files * here * wide, "the list's index")?);
    let grow = |data: &[u8]| aircraft::grow(List { header: &head, columns: &columns, index: &index, data }, &change.added);
    // A sixth of a list is of no use once it is taken in, and the title gives
    // that end back, sometimes before this and sometimes after. What is left
    // will do when nothing named in the list lies behind it: `grow` looks.
    let (says, left) = (end - data, there(data, end - data));
    let short = (left < says).then(|| mem::read_vec(data, left).and_then(|b| grow(&b).ok())).flatten();
    let grown = match short {
        Some(g) => {
            say(format!("archive {:016X}: the end of its list is gone, {left:#x} of {says:#x} bytes are enough", change.archive));
            g
        }
        None => grow(&steady(data, says, "the list's data")?)?,
    };
    // SAFETY: fresh memory of the size asked for, never given back: the title
    // keeps the list for good. Then the archive's four ways into its list, all
    // aligned, the header last: who reads the longer count finds the rest.
    unsafe {
        let new = VirtualAlloc(std::ptr::null(), grown.bytes.len(), MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) as usize;
        if new == 0 {
            return Err("no memory for the list".into());
        }
        std::ptr::copy_nonoverlapping(grown.bytes.as_ptr(), new as *mut u8, grown.bytes.len());
        for (n, to) in [(0x58, new + grown.data), (0x50, new + grown.index), (0x48, new + grown.columns), (0x30, new)] {
            (*((file + n) as *const AtomicUsize)).store(to, Ordering::SeqCst);
        }
        Ok(Some((new, grown.first)))
    }
}

#[path = "aircraft_nozzle.rs"]
pub(super) mod nozzle;

/// Read-only flight check for a missed extension. No vehicle calls or hooks.
/// Sample on the care pass even when both automatic repair switches are off.
pub(super) mod gear {
    use super::*;
    use std::sync::atomic::AtomicU64;

    // 0x528A760 is the build's lookup for component 26 of vehicle type 2.
    pub(super) const LOOKUP: (usize, &[u8]) = (0x528_A760, &[
        0x89,0xC8,0x25,0,0,0x3E,0,0x3D,0,0,4,0,0x75,0x23,0x81,0xE1,0xFF,0xFF,1,0,
        0x0F,0xAF,0x0D,0x69,0x38,0x93,5,0x48,0x8B,5,0x6E,0x38,0x93,5,0x83,0xC1,0x1A,
        0x0F,0xB7,4,0x48,0x48,0x3D,0xFF,0xFF,0,0,0x75,3,0x31,0xC0,0xC3,0x48,0x8B,0x0D,
        0x65,0x38,0x93,5,0x48,0x0F,0xAF,0x81,0xA8,1,0,0,0x48,3,0x81,0xA0,1,0,0,0xC3,
    ]);
    static FIX: AtomicU64 = AtomicU64::new(u64::MAX);
    static LAST: Mutex<Option<Reading>> = Mutex::new(None);

    pub(in crate::game) fn repair_requested(frame: u64) {
        FIX.store(frame, Ordering::Relaxed);
    }

    pub(in crate::game) fn enabled(base: usize) -> bool {
        static KNOWN: OnceLock<bool> = OnceLock::new();
        !packs().is_empty() && *KNOWN.get_or_init(|| {
            mem::read_vec(base + LOOKUP.0, LOOKUP.1.len()).as_deref() == Some(LOOKUP.1)
        })
    }

    fn ptr(at: usize) -> Option<usize> {
        mem::read_u64(at).map(|v| v as usize).filter(|p| mem::plausible_ptr(*p))
    }

    fn short(at: usize) -> Option<i16> {
        let mut b = [0; 2];
        mem::read(at, &mut b).then(|| i16::from_le_bytes(b))
    }

    // As in the supplied recording. Take one copy of the model-space transforms
    // and remap table. A missing pose must not look like a straight leg.
    fn poses(body: usize) -> Option<([i16; 8], [i16; 3])> {
        let sk = ptr(body + 0x170).and_then(|p| ptr(ptr(p + 0x100)? + 0x1A0))
            .or_else(|| ptr(body + 0x1A0))?;
        let data = ptr(sk)?;
        let n = mem::read_u32(sk + 0x1D8)? as usize;
        if mem::read_u32(sk + 0x1D4)? != 167 || !(1..=167).contains(&n) {
            return None;
        }
        let first = data + 0x30 + n * 48;
        let bytes = mem::read_vec(first, n * 48 + 334)?;
        if ptr(sk)? != data || mem::read_u32(sk + 0x1D8)? as usize != n {
            return None;
        }
        let value = |joint: usize, field: usize| {
            let at = n * 48 + joint * 2;
            let i = u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
            if i >= n { return None }
            let at = i * 48 + field;
            let x = f32::from_le_bytes(bytes[at..at + 4].try_into().ok()?);
            x.is_finite().then_some(x)
        };
        let angles = [42, 98, 113, 95, 110, 24, 33, 38].map(|j| {
            value(j, 12).map_or(-1, |w| (2.0 * w.abs().min(1.0).acos().to_degrees()).round() as i16)
        });
        let heights = [51, 103, 118].map(|j| value(j, 24).map_or(-999, |z| (100.0 * z).round() as i16));
        Some((angles, heights))
    }

    type Part = fn(usize, usize, usize, usize, usize) -> Option<usize>;

    #[derive(PartialEq)]
    struct Reading {
        handle: u32,
        state: [u32; 2],
        travel: [i16; 2],
        flags: u8,
        links: [(i16, i16); 3],
        pose: Option<([i16; 8], [i16; 3])>,
    }

    fn read(base: usize, car: usize, part: Part) -> Option<Reading> {
        let handle = mem::read_u32(car + 0x9C)?;
        if handle & 0x3E_0000 != 0x4_0000 { return None }
        let i = (handle & 0x1_FFFF) as usize;
        let gear = part(i, mem::read_u32(base + 0xABB_DFE4)? as usize,
            ptr(base + 0xABB_DFF0)?, ptr(base + 0xABB_E000)?, 0x1A)?;
        if mem::read_u64(gear + 8)? as usize & !15 != car { return None }
        let count = mem::read_u32(gear + 0x14)? as usize;
        if count > 3 { return None }
        let kind = base + 0xABB_F3B0 + 2 * 0x238;
        let body = (|| {
            let c = part(i, mem::read_u32(kind + 0x14)? as usize, ptr(kind + 0x20)?,
                ptr(kind + 0x30)?, mem::read_vec(kind + 0x61, 1)?[0] as usize)?;
            ptr(c + 0x18)
        })();
        let map = body.and_then(|b| ptr(ptr(b + 0x170)? + 0x180));
        let mut links = [(-2, -2); 3];
        for (k, link) in links.iter_mut().take(count).enumerate() {
            let leg = ptr(ptr(gear + 0x18)? + k * 8)?;
            let id = short(leg + 0x10)?;
            // Raw physics part map (0x4E3F970), -1 absent, -2 unavailable.
            let slot = map.filter(|_| (0..512).contains(&id)).and_then(|p| short(p + 2 * id as usize));
            *link = (id, slot.unwrap_or(-2));
        }
        let percent = |offset: usize| {
            let f = f32::from_bits(mem::read_u32(gear + offset)?);
            f.is_finite().then(|| (100.0 * f).round() as i16)
        };
        let reading = Reading {
            handle, links, flags: mem::read_vec(gear + 0x8D, 1)?[0],
            state: [mem::read_u32(gear + 0x40)?, mem::read_u32(gear + 0x44)?],
            travel: [percent(0x38)?, percent(0x3C)?],
            pose: body.and_then(poses),
        };
        (mem::read_u32(car + 0x9C)? == handle).then_some(reading)
    }

    fn changed(old: &Reading, now: &Reading) -> bool {
        if (old.handle, old.state, old.flags, old.links) != (now.handle, now.state, now.flags, now.links)
            || old.travel != now.travel { return true }
        match (old.pose, now.pose) {
            (Some((a, z)), Some((b, h))) => {
                a.iter().zip(b).any(|(&x, y)| x.abs_diff(y) >= 5 || (x == -1) != (y == -1))
                    || z.iter().zip(h).any(|(&x, y)| x.abs_diff(y) >= 10)
            }
            _ => old.pose != now.pose,
        }
    }

    pub(in crate::game) fn sample(base: usize, frame: u64, car: Option<usize>, part: Part) {
        static MISSED: AtomicBool = AtomicBool::new(false);
        let Ok(mut last) = LAST.try_lock() else { return };
        let model = |v: usize| mem::read_u32(ptr(v + 0x20)? + 0x68);
        let Some(car) = car.filter(|&v| model(v).and_then(nozzle::of).is_some()) else {
            *last = None;
            return;
        };
        let Some(now) = read(base, car, part) else {
            if !MISSED.swap(true, Ordering::Relaxed) {
                log(&format!("aircraft: gear f={frame} could not read the controller or leg list"));
            }
            *last = None;
            return;
        };
        if last.as_ref().is_some_and(|old| !changed(old, &now)) { return }
        let fix = FIX.load(Ordering::Relaxed);
        let since = frame.checked_sub(fix);
        log(&format!("aircraft: gear f={frame} repairAgo={since:?} state/prev={:?} door/legs%={:?} flags={:02x} parts={:?} angles/cm={:?}",
            now.state, now.travel, now.flags, now.links, now.pose));
        *last = Some(now);
    }

    /// States 5 and up drive the legs; 0 to 4 are where they rest.
    fn on_its_way(state: u32, travel: [i16; 2]) -> bool {
        (5..=13).contains(&state) || travel.iter().any(|t| (2..=98).contains(t))
    }

    /// Whether the added jet's gear is coming down or going up just now: a
    /// whole repair in the middle of that may put its joints back. Not for
    /// ever, in case a leg is stuck there.
    pub(in crate::game) fn moving(base: usize, frame: u64, car: Option<usize>, part: Part) -> bool {
        static SINCE: AtomicU64 = AtomicU64::new(0);
        let model = |v: usize| mem::read_u32(ptr(v + 0x20)? + 0x68);
        let moves = enabled(base)
            && car.filter(|&v| model(v).and_then(nozzle::of).is_some())
                .and_then(|v| read(base, v, part))
                .is_some_and(|r| on_its_way(r.state[0], r.travel));
        if !moves {
            SINCE.store(0, Ordering::Relaxed);
            return false;
        }
        let first = SINCE.compare_exchange(0, frame.max(1), Ordering::Relaxed, Ordering::Relaxed).unwrap_or_else(|f| f);
        first == 0 || frame.saturating_sub(first) < 600
    }

    #[test]
    fn repairs_wait_only_while_the_legs_move() {
        assert!(on_its_way(6, [40, 0]) && on_its_way(5, [100, 100]) && on_its_way(1, [100, 60]));
        assert!(!on_its_way(1, [0, 100]) && !on_its_way(0, [0, 0]) && !on_its_way(3, [100, 100]));
        // Without the game there is no gear to wait for.
        assert!(!moving(0, 60, None, |_, _, _, _, _| None));
    }

    #[test]
    fn pose_slots_follow_the_remap_and_missing_is_distinct_from_level() {
        let mut body = [0usize; 0x1B0 / 8];
        let mut sk = [0u64; 0x1E0 / 8];
        #[repr(align(16))]
        struct Poses([u8; 0x30 + 96 + 334]);
        let data = &mut Poses([0; 0x30 + 96 + 334]).0;
        body[0x1A0 / 8] = sk.as_ptr() as usize;
        sk[0] = data.as_ptr() as u64;
        sk[0x1D0 / 8] = 167 << 32;
        sk[0x1D8 / 8] = 1;
        data[96 + 12..96 + 16].copy_from_slice(&1f32.to_le_bytes());
        data[96 + 24..96 + 28].copy_from_slice(&(-1.5f32).to_le_bytes());
        data[144..].fill(255);
        for joint in [42, 103] { data[144 + joint * 2..146 + joint * 2].fill(0); }
        assert_eq!(poses(body.as_ptr() as usize),
            Some(([0, -1, -1, -1, -1, -1, -1, -1], [-999, -150, -999])));
        sk[0x1D8 / 8] = 168;
        std::hint::black_box(&sk);
        assert_eq!(poses(body.as_ptr() as usize), None);
    }

    #[test]
    fn a_missing_leg_or_part_is_logged_even_if_the_average_stays_down() {
        let reading = || Reading { handle: 2, state: [0, 1], travel: [100; 2], flags: 0,
            links: [(0, 0); 3], pose: Some(([0; 8], [-150; 3])) };
        let mut now = reading();
        now.pose.as_mut().unwrap().1[2] += 3;
        assert!(!changed(&reading(), &now));
        now.pose.as_mut().unwrap().0[2] = -1;
        assert!(changed(&reading(), &now));
        let mut now = reading();
        now.links[1].1 = -1;
        assert!(changed(&reading(), &now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_begin_as_the_listener_needs() {
        for (rva, bytes) in CHECKS {
            assert_eq!(bytes[..6], BEGIN);
            assert_eq!(rva % 8, 0);
        }
    }

    #[test]
    fn every_other_question_gets_the_longer_answer() {
        let mut asked = (0, false);
        let mut ask = |file| {
            let (give, now) = second(asked, file);
            asked = now;
            give
        };
        assert_eq!([ask(8), ask(8), ask(8), ask(8)], [false, true, false, true]);
        assert_eq!([ask(8), ask(12), ask(12), ask(8), ask(8)], [false, false, true, false, true]);
    }

    /// Reads real files with the listener in place: one the pack knows and one
    /// it does not.
    #[test]
    fn a_read_past_the_end_is_answered() {
        use std::io::{Read as _, Seek as _, SeekFrom};
        use std::os::windows::fs::FileExt as _;
        let sum = |b: &[u8]| b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let text = format!("name vdx\npiece 1f40 5000000 0 b\nadd 1F 02 0102030405060708 0A=0B\nsum {:x}\n", sum(b"hello there"));
        let pack = [b"VDAIR001".as_slice(), &(text.len() as u32).to_le_bytes(), text.as_bytes(), b"hello there"].concat();
        let _ = PACKS.set(vec![Pack::read(&pack).unwrap()]);
        // SAFETY: this test's own process; the listener stays, and passes on
        // whatever is not past an end.
        unsafe { listen_to_reads() }.unwrap();
        let path = std::env::temp_dir().join(format!("vicedeck-aircraft-{}", std::process::id()));
        std::fs::write(&path, vec![7u8; 8000]).unwrap();
        let mut f = std::fs::File::open(&path).unwrap();
        let mut b = [0u8; 16];
        assert_eq!((f.seek_read(&mut b, 0x500_0000).unwrap(), &b[..11]), (11, &b"hello there"[..]));
        assert_eq!((f.seek_read(&mut b[..4], 0x500_0006).unwrap(), &b[..4]), (4, &b"ther"[..]));
        assert_eq!(f.seek_read(&mut b, 0x500_000B).unwrap(), 0);
        assert_eq!(f.seek_read(&mut b, 9000).unwrap(), 0);
        assert_eq!((f.seek_read(&mut b, 7990).unwrap(), b[0]), (10, 7));
        // Read in turn, as the title's own reading may be.
        f.seek(SeekFrom::Start(0x500_0000)).unwrap();
        let mut all = Vec::new();
        f.read_to_end(&mut all).unwrap();
        assert_eq!(all, b"hello there");
        // Asked twice as the port does: the true length, then the longer one.
        // SAFETY: as above, one entry of this program's import table.
        unsafe { longer_files() }.unwrap();
        let long = 0x500_0000 + 11;
        assert_eq!([(); 4].map(|()| f.metadata().unwrap().len()), [8000, long, 8000, long]);
        std::fs::write(path.with_extension("other"), b"four").unwrap();
        let other = std::fs::File::open(path.with_extension("other")).unwrap();
        assert_eq!([(); 2].map(|()| other.metadata().unwrap().len()), [4, 4]);
        drop((f, other));
        let _ = std::fs::remove_file(path.with_extension("other"));
        let _ = std::fs::remove_file(path);
    }

    /// `on_set_up` hands on four arguments and the way back.
    #[test]
    fn the_way_back_is_the_fifth_argument() {
        unsafe extern "win64" fn title(a: usize, b: u32, c: usize, d: usize) -> usize {
            a + b as usize * 10 + c * 100 + d * 1000
        }
        SET_UP_ON.store(title as *const () as usize, Ordering::SeqCst);
        // SAFETY: the same signature as the title's; no header, so nothing else happens.
        let f: unsafe extern "win64" fn(usize, u32, usize, usize) -> usize = unsafe { std::mem::transmute(on_set_up as *const ()) };
        assert_eq!(unsafe { f(1, 2, 3, 4) }, 4321);
    }

    /// Only the title's own flame of the pack's own jet is drawn twice, at the
    /// pack's joints, the second under another number.
    #[test]
    fn a_pack_is_read_where_it_lies() {
        let sum = b"hello there".iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let text = format!("name vdx\npiece 1f40 5000000 0 b\nadd 1F 02 0102030405060708 0A=0B\nsum {sum:x}\n");
        let bytes = [b"VDAIR001".as_slice(), &(text.len() as u32).to_le_bytes(), text.as_bytes(), b"hello there"].concat();
        let file = std::env::temp_dir().join(format!("vicedeck-lying-{}.vda", std::process::id()));
        std::fs::write(&file, &bytes).unwrap();
        let there = lying(&file).unwrap();
        assert_eq!(there, bytes);
        let (a, b) = (Pack::take(there).unwrap(), Pack::take(bytes).unwrap());
        assert_eq!((a.at(0x500_0006, 5), a.at(0x500_0006, 5)), (Some(b"there".as_slice()), b.at(0x500_0006, 5)));
        assert!(lying(&std::env::temp_dir().join("vicedeck-no-such.vda")).is_none());
    }

    #[test]
    fn two_flames_are_one_at_two_joints() {
        let text = format!("name vdx\npiece 1f40 5000000 0 b\nadd 1F 02 0102030405060708 0A=0B\nflames 1 4e\nsum {:x}\n", 0x4e92_c8a2_5b1f_7b4e_u64);
        let read = |text: &str| Pack::read(&[b"VDAIR001".as_slice(), &(text.len() as u32).to_le_bytes(), text.as_bytes(), b"hello there"].concat());
        let sum = b"hello there".iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let text = text.replace("4e92c8a25b1f7b4e", &format!("{sum:x}"));
        let pack = read(&text).unwrap();
        assert_eq!(pack.flames, Some((1, [1, 0x4E])));
        assert_eq!(read(&text.replace("flames 1 4e", "flames 1 10 12")).unwrap().flames, Some((1, [0x10, 0x12])));
        assert!(read(&text.replace("flames 1 4e", "flames 1")).is_err());
        let packs = [pack];
        let mut model = [0u32; 0x40];
        model[0x68 / 4] = joaat("vdx");
        let vehicle = [0u64, 0, 0, 0, model.as_ptr() as u64, 0];
        let mut order = [7u64, 0, FIRST_FLAME, 0x1234_5678, vehicle.as_ptr() as u64, 1 | 0x3F00_0000 << 32, 9];
        let ask = |o: &[u64; 7]| {
            two_flames(o.as_ptr() as usize, &packs)
                .map(|both| both.map(|o| -> [u64; 7] { std::array::from_fn(|i| u64::from_le_bytes(o.0[i * 8..][..8].try_into().unwrap())) }))
        };
        assert_eq!(ask(&order), Some([order, [7, 0, SECOND_FLAME, 0x1234_5678, vehicle.as_ptr() as u64, 0x4E | 0x3F00_0000 << 32, 9]]));
        // Another joint, another effect, another model, no vehicle.
        order[5] += 1;
        assert_eq!(ask(&order), None);
        order[5] -= 1;
        order[2] = SECOND_FLAME;
        assert_eq!(ask(&order), None);
        order[2] = FIRST_FLAME;
        model[0x68 / 4] = joaat("lazer");
        std::hint::black_box(&model);
        assert_eq!(ask(&order), None);
        order[4] = 0;
        assert_eq!(ask(&order), None);
        assert!(two_flames(0x10, &packs).is_none());
    }

    /// Whatever is no loose part goes straight on to the title's function,
    /// with all four arguments and its answer.
    #[test]
    fn everything_else_is_drawn_as_ever() {
        unsafe extern "win64" fn title(to: usize, thing: usize, how: u32, more: usize) -> usize {
            // SAFETY: this test's own list.
            unsafe { *((to + 0x10) as *const usize) + usize::from(thing != 0) + how as usize * 10 + more }
        }
        TABLES_ON.store(title as *const () as usize, Ordering::SeqCst);
        let at = |b: &[u64]| b.as_ptr() as usize;
        // A model nobody could read: it is not even looked at.
        let car = [0u64, 0, 0, 0, 0x10, 0, 2];
        let (none, some) = ([0u64, 0, 0], [0u64, 0, 1000]);
        // SAFETY: the same signature; what it reads is here.
        unsafe {
            assert_eq!(on_tables(at(&some), at(&car), 3, 4), 1035);
            assert_eq!(on_tables(at(&none), at(&car), 3, 4), 35);
            assert_eq!(on_tables(at(&some), 0, 3, 4), 1034);
            let part = [0u64, 0, 0, 0, 0x10, 0, 4];
            assert_eq!(on_tables(at(&some), at(&part), 3, 4), 1035, "a part of nobody we know");
        }
        let (from, turns) = (Instant::now(), 200_000);
        for _ in 0..turns {
            // SAFETY: as above.
            std::hint::black_box(unsafe { on_tables(at(&some), at(&car), 3, 4) });
        }
        let each = from.elapsed().as_nanos() / turns;
        assert!(each < 150, "{each} ns for each thing that is drawn");
    }

    #[test]
    fn a_flame_is_made_of_pieces() {
        let list = Puff::list("# right ahead up size\n-0.2 0.4 0 0.3\n\n0 -0.2 0 0.5 1.4 0.6 # the core\n").unwrap();
        assert_eq!(list[0], Puff { at: [-0.2, 0.4, 0.0], size: 0.3, wide: 1.0, high: 1.0, long: 1.0 });
        assert_eq!((list[1].wide, list[1].high), (1.4, 0.6));
        for bad in ["1 2 3", "1 2 3 0", "1 2 3 nan", "1 2 3 1 1", "99 0 0 1", "a b c d"] {
            assert_eq!(Puff::list(bad), None, "{bad}");
        }
        assert_eq!(Puff::list(&"0 0 0 1\n".repeat(9)), None);
        let mut order = Order([0; ORDER]);
        assert_eq!(sized(&order, &list[0]), None);
        order.0[ORDER_SIZE..ORDER_SIZE + 4].copy_from_slice(&2.0f32.to_le_bytes());
        assert_eq!(sized(&order, &list[0]), Some(0.6));
        let b = lies(&list[1], false);
        let at = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([at(0), at(5), at(10), at(12), at(13), at(14)], [1.4, 1.0, 0.6, 0.0, -0.2, 0.0]);
    }

    #[test]
    fn nozzle_scale_is_separate_from_rotation() {
        let puff = Puff::read("0 0.14 0 0.54 1.36 0.42").unwrap();
        let b = lies(&puff, true);
        let rows: Vec<_> = b.chunks_exact(4).map(|v| f32::from_le_bytes(v.try_into().unwrap())).collect();
        assert_eq!(rows, [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.14,0.,0.]);
        let mut width = f32::MAX;
        let mut length = 0.;
        for (suffix, id) in [("", BURNER), ("_2", BURNER_2), ("_3", BURNER_3)] {
            assert_eq!(id, joaat(&format!("veh_plane_afterburner{suffix}")));
            let [x, y, z] = dimensions(id, puff).unwrap();
            assert!(x < width && y > length && z == puff.high);
            (width, length) = (x, y);
        }
        assert!(dimensions(joaat("veh_plane_afterburner_core"), puff).is_none());
    }

    #[test]
    fn model_size_only_touches_the_registered_jets_mesh_batch() {
        let puff = Puff::read("0 0.14 0 0.54 1.36 0.42").unwrap();
        let mut rule = [0u32; 144];
        rule[0x230 / 4] = BURNER;
        let mut source = [0u32; 8];
        source[7] = BURNER;
        let mut effect = [0usize; 134];
        effect[0] = rule.as_ptr() as usize;
        let mut emitter = [0usize; 18];
        emitter[17] = source.as_ptr() as usize;
        let (e, m) = (effect.as_ptr() as usize, emitter.as_ptr() as usize);
        let mut scratch = [2f32; 9];
        let w = scratch.as_mut_ptr() as usize;
        let slot = &JETS[jet_slot(e)];
        remember(&mut slot.lock().unwrap(), e, 1, puff);
        assert!(scale_mesh(e, m, w).is_none());
        remember(&mut slot.lock().unwrap(), e, 0, puff);
        assert_eq!(jet_slot(e), jet_slot(e + 2048));
        remember(&mut slot.lock().unwrap(), e + 2048, 0, puff);
        scale_mesh(e, m, w).unwrap();
        assert_eq!(scratch, [2., 2., 2., 2., 2.72, 2.36, 0.84, 2., 2.]);
        source[7] = joaat("veh_plane_afterburner_lit");
        std::hint::black_box(&source);
        assert!(scale_mesh(e, m, w).is_none());
        *slot.lock().unwrap() = [None; 2];
    }

    /// A fitted part's picture comes from its own record, or from the usual one
    /// when it has none, whoever asks; the routine that takes parts along gets
    /// none when the record is gone, as in the crash.
    #[test]
    fn a_fitted_part_whose_record_is_gone_has_no_picture() {
        type Asks = unsafe extern "win64" fn(usize, usize, *mut u64);
        unsafe extern "win64" fn stores(value: u64, to: *mut u64) {
            // SAFETY: the test's own place.
            unsafe { to.write(value) }
        }
        #[inline(never)]
        extern "win64" fn takes_along(asks: Asks, own: usize, usual: usize) -> u64 {
            let mut out = 7;
            // SAFETY: memory of the test, or read with care.
            unsafe { asks(own, usual, &raw mut out) };
            std::hint::black_box(out)
        }
        STORES_AT.store(stores as *const () as usize, Ordering::SeqCst);
        let all: [Asks; 3] = [on_picture::<0x10, 0x40>, on_picture::<0x18, 0x48>, on_picture::<0x20, 0x50>];
        assert_eq!(PICTURES.map(|p| p.1), [0x10, 0x18, 0x20]);
        let record: Vec<u64> = (0..12).map(|i| 0x100 + i).collect();
        let usual_record: Vec<u64> = (0..12).map(|i| 0x200 + i).collect();
        let at = |b: &[u64]| b.as_ptr() as usize;
        let mut own = [0u64, 0, at(&record) as u64];
        let mut usual = [0u64, 0, at(&usual_record) as u64];
        // Asked by anybody, then by the one that takes parts along.
        for by in [0, takes_along as *const () as usize] {
            ALONG_AT.store(by, Ordering::SeqCst);
            for (i, asks) in all.into_iter().enumerate() {
                assert_eq!(takes_along(asks, at(&own), at(&usual)), 0x102 + i as u64);
                assert_eq!(takes_along(asks, 0, at(&usual)), 0x208 + i as u64);
            }
        }
        for gone in [0u64, 0x10, 0xDEAD_BEEF_DEAD_BEE0, 0x7FFF_FFFF_0000] {
            (own[2], usual[2]) = (gone, gone);
            std::hint::black_box((&own, &usual));
            for asks in all {
                assert_eq!(takes_along(asks, at(&own), at(&usual)), 0);
                assert_eq!(takes_along(asks, 0, at(&usual)), 0);
            }
        }
        assert!(picture(usize::MAX, 0x10).is_none() && picture(0, 0x10).is_none());
        let code = [0x48, 0x85, 0xC9, 0x74, 0x10, 0x48, 0x8B, 0x41, 0x10, 0x4C, 0x89, 0xC2, 0x48, 0x8B, 0x48, 0x18, 0xE9, 0x3B, 0x7D, 0x89, 0xFF, 0x48, 0x8B, 0x42, 0x10, 0x4C, 0x89, 0xC2, 0x48, 0x8B, 0x48, 0x48, 0xE9, 0x2B, 0x7D, 0x89, 0xFF];
        assert!(reads_picture(&code, 0x18) && !reads_picture(&code, 0x10) && !reads_picture(&code[..30], 0x18));
        // The name in the log.
        let mut model = vec![0u64; 0x10];
        model[0x68 / 8] = u64::from(joaat("vitello"));
        let thing = [0u64, 0, 0, 0, at(&model) as u64];
        assert_eq!(whose(at(&thing), &[]), format!("one of the title's own ({:08X})", joaat("vitello")));
        assert_eq!(whose(0, &[]), "something unknown");
    }

    /// The bytes compared are the title's.
    #[test]
    #[ignore = "needs the player's own game"]
    fn the_fitted_parts_routines_are_the_builds() {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        let mut at = |rva: usize, n: usize| {
            let mut b = vec![0; n];
            f.seek(SeekFrom::Start(rva as u64)).unwrap();
            f.read_exact(&mut b).unwrap();
            b
        };
        let goes = |rva: usize, b: &[u8]| (rva as i64 + 5 + i64::from(i32::from_le_bytes(b.try_into().unwrap()))) as usize;
        for (&(rva, k), asks) in PICTURES.iter().zip(ALONG.2) {
            let b = at(rva, 37);
            assert!(reads_picture(&b, k) && rva % 8 == 0);
            assert_eq!((goes(rva + 16, &b[17..21]), goes(rva + 32, &b[33..37])), (STORES.0, STORES.0));
            let call = at(asks, 5);
            assert!(call[0] == 0xE8 && goes(asks, &call[1..]) == rva && (ALONG.0..ALONG.1).contains(&asks));
        }
        assert_eq!((at(STORES.0, 4), at(BREAKS.0, 8)), (STORES.1.to_vec(), BREAKS.1.to_vec()));
        assert_eq!(BREAKS.0 % 8, 0);
    }

    /// Only a loose part of a pack's own jet is held back, and only when its
    /// colour tables are gone.
    #[test]
    fn a_loose_part_without_colours_is_not_drawn() {
        let sum = b"hello there".iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let text = format!("name vdx\npiece 1f40 5000000 0 b\nadd 1F 02 0102030405060708 0A=0B\nsum {sum:x}\n");
        let packs = [Pack::read(&[b"VDAIR001".as_slice(), &(text.len() as u32).to_le_bytes(), text.as_bytes(), b"hello there"].concat()).unwrap()];
        let at = |b: &[u64]| b.as_ptr() as u64;
        let colours = vec![7u64; 0x40];
        let mut first = vec![0u64; 16];
        (first[3], first[5], first[8 + 3], first[8 + 5]) = (at(&colours), at(&colours), at(&colours), at(&colours));
        let mut second = vec![0u64; 5];
        second[3] = at(&colours);
        let mut tables = vec![0u64; 14];
        (tables[3], tables[4], tables[5], tables[6], tables[12]) = (at(&first), 2, at(&second), 1, at(&colours));
        let entry = vec![0u64, 0, at(&tables)];
        // The title's list, counted from just before the entry.
        let places = vec![0x5000_0000u64 | 0x20 << 32];
        let list = vec![0u64, 0, 2 << 32, at(&places)];
        let (list_at, from) = (vec![at(&list)], vec![at(&entry) - 0x20]);
        let mut model = vec![0u8; 0xA0];
        model[0x68..0x6C].copy_from_slice(&joaat("vdx").to_le_bytes());
        model[0x99] = 5;
        let mut thing = vec![0u64, 0, 0, 0, model.as_ptr() as u64, 0, 4];
        let mut to = vec![0u64, 0, at(&entry)];
        let ask = |to: &[u64], thing: &[u64], list: &[u64]| tables_gone(at(to) as usize, at(thing) as usize, at(list) as usize, at(&from) as usize, &packs);
        assert_eq!(ask(&to, &thing, &list_at), None);
        // Another thing, no entry: the title's own affair.
        thing[6] = 2;
        assert_eq!(ask(&to, &thing, &[0]), None);
        thing[6] = 4;
        to[2] = 0;
        assert_eq!(ask(&to, &thing, &[0]), None);
        // An entry the title let go of.
        to[2] = at(&tables);
        assert_eq!(ask(&to, &thing, &list_at), Some("the title no longer has its colours"));
        // Its memory given to somebody else, as in the crash.
        to[2] = at(&entry);
        let was = std::mem::replace(&mut tables[3], 0xDEAD_BEEF_DEAD_BEEF);
        assert_eq!(ask(&to, &thing, &list_at), Some("its colours cannot be read"));
        tables[3] = was;
        second[3] = 0x10;
        std::hint::black_box((&tables, &second));
        assert_eq!(ask(&to, &thing, &list_at), Some("its colours cannot be read"));
        // Somebody else's vehicle.
        model[0x68] ^= 1;
        std::hint::black_box(&model);
        assert_eq!(ask(&to, &thing, &list_at), None);
    }

    /// A list in memory as the title keeps one, made longer through the
    /// archive's four ways into it (VICEDECK_LISTS, VICEDECK_PACK as in
    /// `aircraft.rs`).
    #[test]
    #[ignore = "needs the player's own game"]
    fn the_titles_own_lists_are_made_longer_in_place() {
        let pack = Pack::read(&std::fs::read(std::env::var("VICEDECK_PACK").unwrap()).unwrap()).unwrap();
        let mut done = 0;
        for f in std::fs::read_dir(std::env::var("VICEDECK_LISTS").unwrap()).unwrap().flatten() {
            let bytes: &'static mut [u8] = std::fs::read(f.path()).unwrap().leak();
            let header = bytes.as_ptr() as usize;
            let id = u64::from_le_bytes(bytes[0x10..0x18].try_into().unwrap());
            let Some(change) = pack.changes.iter().find(|c| c.archive == id) else { continue };
            let (all, here, files, wide) = aircraft::shape(bytes).unwrap();
            let first = bytes.windows(8).position(|w| w == [0x89, 0x09, 0xC5, 0xF2, 0xFA, 0x0D, 0xF7, 0x33]).unwrap();
            let index = first + all * 24;
            let mut file = [0usize; 12];
            file[6] = header;
            file[9] = header + first;
            file[10] = header + index;
            file[11] = header + (index + files * here * wide).next_multiple_of(8);
            if change.added.is_empty() {
                continue;
            }
            let (new, at) = longer_list(file.as_ptr() as usize, header, change).unwrap().unwrap();
            assert_eq!((at, file[6]), (files, new));
            assert_eq!(aircraft::shape(&mem::read_vec(new, HEADER).unwrap()).unwrap().2, files + change.added.len());
            assert!(file[9..].iter().all(|&p| p > new));
            done += 1;
        }
        assert_eq!(done, pack.changes.iter().filter(|c| !c.added.is_empty()).count());
    }

    /// The start on which the jet was missing: the title had given back the
    /// end of the list, which nothing in it names.
    #[test]
    #[ignore = "needs the player's own game"]
    fn a_list_without_its_unused_end_is_made_longer() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_DECOMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};
        let pack = Pack::read(&std::fs::read(std::env::var("VICEDECK_PACK").unwrap()).unwrap()).unwrap();
        let mut done = 0;
        for f in std::fs::read_dir(std::env::var("VICEDECK_LISTS").unwrap()).unwrap().flatten() {
            let bytes = std::fs::read(f.path()).unwrap();
            let id = u64::from_le_bytes(bytes[0x10..0x18].try_into().unwrap());
            let Some(change) = pack.changes.iter().find(|c| c.archive == id && !c.added.is_empty()) else { continue };
            let (all, here, files, wide) = aircraft::shape(&bytes).unwrap();
            let first = bytes.windows(8).position(|w| w == [0x89, 0x09, 0xC5, 0xF2, 0xFA, 0x0D, 0xF7, 0x33]).unwrap();
            let index = first + all * 24;
            let data = (index + files * here * wide).next_multiple_of(8);
            // The last pages one after the other, until something is missing.
            let pages = bytes.len().div_ceil(0x1000);
            let mut kept = Vec::new();
            for gone in 0..pages {
                // SAFETY: pages of this test's own, written before some go.
                let header = unsafe {
                    let page = VirtualAlloc(std::ptr::null(), pages * 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) as *mut u8;
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), page, bytes.len());
                    if gone > 0 {
                        assert!(VirtualFree(page.add((pages - gone) * 0x1000) as *mut c_void, gone * 0x1000, MEM_DECOMMIT) != 0);
                    }
                    page as usize
                };
                if (pages - gone) * 0x1000 <= data {
                    break;
                }
                let file = [0, 0, 0, 0, 0, 0, header, 0, 0, header + first, header + index, header + data];
                match longer_or_as_it_was(file.as_ptr() as usize, header, change) {
                    Ok(Some((new, _))) => {
                        let long = mem::read_vec(new, there(new, 0x40_0000)).unwrap();
                        kept.push(long);
                    }
                    e => {
                        assert!(e.unwrap_err().contains("the list's data cannot be read"));
                        break;
                    }
                }
            }
            // Whatever was gone: the same longer list each time.
            assert!(kept.iter().all(|k| *k == kept[0]), "{id:016X}");
            done += usize::from(kept.len() > 1);
        }
        assert!(done >= 1, "no list has an end to spare");
    }

    /// A list that cannot be made longer keeps the title's own entries.
    #[test]
    #[ignore = "needs the player's own game"]
    fn a_list_that_cannot_grow_is_left_as_it_was() {
        use windows_sys::Win32::System::Memory::{MEM_RESERVE, PAGE_NOACCESS, VirtualAlloc};
        let pack = Pack::read(&std::fs::read(std::env::var("VICEDECK_PACK").unwrap()).unwrap()).unwrap();
        let mut done = 0;
        for f in std::fs::read_dir(std::env::var("VICEDECK_LISTS").unwrap()).unwrap().flatten() {
            let bytes: &'static mut [u8] = std::fs::read(f.path()).unwrap().leak();
            let (was, header) = (bytes.to_vec(), bytes.as_ptr() as usize);
            let id = u64::from_le_bytes(bytes[0x10..0x18].try_into().unwrap());
            let Some(change) = pack.changes.iter().find(|c| c.archive == id && !c.added.is_empty()) else { continue };
            let (all, here, files, wide) = aircraft::shape(bytes).unwrap();
            let first = bytes.windows(8).position(|w| w == [0x89, 0x09, 0xC5, 0xF2, 0xFA, 0x0D, 0xF7, 0x33]).unwrap();
            let index = first + all * 24;
            let data = header + (index + files * here * wide).next_multiple_of(8);
            // SAFETY: an address nobody can read, kept for this test.
            let nowhere = unsafe { VirtualAlloc(std::ptr::null(), 0x10_0000, MEM_RESERVE, PAGE_NOACCESS) } as usize;
            let mut file = [0, 0, 0, 0, 0, 0, header, 0, 0, header + first, nowhere, data];
            let now = || mem::read_vec(header, was.len()).unwrap();
            lead(header, change);
            assert!(now() != was);
            let e = longer_or_as_it_was(file.as_ptr() as usize, header, change).unwrap_err();
            assert!(e.contains("the list's index cannot be read") && e.ends_with("as the title made it"), "{e}");
            assert!(now() == was);
            assert_eq!(file[6], header);
            // The next time it can, though nobody leads the entries again.
            file[10] = header + index;
            let (new, _) = longer_or_as_it_was(file.as_ptr() as usize, header, change).unwrap().unwrap();
            // Its entries moved on behind the longer index, and lead to the pack.
            let long: Vec<u8> = (0..).map_while(|n| mem::read_vec(new + n * 0x1000, 0x1000)).take(0x4000).flatten().collect();
            let m = &change.moved[0];
            let old = &was[HEADER + m.record_at..][..m.record.len()];
            // Scrambled at the first look, and not led then: it is before the
            // files are added.
            let mut fresh = was.clone().leak().to_vec();
            fresh[HEADER + m.row_at + 6] ^= 0xFF;
            let h = fresh.as_ptr() as usize;
            lead(h, change);
            assert_eq!(fresh[HEADER + m.record_at..][..old.len()], *old);
            fresh[HEADER + m.row_at + 6] ^= 0xFF;
            let late = [0, 0, 0, 0, 0, 0, h, 0, 0, h + first, h + index, h + (data - header)];
            assert!(longer_or_as_it_was(late.as_ptr() as usize, h, change).unwrap().is_some());
            assert_eq!(fresh[HEADER + m.record_at..][..old.len()], m.record);
            assert!(long.windows(old.len()).any(|w| w == m.record));
            assert!(!long.windows(old.len()).any(|w| w == old));
            done += 1;
        }
        assert_eq!(done, pack.changes.iter().filter(|c| !c.added.is_empty()).count());
    }

    /// The title's own routine, taken from its image, sets up the player's own
    /// lists: the archive's ways into a list are where `longer_list` takes
    /// them from.
    #[test]
    #[ignore = "needs the player's own game and its image"]
    fn the_title_keeps_its_ways_into_a_list_where_we_look() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        let part = &image[SET_UP - 0x1000..SET_UP + 0x1000];
        // SAFETY: a page of this test's own; the routine only follows its
        // arguments and calls what lies next to it.
        let f: unsafe extern "win64" fn(usize, u32, usize, usize) -> usize = unsafe {
            let page = VirtualAlloc(std::ptr::null(), part.len(), MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as *mut u8;
            std::ptr::copy_nonoverlapping(part.as_ptr(), page, part.len());
            std::mem::transmute(page.add(0x1000))
        };
        let mut seen = 0;
        for f_ in std::fs::read_dir(std::env::var("VICEDECK_LISTS").unwrap()).unwrap().flatten() {
            let bytes: &'static [u8] = std::fs::read(f_.path()).unwrap().leak();
            let header = bytes.as_ptr() as usize;
            let (all, here, files, wide) = aircraft::shape(bytes).unwrap();
            let first = bytes.windows(8).position(|w| w == [0x89, 0x09, 0xC5, 0xF2, 0xFA, 0x0D, 0xF7, 0x33]).unwrap();
            let mut archive = [0usize; 16];
            // SAFETY: as above; 2 leaves out the columns kept elsewhere.
            unsafe { f(archive.as_mut_ptr().add(5) as usize, 2, header, 0) };
            let index = header + first + all * 24;
            assert_eq!(archive[6], header, "+30");
            assert_eq!(archive[9], header + first, "+48");
            assert_eq!(archive[10], index, "+50");
            assert_eq!(archive[11] - header, (index - header + files * here * wide).next_multiple_of(8), "+58");
            seen += 1;
        }
        assert!(seen >= 3);
    }

    /// Against the image of the build this is made for (VICEDECK_IMAGE).
    #[test]
    #[ignore = "needs the game's image"]
    fn every_address_fits_the_build() {
        let image = std::fs::read(std::env::var("VICEDECK_IMAGE").unwrap()).unwrap();
        for (rva, bytes) in CHECKS.into_iter().chain([FLAME, TABLES, EFFECT, MODEL_SIZE, gear::LOOKUP]) {
            assert_eq!(&image[rva..rva + bytes.len()], bytes);
        }
        assert_eq!((FLAME.0 % 8, TABLES.0 % 8), (0, 0));
        // Both ways back follow a call of SET_UP.
        for back in FROM {
            let ahead = i32::from_le_bytes(image[back - 4..back].try_into().unwrap());
            assert_eq!((image[back - 5], back as i64 + i64::from(ahead)), (0xE8, SET_UP as i64));
        }
    }
}
