// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the PC is doing, read without any driver of our own: Windows'
//! counters, and NVIDIA's management library when the card has one.

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Frames that reach the screen, frame generation's among them.
    pub fps: Option<f32>,
    /// Frames the game makes itself.
    pub fps_game: Option<f32>,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    /// Used and total, GB.
    pub ram: Option<(f32, f32)>,
    pub vram: Option<(f32, f32)>,
    pub gpu_temp: Option<f32>,
    pub gpu_power: Option<f32>,
    pub gpu_clock: Option<f32>,
}

impl Sample {
    pub const NONE: Sample = Sample {
        fps: None, fps_game: None, cpu: None, gpu: None, ram: None, vram: None, gpu_temp: None, gpu_power: None, gpu_clock: None,
    };
}

#[cfg(windows)]
fn rate(last: &mut Option<(u64, std::time::Instant)>, count: u64) -> Option<f32> {
    let now = (count, std::time::Instant::now());
    let was = last.replace(now)?;
    let dt = (now.1 - was.1).as_secs_f32();
    (now.0 > was.0 && dt > 0.05).then(|| (now.0 - was.0) as f32 / dt)
}

/// Keeps what the rates are measured from.
#[derive(Default)]
pub struct Reader {
    cpu: Option<(u64, u64)>,
    frames: Option<(u64, std::time::Instant)>,
    shown: Option<(u64, std::time::Instant)>,
}

#[cfg(windows)]
impl Reader {
    pub fn read(&mut self) -> Sample {
        let mut s = Sample { cpu: self.cpu(), ram: ram(), fps_game: self.fps(), ..Sample::default() };
        // Never less than the game makes: then the count is not what it was
        // taken for, or a menu shows still pictures.
        s.fps = match (self.shown(), s.fps_game) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        if let Some(n) = nvml::read() {
            s.gpu = n.load;
            s.vram = n.memory;
            s.gpu_temp = n.temp;
            s.gpu_power = n.power;
            s.gpu_clock = n.clock;
        }
        if s.gpu.is_none() {
            s.gpu = crate::sysinfo::gpu3d_percent();
        }
        if s.vram.is_none() {
            let total = crate::sysinfo::components().gpu_vram_gb;
            s.vram = crate::sysinfo::gpu_vram_used_gb().filter(|_| total > 0.0).map(|u| (u.min(total), total));
        }
        s
    }

    fn fps(&mut self) -> Option<f32> {
        rate(&mut self.frames, crate::game::frames())
    }

    fn shown(&mut self) -> Option<f32> {
        rate(&mut self.shown, super::shown::count()?).filter(|v| *v < 2000.0)
    }

    fn cpu(&mut self) -> Option<f32> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut idle, mut kernel, mut user) = (zero, zero, zero);
        // SAFETY: three valid out structs.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return None;
        }
        let n = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
        // Kernel time includes idle time.
        let now = (n(idle), n(kernel) + n(user));
        let last = self.cpu.replace(now)?;
        let (idle, all) = (now.0.saturating_sub(last.0), now.1.saturating_sub(last.1));
        (all > 0).then(|| (100.0 * (1.0 - idle as f32 / all as f32)).clamp(0.0, 100.0))
    }
}

#[cfg(not(windows))]
impl Reader {
    pub fn read(&mut self) -> Sample {
        Sample::default()
    }
}

#[cfg(windows)]
fn ram() -> Option<(f32, f32)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain struct whose length field says its size.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return None;
        }
        let gb = |b: u64| b as f32 / 1_073_741_824.0;
        Some((gb(m.ullTotalPhys - m.ullAvailPhys), gb(m.ullTotalPhys)))
    }
}

#[cfg(windows)]
mod nvml {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

