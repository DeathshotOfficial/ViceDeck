// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Which button of the controller does what at this moment, from the game's
//! own table: it follows the layout picked in the game's settings and changes
//! with what the player does. Read the way VODKA's `native_actions.rs` finds
//! it (GPL-3.0-or-later, github.com/skuza-oss/vodka), through checked reads.

use super::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CONTROLS: usize = 0x0AB7_7BD4;
const CONTROL: usize = 0x160;
const SOURCES: usize = 0x0AB7_7E80;
const GROUP: usize = 0x790;
/// The pad's sources are 0x3000 and on: d-pad up, right, down, left; Y, B, A,
/// X; LB, LT, L3, RB, RT, R3; View, Menu.
const PAD: std::ops::Range<u32> = 0x3000..0x3010;

type Buttons = HashMap<u32, u16>;

fn word(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}
fn long(b: &[u8], at: usize) -> usize {
    b.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()) as usize)
}

/// Every action that listens now, with its buttons as bits.
fn read(base: usize) -> Option<Buttons> {
    let head = mem::read_vec(base + CONTROLS, 12)?;
    let (count, table) = (word(&head, 0) as usize, long(&head, 4));
    if !(1..4096).contains(&count) || !mem::plausible_ptr(table) {
        return None;
    }
    let controls = mem::read_vec(table, count * CONTROL)?;
    let head = mem::read_vec(base + SOURCES, 16)?;
    let (groups, at) = ((word(&head, 0) & 0x0FFF_FFFF) as usize, long(&head, 8));
    if !(1..4096).contains(&groups) || !mem::plausible_ptr(at) {
        return None;
    }
    let all = mem::read_vec(at, groups * GROUP)?;
    let mut out = Buttons::new();
    for block in all.chunks_exact(GROUP) {
        for j in (0..16).filter(|j| block[*j] < 0x80) {
            let rec = 0x10 + j * 0x78;
            let source = word(block, rec);
            if !PAD.contains(&source) {
                continue;
            }
            for (n, p) in [(0x0C, 0x10), (0x1C, 0x20)] {
                let (n, p) = (word(block, rec + n) as usize, long(block, rec + p));
                if !(1..=256).contains(&n) || !mem::plausible_ptr(p) {
                    continue;
                }
                let Some(list) = mem::read_vec(p, n * 8) else { continue };
                for k in 0..n {
                    let m = long(&list, k * 8);
                    let Some(m) = mem::plausible_ptr(m).then(|| mem::read_vec(m, 0x44)).flatten() else { continue };
                    let which = usize::from(u16::from_le_bytes([m[0x18], m[0x19]]));
                    if m[0x41] != 1 || which >= count {
                        continue;
                    }
                    let c = &controls[which * CONTROL..][..CONTROL];
                    if c[0x158] & 2 != 0 {
                        *out.entry(word(c, 0x128)).or_default() |= 1 << (source - PAD.start);
                    }
                }
            }
        }
    }
    Some(out)
}

/// The table now; looked at anew once a second, and only while asked for.
pub fn buttons() -> Option<Arc<Buttons>> {
    static LAST: Mutex<Option<(Instant, Option<Arc<Buttons>>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, b)) = &*last
        && at.elapsed() < Duration::from_secs(1)
    {
        return b.clone();
    }
    let b = super::deck_aim::base().and_then(read).filter(|b| b.len() > 8).map(Arc::new);
    *last = Some((Instant::now(), b.clone()));
    b
}

/// The name of an action as the table has it.
pub fn action(name: &str) -> u32 {
    joaat(name)
}
