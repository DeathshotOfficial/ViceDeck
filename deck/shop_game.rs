// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The game's side of buying and selling a car: the bank account, asked,
//! charged and paid into on a title script's thread. A child module of the trainer's `actions`.

use super::*;
use crate::deck::shop::{self, Bank, End};
use std::time::Instant;

const SAVING_NOW: u64 = 0xF5B0_5E48_C919_637E; // _IS_SAVE_IN_PROGRESS
#[cfg(test)]
pub(super) const USED: [u64; 1] = [SAVING_NOW];

/// The balance is wanted: Plug or the garage is looked at.
static LOOKED_AT: AtomicBool = AtomicBool::new(false);

pub fn want_balance() {
    LOOKED_AT.store(true, Ordering::Relaxed);
}

/// How much more the account takes is wanted: a car may be sold.
static ROOM_WANTED: AtomicBool = AtomicBool::new(false);

pub fn want_room() {
    ROOM_WANTED.store(true, Ordering::Relaxed);
    want_balance();
}

struct Account<'a> {
    game: &'a Game,
    wallet: Wallet,
}

impl Bank for Account<'_> {
    fn balance(&mut self) -> Option<i64> {
        // SAFETY: made in `shop_tick` only, on a script thread; the title's
        // getter takes nothing.
        let now = unsafe { self.wallet.player_entity().ok().map(|_| self.wallet.bank_balance()) };
        now.filter(|b| (0..=super::super::wallet::BANK_CAP).contains(b)).inspect(|b| shop::told(*b))
    }

    fn take(&mut self, amount: i64) -> Result<(), String> {
        // SAFETY: as above.
        unsafe {
            if self.game.native(SAVING_NOW, &[]).is_ok_and(|r| r[0] & 0xFF != 0) {
                return Err("The game is saving right now, try again in a moment.".into());
            }
            let entity = self.wallet.player_entity().map_err(|_| "Your account was not found.")?;
            let done = self.wallet.withdraw(entity, amount);
            log(&format!("shop: {amount} asked of the bank: {done:?}"));
            done
        }
    }

    fn room(&mut self) -> Option<i64> {
        // SAFETY: as above.
        unsafe { self.wallet.player_entity().ok().and_then(|e| self.wallet.room(e)) }.inspect(|r| shop::told_room(*r))
    }

    fn give(&mut self, amount: i64) -> Result<(), String> {
        use super::super::wallet::Deposit;
        // SAFETY: as above.
        unsafe {
            if self.game.native(SAVING_NOW, &[]).is_ok_and(|r| r[0] & 0xFF != 0) {
                return Err("The game is saving right now, try again in a moment.".into());
            }
            let entity = self.wallet.player_entity().map_err(|_| "Your account was not found.")?;
            match self.wallet.deposit(entity, amount)? {
                Deposit::Taken(n) => {
                    log(&format!("shop: {amount} given to the bank, it takes {n}"));
                    Ok(())
                }
                Deposit::Full => Err("Your bank is full.".into()),
                Deposit::NotReady | Deposit::Refused => Err("The bank took no money just now.".into()),
            }
        }
    }
}

impl Game {
    /// # Safety
    /// From a job posted to a script thread.
    pub(super) unsafe fn shop_tick(&self) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        let busy = shop::busy();
        let wait = if busy { 0.25 } else { 1.5 };
        {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_some_and(|t| t.elapsed().as_secs_f32() < wait) || !busy && !LOOKED_AT.swap(false, Ordering::Relaxed) {
                return;
            }
            *last = Some(Instant::now());
        }
        // Every title function is checked by its first bytes in there.
        let Ok(wallet) = Wallet::checked(self.base, self.size as u32) else { return };
        let mut account = Account { game: self, wallet };
        if !busy {
            let known = account.balance().is_some();
            if ROOM_WANTED.swap(false, Ordering::Relaxed) && known {
                let _ = account.room();
            }
            return;
        }
        let Some(end) = shop::tick(&mut account) else { return };
        log(&format!("shop: {end:?}"));
        match end {
            End::Bought { model, bring, left } => {
                let name = crate::deck::garage::find(&model).map_or(model.as_str(), |v| v.name);
                // There was room when it was asked for.
                let put = crate::deck::garage::add(&model);
                crate::knobs::show_notice(match put {
                    Ok(_) => format!("{name} is yours. {} left in the bank.", shop::money(left)),
                    Err(why) => format!("{name} is paid for, but: {why}"),
                });
                if bring {
                    crate::deck::garage::say(crate::deck::garage::Progress::Asked);
                    deck_garage::ask();
                }
            }
            End::Sold { model, got, left } => {
                let name = crate::deck::garage::find(&model).map_or(model.as_str(), |v| v.name);
                let _ = crate::deck::garage::remove_model(&model);
                // SAFETY: forwarded; on a script thread.
                unsafe { self.garage_sold(&model) };
                crate::knobs::show_notice(format!("{name} sold for {}. {} in the bank.", shop::money(got), shop::money(left)));
            }
            End::Nothing(why) => crate::knobs::show_notice(why),
        }
    }
}
