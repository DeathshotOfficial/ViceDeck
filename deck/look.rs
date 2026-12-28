// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! A listener on one function of the game: it runs as always, and just after
//! it returns our routine may add to what it left behind.
//!
//! The game's port hooks the same function for its precise mouse aim, by
//! turning its first bytes into a jump. Ours goes in front of that one and
//! leads on to it, so both work; without the port's, the function's own
//! first bytes move into ours. Nothing is changed unless the bytes there are
//! one of the two.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// The function's own first bytes: eight, of whole instructions.
pub const OWN: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];

/// Called with the function's first argument once it is done.
pub type After = unsafe fn(usize);

struct Hooked {
    entry: usize,
    was: u64,
    ours: u64,
}

static HOOKED: Mutex<Option<Hooked>> = Mutex::new(None);
static AFTER: AtomicUsize = AtomicUsize::new(0);
static RETURN: AtomicU64 = AtomicU64::new(0);
/// Calls that come back through our code: it must stay until none is left.
static INSIDE: AtomicUsize = AtomicUsize::new(0);

const DEEP: usize = 8;
thread_local! {
    /// (where the call returns to, its first argument), innermost last. Plain
    /// cells: nothing to clean up when a thread ends.
    static CALLS: [Cell<(u64, u64)>; DEEP] = const { [const { Cell::new((0, 0)) }; DEEP] };
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// The registers as our code saved them, lowest address first.
#[repr(C)]
struct Regs {
    r11_to_rdx: [u64; 5],
    rcx: u64,
    rax: u64,
    flags: u64,
    back: u64,
}

unsafe extern "win64" fn entered(regs: *mut Regs) {
    // SAFETY: our own code passes the registers it has just saved.
    let regs = unsafe { &mut *regs };
    let depth = DEPTH.get();
    let (to, after) = (RETURN.load(Ordering::Relaxed), AFTER.load(Ordering::Relaxed));
    if depth >= DEEP || to == 0 || after == 0 {
        return;
    }
    INSIDE.fetch_add(1, Ordering::SeqCst);
    CALLS.with(|c| c[depth].set((regs.back, regs.rcx)));
    DEPTH.set(depth + 1);
    regs.back = to;
}

unsafe extern "win64" fn returned(_rax: u64, slot: *mut u64) {
    // Never zero here: only a call `entered` counted comes back this way.
    let depth = DEPTH.get().saturating_sub(1);
    DEPTH.set(depth);
    let (back, first) = CALLS.with(|c| c[depth].get());
    // SAFETY: the slot our own code keeps for the way back.
    unsafe { *slot = back };
    let after = AFTER.load(Ordering::Relaxed);
    if after != 0 {
        // SAFETY: only `install` stores one, a function of this type.
        let after: After = unsafe { std::mem::transmute(after) };
        let _ = std::panic::catch_unwind(|| unsafe { after(first as usize) });
    }
    INSIDE.fetch_sub(1, Ordering::SeqCst);
}

/// Saves every register a function may change, calls `entered`, puts them
/// back, runs `first` and goes on at `on`.
fn way_in(first: &[u8], on: usize) -> Vec<u8> {
    let mut c = vec![0x9C, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53];
    c.extend([0x48, 0x81, 0xEC, 0x88, 0, 0, 0]);
    for x in 0..6u8 {
        c.extend([0xF3, 0x0F, 0x7F, 0x44 | x << 3, 0x24, 0x20 + 0x10 * x]);
    }
    c.extend([0x48, 0x8D, 0x8C, 0x24, 0x88, 0, 0, 0, 0x48, 0xB8]);
    c.extend((entered as *const () as u64).to_le_bytes());
    c.extend([0xFF, 0xD0]);
    for x in 0..6u8 {
        c.extend([0xF3, 0x0F, 0x6F, 0x44 | x << 3, 0x24, 0x20 + 0x10 * x]);
    }
    c.extend([0x48, 0x81, 0xC4, 0x88, 0, 0, 0]);
    c.extend([0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58, 0x9D]);
    c.extend(first);
    c.extend([0xFF, 0x25, 0, 0, 0, 0]);
    c.extend((on as u64).to_le_bytes());
    c
}

/// Where the function returns to: calls `returned`, then goes back to the
/// caller with the function's answer untouched.
fn way_out() -> Vec<u8> {
    let mut c = vec![0x48, 0x83, 0xEC, 0x08, 0x50, 0x48, 0x83, 0xEC, 0x30];
    c.extend([0xF3, 0x0F, 0x7F, 0x44, 0x24, 0x20, 0x48, 0x89, 0xC1, 0x48, 0x8D, 0x54, 0x24, 0x38, 0x48, 0xB8]);
    c.extend((returned as *const () as u64).to_le_bytes());
    c.extend([0xFF, 0xD0, 0xF3, 0x0F, 0x6F, 0x44, 0x24, 0x20, 0x48, 0x83, 0xC4, 0x30, 0x58, 0xC3]);
    c
}

/// Swaps the entry's eight bytes at once: a thread running into it finds
/// either the old jump or the new one, never half of each.
///
/// # Safety
/// `entry` is mapped code, on an 8-byte boundary.
unsafe fn write_entry(entry: usize, from: u64, to: u64) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old = 0;
    // SAFETY: the caller's code; its protection is put back.
    unsafe {
        if VirtualProtect(entry as _, 8, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return false;
        }
        let done = (*(entry as *const AtomicU64)).compare_exchange(from, to, Ordering::SeqCst, Ordering::SeqCst).is_ok();
        VirtualProtect(entry as _, 8, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), entry as _, 8);
        done
    }
}

