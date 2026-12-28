// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Buying and selling a car: what it costs now, and the way from "Pay" to its
//! keys and back. The money goes out of the player's bank account in the game
//! and into it. Nothing is paid before the save has been copied, and no car
//! changes hands before the game has booked the money.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use super::{garage, store};

pub const LEVELS: [&str; 3] = ["Free", "A tenth", "Realistic"];

/// What `model` costs now; 0 when it is free.
pub fn price(model: &str) -> i64 {
    let full = super::prices::listed(model).unwrap_or(40_000);
    match store::get().prices {
        0 => 0,
        1 => (full / 10).max(1),
        _ => full,
    }
}

/// What the player gets for a car: three fifths of its price, in tens.
pub fn worth(model: &str) -> i64 {
    let p = price(model);
    if p == 0 { 0 } else { (p * 6 / 100 * 10).max(1) }
}

/// "$38,000".
pub fn money(v: i64) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if v < 0 { "-" } else { "" })
}

/// What the bank held when last looked at; below zero before that.
static BALANCE: AtomicI64 = AtomicI64::new(-1);

pub fn balance() -> Option<i64> {
    Some(BALANCE.load(Ordering::Relaxed)).filter(|b| *b >= 0)
}

pub fn told(balance: i64) {
    // The room of before says nothing about another balance.
    if BALANCE.swap(balance, Ordering::Relaxed) != balance {
        ROOM.store(-1, Ordering::Relaxed);
    }
}

/// How much more the account takes: it has a limit that grows with the story.
static ROOM: AtomicI64 = AtomicI64::new(-1);

pub fn room() -> Option<i64> {
    Some(ROOM.load(Ordering::Relaxed)).filter(|b| *b >= 0)
}

pub fn told_room(room: i64) {
    ROOM.store(room, Ordering::Relaxed);
}

/// How far a purchase has come, for the phone.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    Saving,
    Paying(i64),
    /// What is left in the bank.
    Paid(i64),
    Selling(i64),
    /// What is in the bank now.
    Sold(i64),
    Failed(String),
}

#[derive(Debug)]
enum Step {
    Asked,
    Saving(Receiver<Result<(), String>>),
    /// The bank has the order: its balance before, and when last looked.
    Filed { before: i64, last: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Buy { bring: bool },
    Sell,
}

#[derive(Debug)]
struct Deal {
    model: String,
    price: i64,
    way: Way,
    step: Step,
    since: Instant,
}

static DEAL: Mutex<Option<Deal>> = Mutex::new(None);
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);

