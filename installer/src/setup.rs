// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the installer does to the game's folder. No window here.
//!
//! Tequila, Suspect and native LMB each load one mod.
//! On legacy ports a trainer sits in three places, and whichever loads first runs:
//! its own file in `mods`, and copies named `winmm.dll` and
//! `version.dll` beside the game. All three change together or not at all.
//! A file that is not the trainer is never touched.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use cptn_trainer_menu::deck::{runtime::{self, Port}, tequila};

const SLOTS: [&str; 3] = ["mods/ViceDeck.dll", "winmm.dll", "version.dll"];
/// The original's own file, and ViceDeck's before it had its own name. Both
/// in the folder would mean two trainers.
const FORMER: &str = "mods/CptnTrainer.dll";
const PLACES: [&str; 4] = [SLOTS[0], SLOTS[1], SLOTS[2], FORMER];
const MOD_PLACES: [&str; 2] = [SLOTS[0], FORMER];
const SUSPECT_PLACES: [&str; 2] = ["plugins/ViceDeck.asi", FORMER];
const RUNNERS: [&str; 2] = ["vodka.exe", "larp.exe"];
/// What only ViceDeck's trainer carries: its settings file's name, and the
/// About text of its first builds.
const OURS: [&[u8]; 2] = [b"ViceDeck-Setting.toml", b"ViceDeck, a UI for CptnMath"];
// Neither ending is one the game loads from its mods folder.
const NEW: &str = "vicedeck-new";
const OLD: &str = "vicedeck-old";

pub const CLOSE_GAME: &str = "The game is still running. Close it, then try again.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The very build this installer carries.
    Current,
    /// Another build of ViceDeck.
    Older,
    Original,
    /// Somebody else's file.
    Foreign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    NoFolder,
    Nothing,
    Original,
    /// ViceDeck, but not this build or not in every place.
    Outdated,
    Installed,
}

pub struct Setup {
    /// `%LOCALAPPDATA%`.
    pub local: PathBuf,
    pub dll: &'static [u8],
    pub folder: Option<PathBuf>,
    port: Port,
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// The names a 64-bit DLL exports; empty when the file is not a sound one.
fn exports(b: &[u8]) -> Vec<&[u8]> {
    fn read(b: &[u8]) -> Option<Vec<&[u8]>> {
        let u32at = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
        let u16at = |at: usize| Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize);
        let pe = u32at(0x3C)?;
        if u32at(pe)? != 0x4550 || u16at(pe + 24)? != 0x20B {
            return None;
        }
        let (count, first) = (u16at(pe + 6)?.min(96), pe + 24 + u16at(pe + 20)?);
        let file = |rva: usize| {
            (0..count).find_map(|i| {
                let s = first + i * 40;
                let (size, va) = (u32at(s + 8)?.max(u32at(s + 16)?), u32at(s + 12)?);
                (rva >= va && rva < va + size).then(|| Some(u32at(s + 20)? + rva - va))?
            })
        };
        let dir = file(u32at(pe + 24 + 112)?)?;
        let names = file(u32at(dir + 32)?)?;
        Some(
            (0..u32at(dir + 24)?.min(8192))
                .filter_map(|i| {
                    let at = file(u32at(names + i * 4)?)?;
                    let name = b.get(at..(at + 64).min(b.len()))?;
                    Some(&name[..name.iter().position(|c| *c == 0)?])
                })
                .collect(),
        )
    }
    read(b).unwrap_or_default()
}

pub fn kind(bytes: &[u8], current: &[u8]) -> Kind {
    if bytes == current {
        return Kind::Current;
    }
    // The trainer alone answers for both system files at once.
    let names = exports(bytes);
    if !(names.contains(&b"timeBeginPeriod".as_slice()) && names.contains(&b"GetFileVersionInfoW".as_slice())) {
        Kind::Foreign
    } else if OURS.iter().any(|o| contains(bytes, o)) {
        Kind::Older
    } else {
        Kind::Original
    }
}

fn with(path: &Path, end: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".");
    p.push(end);
    p.into()
}

fn plain(what: &str, e: io::Error) -> String {
    match e.raw_os_error() {
        // In use, or mapped by a running program.
        Some(32 | 33 | 1224) => CLOSE_GAME.into(),
        Some(5) => format!("Windows did not allow it ({what}). If the game is open, close it; otherwise your antivirus may be blocking the file."),
        Some(112) => "The disk is full.".into(),
        Some(225 | 226) => "Your antivirus blocked the file.".into(),
        _ => format!("{what}: {e}"),
    }
}

