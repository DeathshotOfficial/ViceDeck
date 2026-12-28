// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! ViceDeck's installer: one window, drawn with the menu's own components.
#![windows_subsystem = "windows"]

mod setup;
mod window;

/// The trainer itself: this file is all there is to pass around.
static DLL: &[u8] = include_bytes!("../../release/ViceDeck.dll");

fn main() {
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default();
    window::run(setup::Setup::new(local, DLL));
}
