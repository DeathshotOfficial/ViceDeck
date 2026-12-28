// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! People the trainer puts into the world, made the way the title's own
//! missions make theirs: what they wear is asked for and loaded first, they
//! are made wearing it, and neither is let go before it is on them. Made
//! without it most models have nothing on their bones: heard, not seen.
//! A child module of the trainer's `actions`.

use super::*;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// The part of a person that says what is drawn on their bones, and where
/// its list of drawn pieces lies. Whoever can be seen up close has five or
/// more, whoever cannot has none or one.
const LOOKS: usize = 6;
const PIECES: std::ops::Range<usize> = 0x230..0x2B0;
const ENOUGH: usize = 4;
const OUTFIT_OF_MODEL: u64 = 0xF523_2E67_08E8_7849; // _REQUEST_OUTFIT_FROM_MODEL
const OUTFIT_LOADED: u64 = 0xFCB8_DFE9_6657_55DB; // _HAS_OUTFIT_REQUEST_LOADED
const PED_NOT_NEEDED: u64 = 0xC9AB_631C_DA6A_22BD; // SET_PED_AS_NO_LONGER_NEEDED
#[cfg(test)]
pub(super) const USED: [u64; 6] =
    [OUTFIT_OF_MODEL, OUTFIT_LOADED, PED_NOT_NEEDED, REQUEST_OUTFIT_FROM_PED, APPLY_INVENTORY_ITEM_TO_PED, RELEASE_OUTFIT];
/// No outfit, as the title writes it.
pub(super) const BARE: [u64; 2] = [0, 0xFF0F_0403];
/// Loading at a time, and made but not dressed yet: the title streams all
/// of it through one narrow pipe, and with too many nobody is ever ready.
const LOADING: usize = 3;
const UNDRESSED: usize = 6;
const QUEUE: usize = 60;

enum Step {
    Waiting,
    Asked(Receiver<Result<([u64; 4], u32), String>>),
    Task { holder: [u64; 4], answer: Option<Receiver<PollAnswer>> },
    /// The answer: which of the four levels of detail are loaded, and
    /// whether that is what was asked for.
    Loading(Option<Receiver<(u8, bool)>>),
    Making,
    Made { ped: [u64; 2], again: bool, let_go: bool },
}

struct Person {
    id: u64,
    model: u64,
    i: usize,
    place: [f32; 3],
    kind: u8,
    exact: bool,
    step: Step,
    since: Instant,
    looked: Instant,
    outfit: Option<[u64; 2]>,
    /// The script thread the outfit was asked for in.
    thread: u32,
    /// Not wanted any more: taken away wherever they have got to.
    cancel: bool,
}

/// Those asked for together, as the screen tells of them.
struct Batch {
    name: String,
    asked: usize,
    came: usize,
    lost: usize,
    /// When it was last said, and whether that is old by now.
    said: Instant,
    news: bool,
}

static BATCH: Mutex<Option<Batch>> = Mutex::new(None);
/// Who came and is still there, the dead too.
static HERE: Mutex<Vec<[u64; 2]>> = Mutex::new(Vec::new());
static COUNTS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// How many of those put into the world live, and how many are coming.
pub fn spawned() -> (usize, usize) {
    (COUNTS[0].load(Ordering::Relaxed), COUNTS[1].load(Ordering::Relaxed))
}

pub(super) fn places_taken() -> usize {
    let here = HERE.lock().unwrap_or_else(|e| e.into_inner()).len();
    (here + waiting()).min(60)
}

/// Their name as the menu's row has it.
pub(super) fn name(model: u64) -> String {
    crate::peds::find(model).map_or_else(|| "people".to_owned(), |m| crate::peds::npc_label(m.name, true))
}

/// What became of a request for people, for the screen: those who are made
/// one by one are told of as they come.
pub(super) fn say(request: &Request, done: &Result<String, String>) {
    let told = match request {
        Request::SpawnGuards(_) | Request::DismissGuards => true,
        Request::SpawnModel(_) | Request::SpawnPeds { .. } | Request::SpawnCopyNearest => done.is_err(),
        _ => false,
    };
    if told {
        let line = match done { Ok(line) | Err(line) => line };
        let mut c = line.chars();
        let line: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        crate::knobs::show_notice(if line.ends_with('.') { line } else { line + "." });
    }
}

