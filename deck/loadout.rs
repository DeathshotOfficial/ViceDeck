// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The weapons the player carries, back on them after the game was loaded.
//!
//! The game keeps the player's own weapons, bought or from the menu, in
//! storage and takes the long ones off the body when it loads; anything picked
//! up counts as borrowed and is gone. So
//! what is carried is written down while the player plays freely, and handed
//! back once after each load. In between nothing is ever handed out: what the
//! player drops, sells or puts away is simply written down as gone, and in a
//! mission nothing is written or handed out at all.
//!
//! This file decides, `loadout_game.rs` reads the game and does it.

pub const WHO: [&str; 2] = ["Jason", "Lucia"];
/// More than anybody can carry: a damaged settings file ends here.
const MOST: usize = 16;

/// Seconds. How long the player must play undisturbed after a load before
/// anything is handed back, and at other times before anything is written.
const CALM_LOAD: f64 = 4.0;
const CALM: f64 = 1.5;
/// How long a change must last to be written down. One weapon less is a drop;
/// several at once can also be the game clearing up, so that takes longer.
const LASTS: f64 = 1.5;
const LASTS_MANY: f64 = 10.0;
/// How long the game gets to put a weapon on the body, and how often it is asked.
const ARRIVES: f64 = 4.0;
const TRIES: u32 = 2;
/// How long "not now" is taken for an answer.
const NOT_NOW: f64 = 12.0;
/// Rounds alone are not written more often than this.
const AMMO_EVERY: f64 = 60.0;

/// One weapon as it was carried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    pub weapon: u32,
    /// The player's own, waiting in storage; otherwise borrowed.
    pub owned: bool,
    /// Their own from the menu, not from the game: should the game not have
    /// kept it, it is given again instead of being taken for sold.
    pub given: bool,
    pub ammo: i32,
}

impl Kept {
    pub fn text(&self) -> String {
        let whose = match (self.owned, self.given) {
            (true, true) => "given",
            (true, false) => "own",
            _ => "borrowed",
        };
        format!("{:08X} {whose} {}", self.weapon, self.ammo)
    }

    pub fn read(s: &str) -> Option<Kept> {
        let mut words = s.split_whitespace();
        let weapon = u32::from_str_radix(words.next()?, 16).ok().filter(|w| *w != 0)?;
        let (owned, given) = match words.next()? {
            "own" => (true, false),
            "given" => (true, true),
            "borrowed" => (false, false),
            _ => return None,
        };
        let ammo = words.next()?.parse::<i32>().ok()?.clamp(0, 9999);
        Some(Kept { weapon, owned, given, ammo })
    }
}

/// A list as it stands in the settings file, without what makes no sense.
pub fn read_all(lines: Vec<String>) -> Vec<Kept> {
    let mut all: Vec<Kept> = Vec::new();
    for k in lines.iter().filter_map(|s| Kept::read(s)) {
        if all.len() < MOST && all.iter().all(|a| a.weapon != k.weapon) {
            all.push(k);
        }
    }
    all
}

pub fn name(weapon: u32) -> String {
    let known = crate::game::weapon_catalog().iter().find(|w| w.0 == weapon);
    known.map_or_else(|| format!("weapon {weapon:08X}"), |w| w.1.to_owned())
}

pub fn names(all: &[u32]) -> String {
    all.iter().map(|w| name(*w)).collect::<Vec<_>>().join(", ")
}

/// What one look at the game says.
#[derive(Clone, Debug, PartialEq)]
pub enum Sight {
    /// In a mission, a menu, a vehicle, a cutscene, another body.
    Busy { mission: bool },
    /// The player plays freely, on foot, as one of [`WHO`].
    Free { who: usize, has: Vec<Kept> },
}

/// What the game says when a weapon is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Asked,
    /// The places for this kind are taken.
    NoRoom,
    /// It was the player's own and is not any more: sold.
    NotTheirs,
    NotNow,
}