// Suspect's launcher and selected runtime can live on different drives.
fn selected_suspect(local: &Path) -> Option<PathBuf> {
    let home = local.join("VIctorySuspect");
    let config = fs::read(home.join("launcher/config.json")).ok()?;
    let doc: serde_json::Value = serde_json::from_slice(&config).ok()?;
    let tag = doc.get("selected")?.as_str()?;
    if !tag.starts_with('v') || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) {
        return None;
    }
    let dir = home.join("versions").join(tag);
    dir.join("victory-suspect.exe").is_file().then_some(dir)
}

fn runtime_folder(dir: &Path, local: &Path) -> Option<(PathBuf, Port)> {
    if let Some(root) = tequila::root(dir) {
        return Some((root.to_owned(), Port::Tequila));
    }
    if dir.join("victory-suspect.exe").is_file() {
        return Some((dir.to_owned(), Port::Suspect));
    }
    if dir.join("VIctory-Suspect-Launcher.exe").is_file() {
        return Some((selected_suspect(local)?, Port::Suspect));
    }
    for root in [dir.to_owned(), dir.join("bin")] {
        if runtime::lmb_native(&root) && ["larp.exe", "larp-znver5.exe"].iter().any(|n| root.join(n).is_file()) {
            return Some((root, Port::Lmb));
        }
    }
    RUNNERS.iter().any(|r| dir.join(r).is_file()).then(|| (dir.to_owned(), Port::Legacy))
}

/// Puts `files` in place (`None`: takes the file away) together: when one
/// cannot be done, those already done are put back.
fn swap(files: &[(PathBuf, Option<&[u8]>)]) -> Result<(), String> {
    for (path, _) in files {
        if path.is_file()
            && let Err(e) = fs::OpenOptions::new().write(true).open(path)
        {
            return Err(plain("checking the current file", e));
        }
    }
    let clean = |end: &str| files.iter().for_each(|(p, _)| drop(fs::remove_file(with(p, end))));
    // Everything is on the disk before anything changes.
    for (path, bytes) in files {
        if let Some(bytes) = bytes {
            let made = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(with(path, NEW), bytes))
                .and_then(|()| fs::read(with(path, NEW)));
            match made {
                Ok(back) if back == *bytes => {}
                Ok(_) => {
                    clean(NEW);
                    return Err("The file did not arrive whole. Your antivirus may be blocking it.".into());
                }
                Err(e) => {
                    clean(NEW);
                    return Err(plain("copying the trainer", e));
                }
            }
        }
    }
    let mut done: Vec<&PathBuf> = Vec::new();
    let mut failed = None;
    for (path, bytes) in files {
        let step = || -> io::Result<()> {
            if path.is_file() {
                fs::rename(path, with(path, OLD))?;
            }
            if bytes.is_some() {
                fs::rename(with(path, NEW), path)?;
            }
            Ok(())
        };
        done.push(path);
        if let Err(e) = step() {
            failed = Some(e);
            break;
        }
    }
    if let Some(e) = failed {
        for path in done {
            let old = with(path, OLD);
            if old.is_file() {
                let _ = fs::rename(old, path);
            } else if files.iter().any(|(p, b)| p == path && b.is_some()) && !with(path, NEW).is_file() {
                // Nothing was here before.
                let _ = fs::remove_file(path);
            }
        }
        clean(NEW);
        return Err(plain("replacing the trainer", e));
    }
    clean(OLD);
    Ok(())
}

impl Setup {
    pub fn new(local: PathBuf, dll: &'static [u8]) -> Setup {
        let mut s = Setup { local, dll, folder: None, port: Port::Legacy };
        if let Some((root, port)) = s.find() {
            s.folder = Some(root);
            s.port = port;
        }
        s
    }