pub fn status() -> Status {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn say(s: Status) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

pub fn busy() -> bool {
    DEAL.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Asks for `model`: paid for first, then put into the garage and, with
/// `bring`, driven over.
pub fn buy(model: &str, bring: bool) -> Result<String, String> {
    let mut deal = DEAL.lock().unwrap_or_else(|e| e.into_inner());
    if deal.is_some() {
        return Err("One moment, the last purchase is not through yet.".into());
    }
    if store::get().cars.len() >= garage::SLOTS {
        return Err(format!("Your garage is full ({}). Sell one first.", garage::SLOTS));
    }
    let price = price(model);
    if let Some(have) = balance().filter(|b| *b <= price) {
        return Err(short(have, price));
    }
    *deal = Some(Deal { model: model.to_owned(), price, way: Way::Buy { bring }, step: Step::Asked, since: Instant::now() });
    say(Status::Checking);
    Ok(format!("Paying {} from your bank.", money(price)))
}

/// Sells `model` out of the garage: the money first, then it goes.
pub fn sell(model: &str) -> Result<String, String> {
    // Asked before the deal is held: the valet's side asks the other way.
    let coming = crate::game::car_coming(model);
    let mut deal = DEAL.lock().unwrap_or_else(|e| e.into_inner());
    if deal.is_some() {
        return Err("One moment, the last deal is not through yet.".into());
    }
    if !garage::owned(model) {
        return Err("It is not in your garage.".into());
    }
    if coming {
        return Err("It is on its way to you. Sell it once it is there.".into());
    }
    let price = worth(model);
    if price == 0 {
        return garage::remove_model(model);
    }
    if let Some(room) = room().filter(|r| *r < price) {
        return Err(full(room, price));
    }
    *deal = Some(Deal { model: model.to_owned(), price, way: Way::Sell, step: Step::Asked, since: Instant::now() });
    say(Status::Checking);
    Ok(format!("Selling it for {}.", money(price)))
}

/// It is being sold right now: nobody brings it any more.
pub fn selling(model: &str) -> bool {
    DEAL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|d| d.way == Way::Sell && d.model == model)
}

/// Why it cannot be sold just now.
pub fn full(room: i64, price: i64) -> String {
    match room {
        0 => format!("Your bank is full, there is no room for {}. The car stays yours.", money(price)),
        _ => format!("Your bank only has room for {}, not for {}. The car stays yours.", money(room), money(price)),
    }
}

pub fn short(have: i64, price: i64) -> String {
    format!("It costs {}, and you have {} in the bank.", money(price), money(have))
}

/// The bank, as a purchase sees it.
pub trait Bank {
    /// None: it cannot be asked just now.
    fn balance(&mut self) -> Option<i64>;
    /// Orders `amount` out of the account, all of it or nothing. Err: nothing
    /// was ordered, and why.
    fn take(&mut self, amount: i64) -> Result<(), String>;
    /// How much more it holds. None: it cannot be asked just now.
    fn room(&mut self) -> Option<i64>;
    /// Orders `amount` into the account. Err: nothing was ordered, and why.
    fn give(&mut self, amount: i64) -> Result<(), String>;
}

/// What came of a purchase.
#[derive(Debug, PartialEq)]
pub enum End {
    Bought { model: String, bring: bool, left: i64 },
    Sold { model: String, got: i64, left: i64 },
    Nothing(String),
}

/// One look at the purchase that is going on, a few times a second.
pub fn tick(bank: &mut dyn Bank) -> Option<End> {
    let mut lock = DEAL.lock().unwrap_or_else(|e| e.into_inner());
    let deal = lock.as_mut()?;
    let end = step(deal, bank, Instant::now(), copy_once)?;
    *lock = None;
    say(match &end {
        End::Bought { left, .. } => Status::Paid(*left),
        End::Sold { left, .. } => Status::Sold(*left),
        End::Nothing(why) => Status::Failed(why.clone()),
    });
    Some(end)
}

const STALE: f32 = 25.0;

fn step(d: &mut Deal, bank: &mut dyn Bank, now: Instant, copy: fn() -> Receiver<Result<(), String>>) -> Option<End> {
    let age = now.saturating_duration_since(d.since).as_secs_f32();
    let nothing = |why: &str| Some(End::Nothing(why.to_owned()));
    // Asked for before a loading screen or a long pause: nobody expects to
    // pay when that is over.
    if age > STALE && !matches!(d.step, Step::Filed { .. }) {
        return nothing("That took too long. Nothing was paid.");
    }
    if d.way == Way::Sell {
        return step_sell(d, bank, now, age, copy);
    }
    let Way::Buy { bring } = d.way else { return None };
    match &mut d.step {
        Step::Asked => {
            let Some(have) = bank.balance() else {
                return if age > 6.0 { nothing("The bank does not answer right now. Nothing was paid.") } else { None };
            };
            // One dollar stays: an account is never emptied.
            if have <= d.price {
                return Some(End::Nothing(short(have, d.price)));
            }
            say(Status::Saving);
            (d.step, d.since) = (Step::Saving(copy()), now);
        }
        Step::Saving(rx) => match rx.try_recv() {
            Err(TryRecvError::Empty) if age < 20.0 => {}
            Ok(Ok(())) => {
                let Some(before) = bank.balance() else { return nothing("The bank does not answer right now. Nothing was paid.") };
                if before <= d.price {
                    return Some(End::Nothing(short(before, d.price)));
                }
                if let Err(why) = bank.take(d.price) {
                    return Some(End::Nothing(format!("{why} Nothing was paid.")));
                }
                say(Status::Paying(d.price));
                (d.step, d.since) = (Step::Filed { before, last: before }, now);
            }
            Ok(Err(why)) => return Some(End::Nothing(format!("Your save could not be copied, so nothing was paid: {why}."))),
            Err(_) => return nothing("Your save could not be copied, so nothing was paid."),
        },
        Step::Filed { before, last } => {
            if let Some(b) = bank.balance() {
                // Other money may come in at the same moment: a drop at once
                // is as good as the sum.
                if b <= *before - d.price || *last - b > d.price / 2 {
                    return Some(End::Bought { model: d.model.clone(), bring, left: b });
                }
                *last = b;
            }
            if age > 45.0 {
                return nothing("The bank did not book it, so you did not get the car. Your money should still be there.");
            }
        }
    }
    None
}

/// The same the other way round.
fn step_sell(d: &mut Deal, bank: &mut dyn Bank, now: Instant, age: f32, copy: fn() -> Receiver<Result<(), String>>) -> Option<End> {
    const SILENT: &str = "The bank does not answer right now. The car stays yours.";
    let nothing = |why: &str| Some(End::Nothing(why.to_owned()));
    match &mut d.step {
        Step::Asked => {
            let (Some(_), Some(room)) = (bank.balance(), bank.room()) else {
                return if age > 6.0 { nothing(SILENT) } else { None };
            };
            if room < d.price {
                return Some(End::Nothing(full(room, d.price)));
            }
            say(Status::Saving);
            (d.step, d.since) = (Step::Saving(copy()), now);
        }
        Step::Saving(rx) => match rx.try_recv() {
            Err(TryRecvError::Empty) if age < 20.0 => {}
            Ok(Ok(())) => {
                let (Some(before), Some(room)) = (bank.balance(), bank.room()) else { return nothing(SILENT) };
                if room < d.price {
                    return Some(End::Nothing(full(room, d.price)));
                }
                if let Err(why) = bank.give(d.price) {
                    return Some(End::Nothing(format!("{why} The car stays yours.")));
                }
                say(Status::Selling(d.price));
                (d.step, d.since) = (Step::Filed { before, last: before }, now);
            }
            Ok(Err(why)) => return Some(End::Nothing(format!("Your save could not be copied, so nothing was sold: {why}."))),
            Err(_) => return nothing("Your save could not be copied, so nothing was sold."),
        },
        Step::Filed { before, last } => {
            if let Some(b) = bank.balance() {
                if b >= *before + d.price || b - *last > d.price / 2 {
                    return Some(End::Sold { model: d.model.clone(), got: d.price, left: b });
                }
                *last = b;
            }
            if age > 45.0 {
                return nothing("The bank did not book it, so the car stays yours.");
            }
        }
    }
    None
}

// ---- The copy of the save. ----

/// Copies are kept until there are this many.
const COPIES: usize = 5;
const MOST: u64 = 300 << 20;

/// A copy for this session, made beside the game; done at once later on.
pub fn copy_once() -> Receiver<Result<(), String>> {
    static DONE: Mutex<bool> = Mutex::new(false);
    let (tx, rx) = channel();
    if *DONE.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = tx.send(Ok(()));
        return rx;
    }
    let work = move || {
        let done = saves().ok_or_else(|| "it was not found".to_owned()).and_then(|from| copy(&from, &crate::settings::dir().join("save copies"), &when()));
        match &done {
            Ok(to) => {
                crate::app::diag(&format!("shop: the save is copied to {}", to.display()));
                *DONE.lock().unwrap_or_else(|e| e.into_inner()) = true;
            }
            Err(why) => crate::app::diag(&format!("shop: the save is not copied: {why}")),
        }
        let _ = tx.send(done.map(|_| ()));
    };
    let _ = std::thread::Builder::new().name("ViceDeck-copy".into()).spawn(work);
    rx
}

