// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! How many frames really reach the screen, frame generation's among them.
//!
//! The game's port counts them (its F9 panel shows them) but tells nobody.
//! The routine that counts is `larp_gpu::host::presented`; the port is built
//! on the player's own PC with its symbol file beside it, so Windows' own
//! symbol reader finds that routine in whatever version is installed, and
//! the routine's first counting instruction names the counter. A finished port
//! (vodka 0.9.2 on its own) comes without that file: there the routine is the
//! one that warns with a text nobody else has. Only read, never written; when
//! any of it is not as known there is simply no answer.

/// The counter's address if `code`, which lies at `at`, adds one to a
/// 64-bit counter in its first instructions.
fn counter_in(code: &[u8], at: usize) -> Option<usize> {
    // lock inc qword [rip+d]; lock add qword [rip+d], 1
    let found = |shape: &[u8], len: usize| {
        code.windows(len).position(|w| w.starts_with(shape)).and_then(|i| {
            let d = i32::from_le_bytes(code[i + shape.len()..i + shape.len() + 4].try_into().ok()?);
            (at + i + len).checked_add_signed(d as isize).map(|a| (i, a))
        })
    };
    let first = [found(&[0xF0, 0x48, 0xFF, 0x05], 8), found(&[0xF0, 0x48, 0x83, 0x05], 9)];
    first.into_iter().flatten().min().map(|(_, a)| a).filter(|a| a % 8 == 0)
}

/// What the counting routine says when a picture did not reach the screen.
const WARNS: &[u8] = b"swap chain: Present did not plainly succeed";

/// The counter's place, counted from the start of a program, out of its code
/// (which begins at `code_at`), its texts (at `texts_at`) and the table of its
/// routines (begin, end and one more number each, in order). `None` unless one
/// routine alone uses the text and counts exactly one thing.
fn counter_by_text(code: &[u8], code_at: usize, texts: &[u8], texts_at: usize, routines: &[u8]) -> Option<usize> {
    let mut there = texts.windows(WARNS.len()).enumerate().filter(|(_, w)| w[0] == WARNS[0] && *w == WARNS).map(|(i, _)| texts_at + i);
    let text = there.next().filter(|_| there.next().is_none())?;
    let word = |b: &[u8], at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    // Where an instruction that ends at `end` and whose last four bytes say
    // how far away something is, points.
    let points = |end: usize| Some((code_at + end).wrapping_add_signed(word(code, end - 4)? as i32 as isize));
    // lea reg, [rip+d]
    let mut uses = (0..code.len().saturating_sub(7))
        .filter(|&i| code[i + 1] == 0x8D && code[i] & 0xF8 == 0x48 && code[i + 2] & 0xC7 == 5 && points(i + 7) == Some(text))
        .map(|i| code_at + i);
    let user = uses.next().filter(|_| uses.next().is_none())?;
    let (from, to) = routines.chunks_exact(12).find_map(|r| {
        let (a, b) = (word(r, 0)? as usize, word(r, 4)? as usize);
        (a..b).contains(&user).then_some((a, b))
    })?;
    // lock inc qword [rip+d]
    let body = code.get(from.checked_sub(code_at)?..to.checked_sub(code_at)?)?;
    let mut adds = body.windows(8).enumerate().filter(|(_, w)| w[..4] == [0xF0, 0x48, 0xFF, 0x05]).map(|(i, _)| from - code_at + i + 8);
    let end = adds.next().filter(|_| adds.next().is_none())?;
    points(end).filter(|a| a % 8 == 0)
}

/// The frames shown so far. `None` until found, and for good when not.
#[cfg(windows)]
pub fn count() -> Option<u64> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static AT: AtomicUsize = AtomicUsize::new(0);
    static LOOK: std::sync::Once = std::sync::Once::new();
    // Beside the drawing: tens of megabytes may have to be looked through.
    LOOK.call_once(|| {
        let _ = std::thread::Builder::new().name("ViceDeck-shown".into()).spawn(|| {
            let (at, how) = match find::counter() {
                Some(at) => (Some(at), "counted by the port"),
                None => match find::by_text() {
                    Some(at) => (Some(at), "counted by the port, found by its warning"),
                    None => (None, "not known; the game's own are shown"),
                },
            };
            AT.store(at.unwrap_or(0), Ordering::Release);
            crate::app::diag(&format!("overlay: frames shown are {how}"));
        });
    });
    Some(AT.load(Ordering::Acquire)).filter(|a| *a != 0).and_then(peek_u64)
}

#[cfg(windows)]
fn peek_u64(at: usize) -> Option<u64> {
    crate::game::peek(at, 8)?.try_into().ok().map(u64::from_le_bytes)
}

