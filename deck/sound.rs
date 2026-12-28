// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! ViceDeck's own sounds: made here, mixed here, played through Windows. The
//! game's own sounds go on beside them, and several of these at once.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

const RATE: u32 = 44100;
/// Voices at once: the oldest gives way.
const MOST: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// A missile's motor lights and roars away.
    Launch,
    /// Locked on.
    Lock,
    /// A small rocket leaves its pod.
    Rocket,
    /// One shot of the 30 mm gun.
    Gun,
}

const ALL: [Sound; 4] = [Sound::Launch, Sound::Lock, Sound::Rocket, Sound::Gun];

/// An ordinary xorshift, -1 to 1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn made(secs: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    // Out within the last 5 ms: a sound that stops short clicks.
    (0..n).map(|i| at(i as f32 / RATE as f32) * ((n - i) as f32 / 220.0).min(1.0)).collect()
}

fn make(what: Sound) -> Vec<f32> {
    use std::f32::consts::TAU;
    let mut noise = Noise(0x2545_F491);
    let (mut low, mut deep, mut lower) = (0.0f32, 0.0f32, 0.0f32);
    match what {
        // Loud beside a rotor: driven hard, bright when it lights, then a
        // rumble that goes away.
        Sound::Launch => made(3.0, move |t| {
            let n = noise.next();
            low += (n - low) * (0.42 * (-t * 1.3).exp() + 0.035);
            deep += (n - deep) * 0.012;
            let crack = (-t * 42.0).exp() * n;
            let loud = (t / 0.008).min(1.0) * (-(t - 0.22).max(0.0) * 1.35).exp();
            ((low * 2.6 + deep * 9.0) * loud + crack * 0.9).tanh()
        }),
        Sound::Rocket => made(1.1, move |t| {
            let n = noise.next();
            low += (n - low) * (0.5 * (-t * 3.0).exp() + 0.05);
            deep += (n - deep) * 0.015;
            let loud = (t / 0.004).min(1.0) * (-(t - 0.07).max(0.0) * 4.2).exp();
            ((low * 2.3 + deep * 6.0) * loud).tanh() * 0.85
        }),
        // A thump that falls, a crack, and the hull ringing after it.
        Sound::Gun => made(0.34, move |t| {
            let n = noise.next();
            low += (n - low) * 0.35;
            lower += (low - lower) * 0.08;
            let thump = (TAU * (62.0 * t + 95.0 * (1.0 - (-t * 26.0).exp()) / 26.0)).sin() * (-t * 17.0).exp();
            let ring = (TAU * 415.0 * t).sin() * (-t * 34.0).exp() * 0.16;
            (thump * 1.7 + low * 1.5 * (-t * 38.0).exp() + lower * 4.0 * (-t * 11.0).exp() + ring).tanh() * 0.9
        }),
        Sound::Lock => made(0.16, |t| (t * 1480.0 * TAU).sin() * 0.3 * (t / 0.005).min(1.0) * ((0.16 - t) / 0.02).clamp(0.0, 1.0)),
    }
}

fn samples(what: Sound) -> &'static [f32] {
    static MADE: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    &MADE.get_or_init(|| ALL.iter().map(|s| make(*s)).collect())[what as usize]
}

struct Voice {
    of: &'static [f32],
    at: f32,
    /// How fast it is read: 1 as made, more is higher and shorter.
    step: f32,
    left: f32,
    right: f32,
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
}

impl Mixer {
    /// `side` from -1, left, to 1, right.
    fn add(&mut self, what: Sound, loud: f32, side: f32, pitch: f32) {
        if self.voices.len() >= MOST {
            self.voices.remove(0);
        }
        let side = side.clamp(-1.0, 1.0);
        let (l, r) = (loud * (1.0 - 0.6 * side.max(0.0)), loud * (1.0 + 0.6 * side.min(0.0)));
        self.voices.push(Voice { of: samples(what), at: 0.0, step: pitch.clamp(0.5, 2.0), left: l, right: r });
    }

    /// The next moment, left and right in turn; `false` when nothing sounds.
    fn fill(&mut self, out: &mut [i16]) -> bool {
        if self.voices.is_empty() {
            out.fill(0);
            return false;
        }
        for pair in out.chunks_exact_mut(2) {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for v in &mut self.voices {
                let i = v.at as usize;
                if i + 1 >= v.of.len() {
                    continue;
                }
                let k = v.at - i as f32;
                let s = v.of[i] + (v.of[i + 1] - v.of[i]) * k;
                l += s * v.left;
                r += s * v.right;
                v.at += v.step;
            }
            // Many at once grow dense, not harsh.
            pair[0] = (l.tanh() * 32000.0) as i16;
            pair[1] = (r.tanh() * 32000.0) as i16;
        }
        self.voices.retain(|v| (v.at as usize) + 1 < v.of.len());
        true
    }
}

type Order = (Sound, f32, f32, f32);

/// 0 nothing tried yet, 1 it plays, 2 Windows does not let it.
static HOW: AtomicU8 = AtomicU8::new(0);