/// Puts `after` behind the function at `entry`; `page` finds a writable,
/// executable page a short jump away. Once only: more calls answer the same.
///
/// # Safety
/// `entry` is the start of a mapped function.
pub unsafe fn install(entry: usize, page: impl Fn(usize) -> Option<usize>, after: After) -> Result<(), &'static str> {
    let mut hooked = HOOKED.lock().unwrap_or_else(|e| e.into_inner());
    if hooked.is_some() {
        return Ok(());
    }
    if entry % 8 != 0 {
        return Err("the function starts at an odd place");
    }
    // SAFETY: the caller's mapped function.
    let was = unsafe { (*(entry as *const AtomicU64)).load(Ordering::SeqCst) };
    let b = was.to_le_bytes();
    let (first, on): (&[u8], usize) = if b == OWN {
        (&OWN, entry + 8)
    } else if b[0] == 0xE9 {
        let ahead = i32::from_le_bytes([b[1], b[2], b[3], b[4]]);
        (&[], (entry + 5).wrapping_add_signed(ahead as isize))
    } else {
        return Err("the function is not the one known");
    };
    let page = page(entry).ok_or("no room near the game's code")?;
    let (way_in, way_out) = (way_in(first, on), way_out());
    // SAFETY: a fresh page of ours; both pieces fit well inside it.
    unsafe {
        std::ptr::copy_nonoverlapping(way_in.as_ptr(), page as *mut u8, way_in.len());
        std::ptr::copy_nonoverlapping(way_out.as_ptr(), (page + 0x200) as *mut u8, way_out.len());
    }
    let ahead = i32::try_from(page as i64 - (entry as i64 + 5)).map_err(|_| "no room near the game's code")?;
    let mut new = b;
    new[0] = 0xE9;
    new[1..5].copy_from_slice(&ahead.to_le_bytes());
    if b == OWN {
        new[5..].fill(0x90);
    }
    let ours = u64::from_le_bytes(new);
    RETURN.store(page as u64 + 0x200, Ordering::SeqCst);
    AFTER.store(after as usize, Ordering::SeqCst);
    // SAFETY: as above.
    if !unsafe { write_entry(entry, was, ours) } {
        AFTER.store(0, Ordering::SeqCst);
        return Err("the game's code could not be changed");
    }
    *hooked = Some(Hooked { entry, was, ours });
    Ok(())
}