#[cfg(windows)]
mod find {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcessId, ReleaseMutex, WaitForSingleObject,
    };

    /// `SYMBOL_INFOW` up to its name, and room for one.
    #[repr(C)]
    struct Symbol {
        size: u32,
        kind: u32,
        reserved: [u64; 2],
        index: u32,
        len: u32,
        base: u64,
        flags: u32,
        value: u64,
        address: u64,
        register: u32,
        scope: u32,
        tag: u32,
        name_len: u32,
        most: u32,
        name: [u16; 260],
    }

    type Set = unsafe extern "system" fn(u32) -> u32;
    type Get = unsafe extern "system" fn() -> u32;
    type Init = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    type Load = unsafe extern "system" fn(
        *mut c_void, *mut c_void, *const u16, *const u16, u64, u32, *mut c_void, u32,
    ) -> u64;
    type ByName = unsafe extern "system" fn(*mut c_void, *const u16, *mut Symbol) -> i32;
    type Clean = unsafe extern "system" fn(*mut c_void) -> i32;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    pub fn counter() -> Option<usize> {
        let exe = std::env::current_exe().ok()?;
        // Not the port as it is built here: nothing to look for.
        if !exe.with_extension("pdb").is_file() {
            return None;
        }
        // The symbol reader serves one caller at a time; Rust programs, the
        // port among them, agree on this name to take turns.
        // SAFETY: a mutex of our own handle, let go below.
        let turn = unsafe {
            let name = wide(std::ffi::OsStr::new(&format!("Local\\RustBacktraceMutex{:08X}", GetCurrentProcessId())));
            CreateMutexW(std::ptr::null(), 0, name.as_ptr())
        };
        if turn.is_null() {
            return None;
        }
        // SAFETY: a live mutex; 0 is ours now, 0x80 ours after its owner died.
        let mine = matches!(unsafe { WaitForSingleObject(turn, 3000) }, 0 | 0x80);
        // SAFETY: the reader is ours alone until the release.
        let at = if mine { unsafe { routine(&exe) } } else { None };
        // SAFETY: as taken above.
        unsafe {
            if mine {
                ReleaseMutex(turn);
            }
            CloseHandle(turn);
        }
        let at = at?;
        let code = crate::game::peek(at, 0x200)?;
        super::counter_in(&code, at).filter(|&c| super::peek_u64(c).is_some())
    }

    /// The same out of the running program itself, without a symbol file.
    pub fn by_text() -> Option<usize> {
        let base = crate::deck::runtime::runtime_base();
        let head = crate::game::peek(base, 0x1000)?;
        let word = |at: usize| Some(u32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?) as usize);
        let pe = word(0x3C)?;
        let (count, first) = (word(pe + 4)? >> 16, pe + 24 + (word(pe + 20)? & 0xFFFF));
        // A part by its name: where it lies and what is in it.
        let part = |name: &[u8]| {
            let s = (0..count.min(96)).map(|i| first + i * 40).find(|&s| head.get(s..s + 8).is_some_and(|n| n.starts_with(name) && n[name.len()..].iter().all(|c| *c == 0)))?;
            let (len, at) = (word(s + 8)?, word(s + 12)?);
            Some((at, crate::game::peek(base + at, len.min(200 << 20))?))
        };
        let ((code_at, code), (texts_at, texts), (_, routines)) = (part(b".text")?, part(b".rdata")?, part(b".pdata")?);
        let at = base + super::counter_by_text(&code, code_at, &texts, texts_at, &routines)?;
        super::peek_u64(at).map(|_| at)
    }

    /// # Safety
    /// No other thread uses the symbol reader meanwhile.
    unsafe fn routine(exe: &std::path::Path) -> Option<usize> {
        // SAFETY: Windows' own library, and its functions as documented.
        unsafe {
            let lib = LoadLibraryExW(
                wide(std::ffi::OsStr::new("dbghelp.dll")).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if lib.is_null() {
                return None;
            }
            macro_rules! f {
                ($name:literal, $t:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(GetProcAddress(lib, $name.as_ptr().cast())?)
                };
            }
            let (get, set) = (f!(b"SymGetOptions\0", Get), f!(b"SymSetOptions\0", Set));
            let (init, clean) = (f!(b"SymInitializeW\0", Init), f!(b"SymCleanup\0", Clean));
            let (load, by_name) = (f!(b"SymLoadModuleExW\0", Load), f!(b"SymFromNameW\0", ByName));
            // A session of our own, so nobody else's is touched; it looks in
            // the port's folder only, never on the internet.
            let own = 0x5649_4345usize as *mut c_void;
            let folder = wide(exe.parent()?.as_os_str());
            let was = get();
            // Plain names, no questions asked in windows.
            set(0x2 | 0x200);
            let mut found = None;
            if init(own, folder.as_ptr(), 0) != 0 {
                let base = GetModuleHandleW(std::ptr::null()) as u64;
                if load(own, std::ptr::null_mut(), wide(exe.as_os_str()).as_ptr(), std::ptr::null(), base, 0, std::ptr::null_mut(), 0) != 0 {
                    let mut s: Symbol = std::mem::zeroed();
                    // The size Windows expects ends with the name's first letter.
                    s.size = 88;
                    s.most = 259;
                    let name = wide(std::ffi::OsStr::new("larp_gpu::host::presented"));
                    if by_name(own, name.as_ptr(), &mut s) != 0 && s.address > base {
                        found = Some(s.address as usize);
                    }
                }
                clean(own);
            }
            set(was);
            found
        }
    }

    #[test]
    fn the_record_is_laid_out_as_windows_has_it() {
        assert_eq!(std::mem::offset_of!(Symbol, address), 56);
        assert_eq!(std::mem::offset_of!(Symbol, name), 84);
    }
}