/// Where the port keeps the game's saves.
fn saves() -> Option<PathBuf> {
    if super::runtime::current() != super::runtime::Port::Legacy {
        let data = super::runtime::data_dir()?;
        return [data.join("7952987A/saves"), data.join("data/7952987A/saves")]
            .into_iter().find(|p| p.is_dir());
    }
    let own = std::env::var_os("LARP_DATA_DIR").filter(|p| !p.is_empty()).map(PathBuf::from);
    let usual = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("larp"));
    [own, usual].into_iter().flatten().flat_map(|d| [d.join("data"), d]).find_map(|d| {
        std::fs::read_dir(d).ok()?.flatten().map(|e| e.path().join("saves")).find(|p| p.is_dir())
    })
}

/// A name that sorts by time.
fn when() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, day) = ((secs / 86_400) as i64, secs % 86_400);
    // Days to a date, by the civil calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}.{:02}.{:02} UTC", day / 3600, day / 60 % 60, day % 60)
}

fn files(dir: &Path, out: &mut Vec<(PathBuf, u64)>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            files(&e.path(), out)?;
        } else if kind.is_file() {
            out.push((e.path(), e.metadata()?.len()));
        }
    }
    Ok(())
}

/// `from` as a whole into a new folder under `to`; the oldest copies go.
fn copy(from: &Path, to: &Path, name: &str) -> Result<PathBuf, String> {
    let words = |e: std::io::Error| e.to_string();
    let mut all = Vec::new();
    files(from, &mut all).map_err(words)?;
    if all.is_empty() {
        return Err("it is empty".into());
    }
    if all.iter().map(|f| f.1).sum::<u64>() > MOST {
        return Err("it is larger than a save should be".into());
    }
    let new = to.join(name);
    for (file, len) in &all {
        let there = new.join(file.strip_prefix(from).map_err(|e| e.to_string())?);
        std::fs::create_dir_all(there.parent().unwrap_or(&new)).map_err(words)?;
        if std::fs::copy(file, &there).map_err(words)? < *len {
            return Err("a file came out shorter".into());
        }
    }
    // Only folders that are named the way this names them.
    let ours = |n: &str| n.len() == name.len() && n.ends_with(" UTC") && n.as_bytes().first().is_some_and(u8::is_ascii_digit);
    let mut old: Vec<_> = std::fs::read_dir(to).map_err(words)?.flatten().filter(|e| e.file_name().to_str().is_some_and(ours)).map(|e| e.path()).collect();
    old.sort();
    for p in old.iter().rev().skip(COPIES) {
        let _ = std::fs::remove_dir_all(p);
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Fake {
        have: Option<i64>,
        /// Booked at the next look, as the game does it.
        due: i64,
        takes: usize,
        no: bool,
        /// The most it holds.
        limit: i64,
    }
    impl Bank for Fake {
        fn balance(&mut self) -> Option<i64> {
            self.have
        }
        fn take(&mut self, amount: i64) -> Result<(), String> {
            self.takes += 1;
            if self.no {
                return Err("The bank refused.".into());
            }
            self.due = amount;
            Ok(())
        }
        fn room(&mut self) -> Option<i64> {
            self.have.map(|h| (self.limit - h).max(0))
        }
        fn give(&mut self, amount: i64) -> Result<(), String> {
            self.takes += 1;
            if self.no {
                return Err("The bank refused.".into());
            }
            self.due = -amount;
            Ok(())
        }
    }
    impl Fake {
        fn new(have: i64) -> Fake {
            Fake { have: Some(have), due: 0, takes: 0, no: false, limit: 1_000_000 }
        }
        fn book(&mut self) {
            self.have = self.have.map(|h| h - self.due);
            self.due = 0;
        }
    }

    fn copied() -> Receiver<Result<(), String>> {
        let (tx, rx) = channel();
        tx.send(Ok(())).unwrap();
        rx
    }
    fn not_copied() -> Receiver<Result<(), String>> {
        let (tx, rx) = channel();
        tx.send(Err("the disk is full".into())).unwrap();
        rx
    }
    fn deal(price: i64) -> Deal {
        Deal { model: "primo".into(), price, way: Way::Buy { bring: true }, step: Step::Asked, since: Instant::now() }
    }
    fn at(s: f32) -> Instant {
        Instant::now() + Duration::from_secs_f32(s)
    }

    #[test]
    fn the_car_is_only_handed_over_once_the_bank_has_booked_it() {
        let (mut b, mut d) = (Fake::new(50_000), deal(16_500));
        assert_eq!(step(&mut d, &mut b, at(0.0), copied), None);
        assert_eq!(b.takes, 0, "first the copy");
        assert_eq!(step(&mut d, &mut b, at(0.3), copied), None);
        assert_eq!(b.takes, 1);
        assert_eq!(step(&mut d, &mut b, at(0.6), copied), None, "not booked yet");
        b.book();
        assert_eq!(step(&mut d, &mut b, at(0.9), copied), Some(End::Bought { model: "primo".into(), bring: true, left: 33_500 }));
        assert_eq!(b.takes, 1, "never twice");
    }

    #[test]
    fn money_that_comes_in_meanwhile_does_not_hide_the_payment() {
        let (mut b, mut d) = (Fake::new(50_000), deal(10_000));
        step(&mut d, &mut b, at(0.0), copied);
        step(&mut d, &mut b, at(0.3), copied);
        b.have = Some(53_000);
        assert_eq!(step(&mut d, &mut b, at(0.6), copied), None);
        b.book();
        assert!(matches!(step(&mut d, &mut b, at(0.9), copied), Some(End::Bought { left: 43_000, .. })));
    }

    #[test]
    fn nothing_is_taken_when_anything_is_wrong() {
        let run = |b: &mut Fake, price, copy: fn() -> Receiver<Result<(), String>>| {
            let mut d = deal(price);
            (0..200).find_map(|i| step(&mut d, b, at(i as f32 * 0.5), copy))
        };
        let why = |e: Option<End>| if let Some(End::Nothing(w)) = e { w } else { panic!("{e:?}") };
        // Too little, or just as much: an account is never emptied.
        for have in [0, 9_999, 10_000] {
            let mut b = Fake::new(have);
            assert!(why(run(&mut b, 10_000, copied)).contains("in the bank"));
            assert_eq!(b.takes, 0);
        }
        let mut b = Fake::new(50_000);
        assert!(why(run(&mut b, 10_000, not_copied)).contains("disk is full"));
        assert_eq!(b.takes, 0, "no copy, no payment");
        let mut b = Fake { have: None, ..Fake::new(0) };
        assert!(why(run(&mut b, 10_000, copied)).contains("does not answer"));
        assert_eq!(b.takes, 0);
        let mut b = Fake { no: true, ..Fake::new(50_000) };
        assert!(why(run(&mut b, 10_000, copied)).starts_with("The bank refused. Nothing"));
        // Ordered and never booked: no car, and it is not ordered again.
        let mut b = Fake::new(50_000);
        assert!(why(run(&mut b, 10_000, copied)).contains("did not book"));
        assert_eq!(b.takes, 1);
    }

    #[test]
    fn a_purchase_is_not_picked_up_again_after_a_long_break() {
        let (mut b, mut d) = (Fake::new(50_000), deal(10_000));
        assert!(matches!(step(&mut d, &mut b, at(90.0), copied), Some(End::Nothing(_))));
        let mut d = deal(10_000);
        assert_eq!(step(&mut d, &mut b, at(0.0), copied), None);
        assert!(matches!(step(&mut d, &mut b, at(90.0), copied), Some(End::Nothing(_))));
        assert_eq!(b.takes, 0);
        // But what was paid is still handed over.
        let mut d = deal(10_000);
        step(&mut d, &mut b, at(0.0), copied);
        step(&mut d, &mut b, at(0.3), copied);
        b.book();
        assert!(matches!(step(&mut d, &mut b, at(90.0), copied), Some(End::Bought { .. })));
    }

    #[test]
    fn a_car_is_only_gone_once_its_money_is_there() {
        let sale = |price| Deal { way: Way::Sell, ..deal(price) };
        let (mut b, mut d) = (Fake { limit: 15_000, ..Fake::new(5_100) }, sale(9_900));
        assert_eq!(step(&mut d, &mut b, at(0.0), copied), None);
        assert_eq!(b.takes, 0, "first the copy");
        assert_eq!(step(&mut d, &mut b, at(0.3), copied), None);
        assert_eq!((b.takes, step(&mut d, &mut b, at(0.6), copied)), (1, None), "not booked yet");
        b.book();
        assert_eq!(step(&mut d, &mut b, at(0.9), copied), Some(End::Sold { model: "primo".into(), got: 9_900, left: 15_000 }));
        assert_eq!(b.takes, 1);
        // Whatever goes wrong, the car stays.
        let run = |b: &mut Fake, copy: fn() -> Receiver<Result<(), String>>| {
            let mut d = sale(9_900);
            match (0..200).find_map(|i| step(&mut d, b, at(i as f32 * 0.5), copy)) {
                Some(End::Nothing(why)) => why,
                e => panic!("{e:?}"),
            }
        };
        let mut b = Fake { limit: 15_000, ..Fake::new(5_101) };
        assert!(run(&mut b, copied).contains("room for $9,899"));
        let mut c = Fake { limit: 15_000, ..Fake::new(15_000) };
        assert!(run(&mut c, copied).contains("is full"));
        assert_eq!((b.takes, c.takes), (0, 0));
        let mut b = Fake::new(0);
        assert!(run(&mut b, not_copied).contains("disk is full"));
        assert_eq!(b.takes, 0);
        assert!(run(&mut Fake { no: true, ..Fake::new(0) }, copied).contains("stays yours"));
        assert!(run(&mut Fake::new(0), copied).contains("did not book"));
        assert!(run(&mut Fake { have: None, ..Fake::new(0) }, copied).contains("does not answer"));
        // Three fifths, in whole tens; and never more than it cost.
        assert_eq!((worth("primo"), worth("bmx")), (9_900, 220));
    }

    #[test]
    fn money_reads_as_money() {
        for (v, s) in [(0, "$0"), (900, "$900"), (1_800, "$1,800"), (38_000, "$38,000"), (2_400_000, "$2,400,000"), (-5_000, "-$5,000")] {
            assert_eq!(money(v), s);
        }
    }

    #[test]
    fn a_save_is_copied_whole_and_only_the_oldest_copies_go() {
        let dir = std::env::temp_dir().join(format!("vicedeck-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (from, to) = (dir.join("saves"), dir.join("copies"));
        assert!(copy(&from, &to, "x").is_err(), "nothing there");
        std::fs::create_dir_all(from.join("a/b")).unwrap();
        std::fs::write(from.join("a/b/0"), [7u8; 5000]).unwrap();
        std::fs::write(from.join("a/manifest"), b"m").unwrap();
        std::fs::create_dir_all(to.join("my own folder")).unwrap();
        for i in 0..8 {
            let new = copy(&from, &to, &format!("2026-12-23 10.00.0{i} UTC")).unwrap();
            assert_eq!(std::fs::read(new.join("a/b/0")).unwrap(), [7u8; 5000]);
            assert!(new.join("a/manifest").is_file());
        }
        let mut left: Vec<_> = std::fs::read_dir(&to).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left.len(), COPIES + 1);
        assert_eq!(left[0], "2026-12-23 10.00.03 UTC");
        assert!(left.contains(&"my own folder".to_owned()));
        assert_eq!(std::fs::read_dir(from.join("a")).unwrap().count(), 2, "the save itself is only read");
        std::fs::remove_dir_all(&dir).unwrap();
        let n = when();
        assert!(n.len() == 23 && n.starts_with("20") && n.ends_with(" UTC"), "{n}");
    }
}