pub trait Hands {
    fn give(&mut self, w: &Kept) -> Answer;
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// To be written down for this one of [`WHO`].
    Remember(usize, Vec<Kept>),
    /// Handing back is over.
    Done { who: usize, back: Vec<u32>, lost: Vec<u32> },
}

struct Asked {
    what: Kept,
    at: f64,
    tries: u32,
}

#[derive(Default)]
struct Work {
    who: usize,
    /// The next one is last.
    todo: Vec<Kept>,
    asked: Option<Asked>,
    /// Since when the game says "not now".
    waits: Option<f64>,
    back: Vec<u32>,
    lost: Vec<u32>,
}

#[derive(Default)]
pub struct Keeper {
    /// What they carry is the player's own doing by now, not the load's.
    settled: [bool; 2],
    /// The world was away; whether that was in a mission.
    left: Option<bool>,
    mission: bool,
    calm: Option<(usize, f64)>,
    work: Option<Work>,
    /// A change not yet written down, and since when.
    seen: Option<(Vec<u32>, f64)>,
    wrote: [f64; 2],
    /// Those the game never put on the body: written down all the same, so
    /// that the next load tries them again.
    owed: [Vec<Kept>; 2],
    /// Those asked for since the load, while it has not been said yet that
    /// they are back: a menu opened in between must not swallow the message.
    came: [Vec<u32>; 2],
}

fn ids(all: &[Kept]) -> Vec<u32> {
    let mut v: Vec<u32> = all.iter().map(|k| k.weapon).collect();
    v.sort_unstable();
    v
}

impl Keeper {
    /// For a switch turned on in the middle: what is carried now counts.
    pub fn begun() -> Keeper {
        Keeper { settled: [true; 2], ..Keeper::default() }
    }

    /// One look, about twice a second. `away`: the world was gone since the
    /// last one. `memory` is what is written down.
    pub fn step(&mut self, now: f64, away: bool, sight: &Sight, memory: &[Vec<Kept>; 2], hands: &mut dyn Hands) -> Vec<News> {
        if away {
            self.left = Some(self.mission);
            self.rest();
            self.came = Default::default();
        }
        let (who, has) = match sight {
            Sight::Busy { mission } => {
                // Away and back in the same mission: it began again, and
                // what the story took stays taken.
                if *mission && self.left == Some(true) {
                    self.left = None;
                }
                self.mission = *mission;
                self.rest();
                return Vec::new();
            }
            Sight::Free { who, has } => ((*who).min(1), has),
        };
        let since = match self.calm {
            Some((w, t)) if w == who => t,
            _ => {
                self.rest();
                self.calm = Some((who, now));
                now
            }
        };
        let fresh = self.left.is_some() || !self.settled[who];
        if now - since < if fresh { CALM_LOAD } else { CALM } {
            return Vec::new();
        }
        self.mission = false;
        if self.left.take().is_some() {
            (self.settled, self.owed) = ([false; 2], Default::default());
        }
        let mut news = Vec::new();
        if !self.settled[who] {
            match self.hand_back(now, who, has, &memory[who], hands) {
                Some(done) => news.extend(done),
                None => return news,
            }
        }
        news.extend(self.write_down(now, who, has, &memory[who]));
        news
    }

    /// Nothing is under way: whatever was asked for is looked at anew.
    fn rest(&mut self) {
        if let Some(w) = self.work.take() {
            self.came[w.who] = w.back.into_iter().chain(w.asked.map(|a| a.what.weapon)).collect();
        }
        (self.calm, self.seen) = (None, None);
    }