#[cfg(test)]
mod tests {
    use super::{WARNS, counter_by_text, counter_in};

    /// A small program: a routine that counts and warns, and others.
    #[test]
    fn the_counter_is_found_by_what_its_routine_says() {
        let texts = [b"something else; ".as_slice(), WARNS, b" (said once)"].concat();
        let mut code = vec![0x90u8; 0x100];
        let mut put = |at: usize, op: &[u8], to: usize| {
            let end = at + op.len() + 4;
            code[at..at + op.len()].copy_from_slice(op);
            code[end - 4..end].copy_from_slice(&(to as i32 - (0x1000 + end) as i32).to_le_bytes());
        };
        put(0x10, &[0xF0, 0x48, 0xFF, 0x05], 0x9000);
        put(0x48, &[0xF0, 0x48, 0xFF, 0x05], 0x9008);
        put(0x60, &[0x48, 0x8D, 0x05], 0x5010);
        let table: Vec<u8> = [0x1000u32, 0x1040, 0, 0x1040, 0x1080, 0, 0x1080, 0x1100, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(counter_by_text(&code, 0x1000, &texts, 0x5000, &table), Some(0x9008));
        // Two counters in it, the text twice, or not at all: no guess.
        let mut two = code.clone();
        two.copy_within(0x48..0x50, 0x50);
        assert_eq!(counter_by_text(&two, 0x1000, &texts, 0x5000, &table), None);
        assert_eq!(counter_by_text(&code, 0x1000, &texts.repeat(2), 0x5000, &table), None);
        assert_eq!(counter_by_text(&code, 0x1000, b"nothing", 0x5000, &table), None);
        assert_eq!(counter_by_text(&[], 0x1000, &texts, 0x5000, &[]), None);
    }

    /// VICEDECK_PORTS: programs, `;` between them, each with `=` and the
    /// place its counter has.
    #[test]
    #[ignore = "needs the player's vodka"]
    fn the_counter_is_found_in_real_ports() {
        for one in std::env::var("VICEDECK_PORTS").unwrap().split(';') {
            let (path, at) = one.split_once('=').unwrap();
            let b = std::fs::read(path).unwrap();
            let w = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
            let pe = w(0x3C);
            let first = pe + 24 + (w(pe + 20) & 0xFFFF);
            let part = |name: &[u8]| {
                let s = (0..20).map(|i| first + i * 40).find(|&s| b[s..].starts_with(name)).unwrap();
                (w(s + 12), &b[w(s + 20)..][..w(s + 8).min(w(s + 16))])
            };
            let (code, texts, table) = (part(b".text\0"), part(b".rdata\0"), part(b".pdata\0"));
            assert_eq!(counter_by_text(code.1, code.0, texts.1, texts.0, table.1), usize::from_str_radix(at, 16).ok(), "{path}");
        }
    }

    #[test]
    fn the_counter_is_named_by_the_first_counting_instruction() {
        // The port's own routine, as it was read from the running game.
        let code = [
            0x55, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xF8, 0, 0, 0, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0, 0, 0, 0x48, 0xC7,
            0x45, 0x70, 0xFE, 0xFF, 0xFF, 0xFF, 0xF0, 0x48, 0xFF, 0x05, 0x95, 0x6E, 0x7C, 0x04, 0x85, 0xC9, 0x0F, 0x84,
        ];
        assert_eq!(counter_in(&code, 0x3464F0), Some(0x4B0_D3A8));
        let add = [0x90, 0xF0, 0x48, 0x83, 0x05, 0xF6, 0x0F, 0, 0, 1];
        assert_eq!(counter_in(&add, 0x1000), Some(0x2000));
        assert_eq!(counter_in(&[0x90; 64], 0x1000), None);
        assert_eq!(counter_in(&[], 0x1000), None);
    }
}