/// Takes it out again and waits for calls still inside. False: something
/// hooked over ours, or a call never came back, and this module must stay.
pub fn remove() -> bool {
    let Some(h) = HOOKED.lock().unwrap_or_else(|e| e.into_inner()).take() else { return true };
    AFTER.store(0, Ordering::SeqCst);
    // SAFETY: the entry `install` changed.
    if !unsafe { write_entry(h.entry, h.ours, h.was) } {
        return false;
    }
    for _ in 0..100 {
        if INSIDE.load(Ordering::SeqCst) == 0 {
            // The last one may still be on its final instructions.
            std::thread::sleep(std::time::Duration::from_millis(20));
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

    unsafe fn add(block: usize) {
        let p = block as *mut f32;
        // SAFETY: the test's own two floats.
        unsafe {
            *p += 0.5;
            *p.add(1) -= 0.25;
        }
    }

    /// A function that begins with the game's own bytes: it fills its first
    /// argument with 1.0 and 2.0 and answers its second plus its third.
    fn fake(page: usize) -> usize {
        let mut c = OWN.to_vec();
        c.extend([0xC7, 0x01]);
        c.extend(1.0f32.to_le_bytes());
        c.extend([0xC7, 0x41, 0x04]);
        c.extend(2.0f32.to_le_bytes());
        c.extend([0x5B, 0x5D, 0x5F, 0x5E, 0x41, 0x5E, 0x41, 0x5F]);
        c.extend([0x4A, 0x8D, 0x04, 0x02, 0xC3]); // lea rax, [rdx + r8]; ret
        // SAFETY: a fresh page.
        unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), page as *mut u8, c.len()) };
        page
    }

    #[test]
    fn it_listens_alone_and_in_front_of_the_ports_own_hook() {
        // SAFETY: fresh pages of the test's own.
        let all = unsafe { VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(all, 0);
        let entry = fake(all);
        // SAFETY: the function just written.
        let call: unsafe extern "win64" fn(*mut f32, u64, u64) -> u64 = unsafe { std::mem::transmute(entry) };
        let run = || {
            let mut b = [0.0f32; 2];
            // SAFETY: as above.
            let answer = unsafe { call(b.as_mut_ptr(), 40, 2) };
            (answer, b)
        };
        assert_eq!(run(), (42, [1.0, 2.0]));
        // On the bare function.
        // SAFETY: as above.
        unsafe { install(entry, |_| Some(all + 0x1000), add) }.unwrap();
        assert_eq!(run(), (42, [1.5, 1.75]));
        assert!(remove());
        assert_eq!(run(), (42, [1.0, 2.0]));
        // The port's: a jump to a thunk that runs the moved bytes.
        let mut thunk = OWN.to_vec();
        thunk.extend([0xFF, 0x25, 0, 0, 0, 0]);
        thunk.extend((entry as u64 + 8).to_le_bytes());
        // SAFETY: as above.
        unsafe {
            std::ptr::copy_nonoverlapping(thunk.as_ptr(), (all + 0x3000) as *mut u8, thunk.len());
            let mut jump = vec![0xE9];
            jump.extend((0x3000i32 - 5).to_le_bytes());
            jump.extend([0x90; 3]);
            std::ptr::copy_nonoverlapping(jump.as_ptr(), entry as *mut u8, 8);
            assert_eq!(run(), (42, [1.0, 2.0]));
            install(entry, |_| Some(all + 0x2000), add).unwrap();
        }
        // From several threads, as cameras are.
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| (0..2000).for_each(|_| assert_eq!(run(), (42, [1.5, 1.75]))));
            }
        });
        assert!(remove());
        assert_eq!(run(), (42, [1.0, 2.0]));
        // Anything else is left alone.
        // SAFETY: as above.
        unsafe {
            (entry as *mut u8).write(0x90);
            assert!(install(entry, |_| Some(all + 0x4000), add).is_err());
        }
    }
}