    /// None: not done yet.
    fn hand_back(&mut self, now: f64, who: usize, has: &[Kept], memory: &[Kept], hands: &mut dyn Hands) -> Option<Option<News>> {
        let on = |w: u32| has.iter().any(|h| h.weapon == w);
        let came = &mut self.came[who];
        let work = self.work.get_or_insert_with(|| Work {
            who,
            todo: memory.iter().rev().filter(|k| !on(k.weapon)).copied().collect(),
            back: std::mem::take(came).into_iter().filter(|w| on(*w)).collect(),
            ..Work::default()
        });
        loop {
            if let Some(a) = &mut work.asked {
                if on(a.what.weapon) {
                    work.back.push(a.what.weapon);
                } else if now - a.at < ARRIVES {
                    return None;
                } else if a.tries < TRIES {
                    a.tries += 1;
                    a.at = now;
                    if hands.give(&a.what) == Answer::Asked {
                        return None;
                    }
                    self.owed[who].push(a.what);
                    work.lost.push(a.what.weapon);
                } else {
                    self.owed[who].push(a.what);
                    work.lost.push(a.what.weapon);
                }
                work.asked = None;
            }
            let Some(next) = work.todo.pop() else { break };
            if on(next.weapon) {
                continue;
            }
            match hands.give(&next) {
                Answer::Asked => {
                    work.waits = None;
                    work.asked = Some(Asked { what: next, at: now, tries: 1 });
                    return None;
                }
                Answer::NotNow if now - *work.waits.get_or_insert(now) < NOT_NOW => {
                    work.todo.push(next);
                    return None;
                }
                Answer::NotNow => {
                    self.owed[who].push(next);
                    work.lost.push(next.weapon);
                }
                Answer::NoRoom | Answer::NotTheirs => work.lost.push(next.weapon),
            }
        }
        let work = self.work.take()?;
        self.settled[who] = true;
        let said = !(work.back.is_empty() && work.lost.is_empty());
        Some(said.then_some(News::Done { who, back: work.back, lost: work.lost }))
    }