    type Dev = *mut c_void;
    type U32Fn = unsafe extern "C" fn(Dev, *mut u32) -> i32;
    type KindFn = unsafe extern "C" fn(Dev, u32, *mut u32) -> i32;
    type PairFn = unsafe extern "C" fn(Dev, *mut [u32; 2]) -> i32;
    type MemFn = unsafe extern "C" fn(Dev, *mut [u64; 3]) -> i32;

    struct Lib {
        device: usize,
        load: Option<PairFn>,
        memory: Option<MemFn>,
        temp: Option<KindFn>,
        power: Option<U32Fn>,
        clock: Option<KindFn>,
    }

    pub struct Reading {
        pub load: Option<f32>,
        pub memory: Option<(f32, f32)>,
        pub temp: Option<f32>,
        pub power: Option<f32>,
        pub clock: Option<f32>,
    }

    fn open() -> Option<Lib> {
        let name: Vec<u16> = "nvml.dll".encode_utf16().chain([0]).collect();
        // SAFETY: loaded from System32 alone, never from the game's folder;
        // each export is given the signature nvml.h declares. The library
        // stays loaded for the process's life, as its handles do.
        unsafe {
            let lib = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if lib.is_null() {
                return None;
            }
            macro_rules! export {
                ($n:literal, $t:ty) => {
                    GetProcAddress(lib, concat!($n, "\0").as_ptr())
                        .map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(f))
                };
            }
            let init = export!("nvmlInit_v2", unsafe extern "C" fn() -> i32)?;
            let by_index = export!("nvmlDeviceGetHandleByIndex_v2", unsafe extern "C" fn(u32, *mut Dev) -> i32)?;
            let mut device: Dev = std::ptr::null_mut();
            if init() != 0 || by_index(0, &mut device) != 0 || device.is_null() {
                return None;
            }
            Some(Lib {
                device: device as usize,
                load: export!("nvmlDeviceGetUtilizationRates", PairFn),
                memory: export!("nvmlDeviceGetMemoryInfo", MemFn),
                temp: export!("nvmlDeviceGetTemperature", KindFn),
                power: export!("nvmlDeviceGetPowerUsage", U32Fn),
                clock: export!("nvmlDeviceGetClockInfo", KindFn),
            })
        }
    }

    pub fn read() -> Option<Reading> {
        static LIB: OnceLock<Option<Lib>> = OnceLock::new();
        let l = LIB.get_or_init(open).as_ref()?;
        let d = l.device as Dev;
        let (mut pair, mut mem, mut v) = ([0u32; 2], [0u64; 3], 0u32);
        // SAFETY: the device came from this library; every out value is as
        // large as nvml.h says (two u32, three u64, one u32).
        unsafe {
            Some(Reading {
                load: l.load.filter(|f| f(d, &mut pair) == 0).map(|_| pair[0] as f32),
                // Total, free, used.
                memory: l.memory.filter(|f| f(d, &mut mem) == 0).map(|_| {
                    (mem[2] as f32 / 1_073_741_824.0, mem[0] as f32 / 1_073_741_824.0)
                }),
                temp: l.temp.filter(|f| f(d, 0, &mut v) == 0).map(|_| v as f32),
                power: l.power.filter(|f| f(d, &mut v) == 0).map(|_| v as f32 / 1000.0),
                clock: l.clock.filter(|f| f(d, 0, &mut v) == 0).map(|_| v as f32),
            })
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn readings_are_sane() {
        let mut r = super::Reader::default();
        r.read();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let at = std::time::Instant::now();
        let s = r.read();
        println!("one reading took {:?}: {s:?}", at.elapsed());
        assert!(s.cpu.is_some_and(|v| (0.0..=100.0).contains(&v)));
        assert!(s.ram.is_some_and(|(u, t)| u > 0.0 && u < t));
        if let Some((u, t)) = s.vram {
            assert!(u >= 0.0 && u <= t && t < 200.0);
        }
        assert!(s.gpu_temp.is_none_or(|t| (1.0..120.0).contains(&t)));
    }
}