impl Batch {
    fn text(&self, here: usize) -> String {
        let Batch { name, asked, came, lost, .. } = self;
        let all = if here > *came { format!(" {here} people you spawned are alive.") } else { String::new() };
        match (came + lost >= *asked, came) {
            (false, 0) => format!("{asked} x {name} on the way. Their clothes load first."),
            (false, _) => format!("{came} of {asked} x {name} here, the rest is on the way."),
            (true, 0) => format!("The game could not make {name} just now."),
            (true, _) if *lost > 0 => format!("{came} of {asked} x {name} here. The game did not make the rest.{all}"),
            (true, _) => format!("{asked} x {name} here. They can take a few seconds to show.{all}"),
        }
    }
}

fn batch(f: impl FnOnce(&mut Batch)) {
    if let Some(b) = &mut *BATCH.lock().unwrap_or_else(|e| e.into_inner()) {
        f(b);
        b.news = true;
    }
}

/// The rain's are not asked for one by one.
const RAIN: u8 = 5;

static PEOPLE: Mutex<Vec<Person>> = Mutex::new(Vec::new());
/// Goes round, so that ten of a kind do not all wear the same.
static TURN: AtomicUsize = AtomicUsize::new(0);

fn people() -> std::sync::MutexGuard<'static, Vec<Person>> {
    PEOPLE.lock().unwrap_or_else(|e| e.into_inner())
}

/// How many are still to come.
pub(super) fn waiting() -> usize {
    people().iter().filter(|p| !p.cancel && !matches!(p.step, Step::Made { .. })).count()
}

pub(super) fn want(model: u64, i: usize, place: [f32; 3], kind: u8, exact: bool) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let now = Instant::now();
    if kind != RAIN {
        let mut b = BATCH.lock().unwrap_or_else(|e| e.into_inner());
        let name = name(model);
        match &mut *b {
            Some(b) if b.came + b.lost < b.asked => {
                if b.name != name {
                    b.name = "people".into();
                }
                (b.asked, b.news) = (b.asked + 1, true);
            }
            _ => *b = Some(Batch { name, asked: 1, came: 0, lost: 0, said: now, news: true }),
        }
    }
    let mut all = people();
    if all.iter().filter(|p| !matches!(p.step, Step::Made { .. })).count() >= QUEUE {
        log("people: too many at once, one left out");
        drop(all);
        if kind != RAIN {
            batch(|b| b.lost += 1);
        }
        return;
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    all.push(Person { id, model, i, place, kind, exact, step: Step::Waiting, since: now, looked: now, outfit: None, thread: 0, cancel: false });
}

/// Person `id` is in the world.
pub(super) fn made(id: u64, ped: [u64; 2]) {
    let kind = people().iter_mut().find(|p| p.id == id && id != 0).map(|p| {
        (p.step, p.since) = (Step::Made { ped, again: false, let_go: false }, Instant::now());
        (p.kind, p.cancel)
    });
    let Some((_, cancel)) = kind.filter(|k| k.0 != RAIN) else { return };
    HERE.lock().unwrap_or_else(|e| e.into_inner()).push(ped);
    if cancel {
        take_away(vec![ped], false);
    } else {
        batch(|b| b.came += 1);
    }
}

fn many(n: usize) -> String {
    if n == 1 { "1 person".into() } else { format!("{n} people") }
}

/// Takes everybody away who was put into the world, the dead too, and those
/// still to come; never whom the player plays now.
pub fn clear_people() -> Result<String, String> {
    if !scriptthread::open() {
        return Err("The game is not ready for that yet.".into());
    }
    // One of them may have become a bodyguard since.
    let guards = GUARDS_LIST.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut here = HERE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    here.retain(|p| !guards.contains(p));
    let mut coming = 0;
    for p in people().iter_mut().filter(|p| p.kind != RAIN && !p.cancel && !matches!(p.step, Step::Made { .. })) {
        p.cancel = true;
        coming += 1;
    }
    *BATCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let said = match (here.len(), coming) {
        (0, 0) => return Err("Nobody you spawned is around.".into()),
        (0, c) => format!("{} on the way will not come.", many(c)),
        (h, 0) => format!("Removing {}.", many(h)),
        (h, c) => format!("Removing {}. {c} more will not come.", many(h)),
    };
    if !here.is_empty() {
        take_away(here, true);
    }
    Ok(said)
}

