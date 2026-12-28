// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Whether the game's own HUD is on the picture now: not with the trainer's
//! option that hides it, not on the pause map or a menu, not in a cutscene.

use super::*;

/// The title's pause switches, as the port reads them, and its clock.
const PAUSES: [usize; 5] = [0x0984_8C01, 0x0ABB_E2E0, 0x0ABB_E2E1, 0x0744_6278, 0x0745_3ED0];
const CLOCK: usize = 0x0ABB_EF40;
/// No picture of a running game takes this long.
const STANDS: f32 = 0.4;

// The HUD's own list of what it shows, and the box that asks something.
// Which of them mean a menu, and how the list is read, is taken from VODKA's
// `mouselook.rs` (GPL-3.0-or-later, github.com/skuza-oss/vodka).
const HUD: usize = 0x0999_ABD8;
const HUD_KIND: usize = 0x04DF_8430;
const ASKS: usize = 0x09E2_4DF8;
/// The pause menu, a shop's list, the wheel of weapons or stations.
const SCREENS: [u32; 3] = [0x01C4_6AD2, 0x4CE0_2008, 0x2C79_0E9C];

/// Whether part `hash` of the HUD is on the picture. None: not readable.
fn part_shows(base: usize, list: usize, count: usize, hash: u32) -> Option<bool> {
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match mem::read_u32(list + mid * 16)?.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let part = mem::read_u64(list + mid * 16 + 8).filter(|p| mem::plausible_ptr(*p as usize))? as usize;
                let kind = mem::read_u64(part).filter(|p| mem::plausible_ptr(*p as usize))? as usize;
                if mem::read_u64(kind + 0x28)? != (base + HUD_KIND) as u64 {
                    return None;
                }
                let b = mem::read_vec(part + 0x34, 8)?;
                let there = b[6] == 2 && b[4] == 0 && b[5] == 0;
                return Some(there && (b[0] & 2 != 0 || b[0] & 1 == 0));
            }
        }
    }
    None
}

/// The player plays: no menu, shop, wheel, question or phone is up. When it
/// cannot be told, no.
pub fn plays() -> bool {
    let Some(base) = super::deck_aim::base() else { return false };
    if !PAUSES.iter().all(|p| mem::read_vec(base + p, 1).is_some_and(|b| b[0] == 0)) {
        return false;
    }
    #[cfg(windows)]
    if super::deck_plug::phone_out() {
        return false;
    }
    let read = || {
        let hud = mem::read_u64(base + HUD).filter(|p| mem::plausible_ptr(*p as usize))? as usize;
        let list = mem::read_u64(hud + 0x20).filter(|p| mem::plausible_ptr(*p as usize))? as usize;
        let count = usize::from(u16::from_le_bytes(mem::read_vec(hud + 0x28, 2)?.try_into().ok()?));
        let asks = mem::read_u64(base + ASKS).filter(|p| mem::plausible_ptr(*p as usize))? as usize;
        let clear = (1..=4096).contains(&count) && SCREENS.iter().all(|s| part_shows(base, list, count, *s) == Some(false));
        Some(clear && mem::read_u32(asks + 0x14)? == 0)
    };
    read().unwrap_or(false)
}

/// The same, looked at regularly: on the map the game's clock stands still.
pub fn plays_on() -> bool {
    static LAST: Mutex<Option<(u32, std::time::Instant)>> = Mutex::new(None);
    let Some(now) = super::deck_aim::base().and_then(|b| mem::read_u32(b + CLOCK)) else { return false };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let moves = match &*last {
        Some((was, since)) if *was == now => since.elapsed().as_secs_f32() < STANDS,
        _ => {
            *last = Some((now, std::time::Instant::now()));
            true
        }
    };
    moves && plays()
}

static CUTSCENE: AtomicBool = AtomicBool::new(false);

impl Game {
    /// # Safety
    /// On a script thread, once a frame.
    pub(super) unsafe fn hud_tick(&self, frame: u64) {
        if frame.is_multiple_of(10) {
            // SAFETY: forwarded from the caller; it takes no arguments.
            let on = unsafe { self.native(IS_CUTSCENE_PLAYING, &[]) }.is_ok_and(|r| r[0] & 0xFF != 0);
            CUTSCENE.store(on, Ordering::Relaxed);
        }
    }
}

pub fn hud_shows() -> bool {
    if HIDE_HUD.load(Ordering::Relaxed) || CUTSCENE.load(Ordering::Relaxed) {
        return false;
    }
    let Some(base) = super::deck_aim::base() else { return true };
    if PAUSES.iter().any(|p| mem::read_vec(base + p, 1).is_some_and(|b| b[0] == 1)) {
        return false;
    }
    static LAST: Mutex<Option<(u32, std::time::Instant)>> = Mutex::new(None);
    let Some(now) = mem::read_u32(base + CLOCK) else { return true };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match &*last {
        Some((was, since)) if *was == now => since.elapsed().as_secs_f32() < STANDS,
        _ => {
            *last = Some((now, std::time::Instant::now()));
            true
        }
    }
}