    fn write_down(&mut self, now: f64, who: usize, has: &[Kept], memory: &[Kept]) -> Option<News> {
        self.owed[who].retain(|o| has.iter().all(|h| h.weapon != o.weapon));
        let mut want = has.to_vec();
        want.extend(&self.owed[who]);
        want.truncate(MOST);
        let (now_has, had) = (ids(&want), ids(memory));
        let own = |all: &[Kept]| all.iter().filter(|k| k.owned).count();
        if now_has == had && own(&want) == own(memory) {
            self.seen = None;
            let same = want.iter().all(|k| memory.contains(k));
            if same || now - self.wrote[who] < AMMO_EVERY {
                return None;
            }
        } else {
            let fewer = had.iter().filter(|w| !now_has.contains(w)).count();
            let lasts = if fewer > 1 { LASTS_MANY } else { LASTS };
            match &self.seen {
                Some((what, since)) if *what == now_has => {
                    if now - since < lasts {
                        return None;
                    }
                }
                _ => {
                    self.seen = Some((now_has, now));
                    return None;
                }
            }
        }
        self.seen = None;
        self.wrote[who] = now;
        Some(News::Remember(who, want))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIFLE: Kept = Kept { weapon: 0x5DD5_E66D, owned: true, given: false, ammo: 120 };
    const PISTOL: Kept = Kept { weapon: 0x362C_337E, owned: true, given: false, ammo: 60 };
    const SNIPER: Kept = Kept { weapon: 0x3DB0_3763, owned: false, given: false, ammo: 20 };
    const LMG: Kept = Kept { weapon: 0xF2FB_85F4, owned: false, given: false, ammo: 200 };
    /// From the menu, for good.
    const RPG: Kept = Kept { weapon: 0x1FEF_3CBD, owned: true, given: true, ammo: 5 };

    /// A game: a body, storage, and what a load does to them.
    struct Game {
        now: f64,
        who: usize,
        body: [Vec<Kept>; 2],
        storage: Vec<u32>,
        room: usize,
        /// Seconds until a weapon asked for is on the body; none: never.
        slow: Option<f64>,
        coming: Vec<(f64, Kept)>,
        asked: Vec<u32>,
        busy: Option<bool>,
        not_now: bool,
        away: bool,
        memory: [Vec<Kept>; 2],
        keeper: Keeper,
        said: Vec<News>,
    }

    impl Hands for (&mut Vec<(f64, Kept)>, &mut Vec<u32>, &[u32], usize, Option<f64>, f64, bool) {
        fn give(&mut self, w: &Kept) -> Answer {
            if self.6 {
                return Answer::NotNow;
            }
            if w.owned && !w.given && !self.2.contains(&w.weapon) {
                return Answer::NotTheirs;
            }
            if self.3 == 0 {
                return Answer::NoRoom;
            }
            self.1.push(w.weapon);
            if let Some(s) = self.4 {
                self.0.push((self.5 + s, *w));
            }
            Answer::Asked
        }
    }

    impl Game {
        fn new() -> Game {
            Game {
                now: 0.0, who: 0, body: Default::default(), storage: vec![RIFLE.weapon, PISTOL.weapon], room: 4,
                slow: Some(0.6), coming: vec![], asked: vec![], busy: None, not_now: false, away: false,
                memory: Default::default(), keeper: Keeper::default(), said: vec![],
            }
        }

        fn run(&mut self, seconds: f64) {
            let end = self.now + seconds;
            while self.now < end {
                self.now += 0.5;
                let now = self.now;
                for (_, w) in self.coming.extract_if(.., |c| c.0 <= now) {
                    self.body[self.who].push(w);
                }
                let sight = match self.busy {
                    Some(mission) => Sight::Busy { mission },
                    None => Sight::Free { who: self.who, has: self.body[self.who].clone() },
                };
                let room = self.room.saturating_sub(self.body[self.who].len());
                let mut hands = (&mut self.coming, &mut self.asked, &self.storage[..], room, self.slow, now, self.not_now);
                let away = std::mem::take(&mut self.away);
                for n in self.keeper.step(now, away, &sight, &self.memory, &mut hands) {
                    if let News::Remember(who, what) = &n {
                        self.memory[*who] = what.clone();
                    }
                    self.said.push(n);
                }
            }
        }

        /// The game was closed and started again.
        fn restart(&mut self) {
            self.keeper = Keeper::default();
            self.load();
        }

        /// A save was loaded: only the pistol stays on the body.
        fn load(&mut self) {
            for b in &mut self.body {
                b.retain(|k| *k == PISTOL);
            }
            (self.coming.clear(), self.asked.clear(), self.said.clear());
        }

        fn has(&self) -> Vec<u32> {
            ids(&self.body[self.who])
        }
    }

    fn sorted(all: &[Kept]) -> Vec<u32> {
        ids(all)
    }

    #[test]
    fn all_of_it_is_back_after_a_restart_and_only_once() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        assert_eq!(g.memory[0].len(), 3);
        g.restart();
        g.run(60.0);
        assert_eq!(g.has(), sorted(&[PISTOL, RIFLE, SNIPER]));
        assert_eq!(g.asked, [RIFLE.weapon, SNIPER.weapon], "each asked for once, the pistol never");
        assert!(g.said.contains(&News::Done { who: 0, back: vec![RIFLE.weapon, SNIPER.weapon], lost: vec![] }));
        assert_eq!(g.memory[0].iter().find(|k| k.weapon == SNIPER.weapon), Some(&SNIPER), "its rounds too");
    }

    /// Seen in the player's log: the wheel was opened just before the last one
    /// was there, and nothing was ever said.
    #[test]
    fn a_menu_in_between_does_not_swallow_the_message() {
        // At every moment of it.
        for at in 0..16 {
            let mut g = Game::new();
            g.body[0] = vec![PISTOL, RIFLE, SNIPER];
            g.run(10.0);
            g.restart();
            g.run(4.0 + f64::from(at) * 0.5);
            g.busy = Some(false);
            g.run(3.0);
            g.busy = None;
            g.run(60.0);
            assert_eq!(g.has(), sorted(&[PISTOL, RIFLE, SNIPER]), "{at}");
            let done: Vec<_> = g.said.iter().filter(|n| matches!(n, News::Done { .. })).collect();
            assert_eq!(done, [&News::Done { who: 0, back: vec![RIFLE.weapon, SNIPER.weapon], lost: vec![] }], "said once, {at}");
        }
    }