fn take_away(all: Vec<[u64; 2]>, tell: bool) {
    // Only a title's script may do it, as with the bodyguards.
    scriptthread::post(Want::Script, move |ctx| {
        let yes = |r: Option<[u64; 4]>| r.is_some_and(|r| r[0] & 0xFF != 0);
        let Some(me) = ctx.native(PLAYER_PED_ID, &[]).filter(|m| m[0] != 0) else { return };
        let mut gone = 0;
        for ped in all {
            if ped == [me[0], me[1]] || !yes(ctx.native(DOES_ENTITY_EXIST, &ped)) {
                continue;
            }
            ctx.native(SET_ENTITY_AS_MISSION_ENTITY, &[ped[0], ped[1], 1, 1]);
            let mut e = Out(ped);
            ctx.native(DELETE_PED, &[e.0.as_mut_ptr() as u64]);
            gone += 1;
        }
        log(&format!("people: {gone} taken away"));
        if tell {
            crate::knobs::show_notice(format!("{} you spawned removed.", many(gone)));
        }
    });
}

/// Which levels of the outfit are loaded, one bit each, and whether that is
/// all of what was asked for.
fn loaded(ctx: &scriptthread::Ctx, o: [u64; 2]) -> (u8, bool) {
    let yes = |o1: u64| ctx.native(OUTFIT_LOADED, &[o[0], o1]).is_some_and(|r| r[0] & 0xFF != 0);
    let levels = (0..4).filter(|b| yes(o[1] & !0xFF_0000 | 1 << (16 + b))).fold(0, |a, b| a | 1 << b);
    (levels, yes(o[1]))
}

fn give_back(thread: u32, o: [u64; 2]) {
    scriptthread::post(if thread != 0 { Want::Thread(thread) } else { Want::Script }, move |ctx| {
        let _ = ctx.native(RELEASE_OUTFIT, &o);
    });
}

fn put_on(thread: u32, ped: [u64; 2], o: [u64; 2]) {
    scriptthread::post(if thread != 0 { Want::Thread(thread) } else { Want::Script }, move |ctx| {
        let on = ctx.native(APPLY_INVENTORY_ITEM_TO_PED, &[ped[0], ped[1], o[0], o[1], 0]).is_some_and(|r| r[0] & 0xFF != 0);
        let _ = ctx.native(SET_ENTITY_VISIBLE, &[ped[0], ped[1], 1]);
        log(&format!("people: an outfit put on once more: {on}"));
    });
}

/// How many pieces are drawn on the person at `entity`.
fn pieces(base: usize, entity: usize) -> Option<usize> {
    let handle = mem::read_u32(entity + 0x9C)?;
    let looks = deck_mode::ped_part(base, handle, LOOKS)?;
    let list = mem::read_vec(looks + PIECES.start, PIECES.len())?;
    Some(list.chunks_exact(8).filter(|p| p.iter().any(|b| *b != 0)).count())
}

/// An outfit for somebody who is there already: worn once it is loaded,
/// given back when it has had the time to be drawn.
struct Change {
    ped: [u64; 2],
    outfit: [u64; 2],
    thread: u32,
    since: Instant,
    worn: bool,
    asked: Option<Receiver<bool>>,
}

static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());

pub(super) fn wear(ped: [u64; 2], outfit: [u64; 2], thread: u32) {
    CHANGES.lock().unwrap_or_else(|e| e.into_inner()).push(Change { ped, outfit, thread, since: Instant::now(), worn: false, asked: None });
}

fn changes_tick() {
    let Ok(mut all) = CHANGES.try_lock() else { return };
    all.retain_mut(|c| {
        let age = c.since.elapsed().as_secs();
        if c.worn || age >= 15 {
            if age >= 20 || !c.worn {
                give_back(c.thread, c.outfit);
                return false;
            }
            return true;
        }
        match c.asked.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return true,
            Some(Ok(true)) => {
                put_on(c.thread, c.ped, c.outfit);
                (c.worn, c.since) = (true, Instant::now());
                return true;
            }
            Some(Err(TryRecvError::Disconnected)) => c.thread = 0,
            Some(Ok(false)) | None => {}
        }
        let (tx, rx) = channel();
        let o = c.outfit;
        scriptthread::post(if c.thread != 0 { Want::Thread(c.thread) } else { Want::Script }, move |ctx| {
            let _ = tx.send(loaded(ctx, o).1);
        });
        c.asked = Some(rx);
        true
    });
}

