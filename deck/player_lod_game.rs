// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Per-player distance request. This is independent of the scene-wide
//! streaming budget and cannot select a particular mesh or texture mip.
use super::*;

// ragetools/vi-natives, natives/ENTITY/{Get,Set}EntityLodDist.md.
// 1.0.2.1 signatures also checked against OpenRAGE's native call counts.
const GET: u64 = 0xD56B_797C_20DB_F2F3;
const SET: u64 = 0x5837_8840_A04B_F80F;
const DISTANCE: i32 = 500;

#[derive(Clone, Copy)]
struct Request {
    entity: [u64; 2],
    original: i32,
    applied: i32,
}

impl Request {
    fn restore(self, current: i32) -> Option<i32> {
        (current == self.applied && self.original != current).then_some(self.original)
    }
}

impl Game {
    /// # Safety
    /// Called only from script_side on the game's script thread.
    pub(super) unsafe fn player_lod_tick(&self, frame: u64) {
        static LAST: Mutex<Option<Request>> = Mutex::new(None);
        if !frame.is_multiple_of(10) { return; }
        let enabled = crate::deck::store::player_lod();
        let Ok(mut last) = LAST.try_lock() else { return };
        if !enabled && last.is_none() { return; }
        // Do not substitute a different native or guessed offset on other builds.
        if self.natives.find(GET) != Some(0x03C0_A310) || self.natives.find(SET) != Some(0x03C1_4660) {
            static WARNED: AtomicBool = AtomicBool::new(false);
            if !WARNED.swap(true, Ordering::Relaxed) {
                log("player LOD: native pair not verified on this build, skipped");
            }
            return;
        }
        // SAFETY: verified handlers, two-slot script references. Never keep a ped pointer.
        let distance = |id: [u64; 2]| -> Option<i32> {
            if unsafe { self.native(DOES_ENTITY_EXIST, &id) }.ok()?[0] == 0 { return None; }
            Some(unsafe { self.native(GET, &id) }.ok()?[0] as i32)
        };
        let set = |id: [u64; 2], value: i32| {
            unsafe { self.native(SET, &[id[0], id[1], value as u64]) }.ok()?;
            distance(id)
        };
        let current = if enabled {
            let Ok([a, b, ..]) = (unsafe { self.native(PLAYER_PED_ID, &[]) }) else { return };
            if a == 0 { return; }
            Some([a, b])
        } else { None };
        if let Some(old) = *last {
            if Some(old.entity) == current {
                if !frame.is_multiple_of(90) { return; }
                let Some(now) = distance(old.entity) else { *last = None; return };
                if now == old.applied { return; }
                log(&format!("player LOD: game changed distance to {now}, leaving it in control"));
                *last = Some(Request { entity: old.entity, original: now, applied: now });
                return;
            }
            if let Some(original) = distance(old.entity).and_then(|d| old.restore(d)) {
                let result = set(old.entity, original);
                log(&format!("player LOD: restoring {original}, read back {result:?}"));
            }
            *last = None;
        }
        let Some(id) = current else { return };
        let Some(original) = distance(id) else { return };
        // Negative distances may be sentinels. Leave higher distances alone.
        let applied = if (0..DISTANCE).contains(&original) {
            set(id, DISTANCE).unwrap_or_else(|| {
                let _ = set(id, original);
                original
            })
        } else { original };
        log(&format!("player LOD: original {original}, target {DISTANCE}, read back {applied}"));
        *last = Some(Request { entity: id, original, applied });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_only_the_distance_still_owned_by_the_player_override() {
        let r = Request { entity: [1, 2], original: 80, applied: 500 };
        assert_eq!(r.restore(500), Some(80));
        assert_eq!(r.restore(240), None);
        assert_eq!(Request { original: 500, ..r }.restore(500), None);
    }
}
