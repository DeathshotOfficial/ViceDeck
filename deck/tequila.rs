// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Both Tequila renderers use the launcher's paths and mods directory.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Input, file services and rendering live outside the game in native mode.
#[cfg(windows)]
pub fn runtime_base() -> usize {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let name = if current().is_some_and(|t| t.native) {
        windows_sys::w!("tequila_native.dll")
    } else {
        std::ptr::null()
    };
    // SAFETY: the host keeps its runtime mapped for the life of the process.
    unsafe { GetModuleHandleW(name) as usize }
}

pub fn root(dir: &Path) -> Option<&Path> {
    let native = dir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("native"));
    let root = if native
        && (dir.join("tequila_native.dll").is_file()
            || dir
                .parent()
                .is_some_and(|p| p.join("tequila.exe").is_file()))
    {
        dir.parent()?
    } else {
        dir
    };
    root.join("tequila.exe").is_file().then_some(root)
}

pub struct Paths {
    pub native: bool,
    pub bindings: PathBuf,
    pub data: PathBuf,
}

impl Paths {
    fn read(root: &Path, native: bool) -> Self {
        let config = std::fs::read(root.join("launcher-config.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        let configured = |key: &str| {
            let value = config.as_ref()?.get("paths")?.get(key)?.as_str()?;
            (!value.is_empty()).then(|| root.join(value))
        };
        let bindings = configured("bindings")
            .or_else(|| configured("gameDir").map(|d| d.join("bindings.ini")))
            .unwrap_or_else(|| root.join("bindings.ini"));
        let data = configured("dataDir").unwrap_or_else(|| root.join("data"));
        Self {
            native,
            bindings,
            data,
        }
    }
}

pub fn current() -> Option<&'static Paths> {
    static PATHS: OnceLock<Option<Paths>> = OnceLock::new();
    PATHS
        .get_or_init(|| {
            let exe = std::env::current_exe().ok()?;
            let dir = exe.parent()?;
            // The native launcher may temporarily present a different host name
            // while loading mods. The native directory and library still identify it.
            if !exe.file_name()?.eq_ignore_ascii_case("tequila.exe")
                && !(dir.file_name()?.eq_ignore_ascii_case("native")
                    && dir.join("tequila_native.dll").is_file())
            {
                return None;
            }
            let root = root(dir)?;
            Some(Paths::read(root, root != dir))
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_paths_are_shared_and_explicit_bindings_win() {
        let home = std::env::temp_dir().join(format!("vicedeck-paths-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let config = home.join("launcher-config.json");
        std::fs::write(
            &config,
            r#"{"paths":{"gameDir":"Game","bindings":"","dataDir":"My Data"}}"#,
        )
        .unwrap();
        let paths = Paths::read(&home, true);
        assert_eq!(paths.bindings, home.join("Game/bindings.ini"));
        assert_eq!(paths.data, home.join("My Data"));
        std::fs::write(
            &config,
            r#"{"paths":{"gameDir":"Game","bindings":"my keys.ini"}}"#,
        )
        .unwrap();
        let paths = Paths::read(&home, false);
        assert_eq!(paths.bindings, home.join("my keys.ini"));
        assert_eq!(paths.data, home.join("data"));
        std::fs::remove_file(config).unwrap();
        std::fs::remove_dir(home).unwrap();
    }
}