    fn places(&self) -> &'static [&'static str] {
        match self.port {
            Port::Legacy => &PLACES,
            Port::Tequila | Port::Lmb => &MOD_PLACES,
            Port::Suspect => &SUSPECT_PLACES,
        }
    }

    pub fn uses_ctrl_m(&self) -> bool {
        self.port.launcher_keys()
    }

    fn note(&self) -> PathBuf {
        self.local.join("ViceDeck").join("game-folder.txt")
    }

    fn kept(&self) -> PathBuf {
        let dir = self.local.join("ViceDeck").join("original");
        dir.join(self.port.subdir())
    }

    /// The last folder used, the original installer's, the launcher's own.
    fn find(&self) -> Option<(PathBuf, Port)> {
        let lines = |p: PathBuf| fs::read_to_string(p).unwrap_or_default();
        let known = lines(self.note()) + "\n" + &lines(self.local.join("victory/CptnTrainer/injector-install.txt"));
        known
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .filter(|p| p.is_absolute())
            .chain([self.local.join("AmericasLauncher\\sources\\vodka\\target\\release")])
            .chain(selected_suspect(&self.local))
            .find_map(|p| runtime_folder(&p, &self.local))
    }

    pub fn choose(&mut self, dir: PathBuf) -> Result<(), String> {
        // One level off either way is an easy slip.
        let tries = [Some(dir.clone()), dir.parent().map(Path::to_owned), Some(dir.join("target\\release"))];
        let Some((found, port)) = tries.iter().flatten().find_map(|d| runtime_folder(d, &self.local)) else {
            if dir.join("larp-launcher.exe").is_file() {
                return Err("Finish LarpMoreBetter Native Setup, then choose the install folder containing larp.exe.".into());
            }
            return Err("Choose the Suspect launcher or the folder with victory-suspect.exe, tequila.exe, vodka.exe or larp.exe.".into());
        };
        if let Some(p) = self.note().parent() {
            let _ = fs::create_dir_all(p);
        }
        let _ = fs::write(self.note(), found.to_string_lossy().as_bytes());
        self.port = port;
        self.folder = Some(found);
        Ok(())
    }

    fn slots(&self) -> Vec<(PathBuf, Option<Vec<u8>>, Option<Kind>)> {
        let Some(dir) = &self.folder else { return Vec::new() };
        self.places()
            .iter()
            .map(|s| {
                let path = dir.join(s.replace('/', "\\"));
                let bytes = fs::read(&path).ok();
                let kind = if path.is_file() {
                    // Unreadable is not ours to judge.
                    Some(bytes.as_deref().map_or(Kind::Foreign, |b| kind(b, self.dll)))
                } else {
                    None
                };
                (path, bytes, kind)
            })
            .collect()
    }

    pub fn state(&self) -> State {
        if self.folder.is_none() {
            return State::NoFolder;
        }
        let kinds: Vec<_> = self.slots().into_iter().map(|s| s.2).collect();
        let any = |k| kinds.contains(&Some(k));
        // A foreign winmm or version stays: the other places carry us.
        let full = kinds[0] == Some(Kind::Current)
            && kinds[1..kinds.len()-1].iter().all(|k| matches!(k, Some(Kind::Current | Kind::Foreign)))
            && matches!(kinds.last(), Some(None | Some(Kind::Foreign)));
        if full {
            State::Installed
        } else if any(Kind::Current) || any(Kind::Older) {
            State::Outdated
        } else if any(Kind::Original) {
            State::Original
        } else {
            State::Nothing
        }
    }

    /// `state` from names and sizes alone, at once. Windows checks a file it has
    /// not seen for seconds before anybody may read it, and `state` reads them
    /// all. `None` when only their contents tell.
    pub fn guess(&self) -> Option<State> {
        let Some(dir) = &self.folder else { return Some(State::NoFolder) };
        let size = |n: &str| fs::metadata(dir.join(n.replace('/', "\\"))).ok().filter(|m| m.is_file()).map(|m| m.len());
        let sizes: Vec<_> = self.places().iter().map(|name| size(name)).collect();
        match sizes.as_slice() {
            all if all.iter().all(Option::is_none) => Some(State::Nothing),
            // Its own name, and not this build.
            [Some(n), ..] if *n != self.dll.len() as u64 => Some(State::Outdated),
            _ => None,
        }
    }

    pub fn has_original(&self) -> bool {
        self.kept().join("CptnTrainer.dll").is_file()
    }

    pub fn install(&self) -> Result<(), String> {
        // Moved or deleted since it was found.
        if let Some(dir) = &self.folder {
            if runtime_folder(dir, &self.local) != Some((dir.clone(), self.port)) {
                return Err("The runtime has changed. Choose the Suspect, tequila.exe, vodka.exe or larp.exe folder again.".into());
            }
            if self.port == Port::Suspect && !dir.join("vise_core.dll").is_file() {
                return Err("Enable the Suspect Menu in the launcher first. ViceDeck loads through its VISE plugins folder.".into());
            }
        }
        let slots = self.slots();
        if slots.is_empty() {
            return Err("Choose the game's folder first.".into());
        }
        if slots[0].2 == Some(Kind::Foreign) {
            return Err(format!("Another mod already uses {}. Nothing was changed.", self.places()[0]));
        }
        if let Some((_, Some(bytes), _)) = slots.iter().find(|s| s.2 == Some(Kind::Original)) {
            self.keep(bytes, &slots).map_err(|e| plain("keeping a copy of the original", e))?;
        }
        let files: Vec<_> = slots
            .iter()
            .zip(self.places().iter().copied())
            .filter(|(s, _)| s.2 != Some(Kind::Foreign))
            // The former name is emptied, not filled.
            .map(|(s, n)| (s.0.clone(), (n != FORMER).then_some(self.dll)))
            .filter(|(p, b)| b.is_some() || p.is_file())
            .collect();
        swap(&files)
    }

    /// The original, where it was, and the trainer's settings as they were.
    fn keep(&self, bytes: &[u8], slots: &[(PathBuf, Option<Vec<u8>>, Option<Kind>)]) -> io::Result<()> {
        let to = self.kept();
        fs::create_dir_all(&to)?;
        let new = to.join("CptnTrainer.dll.part");
        fs::write(&new, bytes)?;
        if fs::read(&new)? != bytes {
            return Err(io::Error::other("the copy is not whole"));
        }
        fs::rename(new, to.join("CptnTrainer.dll"))?;
        let places: Vec<_> =
            slots.iter().zip(self.places().iter().copied()).filter(|(s, _)| s.2 == Some(Kind::Original)).map(|(_, n)| n).collect();
        fs::write(to.join("places.txt"), places.join("\n"))?;
        let settings = self.local.join("victory\\CptnTrainer\\CptnTrainer-Setting.toml");
        if settings.is_file() {
            fs::copy(settings, to.join("CptnTrainer-Setting.toml"))?;
        }
        Ok(())
    }

    pub fn restore(&self) -> Result<(), String> {
        let bytes = fs::read(self.kept().join("CptnTrainer.dll")).map_err(|e| plain("reading the kept original", e))?;
        if kind(&bytes, self.dll) != Kind::Original {
            return Err("The kept copy of the original is damaged. Reinstall it with its own launcher.".into());
        }
        let places = fs::read_to_string(self.kept().join("places.txt")).unwrap_or_else(|_| [FORMER, SLOTS[1], SLOTS[2]].join("\n"));
        let files: Vec<_> = self
            .slots()
            .into_iter()
            .zip(self.places().iter().copied())
            .filter(|(s, _)| s.2 != Some(Kind::Foreign))
            .map(|(s, n)| (s.0, places.lines().any(|p| p == n).then_some(bytes.as_slice())))
            .filter(|(p, b)| b.is_some() || p.is_file())
            .collect();
        if files.is_empty() {
            return Err("Choose the game's folder first.".into());
        }
        swap(&files)?;
        self.keys_back()
    }

    /// The game's keys as they were before ViceDeck changed any.
    fn keys_back(&self) -> Result<(), String> {
        if self.port.launcher_keys() {
            return Ok(());
        }
        cptn_trainer_menu::deck::keys::restore_keys(&self.local.join("ViceDeck"), self.port == Port::Tequila)
            .map_err(|e| format!("The trainer is out, but {e}. Check your key bindings in the launcher."))
    }

    /// Takes the trainer out, ours or the original. Other mods stay.
    pub fn remove(&self) -> Result<(), String> {
        let files: Vec<_> = self
            .slots()
            .into_iter()
            .filter(|s| !matches!(s.2, None | Some(Kind::Foreign)))
            .map(|s| (s.0, None))
            .collect();
        swap(&files)?;
        self.keys_back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small real DLL shape: just enough for the exports to be read.
    fn dll(names: &[&str], tail: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut b, 0x3C, 0x40);
        put(&mut b, 0x40, 0x4550);
        b[0x46] = 1;
        b[0x54] = 0xF0;
        b[0x58..0x5A].copy_from_slice(&[0x0B, 0x02]);
        put(&mut b, 0x58 + 112, 0x1000);
        let s = 0x58 + 0xF0;
        put(&mut b, s + 8, 0x1000);
        put(&mut b, s + 12, 0x1000);
        put(&mut b, s + 20, 0x200);
        put(&mut b, 0x200 + 24, names.len() as u32);
        put(&mut b, 0x200 + 32, 0x1040);
        for (i, n) in names.iter().enumerate() {
            put(&mut b, 0x240 + i * 4, 0x1080 + i as u32 * 0x20);
            b[0x280 + i * 0x20..][..n.len()].copy_from_slice(n.as_bytes());
        }
        b.extend_from_slice(tail);
        b
    }

    const BOTH: [&str; 2] = ["timeBeginPeriod", "GetFileVersionInfoW"];

    struct Pc(Setup, Vec<u8>);

    fn pc(name: &str) -> Pc {
        let local = std::env::temp_dir().join(format!("vicedeck-setup-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&local);
        let game = local.join("AmericasLauncher\\sources\\vodka\\target\\release");
        fs::create_dir_all(game.join("mods")).unwrap();
        fs::write(game.join("vodka.exe"), "game").unwrap();
        let new: &'static [u8] = Vec::leak(dll(&BOTH, b"ViceDeck-Setting.toml v2"));
        Pc(Setup::new(local, new), dll(&BOTH, b"original"))
    }

    impl Pc {
        fn put(&self, slot: usize, b: &[u8]) {
            fs::write(self.at(slot), b).unwrap();
        }
        fn at(&self, slot: usize) -> PathBuf {
            self.0.folder.as_ref().unwrap().join(PLACES[slot])
        }
        fn has(&self, slot: usize) -> Option<Vec<u8>> {
            fs::read(self.at(slot)).ok()
        }
        /// Every file under the game's folder but the expected ones.
        fn litter(&self) -> usize {
            let g = self.0.folder.as_ref().unwrap();
            [g.clone(), g.join("mods")].iter().flat_map(|d| fs::read_dir(d).unwrap().flatten())
                .filter(|e| e.file_name().to_string_lossy().contains("vicedeck-")).count()
        }
    }

    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.local);
        }
    }

    #[test]
    fn the_original_is_replaced_everywhere_and_comes_back() {
        let p = pc("swap");
        (1..4).for_each(|i| p.put(i, &p.1));
        assert_eq!(p.0.state(), State::Original);
        p.0.install().unwrap();
        assert_eq!(p.0.state(), State::Installed);
        assert!((0..3).all(|i| p.has(i).as_deref() == Some(p.0.dll)));
        assert!(p.has(3).is_none(), "never two trainers side by side");
        // Installing again must not mistake ours for the original.
        p.0.install().unwrap();
        p.0.restore().unwrap();
        assert!((1..4).all(|i| p.has(i).as_ref() == Some(&p.1)));
        assert!(p.has(0).is_none());
        assert_eq!((p.0.state(), p.litter()), (State::Original, 0));
    }

    #[test]
    fn suspect_launcher_uses_selected_vise_folder_and_preserves_the_menu() {
        let mut p = pc("suspect");
        let launcher = p.0.local.join("My launcher");
        let home = p.0.local.join("VIctorySuspect");
        let version = home.join("versions/v2.4.0");
        fs::create_dir_all(&launcher).unwrap();
        fs::create_dir_all(home.join("launcher")).unwrap();
        fs::create_dir_all(version.join("plugins")).unwrap();
        fs::write(launcher.join("VIctory-Suspect-Launcher.exe"), "launcher").unwrap();
        fs::write(version.join("victory-suspect.exe"), "game").unwrap();
        let config = home.join("launcher/config.json");
        fs::write(&config, r#"{"selected":"v2/../v2.4.0"}"#).unwrap();
        assert!(p.0.choose(launcher.clone()).is_err());
        fs::write(&config, r#"{"selected":"v2.4.0"}"#).unwrap();
        p.0.choose(launcher.clone()).unwrap();
        assert_eq!(p.0.folder.as_ref(), Some(&version));
        assert!(p.0.install().is_err());
        fs::write(version.join("vise_core.dll"), "vise").unwrap();
        let menu = version.join("plugins/vise-menu.asi");
        fs::write(&menu, "menu").unwrap();
        p.0.install().unwrap();
        let plugin = version.join("plugins/ViceDeck.asi");
        assert_eq!(fs::read(&plugin).unwrap(), p.0.dll);
        assert_eq!(p.0.state(), State::Installed);
        assert!(p.0.uses_ctrl_m() && !version.join("winmm.dll").exists());
        assert!(!launcher.join("mods").exists());
        p.0.remove().unwrap();
        assert!(!plugin.exists());
        assert_eq!(fs::read(menu).unwrap(), b"menu");
    }

    #[test]
    fn native_lmb_needs_setup_and_uses_only_a_mod() {
        let mut p = pc("lmb");
        let root = p.0.local.join("LMB");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("larp-launcher.exe"), "launcher").unwrap();
        assert!(p.0.choose(root.clone()).unwrap_err().contains("Native Setup"));
        for file in ["larp.exe", "larp_runtime.dll", "larp_hal.dll"] {
            fs::write(root.join(file), "game").unwrap();
        }
        p.0.choose(root.clone()).unwrap();
        assert_eq!(p.0.port, Port::Lmb);
        p.0.install().unwrap();
        assert_eq!(p.0.state(), State::Installed);
        assert!(!root.join("winmm.dll").exists() && !root.join("version.dll").exists());
        assert_eq!(p.has(0).as_deref(), Some(p.0.dll));
        p.0.remove().unwrap();
        assert_eq!(p.0.state(), State::Nothing);
    }

    #[test]
    fn tequila_uses_one_shared_mod_and_leaves_other_ports_alone() {
        let mut p = pc("tequila");
        let vodka = p.0.folder.clone().unwrap();
        p.put(3, &p.1);
        p.0.install().unwrap();
        let root = p.0.local.join("Tequila");
        fs::create_dir_all(root.join("native")).unwrap();
        fs::write(root.join("tequila.exe"), "classic").unwrap();
        fs::write(root.join("native/tequila.exe"), "native").unwrap();
        fs::write(root.join("native/tequila_native.dll"), "runtime").unwrap();
        fs::write(root.join("version.dll"), "other mod").unwrap();
        p.0.choose(root.join("native")).unwrap();
        assert_eq!(p.0.folder.as_ref(), Some(&root));
        assert!(!p.0.has_original());
        assert_eq!(p.0.guess(), Some(State::Nothing));
        p.0.install().unwrap();
        assert_eq!(p.0.state(), State::Installed);
        assert_eq!(p.has(0).as_deref(), Some(p.0.dll));
        assert!(!root.join("native/mods").exists());
        assert!(!root.join("winmm.dll").exists());
        assert_eq!(p.has(2).unwrap(), b"other mod");
        p.0.choose(root.join("mods")).unwrap();
        let reopened = Setup::new(p.0.local.clone(), p.0.dll);
        assert_eq!(reopened.state(), State::Installed);
        reopened.remove().unwrap();
        assert_eq!(p.0.state(), State::Nothing);
        let original = dll(&BOTH, b"Tequila trainer");
        p.put(3, &original);
        p.0.install().unwrap();
        assert!(p.has(3).is_none());
        p.0.restore().unwrap();
        assert_eq!(p.has(3), Some(original));
        assert!(p.has(0).is_none());
        assert!(!root.join("winmm.dll").exists());
        assert_eq!(p.has(2).unwrap(), b"other mod");
        p.0.choose(vodka).unwrap();
        p.0.restore().unwrap();
        assert_eq!(p.has(3).as_ref(), Some(&p.1));
    }

    #[test]
    fn a_fresh_game_installs_and_removes_clean() {
        let p = pc("fresh");
        assert_eq!(p.0.state(), State::Nothing);
        p.0.install().unwrap();
        assert_eq!(p.0.state(), State::Installed);
        assert!(!p.0.has_original());
        p.0.remove().unwrap();
        assert!((0..3).all(|i| p.has(i).is_none()));
        assert_eq!((p.0.state(), p.litter()), (State::Nothing, 0));
        assert!(p.0.folder.as_ref().unwrap().join("vodka.exe").is_file());
    }

    #[test]
    fn other_mods_are_never_touched() {
        let p = pc("foreign");
        let other = dll(&["timeBeginPeriod"], b"someone else");
        p.put(1, &other);
        p.put(3, &p.1);
        p.0.install().unwrap();
        assert_eq!(p.0.state(), State::Installed);
        p.0.remove().unwrap();
        assert_eq!(p.has(1).as_ref(), Some(&other));
        p.put(0, b"not a dll");
        assert!(p.0.install().is_err());
        assert_eq!(p.has(0).unwrap(), b"not a dll");
        assert!(p.has(2).is_none());
    }

    /// The running game holds its files: nothing at all may change.
    /// What shows before any file is read must be what reading them says.
    #[test]
    fn the_quick_look_agrees_with_the_long_one() {
        let p = pc("guess");
        let same = |s: State| assert!(p.0.guess().is_none_or(|g| g == s) && p.0.state() == s, "{s:?}");
        same(State::Nothing);
        assert_eq!(p.0.guess(), Some(State::Nothing));
        p.0.install().unwrap();
        same(State::Installed);
        let older = [p.0.dll, b"an older one".as_slice()].concat();
        (0..3).for_each(|i| p.put(i, &older));
        same(State::Outdated);
        assert_eq!(p.0.guess(), Some(State::Outdated));
    }

    #[test]
    fn a_folder_without_the_game_gets_nothing() {
        let mut p = pc("wrong");
        let game = p.0.folder.clone().unwrap();
        let other = p.0.local.join("Holiday pictures");
        fs::create_dir_all(&other).unwrap();
        // The launcher beside the game is not the game.
        fs::write(other.join("vodka-launcher.exe"), "launcher").unwrap();
        assert!(p.0.choose(other.clone()).unwrap_err().contains("vodka.exe"));
        assert_eq!(p.0.folder.as_ref(), Some(&game));
        // Gone after it was found: refused too, and nothing is made there.
        fs::remove_file(game.join("vodka.exe")).unwrap();
        assert!(p.0.install().unwrap_err().contains("vodka.exe"));
        assert!((0..4).all(|i| p.has(i).is_none()));
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);
    }

    #[test]
    fn a_running_game_changes_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let p = pc("running");
        (0..3).for_each(|i| p.put(i, &p.1));
        // Read shared, neither write nor delete: how a loaded DLL is held.
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(p.at(2)).unwrap();
        assert_eq!(p.0.install().unwrap_err(), CLOSE_GAME);
        assert!((0..3).all(|i| p.has(i).as_ref() == Some(&p.1)));
        assert_eq!(p.litter(), 0);
        drop(held);
        p.0.install().unwrap();
    }

    #[test]
    fn a_failure_halfway_puts_everything_back() {
        let p = pc("halfway");
        (0..2).for_each(|i| p.put(i, &p.1));
        // A folder where the third file belongs cannot be replaced by one.
        fs::create_dir_all(p.at(2).join("x")).unwrap();
        assert!(p.0.install().is_err());
        assert!((0..2).all(|i| p.has(i).as_ref() == Some(&p.1)));
        assert_eq!(p.litter(), 0);
        assert!(p.at(2).join("x").is_dir());
    }

    #[test]
    fn older_builds_update_and_damaged_files_are_not_ours() {
        let p = pc("older");
        // ViceDeck 1.0 still sat under the original's name.
        p.put(3, &dll(&BOTH, b"ViceDeck, a UI for CptnMath v1"));
        p.put(1, &dll(&BOTH, b"ViceDeck, a UI for CptnMath v1"));
        assert_eq!(p.0.state(), State::Outdated);
        p.0.install().unwrap();
        assert_eq!((p.0.state(), p.has(3)), (State::Installed, None));
        assert!(!p.0.has_original(), "an older ViceDeck is not the original");
        let whole = dll(&BOTH, b"");
        for cut in 0..whole.len() {
            let _ = kind(&whole[..cut], p.0.dll);
        }
        assert_eq!(kind(b"", p.0.dll), Kind::Foreign);
    }

    #[test]
    fn the_folder_is_found_and_slips_are_forgiven() {
        let mut p = pc("folder");
        let game = p.0.folder.clone().unwrap();
        p.0.choose(game.join("mods")).unwrap();
        assert_eq!(p.0.folder.as_ref(), Some(&game));
        assert!(p.0.choose(std::env::temp_dir().join("nowhere")).is_err());
        assert_eq!(Setup::new(p.0.local.clone(), p.0.dll).folder, Some(game));
    }
}
