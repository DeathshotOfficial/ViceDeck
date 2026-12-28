// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Identify the host separately from the title. Some launchers put their
//! renderer in a DLL, and some install the runtime away from the launcher.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Port {
    Legacy,
    Tequila,
    Suspect,
    Lmb,
}

impl Port {
    pub fn subdir(self) -> &'static str {
        match self {
            Self::Legacy => "",
            Self::Tequila => "tequila",
            Self::Suspect => "suspect",
            Self::Lmb => "lmb",
        }
    }

    pub fn launcher_keys(self) -> bool {
        matches!(self, Self::Suspect | Self::Lmb)
    }
}

/// A classic larp.exe still uses an image DLL. Only the converted one
/// ships with the native HAL and runtime in the same directory.
pub fn lmb_native(dir: &Path) -> bool {
    dir.join("larp_hal.dll").is_file()
        && ["larp_runtime.dll", "larp_runtime_znver5.dll"]
            .iter()
            .any(|n| dir.join(n).is_file())
}

pub fn current() -> Port {
    static PORT: OnceLock<Port> = OnceLock::new();
    *PORT.get_or_init(|| {
        if super::tequila::current().is_some() {
            return Port::Tequila;
        }
        let Ok(exe) = std::env::current_exe() else {
            return Port::Legacy;
        };
        let Some(dir) = exe.parent() else {
            return Port::Legacy;
        };
        if dir.join("victory-suspect.exe").is_file() {
            Port::Suspect
        } else if lmb_native(dir) {
            Port::Lmb
        } else {
            Port::Legacy
        }
    })
}

pub fn native() -> bool {
    current() == Port::Lmb || super::tequila::current().is_some_and(|t| t.native)
}

/// Leave F4 and Insert to the bundled VISE menu.
pub fn separate_toggle() -> bool {
    current().launcher_keys()
}

pub fn toggle_label() -> &'static str {
    if separate_toggle() { "Ctrl+M" } else { "F4" }
}

#[cfg(windows)]
pub fn runtime_base() -> usize {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    if current() != Port::Lmb {
        return super::tequila::runtime_base();
    }
    // SAFETY: only query already loaded modules with terminated wide names.
    for name in [
        windows_sys::w!("larp_runtime.dll"),
        windows_sys::w!("larp_runtime_znver5.dll"),
    ] {
        let module = unsafe { GetModuleHandleW(name) };
        if !module.is_null() {
            return module as usize;
        }
    }
    0
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn lmb_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir.file_name()?.eq_ignore_ascii_case("bin")
        && dir.parent()?.join("larp-launcher.exe").is_file()
    {
        return Some(dir.parent()?.to_owned());
    }
    Some(dir.to_owned())
}

pub fn data_dir() -> Option<PathBuf> {
    match current() {
        Port::Suspect => env_path("SUSPECT_DATA_DIR")
            .or_else(|| env_path("LOCALAPPDATA").map(|p| p.join("VIctorySuspect/data"))),
        Port::Lmb => env_path("LARP_DATA_DIR").or_else(|| lmb_root().map(|p| p.join("data"))),
        Port::Tequila => {
            env_path("LARP_DATA_DIR").or_else(|| super::tequila::current().map(|t| t.data.clone()))
        }
        Port::Legacy => None,
    }
}

pub fn controls_file() -> Option<PathBuf> {
    match current() {
        Port::Suspect => Some(data_dir()?.join("suspect.toml")),
        Port::Lmb => env_path("LARP_CONFIG").or_else(|| lmb_root().map(|p| p.join("lmb.toml"))),
        _ => None,
    }
}