/// What the log is to say about the speakers, once there is something.
pub fn says() -> Option<&'static str> {
    match HOW.load(Ordering::Relaxed) {
        1 => Some("ready"),
        2 => Some("Windows gave no speaker"),
        _ => None,
    }
}

/// How much of it is played: as made, up to 1.53, missiles and gun drowned the
/// game, and at a third of that they were still loud. The beep of a lock is no
/// weapon and has to be heard over a rotor.
fn soft(what: Sound) -> f32 {
    if what == Sound::Lock { 0.35 } else { 0.22 }
}

/// Plays a sound and does not wait for it: `loud` 1 for the loudest there is,
/// `side` from -1, left, to 1, right.
pub fn play(what: Sound, loud: f32, side: f32, pitch: f32) {
    static TO: OnceLock<Option<Sender<Order>>> = OnceLock::new();
    // On a thread of its own: Windows may take a moment to open the speakers,
    // and this is called from the title's own frame.
    let to = TO.get_or_init(|| {
        let (to, from) = mpsc::channel::<Order>();
        std::thread::Builder::new().name("ViceDeck-sound".into()).spawn(move || run(&from)).ok().map(|_| to)
    });
    if let Some(to) = to {
        let _ = to.send((what, loud * soft(what), side, pitch));
    }
}

#[cfg(not(windows))]
fn run(_: &Receiver<Order>) {}

/// Waits for a sound, opens the speakers, plays until all is quiet for a
/// while, and gives them back.
#[cfg(windows)]
fn run(from: &Receiver<Order>) {
    let Some(out) = speaker::Speaker::find() else {
        HOW.store(2, Ordering::Relaxed);
        return;
    };
    let mut mixer = Mixer::default();
    while let Ok(first) = from.recv() {
        mixer.voices.clear();
        mixer.add(first.0, first.1, first.2, first.3);
        let done = out.play(&mut |buffer| {
            while let Ok(o) = from.try_recv() {
                mixer.add(o.0, o.1, o.2, o.3);
            }
            mixer.fill(buffer)
        });
        HOW.store(if done { 1 } else { 2 }, Ordering::Relaxed);
    }
}

#[cfg(windows)]
mod speaker {
    use super::RATE;
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    /// Moments each piece holds (12 ms), and how many lie ready.
    const PIECE: usize = 529;
    const PIECES: usize = 4;
    /// Quiet pieces until the speakers are given back: about three seconds.
    const QUIET: u32 = 250;

