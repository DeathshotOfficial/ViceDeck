// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! ViceDeck's own folder. The first start brings along what the trainer it
//! grew out of had saved; that folder is left as it is.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const OLD: &str = "CptnTrainer";
const NEW: &str = "ViceDeck";
const SETTINGS: &str = "ViceDeck-Setting.toml";

/// `%LOCALAPPDATA%\\ViceDeck`.
pub fn dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            return std::env::temp_dir().join(NEW);
        };
        let to = local.join(NEW);
        if !to.join(SETTINGS).exists() {
            let _ = bring(&local.join("victory").join(OLD), &to);
        }
        to
    })
    .clone()
}

/// Copies what the player made, under the new names, the settings last: a
/// copy cut short is done again at the next start.
fn bring(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut settings = None;
    for e in std::fs::read_dir(from)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let kept = !["dll", "log"].iter().any(|x| name.to_lowercase().ends_with(&format!(".{x}"))) && name != "injector-install.txt";
        if !kept {
            continue;
        }
        let new = to.join(name.replace(OLD, NEW));
        if e.path().is_dir() {
            let _ = bring(&e.path(), &new);
        } else if name.replace(OLD, NEW) == SETTINGS {
            settings = Some((e.path(), new));
        } else if !new.exists() {
            let _ = std::fs::copy(e.path(), new);
        }
    }
    if let Some((from, to)) = settings {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_saved_comes_along_once() {
        let root = std::env::temp_dir().join(format!("vicedeck-home-{}", std::process::id()));
        let (from, to) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(from.join("Scenes")).unwrap();
        for (n, t) in [("CptnTrainer-Setting.toml", "a"), ("CptnTrainer-Spots.txt", "b"), ("CptnTrainer.log", "x"), ("CptnTrainer.dll", "x"), ("welcomed", "seen"), ("Scenes/CptnTrainer-SpoonerScene.txt", "c")] {
            std::fs::write(from.join(n), t).unwrap();
        }
        bring(&from, &to).unwrap();
        for (n, t) in [("ViceDeck-Setting.toml", "a"), ("ViceDeck-Spots.txt", "b"), ("welcomed", "seen"), ("Scenes/ViceDeck-SpoonerScene.txt", "c")] {
            assert_eq!(std::fs::read_to_string(to.join(n)).unwrap(), t, "{n}");
        }
        assert!(!to.join("ViceDeck.log").exists() && !to.join("ViceDeck.dll").exists());
        assert!(from.join("CptnTrainer-Setting.toml").exists(), "the old folder stays");
        let _ = std::fs::remove_dir_all(root);
    }
}