impl Game {
    /// Whoever was made here is the world's now, once they are dressed.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call or the frame's update.
    pub(super) unsafe fn let_go(&self, ped: [u64; 2]) {
        let held = people().iter_mut().any(|p| match &mut p.step {
            Step::Made { ped: h, let_go, .. } if *h == ped => {
                *let_go = true;
                true
            }
            _ => false,
        });
        // SAFETY: forwarded; whoever is gone already needs no letting go.
        if !held && unsafe { self.entity_at(ped) }.is_some() {
            let mut gone = Out(ped);
            // SAFETY: forwarded; the reference is read and cleared through
            // the pointer while it lives.
            let _ = unsafe { self.native(PED_NOT_NEEDED, &[gone.0.as_mut_ptr() as u64]) };
        }
    }

    /// One of the model's outfits.
    ///
    /// # Safety
    /// On the title's thread.
    unsafe fn outfit_of(&self, model: u64, pick: usize) -> Option<u32> {
        // SAFETY: the title's own accessor, behind the guard, as the
        // trainer's own dressing step calls it.
        let table = unsafe { super::super::vehguard::guarded4(self.base + MODEL_OUTFITS_RVA as usize, model, 0, 0, 0) } as usize;
        if table == 0 {
            return None;
        }
        let n = mem::read_u32(table + 4)?.min(512) as usize;
        let rows = mem::read_u64(table + 8).filter(|r| *r != 0)? as usize;
        (n > 0).then(|| mem::read_u32(rows + pick % n * 0x20)).flatten().filter(|o| *o != 0)
    }

    /// # Safety
    /// On the title's thread, from the frame's update.
    pub(super) unsafe fn people_tick(&self, frame: u64) {
        changes_tick();
        // SAFETY: forwarded.
        unsafe { self.people_count() };
        let mut all = people();
        if all.is_empty() {
            return;
        }
        let now = Instant::now();
        let busy = |p: &Person| !matches!(p.step, Step::Waiting | Step::Made { .. });
        let mut room = LOADING.saturating_sub(all.iter().filter(|p| busy(p)).count());
        let bare = all.iter().filter(|p| matches!(p.step, Step::Made { .. }) && now.duration_since(p.since).as_secs() < 12).count();
        if bare >= UNDRESSED {
            room = 0;
        }
        let mut free = Vec::new();
        let mut lost = 0;
        all.retain_mut(|p| {
            // SAFETY: forwarded from this method's contract.
            let stays = unsafe { self.person_tick(p, &mut room, now, frame) };
            if !stays {
                if let Some(o) = p.outfit.take() {
                    give_back(p.thread, o);
                }
                match p.step {
                    Step::Made { ped, let_go: true, .. } => free.push(ped),
                    Step::Made { .. } => {}
                    _ => lost += usize::from(p.kind != RAIN && !p.cancel),
                }
            }
            stays
        });
        drop(all);
        if lost > 0 {
            batch(|b| b.lost += lost);
        }
        for ped in free {
            // SAFETY: as above; no longer held, so really let go.
            unsafe { self.let_go(ped) };
        }
    }

    /// Keeps the count, and tells of those who are coming.
    ///
    /// # Safety
    /// As [`Self::people_tick`].
    unsafe fn people_count(&self) {
        static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
        let now = Instant::now();
        {
            let mut looked = LOOKED.lock().unwrap_or_else(|e| e.into_inner());
            if looked.is_some_and(|t| now.duration_since(t).as_secs_f32() < 0.5) {
                return;
            }
            *looked = Some(now);
        }
        let mut here = HERE.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY (both): forwarded; the title checks each reference.
        here.retain(|p| unsafe { self.entity_at(*p) }.is_some());
        let dead = |p: &&[u64; 2]| unsafe { self.native(IS_PED_DEAD_OR_DYING, &[p[0], p[1], 1]) }.is_ok_and(|r| r[0] & 0xFF != 0);
        let alive = here.iter().filter(|p| !dead(p)).count();
        let coming = people().iter().filter(|p| p.kind != RAIN && !p.cancel && !matches!(p.step, Step::Made { .. })).count();
        COUNTS[0].store(alive, Ordering::Relaxed);
        COUNTS[1].store(coming, Ordering::Relaxed);
        let mut lock = BATCH.lock().unwrap_or_else(|e| e.into_inner());
        let Some(b) = &mut *lock else { return };
        let over = b.came + b.lost >= b.asked;
        if b.news || !over && now.duration_since(b.said).as_secs_f32() > 3.0 {
            crate::knobs::show_notice(b.text(alive));
            (b.news, b.said) = (false, now);
        }
        if over {
            *lock = None;
        }
    }