    #[repr(C, packed)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes: u32,
        block: u16,
        bits: u16,
        more: u16,
    }

    #[repr(C)]
    struct Header {
        data: *mut i16,
        length: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut c_void,
        reserved: usize,
    }

    const DONE: u32 = 1;

    type Open = unsafe extern "system" fn(*mut usize, u32, *const Format, usize, usize, u32) -> u32;
    type OnHeader = unsafe extern "system" fn(usize, *mut Header, u32) -> u32;
    type OnOut = unsafe extern "system" fn(usize) -> u32;

    pub struct Speaker {
        open: Open,
        prepare: OnHeader,
        unprepare: OnHeader,
        write: OnHeader,
        reset: OnOut,
        close: OnOut,
    }

    impl Speaker {
        /// Windows' own library by its full place: ViceDeck itself stands
        /// beside the game under the same name.
        pub fn find() -> Option<Speaker> {
            let mut path = [0u16; 300];
            // SAFETY: a buffer and its size; the names below end in a zero, and
            // the functions are taken as Windows documents them.
            unsafe {
                let n = GetSystemDirectoryW(path.as_mut_ptr(), 260) as usize;
                if n == 0 || n >= 260 {
                    return None;
                }
                for (to, c) in path[n..].iter_mut().zip("\\winmm.dll\0".encode_utf16()) {
                    *to = c;
                }
                let library = LoadLibraryW(path.as_ptr());
                if library.is_null() {
                    return None;
                }
                let get = |name: &[u8]| GetProcAddress(library, name.as_ptr()).map(|f| f as usize);
                Some(Speaker {
                    open: std::mem::transmute::<usize, Open>(get(b"waveOutOpen\0")?),
                    prepare: std::mem::transmute::<usize, OnHeader>(get(b"waveOutPrepareHeader\0")?),
                    unprepare: std::mem::transmute::<usize, OnHeader>(get(b"waveOutUnprepareHeader\0")?),
                    write: std::mem::transmute::<usize, OnHeader>(get(b"waveOutWrite\0")?),
                    reset: std::mem::transmute::<usize, OnOut>(get(b"waveOutReset\0")?),
                    close: std::mem::transmute::<usize, OnOut>(get(b"waveOutClose\0")?),
                })
            }
        }

        /// Plays what `fill` gives until it has given nothing for a while.
        /// `false` when there is no speaker.
        pub fn play(&self, fill: &mut dyn FnMut(&mut [i16]) -> bool) -> bool {
            let format = Format { tag: 1, channels: 2, rate: RATE, bytes: RATE * 4, block: 4, bits: 16, more: 0 };
            let size = size_of::<Header>() as u32;
            let mut out = 0usize;
            // SAFETY: the format lives through the call; no callback is asked
            // for; the device is whichever the player has chosen.
            if unsafe { (self.open)(&raw mut out, u32::MAX, &raw const format, 0, 0, 0) } != 0 {
                return false;
            }
            let mut data = vec![[0i16; PIECE * 2]; PIECES];
            let mut headers: Vec<Header> = data
                .iter_mut()
                .map(|d| Header {
                    data: d.as_mut_ptr(),
                    length: (PIECE * 4) as u32,
                    recorded: 0,
                    user: 0,
                    flags: 0,
                    loops: 0,
                    next: std::ptr::null_mut(),
                    reserved: 0,
                })
                .collect();
            let headers_at = headers.as_mut_ptr();
            let mut buffer = [0i16; PIECE * 2];
            let mut good = true;
            // SAFETY: headers and data live, unmoved, until the device is
            // closed below; a piece is written again only once Windows marks
            // it done, and that mark is read as Windows may set it any time.
            unsafe {
                for i in 0..PIECES {
                    good &= (self.prepare)(out, headers_at.add(i), size) == 0;
                }
                let mut quiet = 0;
                let mut stuck = 0;
                let mut first = [true; PIECES];
                while good && quiet < QUIET && stuck < 1000 {
                    let mut wrote = false;
                    for i in 0..PIECES {
                        let h = headers_at.add(i);
                        if !first[i] && std::ptr::read_volatile(&raw const (*h).flags) & DONE == 0 {
                            continue;
                        }
                        first[i] = false;
                        quiet = if fill(&mut buffer) { 0 } else { quiet + 1 };
                        std::ptr::copy_nonoverlapping(buffer.as_ptr(), (*h).data, buffer.len());
                        good &= (self.write)(out, h, size) == 0;
                        wrote = true;
                    }
                    if !wrote {
                        std::thread::sleep(std::time::Duration::from_millis(3));
                    }
                    // The speakers were pulled out: nothing comes back.
                    stuck = if wrote { 0 } else { stuck + 1 };
                }
                (self.reset)(out);
                for i in 0..PIECES {
                    (self.unprepare)(out, headers_at.add(i), size);
                }
                (self.close)(out);
            }
            drop(headers);
            drop(data);
            good
        }
    }

    #[test]
    fn as_windows_lays_them_out() {
        assert_eq!((size_of::<Format>(), size_of::<Header>()), (18, 48));
        assert!(Speaker::find().is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudness(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn they_are_loud_and_end_quietly() {
        for (what, secs, least) in [(Sound::Launch, 3.0, 0.5), (Sound::Rocket, 1.1, 0.4), (Sound::Gun, 0.34, 0.3), (Sound::Lock, 0.16, 0.15)] {
            let s = samples(what);
            assert_eq!(s.len(), (secs * RATE as f32) as usize);
            assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{what:?}");
            // Its loudest tenth of a second.
            let top = s.chunks(RATE as usize / 10).map(loudness).fold(0.0, f32::max);
            assert!(top > least, "{what:?} {top}");
            assert!(s[s.len() - 1].abs() < 0.01 && s[0].abs() < 0.95, "{what:?}");
        }
    }

    /// Also when the gun fires on and its shots lie over each other.
    #[test]
    fn they_are_played_softly() {
        let heard = |what: Sound, loud: f32, every: usize| {
            let (mut m, mut all) = (Mixer::default(), Vec::new());
            for i in 0..20 {
                if i % every == 0 {
                    m.add(what, loud, 0.0, 1.0);
                }
                let mut out = vec![0i16; 2 * RATE as usize / 10];
                m.fill(&mut out);
                all.extend(out.iter().map(|s| f32::from(*s) / 32768.0));
            }
            loudness(&all)
        };
        for (what, loud, every) in [(Sound::Gun, 0.62, 1), (Sound::Rocket, 0.8, 2), (Sound::Launch, 1.0, 20), (Sound::Lock, 1.0, 20)] {
            let (was, is) = (heard(what, loud, every), heard(what, loud * soft(what), every));
            assert!((0.2..0.45).contains(&(is / was)), "{what:?}: {is} of {was}");
        }
    }

    #[test]
    fn several_at_once_and_then_none() {
        let mut m = Mixer::default();
        let mut out = vec![0i16; 2 * 4410];
        assert!(!m.fill(&mut out) && out.iter().all(|s| *s == 0));
        for i in 0..60 {
            m.add(Sound::Gun, 1.0, if i % 2 == 0 { -1.0 } else { 1.0 }, 1.0);
        }
        assert_eq!(m.voices.len(), MOST);
        assert!(m.fill(&mut out) && out.iter().any(|s| s.abs() > 20000));
        for _ in 0..4 {
            m.fill(&mut out);
        }
        assert!(m.voices.is_empty() && !m.fill(&mut out));
        // One side is louder than the other, and neither is silent.
        m.add(Sound::Launch, 0.5, 1.0, 1.0);
        m.fill(&mut out);
        let side = |k: usize| out.iter().skip(k).step_by(2).map(|s| f64::from(*s).abs()).sum::<f64>();
        assert!(side(1) > side(0) * 1.5 && side(0) > 0.0);
    }
}
