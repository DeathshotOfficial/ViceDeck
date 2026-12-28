// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Emote pictures at the size they are shown, made on a thread of their own:
//! the menu never waits for one, it is told when it is there.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Premultiplied RGBA.
#[derive(Debug)]
pub struct Thumb {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

struct Shelf {
    made: HashMap<(usize, u32), (Option<Arc<Thumb>>, u64)>,
    want: Vec<(usize, u32)>,
    clock: u64,
    works: bool,
}

static SHELF: Mutex<Option<Shelf>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
static NEWS: AtomicU64 = AtomicU64::new(0);
/// More than fit on the largest screen, with some to scroll through.
const KEPT: usize = 420;

/// Grows with each picture that is ready.
pub fn news() -> u64 {
    NEWS.load(Ordering::Relaxed)
}

/// The picture of emote `index`, `px` pixels high at most. The first is
/// whether it is still being made.
pub fn get(index: usize, px: u32) -> (bool, Option<Arc<Thumb>>) {
    let mut shelf = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    let s = shelf.get_or_insert_with(|| Shelf { made: HashMap::new(), want: Vec::new(), clock: 0, works: false });
    s.clock += 1;
    let clock = s.clock;
    if let Some((t, used)) = s.made.get_mut(&(index, px)) {
        *used = clock;
        return (false, t.clone());
    }
    if let Some(i) = s.want.iter().position(|w| *w == (index, px)) {
        s.want.remove(i);
    }
    // The newest wish first: what is scrolled past can wait, or be dropped.
    s.want.push((index, px));
    if s.want.len() > 120 {
        s.want.remove(0);
    }
    if !s.works {
        if let Ok(t) = std::thread::Builder::new().name("ViceDeck-pictures".into()).spawn(work) {
            s.works = true;
            crate::app::mind(t);
        }
    }
    WAKE.notify_one();
    (true, None)
}

fn work() {
    let mut idle = 0;
    let mut shelf = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let next = shelf.as_mut().and_then(|s| s.want.pop());
        let Some((index, px)) = next else {
            shelf = WAKE.wait_timeout(shelf, Duration::from_millis(400)).unwrap_or_else(|e| e.into_inner()).0;
            idle += 1;
            let nothing = shelf.as_ref().is_none_or(|s| s.want.is_empty());
            if idle > 12 && nothing || crate::app::quit_requested() {
                // Told while nobody else can ask: a wish made next starts
                // another thread.
                if let Some(s) = shelf.as_mut() {
                    s.works = false;
                }
                return;
            }
            continue;
        };
        idle = 0;
        drop(shelf);
        // A damaged picture is no picture, and no end of the thread.
        let made = std::panic::catch_unwind(|| crate::emotewheel::deck_picture(index).and_then(|(w, h, rgba)| shrink(w, h, &rgba, px))).ok().flatten().map(Arc::new);
        shelf = SHELF.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = shelf.as_mut() {
            let clock = s.clock;
            s.made.insert((index, px), (made, clock));
            if s.made.len() > KEPT {
                let mut ages: Vec<u64> = s.made.values().map(|v| v.1).collect();
                ages.sort_unstable();
                let old = ages[ages.len() / 4];
                s.made.retain(|_, v| v.1 > old);
            }
        }
        NEWS.fetch_add(1, Ordering::Relaxed);
    }
}

/// A straight picture to fit `px`, every source pixel counted.
fn shrink(w: usize, h: usize, rgba: &[u8], px: u32) -> Option<Thumb> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 || px == 0 {
        return None;
    }
    let k = px as f32 / w.max(h) as f32;
    let (dw, dh) = (((w as f32 * k).round() as usize).max(1), ((h as f32 * k).round() as usize).max(1));
    let mut out = Vec::with_capacity(dw * dh * 4);
    for y in 0..dh {
        let (y0, y1) = (y * h / dh, ((y + 1) * h).div_ceil(dh).clamp(y * h / dh + 1, h));
        for x in 0..dw {
            let (x0, x1) = (x * w / dw, ((x + 1) * w).div_ceil(dw).clamp(x * w / dw + 1, w));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for p in rgba[(sy * w + x0) * 4..(sy * w + x1) * 4].chunks_exact(4) {
                    let a = u32::from(p[3]);
                    for c in 0..3 {
                        sum[c] += u32::from(p[c]) * a / 255;
                    }
                    sum[3] += a;
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            out.extend(sum.map(|v| (v / n) as u8));
        }
    }
    Some(Thumb { w: dw as i32, h: dh as i32, px: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_shrinks_evenly_and_grows_without_holes() {
        let px: Vec<u8> = (0..64 * 32).flat_map(|_| [200, 100, 50, 255]).collect();
        for to in [8, 31, 64, 90] {
            let t = shrink(64, 32, &px, to).unwrap();
            assert_eq!((t.w, t.h), (to as i32, (to as f32 / 2.0).round() as i32));
            assert_eq!(t.px.len(), (t.w * t.h * 4) as usize);
            assert!(t.px.chunks(4).all(|p| p == [200, 100, 50, 255]));
        }
        assert!(shrink(64, 32, &px[..9], 8).is_none());
    }

    #[test]
    fn pictures_arrive_by_themselves() {
        let before = news();
        assert!(get(0, 40).0);
        for _ in 0..400 {
            if !get(0, 40).0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!get(0, 40).0 && news() > before);
        assert!(get(0, 40).1.is_some_and(|t| t.w.max(t.h) == 40));
    }
}