    /// Whether they are to be looked at again.
    ///
    /// # Safety
    /// As [`Self::people_tick`].
    unsafe fn person_tick(&self, p: &mut Person, room: &mut usize, now: Instant, frame: u64) -> bool {
        let age = now.duration_since(p.since).as_secs_f32();
        // An outfit that is asked for has to arrive to be given back.
        if p.cancel && matches!(p.step, Step::Waiting | Step::Loading(_)) {
            return false;
        }
        let make = |p: &mut Person| {
            if p.cancel {
                p.step = Step::Waiting;
                return;
            }
            Self::make_ped_at(p.model, p.i, p.place, frame, p.kind, false, p.exact, p.outfit.unwrap_or(BARE), p.id);
            (p.step, p.since) = (Step::Making, Instant::now());
        };
        match &mut p.step {
            Step::Waiting => {
                if *room == 0 {
                    if age > 90.0 {
                        log("people: one never got a turn");
                    }
                    return age <= 90.0;
                }
                *room -= 1;
                // SAFETY: forwarded.
                let Some(outfit) = (unsafe { self.outfit_of(p.model, TURN.fetch_add(1, Ordering::Relaxed)) }) else {
                    log(&format!("people: {:x} has no outfits", p.model));
                    make(p);
                    return true;
                };
                let (tx, rx) = channel();
                let model = p.model;
                scriptthread::post(Want::OwnsType(OUTFIT_TASK), move |ctx| {
                    let _ = tx.send(ask(ctx, model, outfit));
                });
                (p.step, p.since) = (Step::Asked(rx), now);
            }
            Step::Asked(rx) => match rx.try_recv() {
                Ok(Ok((holder, thread))) => (p.step, p.thread) = (Step::Task { holder, answer: None }, thread),
                Err(TryRecvError::Empty) if age < 10.0 => {}
                e => {
                    let why = if let Ok(Err(why)) = e { why } else { "no script answered".into() };
                    log(&format!("people: {:x} gets no outfit: {why}", p.model));
                    make(p);
                }
            },
            Step::Task { holder, answer } => {
                match answer.as_ref().map(Receiver::try_recv) {
                    Some(Ok(PollAnswer::Done(err, o))) => {
                        if err != 0 || o[0] as u32 == 0 {
                            log(&format!("people: the title refused {:x} an outfit ({err:#x})", p.model));
                            make(p);
                        } else {
                            p.outfit = Some([o[0], o[1] & 0xFFFF_FFFF]);
                            (p.step, p.since) = (Step::Loading(None), now);
                        }
                        return true;
                    }
                    Some(Err(TryRecvError::Empty)) if age < 15.0 => return true,
                    _ if age >= 15.0 => {
                        log(&format!("people: the outfit of {:x} never came", p.model));
                        make(p);
                        return true;
                    }
                    _ => {}
                }
                let (tx, rx) = channel();
                let holder = *holder;
                scriptthread::post(if p.thread != 0 { Want::Thread(p.thread) } else { Want::Any }, move |ctx| {
                    let _ = tx.send(done(ctx, holder).unwrap_or(PollAnswer::NotYet));
                });
                *answer = Some(rx);
            }
            Step::Loading(answer) => {
                match answer.as_ref().map(Receiver::try_recv) {
                    Some(Err(TryRecvError::Empty)) if age < 14.0 => return true,
                    // Everything, or after a while at least what was asked.
                    Some(Ok((levels, asked))) if levels == 0xF || asked && age > 2.5 || age >= 12.0 => {
                        log(&format!("people: {:x} has clothes after {age:.1} s, levels {levels:04b}, as asked {asked}, {:x?}", p.model, p.outfit));
                        make(p);
                        return true;
                    }
                    _ if age >= 14.0 => {
                        make(p);
                        return true;
                    }
                    _ => {}
                }
                let Some(o) = p.outfit else { return false };
                let (tx, rx) = channel();
                scriptthread::post(if p.thread != 0 { Want::Thread(p.thread) } else { Want::Script }, move |ctx| {
                    let _ = tx.send(loaded(ctx, o));
                });
                *answer = Some(rx);
            }
            Step::Making => return age < 25.0,
            Step::Made { ped, again, .. } => {
                if now.duration_since(p.looked).as_secs_f32() < 0.5 {
                    return true;
                }
                p.looked = now;
                // SAFETY: forwarded; the title checks the reference.
                let Some(entity) = (unsafe { self.entity_at(*ped) }) else { return false };
                let count = pieces(self.base, entity).unwrap_or(0);
                let far = mem::read_u64(self.base + LOCAL_PED_RVA)
                    .and_then(|me| self.entity_pos(me as usize))
                    .zip(self.entity_pos(entity))
                    .map_or(-1.0, |(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
                if count >= ENOUGH || age > 60.0 {
                    log(&format!("people: {:x} wears {count} pieces after {age:.1} s, {far:.0} m away, once more {again}", p.model));
                    return false;
                }
                if age > 8.0 && !*again {
                    *again = true;
                    log(&format!("people: {:x} wears {count} pieces after {age:.1} s, {far:.0} m away", p.model));
                    if let Some(o) = p.outfit {
                        put_on(p.thread, *ped, o);
                    }
                }
            }
        }
        true
    }
}

/// Asks for the outfit: a task of the script that runs here, held so that
/// the title does not sweep it away.
fn ask(ctx: &scriptthread::Ctx, model: u64, outfit: u32) -> Result<([u64; 4], u32), String> {
    let block = ctx.script_block().ok_or("no script here")?;
    let program = script_program(block).ok_or("the script did not answer")?;
    let token = task_token(program, OUTFIT_TASK).ok_or("the script knows no outfits")?;
    let task = ctx
        .native(OUTFIT_OF_MODEL, &[model, u64::from(outfit), 0, u64::from(token)])
        .ok_or("this build has no such request")?[0] as usize;
    if task == 0 || mem::read_u64(task).is_none() {
        return Err("it gave no task".into());
    }
    let mut holder = [0u64; 4];
    // SAFETY: the title's own hold at its fixed place, behind the guard, as
    // the trainer's other tasks use it; the holder outlives the call.
    let _ = unsafe {
        super::super::vehguard::guarded4(ctx.base() + TASK_PIN_RVA as usize, holder.as_mut_ptr() as u64, task as u64, 0, 0)
    };
    if holder[0] as u32 == 0 {
        return Err("the task could not be held".into());
    }
    Ok((holder, ctx.native(GET_ID_OF_THIS_THREAD, &[]).map_or(0, |r| r[0] as u32)))
}

/// The task's answer once it is done; the hold is let go with it.
fn done(ctx: &scriptthread::Ctx, holder: [u64; 4]) -> Option<PollAnswer> {
    let at = resolve_task(ctx.script_block()?, holder[0] as u32)?;
    let q = mem::read_vec(at, 0x40)?;
    if q[0x12] != 5 {
        return None;
    }
    let mut h = holder;
    // SAFETY: as in `ask`.
    let _ = unsafe { super::super::vehguard::guarded4(ctx.base() + TASK_UNPIN_RVA as usize, h.as_mut_ptr() as u64, 0, 0, 0) };
    let word = |at: usize| u64::from_le_bytes(q[at..at + 8].try_into().unwrap_or([0; 8]));
    Some(PollAnswer::Done(word(0x20), [word(0x28), word(0x30)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_tells_how_many() {
        let b = |asked, came, lost| Batch { name: "Cop".into(), asked, came, lost, said: Instant::now(), news: false };
        assert!(b(3, 0, 0).text(0).starts_with("3 x Cop on the way"));
        assert!(b(3, 2, 0).text(2).starts_with("2 of 3 x Cop here"));
        assert_eq!(b(3, 3, 0).text(3), "3 x Cop here. They can take a few seconds to show.");
        assert!(b(3, 3, 0).text(8).ends_with("8 people you spawned are alive."));
        assert!(b(3, 1, 2).text(1).contains("did not make the rest"));
        assert!(b(3, 0, 3).text(0).contains("could not make"));
        assert_eq!((many(1), many(4)), ("1 person".into(), "4 people".into()));
    }
}