    #[test]
    fn what_was_dropped_stays_dropped() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        g.body[0].retain(|k| *k != SNIPER);
        g.run(4.0);
        assert_eq!(g.asked, [] as [u32; 0], "nothing is handed out while playing");
        g.restart();
        g.run(60.0);
        assert_eq!(g.has(), sorted(&[PISTOL, RIFLE]));
        // All of them put down, one after another.
        g.body[0].clear();
        g.run(30.0);
        g.restart();
        g.run(60.0);
        assert_eq!(g.has(), [] as [u32; 0]);
    }

    #[test]
    fn what_was_sold_is_not_brought_back() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE];
        g.run(10.0);
        // Sold, and the game closed before that was written down.
        g.storage.retain(|w| *w != RIFLE.weapon);
        g.restart();
        g.run(60.0);
        assert_eq!((g.has(), g.asked.len()), (vec![PISTOL.weapon], 0));
        assert_eq!(sorted(&g.memory[0]), [PISTOL.weapon]);
    }

    #[test]
    fn one_from_the_menu_comes_back_even_if_the_game_did_not_keep_it() {
        for kept in [true, false] {
            let mut g = Game::new();
            g.body[0] = vec![PISTOL, RPG];
            if kept {
                g.storage.push(RPG.weapon);
            }
            g.run(10.0);
            assert_eq!(g.memory[0], [PISTOL, RPG]);
            g.restart();
            g.run(60.0);
            assert_eq!((g.has(), g.asked.len()), (sorted(&[PISTOL, RPG]), 1), "kept: {kept}");
            // Dropped or sold while playing it is gone like any other.
            g.body[0].retain(|k| *k != RPG);
            g.run(10.0);
            g.restart();
            g.run(60.0);
            assert_eq!(g.has(), [PISTOL.weapon]);
        }
    }

    #[test]
    fn a_mission_is_left_alone() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        // It takes everything and gives it back: nothing moves on our side.
        g.busy = Some(true);
        let kept = std::mem::take(&mut g.body[0]);
        g.run(600.0);
        assert_eq!((g.memory[0].len(), g.asked.len()), (3, 0));
        // The checkpoint is loaded again in the middle of it.
        g.away = true;
        g.run(60.0);
        // Over, and this time the story keeps the rifle.
        g.busy = None;
        g.body[0] = kept.into_iter().filter(|k| *k != RIFLE).collect();
        g.run(60.0);
        assert_eq!((g.has(), g.asked.len()), (sorted(&[PISTOL, SNIPER]), 0));
        assert_eq!(sorted(&g.memory[0]), sorted(&[PISTOL, SNIPER]));
    }

    #[test]
    fn a_save_loaded_while_playing_counts_as_a_load() {
        for mission in [false, true] {
            let mut g = Game::new();
            g.body[0] = vec![PISTOL, SNIPER];
            g.run(10.0);
            if mission {
                g.busy = Some(true);
                g.run(10.0);
            }
            g.load();
            (g.away, g.busy) = (true, None);
            g.run(30.0);
            assert_eq!(g.has(), sorted(&[PISTOL, SNIPER]), "out of a mission: {mission}");
        }
        // Started right into a mission: after it.
        let mut g = Game::new();
        g.memory[0] = vec![SNIPER];
        g.busy = Some(true);
        g.run(100.0);
        assert_eq!(g.asked.len(), 0);
        g.busy = None;
        g.run(10.0);
        assert_eq!(g.has(), [SNIPER.weapon]);
    }

    #[test]
    fn a_body_cleared_for_a_moment_is_not_believed() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        // Closing the game takes the world apart bit by bit.
        g.body[0].clear();
        g.run(5.0);
        assert_eq!(g.memory[0].len(), 3);
        g.restart();
        g.run(60.0);
        assert_eq!(g.has(), sorted(&[RIFLE, PISTOL, SNIPER]));
    }

    #[test]
    fn each_of_the_two_has_their_own() {
        let mut g = Game::new();
        g.body = [vec![PISTOL, SNIPER], vec![LMG]];
        g.run(10.0);
        g.who = 1;
        g.run(10.0);
        assert_eq!((sorted(&g.memory[0]), sorted(&g.memory[1])), (sorted(&[PISTOL, SNIPER]), vec![LMG.weapon]));
        g.restart();
        g.run(30.0);
        assert_eq!((g.has(), g.body[0].len()), (vec![LMG.weapon], 1));
        g.who = 0;
        g.run(30.0);
        assert_eq!(g.has(), sorted(&[PISTOL, SNIPER]));
    }

    #[test]
    fn nothing_is_thrown_out_for_it() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        g.restart();
        g.room = 1;
        g.run(60.0);
        assert_eq!((g.has(), g.asked.len()), (vec![PISTOL.weapon], 0));
        assert!(g.said.contains(&News::Done { who: 0, back: vec![], lost: vec![RIFLE.weapon, SNIPER.weapon] }));
    }

    #[test]
    fn one_that_never_arrives_is_tried_twice_and_again_next_time() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE];
        g.run(10.0);
        g.restart();
        g.slow = None;
        g.run(120.0);
        assert_eq!(g.asked.len(), 2);
        assert_eq!(sorted(&g.memory[0]), sorted(&[PISTOL, RIFLE]), "still written down");
        g.restart();
        g.slow = Some(0.6);
        g.run(60.0);
        assert_eq!(g.has(), sorted(&[PISTOL, RIFLE]));
        // Once there it is like any other: dropped is dropped.
        g.body[0].retain(|k| *k == PISTOL);
        g.run(10.0);
        assert_eq!(sorted(&g.memory[0]), [PISTOL.weapon]);
    }

    #[test]
    fn a_menu_in_between_and_a_game_that_saves_do_no_harm() {
        let mut g = Game::new();
        g.body[0] = vec![PISTOL, RIFLE, SNIPER];
        g.run(10.0);
        g.restart();
        g.not_now = true;
        g.run(8.0);
        assert_eq!(g.asked.len(), 0);
        g.not_now = false;
        g.run(1.0);
        // Asked for, and the map is opened while it is on its way.
        g.busy = Some(false);
        g.run(5.0);
        g.busy = None;
        g.run(60.0);
        assert_eq!(g.has(), sorted(&[PISTOL, RIFLE, SNIPER]));
        assert_eq!(g.asked, [RIFLE.weapon, SNIPER.weapon]);
    }

    #[test]
    fn switched_on_in_the_middle_it_only_writes() {
        let mut g = Game::new();
        g.memory[0] = vec![LMG];
        g.keeper = Keeper::begun();
        g.body[0] = vec![PISTOL];
        g.run(20.0);
        assert_eq!((g.asked.len(), sorted(&g.memory[0])), (0, vec![PISTOL.weapon]));
    }

    #[test]
    fn rounds_are_written_now_and_then() {
        let mut g = Game::new();
        g.body[0] = vec![RIFLE];
        g.run(10.0);
        let before = g.said.len();
        for n in 0..200 {
            g.body[0][0].ammo = 119 - n % 100;
            g.run(0.5);
        }
        assert!((1..=2).contains(&(g.said.len() - before)), "{}", g.said.len() - before);
    }

    #[test]
    fn the_settings_file_may_hold_anything() {
        for k in [RIFLE, SNIPER, RPG] {
            assert_eq!(Kept::read(&k.text()), Some(k));
        }
        let lines = ["", "5DD5E66D", "5DD5E66D own x", "zz own 1", "00000000 own 1", "5DD5E66D own 999999", "5DD5E66D borrowed 3", "3DB03763 mine 1"];
        assert_eq!(read_all(lines.map(String::from).to_vec()), [Kept { ammo: 9999, ..RIFLE }]);
        let many = (1..100u32).map(|n| format!("{n:08X} own 1")).collect();
        assert_eq!(read_all(many).len(), MOST);
        assert_eq!(name(RIFLE.weapon), "Kozlov KZ-59");
    }
}
