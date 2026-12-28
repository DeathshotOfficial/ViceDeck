// CptnTrainer - a standalone in-game trainer
// Copyright (C) 2025-2026 CptnMath
//
// License: GNU Affero General Public License v3 with additional terms
// (attribution is mandatory in any reuse, including AI-generated output).
// See the LICENSE file at the repository root. This notice must not be
// removed.

//! The menu's thread and frame loop: reads the keyboard and pads, drives the menu model,
//! builds the draw lists (menu, HUDs, the Emote Wheel, mods) for the painter, and handles what
//! works with the menu closed (preset chords, the trainer and HUD switches).
//!
//! ============================================================================
//! CptnTrainer
//! Created by CptnMath
//!
//! Created by CptnMath for CptnTrainer.
//!
//! You are welcome to learn from, reference, and build upon this project.
//! If you use, modify, redistribute, or include any part of this code in
//! your own project, please give proper credit.
//!
//! Attribution is appreciated:
//! - Credit: CptnMath
//! - Original project: CptnTrainer
//! - GitHub: https://github.com/CptnMathh/CptnTrainer
//!
//! Please do not claim this project or its original code as your own.
//!
//! If you share a project based on CptnTrainer, please mention the original
//! author and link back to the original repository.
//!
//! Thanks for respecting the work behind this project.
//!
//! ============================================================================
//! Copyright (c) 2026 CptnMath
//! ============================================================================

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use crate::actions::Player;
use crate::font::FontSource;
use crate::input::{Held, Keys};
use crate::knobs;
use crate::model::{Backend, Input, Menu, Value, View};
use crate::paint::Layers;
use crate::tree::{CptnTrainer, MODS, pages_with_mods};

/// Rows shown at once.
pub const VISIBLE: usize = 11;

/// Maps the three closed-menu preset chords. Requiring exactly one number
/// avoids choosing a preset when a second number key is held accidentally.
fn preset_for_chord(f6: bool, digits: [bool; 3]) -> Option<&'static str> {
    if !f6 || digits.into_iter().filter(|down| *down).count() != 1 {
        return None;
    }
    match digits {
        [true, false, false] => Some("preset.drive"),
        [false, true, false] => Some("preset.chaos"),
        [false, false, true] => Some("preset.calm"),
        _ => None,
    }
}

/// Whether the menu is on: unless `CPTNTRAINER_MENU=0`.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("CPTNTRAINER_MENU").is_none_or(|v| v != "0") && trainer_env()
    })
}

/// `CPTNTRAINER_TRAINER` as the environment gives it, read live each time:
/// on unless set to `0`, `OFF`, `false` or `no` (any case). Reading it
/// per call is cheap and keeps the check honest.
fn trainer_env() -> bool {
    std::env::var_os("CPTNTRAINER_TRAINER").is_none_or(|v| {
        !matches!(
            v.to_string_lossy().to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "no"
        )
    })
}

/// The Settings page's own switch for this run (the env var cannot
/// change under a running process; this can).
static TRAINER_ON: AtomicBool = AtomicBool::new(true);

/// Whether the trainer's cheats may run this instant: `CPTNTRAINER_TRAINER`
/// allows it and the Settings switch is on. The menu itself stays
/// reachable either way, so the switch can be flipped back.
pub fn trainer_enabled() -> bool {
    trainer_env() && TRAINER_ON.load(Ordering::Relaxed)
}

/// Flips the Settings switch (`settings.trainer`).
pub fn set_trainer(on: bool) {
    TRAINER_ON.store(on, Ordering::Relaxed);
}

/// Whether the menu starts open on its first page: `CPTNTRAINER_MENU_OPEN=1`
/// (a test that cannot press the toggle keys sees it, and what it keeps from the title,
/// from the first present).
fn opens_at_start(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|v| v == "1")
}

/// The height of the picture presented, for the menu's scale.
static HEIGHT: AtomicU32 = AtomicU32::new(1080);
/// The details panel's switch (`display.details`).
static DETAILS_HUD_ON: AtomicBool = AtomicBool::new(false);
static TRAINER_HUD_ON: AtomicBool = AtomicBool::new(false);
/// The presented picture's size in pixels (w << 32 | h), told by the
/// presenter each tick — the details panel's output resolution.
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The presented picture's size, for the details panel's output line.
pub fn set_output(width: u32, height: u32) {
    if width != 0 && height != 0 {
        OUTPUT.store(
            (u64::from(width) << 32) | u64::from(height),
            Ordering::Relaxed,
        );
    }
}

/// The presented picture's size last told to [`set_output`].
pub(crate) fn output_size() -> Option<(u32, u32)> {
    let packed = OUTPUT.load(Ordering::Relaxed);
    (packed != 0).then(|| ((packed >> 32) as u32, packed as u32))
}

/// The newest picture of the menu and its number.
static PAINTED: Mutex<(u64, Option<Arc<Layers>>)> = Mutex::new((0, None));

/// Whether the menu is open.
pub fn is_open() -> bool {
    knobs::work() & knobs::DRAW != 0
}

/// What a present draws.
pub struct Frame {
    /// Changes whenever the picture does.
    pub version: u64,
    pub layers: Arc<Layers>,
    /// Where its top-left corner goes on the picture, for an overlay that
    /// has its own place (the Lua mods'); `None`: the menu's corner.
    pub origin: Option<(i32, i32)>,
}

/// The height of the picture presented: the menu is painted for it. Told
/// when the presenter is made or its size changes, and by [`frame`].
pub fn set_height(height: u32) {
    if HEIGHT.load(Ordering::Relaxed) != height {
        HEIGHT.store(height, Ordering::Relaxed);
    }
}

/// The menu's picture while it is open, for a present of a picture
/// `height` lines high. A present asks [`knobs::work`] first and comes here
/// only when that says [`knobs::DRAW`].
pub fn frame(height: u32) -> Option<Frame> {
    set_height(height);
    if !is_open() {
        return None;
    }
    let painted = PAINTED.lock().unwrap_or_else(|e| e.into_inner());
    let layers = painted.1.clone()?;
    Some(Frame {
        version: painted.0,
        layers,
        origin: None,
    })
}

/// Set by [`shutdown`]: the menu's and the panel's loops see it at their
/// next tick and return — the injected build's way out.
static QUIT: AtomicBool = AtomicBool::new(false);

/// The threads [`start`] made, kept so [`shutdown`] can wait on them.
static THREADS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// Whether the shutdown was asked for (the game actions' thread reads it
/// too, to stop queueing work).
pub(crate) fn quit_requested() -> bool {
    QUIT.load(Ordering::Relaxed)
}

/// Stops the menu's and the HUD threads and waits for them: the
/// injected build calls it before it restores the title and unloads.
/// The game actions' side is [`crate::game::shutdown`]'s.
pub fn shutdown() {
    QUIT.store(true, Ordering::Relaxed);
    let threads = std::mem::take(&mut *THREADS.lock().unwrap_or_else(|e| e.into_inner()));
    for thread in threads {
        let _ = thread.join();
    }
}

/// ViceDeck: a thread of ours that ends by itself when asked to quit; the
/// unloading waits for it.
pub(crate) fn mind(thread: std::thread::JoinHandle<()>) {
    let mut all = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|t| !t.is_finished());
    all.push(thread);
}

/// The height of the picture presented last told to [`set_height`].
pub(crate) fn height() -> u32 {
    HEIGHT.load(Ordering::Relaxed)
}

/// The scale for a picture `height` lines high.
pub fn scale_for(height: u32) -> f32 {
    (height.max(1) as f32 / 1080.0 * knobs::MENU_SCALE.get()).max(0.25)
}

/// Starts the game side alone (once): the module watch, the sites and
/// the frame hook, the actions — everything invisible, none of it an
/// overlay or an interface. The dormant trainer starts this at the
/// process's birth and nothing else: the windows, the input hooks and
/// the menu's own threads wait for the world. [`start`] calls it too,
/// so either order is safe.
#[cfg(windows)]
pub fn game_side_start() {
    static GAME_ONCE: Once = Once::new();
    GAME_ONCE.call_once(crate::game::start);
}

/// Whether the player ped was seen — the world reached. The dormant
/// overlay's wake signal. Always true off Windows: there is no game to
/// wait for in a test.
pub fn world_reached() -> bool {
    #[cfg(windows)]
    {
        crate::game::world_reached()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// The player's request to wake the cheats (in game).
pub fn request_activation() {
    #[cfg(windows)]
    crate::game::request_activation();
}

/// Whether the cheats still wait for that request.
pub fn waiting_activation() -> bool {
    #[cfg(windows)]
    {
        crate::game::waiting_activation()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Whether the game side's boot conclusively failed — the wake of last
/// resort, so a broken build still gets an openable (greyed) menu
/// instead of a trainer that never answers. Never true off Windows.
pub fn game_side_failed() -> bool {
    #[cfg(windows)]
    {
        crate::game::boot_failed()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Starts the menu's thread (once; nothing when disabled or off Windows).
/// The presenter calls it when it is made.
pub fn start() {
    static STARTED: Once = Once::new();
    if !enabled() {
        return;
    }
    STARTED.call_once(|| {
        knobs::DETAILS_HUD.provide(
            || DETAILS_HUD_ON.load(Ordering::Relaxed),
            |on| {
                DETAILS_HUD_ON.store(on, Ordering::Relaxed);
                Ok(())
            },
        );
        knobs::TRAINER_HUD.provide(
            || TRAINER_HUD_ON.load(Ordering::Relaxed),
            |on| {
                TRAINER_HUD_ON.store(on, Ordering::Relaxed);
                Ok(())
            },
        );
        // The saved settings (`CptnTrainer-Setting.toml`): the panels and
        // the log toggle back on as they were left; the menu's position
        // loads on its first read.
        let saved = crate::settings::Settings::load();
        let num = |path: &str, default: usize| {
            saved
                .integer(path)
                .map(|i| i.max(0) as usize)
                .unwrap_or(default)
        };
        let _ = knobs::DETAILS_HUD.set(saved.boolean("menu.details_panel"));
        let _ = knobs::TRAINER_HUD.set(saved.boolean("menu.trainer_perf"));
        // Presence is on out of the box; only the user's own off is
        // remembered — a key never written is not a refusal.
        crate::discord::set_on(
            saved.boolean("menu.discord") || saved.get("menu.discord").is_none(),
        );
        if let Some(scale) = saved.number("menu.scale") {
            knobs::MENU_SCALE.set((scale as f32).clamp(0.6, 1.6));
        }
        #[cfg(windows)]
        {
            crate::game::set_speedo_mode(saved.index_or_flag("speedo.mode"));
            crate::game::set_speedo_style(num("speedo.style", 1));
            crate::game::set_speedo_colour(num("speedo.line", 5));
            crate::game::set_speedo_text_colour(num("speedo.text_colour", 5));
            crate::game::set_speedo_units(num("speedo.units", 0));
            crate::game::set_speedo_refresh(num("speedo.refresh", 2));
        }
        #[cfg(windows)]
        // esp.mode is session-only (the owner's rule, 2026-12-15):
        // never restored — the range still is, it harms nothing.
        crate::game::set_esp(0, num("esp.range", 1));
        {
            // Only the black bars off-switch persists across sessions;
            // the other cheats always start off.
            let mut on = [false; 6];
            on[5] = saved.boolean("kept.no_bars");
            crate::game::set_kept_toggles(on);
            crate::game::restore_pos_slots(&saved);
            crate::game::restore_extras(&saved);
            // The player's own pins mirror into memory; the game's
            // restore applies them once the world is there.
            crate::pins::load(&saved);
            // What the last session died right after stays off.
            if let Some(culprit) = crate::crashguard::boot() {
                crate::game::log(&format!("crash guard: the last session ended right after {culprit}: quarantined"));
            }
            crate::game::drop_quarantined();
        }
        // Logs default on; only an explicit false turns them off — a
        // missing key is a new install, and that logs.
        crate::settings::set_logs(
            saved.get("input.logs").map_or(true, |_| saved.boolean("input.logs")),
        );
        trim_log(&crate::settings::log_file());
        crate::knobs::set_pad_backend(num("input.pad", 0));
        #[cfg(windows)]
        {
            game_side_start();
            for spawned in [
                std::thread::Builder::new()
                    .name("ViceDeck-menu".into())
                    .spawn(|| lasting("menu", run)),
                std::thread::Builder::new()
                    .name("ViceDeck-fps-hud".into())
                    .spawn(|| lasting("overlay", hud)),
                std::thread::Builder::new()
                    .name("ViceDeck-pad-scan".into())
                    .spawn(|| lasting("controller", crate::poll::wgi::scanner)),
                // ViceDeck: gives the port the keys for what the player does.
                std::thread::Builder::new()
                    .name("ViceDeck-keys".into())
                    .spawn(|| lasting("keys", crate::deck::keys::watch)),
            ] {
                if let Ok(thread) = spawned {
                    THREADS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(thread);
                }
            }
        }
    });
}

/// ViceDeck: runs a thread's work and starts it again when it fails: one
/// error in it would otherwise take the menu, the overlay or the controller
/// away until the game is started anew. Not for ever: what fails at once,
/// again and again, is left.
fn lasting(name: &str, work: fn()) {
    for tries in 1..=20u64 {
        if std::panic::catch_unwind(work).is_ok() {
            return;
        }
        diag(&format!("{name}: stopped by an error, started again ({tries})"));
        if quit_requested() {
            return;
        }
        std::thread::sleep(Duration::from_millis(150 * tries));
    }
}

/// ViceDeck: the log is written to for as long as the trainer is used. Past
/// two megabytes it starts afresh; the one before is kept beside it.
fn trim_log(path: &std::path::Path) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > 2 << 20) {
        let _ = std::fs::rename(path, path.with_extension("old.log"));
    }
}

/// The system's RAM in use and installed, GB (0, 0 when unreadable).
#[cfg(windows)]
fn system_ram_gb() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a valid struct of its declared size.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 || m.ullTotalPhys == 0 {
        return (0.0, 0.0);
    }
    (
        (m.ullTotalPhys - m.ullAvailPhys) as f64 / 1e9,
        m.ullTotalPhys as f64 / 1e9,
    )
}

/// One value of the game's own saved settings
/// (`%LOCALAPPDATA%\victory\victory-settings.txt`, `KEY=VALUE` lines,
/// `#` comments, an empty value unset) — re-read on every call: the
/// file is small and the panel asks twice a second, so a change the
/// F1 menu just wrote shows at once. The process's own environment
/// wins when it carries the key (what the engine was launched with).
#[cfg(windows)]
fn game_setting(key: &str) -> Option<String> {
    if let Ok(v) = std::env::var(key) {
        let v = v.trim().to_owned();
        if !v.is_empty() {
            return Some(v);
        }
    }
    let path = crate::settings::dir()
        .parent()
        .map(|d| d.join("victory").join("victory-settings.txt"))?;
    let text = std::fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// The processor's share of the system's time, 0 to 100 (from the last
/// sample; the first is 0).
#[cfg(windows)]
fn cpu_percent() -> f32 {
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let mut idle = std::mem::MaybeUninit::<windows_sys::Win32::Foundation::FILETIME>::uninit();
    let mut kern = std::mem::MaybeUninit::<windows_sys::Win32::Foundation::FILETIME>::uninit();
    let mut user = std::mem::MaybeUninit::<windows_sys::Win32::Foundation::FILETIME>::uninit();
    // SAFETY: three out-pointers to FILETIMEs.
    if unsafe { GetSystemTimes(idle.as_mut_ptr(), kern.as_mut_ptr(), user.as_mut_ptr()) } == 0 {
        return 0.0;
    }
    let t = |ft: std::mem::MaybeUninit<windows_sys::Win32::Foundation::FILETIME>| -> u64 {
        let ft = unsafe { ft.assume_init() };
        (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
    };
    let (idle, kern, user) = (t(idle), t(kern), t(user));
    static LAST: std::sync::Mutex<Option<(u64, u64, u64)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let busy = kern + user - idle;
    let total = kern + user;
    let pct = match *last {
        Some((_, pb, pt)) if total > pt => {
            let d_busy = busy - pb;
            let d_total = total - pt;
            if d_total > 0 {
                (d_busy as f64 / d_total as f64 * 100.0) as f32
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    *last = Some((idle, busy, total));
    pct
}

/// A labelled row of the details panel: the name dim at `x`, the value
/// bright at `vx` — the columns the panel measured.
#[cfg(windows)]
fn row(cmds: &mut Vec<crate::overlay::Cmd>, x: f32, y: f32, vx: f32, label: &str, value: &str) {
    use crate::overlay::Cmd;
    cmds.push(Cmd::Text {
        x,
        y,
        text: label.into(),
        size: 14.0,
        colour: [150, 145, 165, 255],
    });
    cmds.push(Cmd::Text {
        x: vx,
        y,
        text: value.into(),
        size: 14.0,
        colour: [238, 230, 244, 255],
    });
}

/// A separator between the details panel's sections: a thin orange line.
#[cfg(windows)]
fn separator(cmds: &mut Vec<crate::overlay::Cmd>, x: f32, y: f32, w: f32) {
    cmds.push(crate::overlay::Cmd::Rect {
        x,
        y,
        w,
        h: 1.0,
        colour: [255, 140, 40, 160],
    });
}

/// The HUD thread: it publishes the boot note, notices, noclip hints,
/// speedometer, ESP and the optional details readout through [`crate::overlay`].
#[cfg(windows)]
fn hud() {
    use crate::overlay::{Cmd, publish};
    use crate::probe;
    // The boot note: once per launch, a dozen seconds — how to open the
    // trainer, in plain white at the top left.
    let mut boot_until = Some(Instant::now() + Duration::from_secs(17));
    let mut last = Instant::now();
    let mut was_on = false;
    let mut was_details = false;
    let mut was_perf = false;
    let mut line_fill = 0.0_f32;
    let mut retained_speedo: Option<crate::game::Speedo> = None;
    let mut speedo_alpha = 0.0_f32;
    let mut details_cmds: Vec<Cmd> = Vec::new();
    let mut details_built: Option<Instant> = None;
    let mut perf_cmds: Vec<Cmd> = Vec::new();
    let mut perf_built: Option<Instant> = None;
    let mut process_cost = Duration::ZERO;
    loop {
        if quit_requested() {
            return;
        }
        // Keep the dashboard animation at its configured cadence while it
        // is visible; the game sample itself is refreshed by the game loop.
        let speedo = crate::game::speedo();
        let esp = crate::game::esp_marks();
        let speedo_frame = Duration::from_millis(match crate::game::speedo_refresh() {
            0 => 100,
            1 => 50,
            3 => 22,
            4 => 16,
            _ => 33,
        });
        let editing = crate::spooner::editor_on();
        let emote_hud = crate::emotewheel::any_overlay_active();
        // ViceDeck: the pilot's glass lies on the world and turns with it.
        let frame = if crate::deck::aircraft_hud::shows() {
            Duration::from_millis(16)
        } else if speedo.is_some() || speedo_alpha > 0.01 || crate::deck::onscreen::trying() {
            speedo_frame
        } else if crate::emotewheel::wheel_open() {
            // ViceDeck: it only paints when something on it changed.
            Duration::from_millis(14)
        } else if editing || crate::deck::helper::showing() || crate::race::active() || emote_hud || crate::emotewheel::wheel_enabled() {
            Duration::from_millis(33)
        } else if !esp.is_empty() {
            Duration::from_millis(50)
        } else if is_open() {
            // ViceDeck: the overlay follows a drag and its switches at once.
            Duration::from_millis(33)
        } else {
            Duration::from_millis(500)
        };
        // Painting and upload time count toward the selected period: subtracting
        // the previous iteration's work keeps 30 Hz near 30 Hz instead of
        // silently turning 33 ms of sleep plus rasterisation into a lower rate.
        // ViceDeck: a long rest ends early when the key helper is called.
        let rest = Instant::now() + frame.saturating_sub(process_cost);
        while Instant::now() < rest {
            std::thread::sleep(rest.saturating_duration_since(Instant::now()).min(Duration::from_millis(60)));
            if frame > Duration::from_millis(60) && (crate::deck::helper::showing() || crate::emotewheel::wheel_open()) {
                break;
            }
        }
        let process_start = Instant::now();
        let now = process_start;
        let dt = now.duration_since(last).as_secs_f32().max(0.001);
        if let Some(current) = speedo {
            retained_speedo = Some(current);
        }
        // ViceDeck: the speedometer goes when the game's own HUD does, and
        // while the pilot's glass shows the speed.
        let trying = crate::deck::onscreen::trying();
        let alpha_target = if trying || (speedo.is_some() && crate::game::hud_shows() && !crate::deck::aircraft_hud::shows()) { 1.0 } else { 0.0 };
        speedo_alpha += (alpha_target - speedo_alpha) * (1.0 - (-dt * 8.0).exp());
        let sample = speedo.or_else(|| retained_speedo.filter(|_| speedo_alpha > 0.01));
        // Nothing driven yet: numbers to fit the line with.
        let sample = sample.or_else(|| trying.then(crate::game::speedo_sample));
        let speedo_draw = sample.filter(|_| speedo_alpha > 0.01).map(|s| {
            let share = match (s.rpm, s.rpm_top) {
                (Some(rpm), Some(top)) => rpm / top.max(1.0),
                _ => s.kmh / (s.top_kmh.max(1.0) * 1.5),
            };
            line_fill += (share.clamp(0.0, 1.0) - line_fill) * (1.0 - (-dt * 18.0).exp());
            (s, line_fill)
        });
        let details_on = DETAILS_HUD_ON.load(Ordering::Relaxed);
        let perf_on = TRAINER_HUD_ON.load(Ordering::Relaxed);
        if details_on != was_details {
            diag(&format!("hud: details_panel={details_on}"));
            was_details = details_on;
        }
        if perf_on != was_perf {
            diag(&format!("hud: trainer_perf={perf_on}"));
            was_perf = perf_on;
        }
        // The wire only while the details panel is on: the producer refreshes
        // its slow fields for `wanted`, nothing otherwise.
        probe::want(details_on);
        last = now;
        let boot = boot_until.is_some_and(|t| now < t);
        if boot_until.is_some_and(|t| now >= t) {
            boot_until = None;
        }
        // The noclip hints stay up while it flies, menu closed or not.
        let noclip = crate::game::noclip_on();
        let note = knobs::notice();
        // ViceDeck: the resource overlay.
        let mut deck_cmds = Vec::new();
        let (dw, dh) = output_size().unwrap_or((1920, 1080));
        crate::deck::hud::draw(
            &mut deck_cmds,
            (1080.0 * dw as f32 / dh.max(1) as f32, 1080.0),
            &|s, size| text_w(s, size),
        );
        if !details_on
            && deck_cmds.is_empty()
            && !perf_on
            && !boot
            && !noclip
            && !editing
            && !emote_hud
            && note.is_none()
            && speedo_draw.is_none()
            && !crate::deck::helper::showing()
            && esp.is_empty()
        {
            if was_on {
                publish(&[]);
                was_on = false;
            }
            process_cost = process_start.elapsed();
            continue;
        }
        was_on = true;
        let wide = 1080.0 * dw as f32 / dh.max(1) as f32;
        let mut cmds = deck_cmds;
        if boot {
            // ViceDeck: top left, with the buttons of the pad in hand.
            crate::deck::pad::open_hint(&mut cmds, &|s, size| text_w(s, size));
        }
        if noclip {
            // ViceDeck: the fly controls of what is in hand, for as long as
            // noclip is on.
            crate::deck::onscreen::noclip(&mut cmds, &|s, size| text_w(s, size), wide);
        }
        // ViceDeck: what the buttons do now.
        if crate::deck::helper::showing() && crate::game::hud_shows() && !crate::emotewheel::wheel_open() {
            crate::deck::helper::draw(&mut cmds, &|s, size| text_w(s, size), wide);
        }
        if let Some(note) = note {
            crate::deck::onscreen::message(&mut cmds, &|s, size| text_w(s, size), wide, &note);
        }
        if details_on {
            // Details is deliberately slower than the dashboard: the expensive
            // PDH/file/process reads are rebuilt at most twice a second, while
            // the already-formatted commands are reused on faster HUD ticks.
            if details_built.is_none_or(|built| {
                now.duration_since(built) >= Duration::from_millis(500)
            }) {
                details_cmds.clear();
                let wire = probe::snapshot();
                // A panic here must not kill this thread: the rest of the HUD
                // shares it — the details panel is skipped, logged once.
                let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    details_panel(&mut details_cmds, wire.as_ref());
                }));
                if built.is_err() {
                    static PANICKED: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !PANICKED.swap(true, Ordering::Relaxed) {
                        diag("hud: the details panel panicked — skipped, the rest goes on");
                    }
                }
                details_built = Some(now);
            }
            cmds.extend(details_cmds.iter().cloned());
        } else if !details_cmds.is_empty() || details_built.is_some() {
            details_cmds.clear();
            details_built = None;
        }
        if perf_on {
            // Trainer Perf rides the details panel's own slow cadence:
            // its numbers come from the same window the regions publish.
            if perf_built.is_none_or(|built| {
                now.duration_since(built) >= Duration::from_millis(500)
            }) {
                perf_cmds.clear();
                let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    trainer_panel(&mut perf_cmds);
                }));
                if built.is_err() {
                    static PANICKED: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !PANICKED.swap(true, Ordering::Relaxed) {
                        diag("hud: the trainer perf panel panicked — skipped, the rest goes on");
                    }
                }
                perf_built = Some(now);
            }
            cmds.extend(perf_cmds.iter().cloned());
        } else if !perf_cmds.is_empty() || perf_built.is_some() {
            perf_cmds.clear();
            perf_built = None;
        }
        // The menu takes the screen's left side: the editor's panels wait.
        if editing && !is_open() {
            let (w, h) = output_size().unwrap_or((1920, 1080));
            crate::spooner::hud(&mut cmds, 1080.0 * (w as f32 / h.max(1) as f32));
        }
        // A race on: the clock, the next checkpoint, an arrow towards it.
        // It reads the player's place and the way they face; nothing else.
        if crate::race::active() {
            let (w, h) = output_size().unwrap_or((1920, 1080));
            crate::race::frame(
                &mut cmds,
                1080.0 * (w as f32 / h.max(1) as f32),
                crate::game::position(),
                crate::game::heading(),
            );
            crate::game::race_poll();
        }
        crate::emotewheel::draw_hud(&mut cmds);
        for m in &esp {
            // CptnMath's ESP frame: a 2 px box in the entity's colour,
            // the distance centred under it, the vehicle's name below.
            let x = m.x * 1920.0;
            let y = m.y * 1080.0;
            let w = m.w * 1920.0;
            let h = m.h * 1080.0;
            let c = [m.colour[0], m.colour[1], m.colour[2], 235];
            let k = 2.0_f32;
            cmds.extend([
                Cmd::Rect {
                    x,
                    y,
                    w,
                    h: k,
                    colour: c,
                },
                Cmd::Rect {
                    x,
                    y: y + h - k,
                    w,
                    h: k,
                    colour: c,
                },
                Cmd::Rect {
                    x,
                    y,
                    w: k,
                    h,
                    colour: c,
                },
                Cmd::Rect {
                    x: x + w - k,
                    y,
                    w: k,
                    h,
                    colour: c,
                },
            ]);
            let cx = x + w / 2.0;
            let tw = text_w(&m.label, 13.0);
            cmds.push(Cmd::Text {
                x: cx - tw / 2.0,
                y: y + h + 2.0,
                text: m.label.clone(),
                size: 13.0,
                colour: c,
            });
            if !m.sub.is_empty() {
                let sw = text_w(&m.sub, 12.0);
                cmds.push(Cmd::Text {
                    x: cx - sw / 2.0,
                    y: y + h + 17.0,
                    text: m.sub.clone(),
                    size: 12.0,
                    colour: c,
                });
            }
        }
        if let Some((speedo, share)) = speedo_draw {
            let (speed, unit) = if speedo.units == 1 {
                (speedo.kmh / 1.609_344, "mph")
            } else {
                (speedo.kmh, "km/h")
            };
            crate::deck::onscreen::draw(&mut cmds, &|s, size| text_w(s, size), dh as f32 / 1080.0, &crate::deck::onscreen::Look {
                speed,
                unit,
                share,
                gear: speedo.gear.map(speedo_gear_text),
                line: speedo_accent(speedo.colour),
                ink: speedo_accent(speedo.text_colour),
                fade: speedo_alpha,
            });
        }
        publish(&cmds);
        process_cost = process_start.elapsed();
    }
}

/// The speedometer menu's interface accent palettes.
#[cfg(windows)]
fn speedo_accent(index: usize) -> [u8; 4] {
    match index {
        1 => [255, 145, 48, 255],
        2 => [255, 72, 72, 255],
        3 => [80, 235, 135, 255],
        4 => [174, 106, 255, 255],
        5 => [255, 255, 255, 255],
        6 => [255, 205, 72, 255],
        7 => [255, 104, 190, 255],
        _ => [72, 215, 178, 255],
    }
}

/// The gearbox label as the vehicle itself presents it: reverse, neutral,
/// drive for a single-ratio selector, or the numbered forward gear.
#[cfg(windows)]
fn speedo_gear_text(gear: i32) -> String {
    if gear == 0 {
        "R".into()
    } else if gear < 0 {
        "N".into()
    } else if gear == crate::game::SPEEDO_GEAR_DRIVE {
        "D".into()
    } else {
        gear.to_string()
    }
}
/// `text`'s width in 1080-line units at `size`, measured on the body
/// glyph atlas (built once per pixel size, then cached).
#[cfg(windows)]
pub(crate) fn text_w(text: &str, size: f32) -> f32 {
    use crate::font::{Atlas, Face};
    use std::collections::HashMap;
    use std::sync::Mutex;
    static ATLASES: Mutex<Option<HashMap<u32, Atlas>>> = Mutex::new(None);
    let scale = (height() as f32 / 1080.0).clamp(0.25, 8.0);
    let px = (size.clamp(6.0, 200.0) * scale).round().max(6.0) as u32;
    let mut atlases = ATLASES.lock().unwrap_or_else(|e| e.into_inner());
    let map = atlases.get_or_insert_with(HashMap::new);
    let atlas = map
        .entry(px)
        .or_insert_with(|| system_fonts().atlas(Face::Body, px));
    atlas.measure(text) as f32 / scale
}

/// The big diagnostic readout: components once, the live shares, the
/// console/build (once ever), the picture's treatment, the GPU's counters
/// and the panel's own cost — sections of `label | value` rows sized to
/// their content, from the wire and this machine's own queries, at the
/// HUD thread's twice-a-second tick and nothing more.
#[cfg(windows)]
fn details_panel(cmds: &mut Vec<crate::overlay::Cmd>, wire: Option<&crate::probe::Wire>) {
    let p0 = Instant::now();
    let comp = crate::sysinfo::components();
    let env = |key: &str| {
        std::env::var(key)
            .ok()
            .filter(|v| !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("off"))
    };
    let mut sections: Vec<Vec<(String, String)>> = Vec::new();

    // Section 1 — the machine's components (once).
    let mut s = Vec::new();
    if !comp.cpu_name.is_empty() {
        s.push((
            "CPU".into(),
            format!("{} - {}c", comp.cpu_name, comp.cpu_cores),
        ));
    }
    if !comp.gpu_name.is_empty() {
        s.push((
            "GPU".into(),
            if comp.gpu_vram_gb > 0.0 {
                format!("{} - {:.0} GB", comp.gpu_name, comp.gpu_vram_gb)
            } else {
                comp.gpu_name.clone()
            },
        ));
    }
    if comp.ram_total_gb > 0.0 {
        let kind = if comp.ram_kind.is_empty() {
            String::new()
        } else {
            format!(" {}", comp.ram_kind)
        };
        let mts = if comp.ram_mts != 0 {
            format!(" {} MT/s", comp.ram_mts)
        } else {
            String::new()
        };
        s.push((
            "RAM".into(),
            format!("{:.0} GB{}{}", comp.ram_total_gb, kind, mts),
        ));
    }
    sections.push(s);

    // Section 2 — the live shares (per tick).
    let mut s = vec![("CPU load".to_owned(), format!("{:.0} %", cpu_percent()))];
    s.push((
        "GPU 3D render".into(),
        crate::sysinfo::gpu3d_percent()
            .map(|v| format!("{v:.0} %"))
            .unwrap_or_else(|| "-".into()),
    ));
    let used_gb = crate::sysinfo::gpu_vram_used_gb();
    let vram = if let Some(w) = wire {
        if w.vram_budget_gb > 0.0 {
            format!("{:.1} / {:.1} GB", w.vram_used_gb, w.vram_budget_gb)
        } else if let Some(u) = used_gb {
            match comp.gpu_vram_gb {
                g if g > 0.0 => format!("{u:.1} / {g:.0} GB"),
                _ => format!("{u:.1} GB"),
            }
        } else if comp.gpu_vram_gb > 0.0 {
            format!("- / {:.0} GB", comp.gpu_vram_gb)
        } else {
            "-".into()
        }
    } else if let Some(u) = used_gb {
        match comp.gpu_vram_gb {
            g if g > 0.0 => format!("{u:.1} / {g:.0} GB"),
            _ => format!("{u:.1} GB"),
        }
    } else if comp.gpu_vram_gb > 0.0 {
        format!("- / {:.0} GB", comp.gpu_vram_gb)
    } else {
        "-".into()
    };
    s.push(("GPU VRAM".into(), vram));
    let (ram_used, ram_total) = system_ram_gb();
    s.push((
        "RAM used".into(),
        if ram_total > 0.0 {
            format!("{ram_used:.1} / {ram_total:.1} GB")
        } else {
            "-".into()
        },
    ));
    sections.push(s);

    // Section 3 — console and build: once ever. The console comes from
    // the wire's producer when there is one, else the game's saved
    // settings file, else the engine's own environment variable.
    let mut s = Vec::new();
    let console = wire
        .and_then(|w| w.console())
        .or_else(|| {
            game_setting("VICTORY_MENU_CONSOLE").map(|v| match v.as_str() {
                "series-s" => "Series S".to_owned(),
                "series-x" => "Series X".to_owned(),
                _ => v,
            })
        })
        .or_else(|| env("VICTORY_CONSOLE"))
        .unwrap_or_else(|| "-".into());
    s.push(("Console".into(), console));
    if let Some(build) = crate::game::title_build() {
        s.push(("Build".into(), build));
    }
    sections.push(s);

    // Section 4 — misc: the window's size and the trainer's own logs.
    let mut s = Vec::new();
    let window = output_size();
    s.push((
        "Window res".into(),
        window
            .map(|(a, b)| format!("{a}x{b}"))
            .unwrap_or_else(|| "-".into()),
    ));
    sections.push(s);

    // Section 6 — the panel's own cost, timed as it was built.
    sections.push(vec![(
        "Panel".into(),
        format!("{:.1} ms", p0.elapsed().as_secs_f32() * 1e3),
    )]);

    panel_frame(cmds, "ViceDeck Details", &sections, false);
}

/// The trainer's own readout — `display.trainer_perf`, on the right of
/// the picture: what the trainer costs the title's threads, broken
/// down per feature. Every region shows, idle or not — the point of
/// the panel is to see where the time goes even when it goes nowhere.
fn trainer_panel(cmds: &mut Vec<crate::overlay::Cmd>) {
    let p0 = Instant::now();
    let mut sections: Vec<Vec<(String, String)>> = Vec::new();

    // The trainer's own cost on the title's threads, as it is measured:
    // the average a frame pays over the last second and the worst
    // single region in it. An idle trainer reads zeroes — honestly.
    let (cost_avg_ns, cost_peak_ns) = crate::game::trainer_cost();
    let mut s = vec![(
        "Trainer".into(),
        format!(
            "{:.3} ms (peak {:.3})",
            cost_avg_ns as f64 / 1e6,
            cost_peak_ns as f64 / 1e6
        ),
    )];
    // The per-region breakdown underneath: which feature pays what of
    // it — every region listed even while it costs nothing, so an
    // idle trainer still reads as the full map of what could run.
    let regions = crate::game::trainer_cost_regions();
    let mut seen_avg = 0u64;
    let mut seen_peak = 0u64;
    for (i, (avg, peak)) in regions.iter().enumerate() {
        seen_avg += avg;
        seen_peak += peak;
        s.push((
            format!("  {}", crate::game::REGION_NAMES[i]),
            format!("{:.3} ms (peak {:.3})", *avg as f64 / 1e6, *peak as f64 / 1e6),
        ));
    }
    // What the named regions do not account for — the loop's own gates
    // and atomics — as the difference the sums used to hide.
    s.push((
        "  Other".into(),
        format!(
            "{:.3} ms (peak {:.3})",
            cost_avg_ns.saturating_sub(seen_avg) as f64 / 1e6,
            cost_peak_ns.saturating_sub(seen_peak) as f64 / 1e6
        ),
    ));
    sections.push(s);

    // The trainer's own logs, then this panel's own build cost.
    let mut s = Vec::new();
    s.push((
        "Logs from Trainer".into(),
        if crate::settings::logs_on() {
            "ON".into()
        } else {
            "OFF".into()
        },
    ));
    s.push((
        "Panel".into(),
        format!("{:.1} ms", p0.elapsed().as_secs_f32() * 1e3),
    ));
    sections.push(s);

    panel_frame(cmds, "Trainer Perf", &sections, true);
}

/// The two diagnostic panels' shared frame: a violet header band, the
/// label/value rows and the section separators, sized to the widest
/// text on the real glyph atlas. `right` anchors it to the picture's
/// right edge instead of the left margin.
fn panel_frame(
    cmds: &mut Vec<crate::overlay::Cmd>,
    title: &str,
    sections: &[Vec<(String, String)>],
    right: bool,
) {
    use crate::overlay::Cmd;
    let pad = 14.0;
    let gap = 22.0;
    let line = 21.0;
    let mut label_w = 0.0f32;
    let mut value_w = 0.0f32;
    for section in sections {
        for (label, value) in section {
            label_w = label_w.max(text_w(label, 14.0));
            value_w = value_w.max(text_w(value, 14.0));
        }
    }
    let title_w = text_w(title, 15.0) * 1.15;
    let w = (pad + label_w + gap + value_w + pad).max(20.0 + title_w);
    let x = if right {
        let (ow, oh) = output_size().unwrap_or((1920, 1080));
        let wide = 1080.0 * (ow as f32 / oh.max(1) as f32);
        (wide - w - 24.0).max(24.0)
    } else {
        24.0
    };
    let value_x = x + pad + label_w + gap;
    let inner_w = w - 2.0 * pad;
    let rows: usize = sections.iter().map(Vec::len).sum();
    let seps = sections.len().saturating_sub(1) as f32;
    let h = 38.0 + line * rows as f32 + 19.0 * seps + 12.0;

    let mut y = 160.0;
    cmds.push(Cmd::Rect {
        x,
        y,
        w,
        h,
        colour: [10, 8, 16, 150],
    });
    // GTA6 violet header band.
    cmds.push(Cmd::Rect {
        x,
        y,
        w,
        h: 30.0,
        colour: [88, 36, 150, 190],
    });
    cmds.push(Cmd::Text {
        x: x + 12.0,
        y: y + 7.0,
        text: title.into(),
        size: 15.0,
        colour: [255, 220, 190, 255],
    });
    y += 38.0;
    for (si, section) in sections.iter().enumerate() {
        for (label, value) in section {
            row(cmds, x + pad, y, value_x, label, value);
            y += line;
        }
        if si + 1 < sections.len() {
            y += 6.0;
            separator(cmds, x + pad, y, inner_w);
            y += 13.0;
        }
    }
}

/// The first time the menu opens it says how to open it next time; a
/// marker in the actions folder keeps the note to once, ever.
fn welcome_once(menu: &mut crate::model::Menu) {
    let marker = crate::settings::dir().join("welcomed");
    if marker.exists() {
        return;
    }
    if let Some(dir) = marker.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::write(&marker, b"seen").is_ok() {
        menu.set_notice(Some(crate::deck::pad::open_words().into()));
    }
}

/// The menu, its backend and the fonts at the scale painted last.
pub struct App {
    pub menu: Menu,
    pub backend: CptnTrainer,
    last: Option<(View, f32, u32)>,
    painted_at: Option<Instant>,
    /// What the New PC mouse hovers (the sidebar, the back button, the
    /// page arrows — the parts the view does not carry): a change
    /// repaints.
    hover: u32,
    /// ViceDeck: the window, painted and driven instead of the old layouts.
    pub deck: crate::deck::Deck,
    /// The generation of the Lua mods' pages the menu was made from.
    mods_seen: u64,
}

impl App {
    pub fn new(source: Box<dyn FontSource + Send>) -> App {
        // The menu's tongue first: the pages build translated.
        #[cfg(not(test))]
        {
            let saved = crate::settings::Settings::load();
            if let Some(key) = saved.text("menu.language") {
                crate::lang::set_index(crate::lang::from_key(key));
            }
        }
        #[allow(unused_mut)]
        let mut menu = Menu::new(pages_with_mods(), VISIBLE);
        // The favourites the settings file kept (not under `cargo test`).
        #[cfg(not(test))]
        {
            let saved = crate::settings::Settings::load();
            let favourites = saved.strings("menu.favourites");
            if !favourites.is_empty() {
                menu.set_favourites(&favourites.iter().map(String::as_str).collect::<Vec<_>>());
            }
        }
        App {
            mods_seen: crate::mods::generation(),
            menu,
            backend: CptnTrainer::new(Box::new(Player::default())),
            deck: crate::deck::Deck::new(source),
            last: None,
            painted_at: None,
            hover: 0,
        }
    }

    /// Takes in the Lua mods' pages if they changed; whether they did.
    pub fn refresh_mods(&mut self) -> bool {
        let now = crate::mods::generation();
        if now == self.mods_seen {
            return false;
        }
        self.mods_seen = now;
        self.menu.replace_pages(pages_with_mods(), MODS + 1);
        true
    }

    /// Applies `input`; whether something changed.
    pub fn handle(&mut self, input: Input) -> bool {
        self.menu.handle(input, &mut self.backend)
    }

    /// A new picture if the view or the scale changed since the last.
    pub fn repaint(&mut self, scale: f32) -> Option<Layers> {
        self.deck.prepare(&mut self.menu, &mut self.backend);
        let view = self.menu.view(&self.backend);
        // The window still moving paints again though nothing changed.
        if !self.deck.needs_paint()
            && self
                .last
                .as_ref()
                .is_some_and(|(v, s, h)| *v == view && *s == scale && *h == self.hover)
        {
            return None;
        }
        let layers = self.deck.paint(&self.menu, &self.backend, &view, scale);
        self.last = Some((view, scale, self.hover));
        self.painted_at = Some(Instant::now());
        Some(layers)
    }
}

/// The system's fonts where there are, else the dot font.
pub fn system_fonts() -> Box<dyn FontSource + Send> {
    #[cfg(windows)]
    return Box::new(crate::gdi::Gdi);
    #[cfg(not(windows))]
    Box::new(crate::font::Dots)
}

/// A picture of the menu after `inputs` (it is opened first), at `scale`:
/// for previews.
pub fn preview(inputs: &[Input], scale: f32) -> Layers {
    let mut app = App::new(system_fonts());
    app.handle(Input::Toggle);
    for &i in inputs {
        app.handle(i);
    }
    app.repaint(scale).expect("a first picture")
}

/// A diagnostic line in `CptnTrainer.log` (menu thread events),
/// only while the Logs toggle is on.
#[cfg(windows)]
pub(crate) fn diag(line: &str) {
    if !crate::settings::logs_on() {
        return;
    }
    use std::io::Write as _;
    let path = crate::settings::log_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let s = t.as_secs();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(
            f,
            "{:02}:{:02}:{:02}.{:03} menu: {line}",
            s / 3600 % 24,
            s / 60 % 60,
            s % 60,
            t.subsec_millis()
        );
    }
}

/// Once per run: every `VICTORY_*` (and a few renderer-ish) variable of
/// this process's environment, and the config-looking files next to the
/// injected exe — the live sources the details panel can read, dumped so
/// the log shows what is actually there.
#[cfg(windows)]
fn diag_env() {
    let mut vars: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| {
            let k = k.to_ascii_uppercase();
            k.contains("CPTNTRAINER")
                || k.contains("VICTORY")
                || k.contains("DLSS")
                || k.contains("FSR")
                || k.contains("RES")
        })
        .collect();
    vars.sort();
    for (k, v) in vars {
        diag(&format!("env {k}={v}"));
    }
    // The injected exe's own folder: config files the game may keep.
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if let Some(dir) = exe.parent() {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if [".ini", ".cfg", ".json", ".txt", ".yaml", ".toml"]
                    .iter()
                    .any(|ext| name.ends_with(ext))
                {
                    diag(&format!(
                        "game dir file: {}",
                        e.file_name().to_string_lossy()
                    ));
                }
            }
        }
    }
}

/// The OS's name, version and build from the registry
/// (`SOFTWARE\Microsoft\Windows NT\CurrentVersion`).
#[cfg(windows)]
fn os_version() -> String {
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    let path: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let query = |key: windows_sys::Win32::System::Registry::HKEY, name: &str| -> String {
        let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut buf = [0u16; 128];
        let mut len = (buf.len() * 2) as u32;
        // SAFETY: plain registry queries on an open key.
        unsafe {
            if RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            ) != 0
            {
                return String::new();
            }
        }
        let n = (len as usize / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
            .trim_matches('\0')
            .trim()
            .to_owned()
    };
    // SAFETY: opens the key read-only.
    let mut key = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
        return String::new();
    }
    let product = query(key, "ProductName");
    let display = query(key, "DisplayVersion");
    let build = query(key, "CurrentBuild");
    // SAFETY: closes the key opened above.
    unsafe { RegCloseKey(key) };
    let mut os = product;
    if !display.is_empty() {
        os.push(' ');
        os.push_str(&display);
    }
    if !build.is_empty() {
        os.push_str(&format!(" ({build})"));
    }
    os
}

/// Once per run: the machine's components for the log — the same
/// figures the details panel shows, so every log carries what it ran on.
#[cfg(windows)]
fn diag_hw() {
    let c = crate::sysinfo::components();
    let mut parts = Vec::new();
    let os = os_version();
    if !os.is_empty() {
        parts.push(os);
    }
    if !c.cpu_name.is_empty() {
        parts.push(format!("CPU {} ({}c)", c.cpu_name, c.cpu_cores));
    }
    if !c.gpu_name.is_empty() {
        parts.push(format!("GPU {} ({:.0} GB VRAM)", c.gpu_name, c.gpu_vram_gb));
    }
    if c.ram_total_gb > 0.0 {
        let kind = if c.ram_kind.is_empty() {
            String::new()
        } else {
            format!(" {}", c.ram_kind)
        };
        let mts = if c.ram_mts != 0 {
            format!(" {} MT/s", c.ram_mts)
        } else {
            String::new()
        };
        parts.push(format!(
            "RAM {:.0} GB{}{} ({:.1} GB used)",
            c.ram_total_gb, kind, mts, c.ram_used_gb
        ));
    }
    if !parts.is_empty() {
        diag(&format!("hw: {}", parts.join(" | ")));
    }
}

/// The New PC layout's mouse: where it was, which buttons were down,
/// and the slider row a drag holds. (ViceDeck drives the mouse itself; kept
/// so the trainer's updates still merge.)
#[cfg(windows)]
#[derive(Default)]
#[allow(dead_code)]
struct PcMouse {
    last: Option<(i32, i32)>,
    left: bool,
    right: bool,
    middle: bool,
    /// The slider row a drag holds and the track position it shows.
    drag: Option<(usize, f64)>,
}

#[cfg(windows)]
#[allow(dead_code)]
impl PcMouse {
    /// Forgets everything: the menu closed or left the PC layout. A
    /// drag cut short sends nothing. The physical button states stay
    /// current, so a button already held outside does not become a fresh
    /// click when the cursor comes back.
    fn reset(&mut self, app: &mut App) {
        if self.drag.is_some() {
            app.menu.cancel_preview();
        }
        let left = Self::button(0, crate::input::VK_LBUTTON);
        let right = Self::button(1, crate::input::VK_RBUTTON);
        let middle = Self::button(2, 0x04);
        *self = PcMouse {
            left,
            right,
            middle,
            ..PcMouse::default()
        };
        knobs::set_cursor(None);
    }

    /// The hook's view of a mouse button when it runs, else the key state.
    fn button(bit: u8, vk: u8) -> bool {
        knobs::ll_button(bit).unwrap_or_else(|| crate::poll::down(vk))
    }

    /// One sample: hover, clicks, drags and the wheel, answered on the
    /// menu. Whether anything changed (a repaint is due).
    fn step(&mut self, app: &mut App) -> bool {
        use crate::input::{VK_LBUTTON, VK_RBUTTON};
        use crate::model::PcHit;
        let (Some(at), Some((sx, sy)), Some((w, h))) = (
            knobs::menu_at(),
            crate::poll::cursor_pos(),
            crate::paint::pc_size(),
        ) else {
            knobs::set_cursor(None);
            return false;
        };
        let (x, y) = (sx - at.0, sy - at.1);
        let over = x >= 0 && y >= 0 && x < w && y < h;
        knobs::set_cursor(over.then_some((x, y)));
        let moved = self.last != Some((x, y));
        self.last = Some((x, y));
        // The hook's view first: the presses it keeps from the title
        // never reach the key state.
        let on_title = knobs::title_under_mouse();
        let left = Self::button(0, VK_LBUTTON);
        let right = Self::button(1, VK_RBUTTON);
        let middle = Self::button(2, 0x04);
        let pressed = on_title && left && !self.left;
        let right_pressed = on_title && right && !self.right;
        let middle_pressed = on_title && middle && !self.middle;
        self.left = left;
        self.right = right;
        self.middle = middle;
        let mut changed = false;
        // A slider drag follows the mouse anywhere and only shows its
        // number; letting go sends it, once.
        if let Some((row, f)) = self.drag {
            if !left {
                self.drag = None;
                changed |= app.menu.mouse_slider(row, f, &mut app.backend);
            } else if moved && let Some(f) = crate::paint::pc_track(row, x) {
                self.drag = Some((row, f));
                changed |= app.menu.mouse_slider_preview(row, f);
            }
            knobs::take_wheel();
            return changed;
        }
        let hit = if over {
            crate::paint::pc_hit(x, y)
        } else {
            PcHit::Nothing
        };
        let hover = match hit {
            PcHit::Back => 1,
            PcHit::Page(down) => 2 + u32::from(down),
            PcHit::Rail(i) => 100 + i as u32,
            PcHit::Search => 4,
            _ => 0,
        };
        if hover != app.hover {
            app.hover = hover;
            changed = true;
        }
        if moved && let PcHit::Row(i) | PcHit::Slider(i, _) = hit {
            changed |= app.menu.mouse_hover(i);
        }
        if pressed {
            changed |= match hit {
                PcHit::Back => app.handle(Input::Back),
                PcHit::Rail(i) => app.menu.mouse_category(i, &mut app.backend),
                PcHit::Row(i) => app.menu.mouse_click(i, &mut app.backend),
                PcHit::Slider(i, f) => {
                    self.drag = Some((i, f));
                    app.menu.mouse_slider_preview(i, f)
                }
                PcHit::Page(down) => app.menu.mouse_page(down),
                PcHit::Search => app.menu.search_open(),
                PcHit::Nothing => false,
            };
        }
        // A right click goes back a page — never closes the menu.
        if right_pressed && over && app.menu.depth() > 0 {
            changed |= app.handle(Input::Back);
        }
        // The middle click stars the row under the pointer.
        if middle_pressed && let PcHit::Row(i) = hit {
            changed |= app.menu.mouse_hover(i);
            changed |= app.menu.toggle_favourite();
        }
        // The wheel steps the selection wherever the pointer is: the
        // title never sees it while this menu is open. It stops at the
        // page's ends — the arrows wrap, the wheel does not.
        let notches = knobs::take_wheel();
        for _ in 0..notches.unsigned_abs().min(10) {
            if !app.menu.mouse_wheel(notches < 0) {
                break;
            }
            changed = true;
        }
        changed
    }
}

/// The text entry's keys, as presses: letters, digits, space, Backspace
/// and Escape on the keyboard; Ctrl+F opens the search, F2 renames the
/// row, H stars it; on the pad the right-stick click stars it.
#[cfg(windows)]
struct TextKeys {
    down: [bool; 256],
    pad: u16,
    primed: bool,
    keys_stale: bool,
}

#[cfg(windows)]
impl Default for TextKeys {
    fn default() -> Self {
        TextKeys {
            down: [false; 256],
            pad: 0,
            primed: false,
            keys_stale: false,
        }
    }
}

#[cfg(windows)]
impl TextKeys {
    const VK_ESCAPE: u8 = 0x1B;
    const VK_SPACE: u8 = 0x20;
    const VK_CONTROL: u8 = 0x11;
    const VK_F2: u8 = 0x71;
    const VK_MINUS: u8 = 0xBD;

    fn edge(&mut self, vk: u8) -> bool {
        let now = crate::poll::down(vk);
        let was = std::mem::replace(&mut self.down[vk as usize], now);
        now && !was
    }

    /// Catches every tracked key edge up with the physical state without
    /// acting on any of them.
    fn sync_keyboard(&mut self) {
        for vk in (b'0'..=b'9').chain(b'A'..=b'Z').chain([
            Self::VK_SPACE,
            Self::VK_MINUS,
            Self::VK_ESCAPE,
            Self::VK_F2,
            crate::input::VK_BACK,
        ]) {
            self.edge(vk);
        }
    }

    /// The menu is closed: the first sample after it opens is a baseline,
    /// never a press that was already held outside it.
    fn unprime(&mut self) {
        self.primed = false;
    }

    fn step(&mut self, app: &mut App, focused: bool, pad: u16) -> bool {
        if !self.primed {
            self.sync_keyboard();
            self.pad = pad;
            self.primed = true;
            self.keys_stale = false;
        }
        let mut changed = false;
        let pressed = pad & !self.pad;
        self.pad = pad;
        let typing = app.menu.entry_typing();
        if !typing && pressed & crate::input::PAD_R3 != 0 {
            changed |= app.menu.toggle_favourite();
        }
        // The left-stick click pins instead — the keep-across-restarts
        // mark, not the favourite's ordering one.
        if !typing && pressed & crate::input::PAD_L3 != 0 {
            changed |= app.menu.toggle_pin(&app.backend);
        }
        // Typing is the keyboard's: the pad writes nothing. Its B backs
        // out of an entry through the usual input path.
        if !focused {
            self.keys_stale = true;
            return changed;
        }
        if self.keys_stale {
            self.sync_keyboard();
            self.keys_stale = false;
        }
        let ctrl = crate::poll::down(Self::VK_CONTROL);
        if ctrl && self.edge(b'F') {
            return app.menu.search_open() | changed;
        }
        // A bare H stars the row — the edge is not consumed while typing,
        // so the letter still writes into a rename or the search. F is the
        // game's own again.
        if !typing && self.edge(b'H') {
            changed |= app.menu.toggle_favourite();
        }
        // A bare J pins the row — same deal as H: never consumed while
        // typing, so the letter still writes into the search or a rename.
        if !typing && self.edge(b'J') {
            changed |= app.menu.toggle_pin(&app.backend);
        }
        if self.edge(Self::VK_F2) {
            changed |= app.menu.rename_selected(&app.backend);
        }
        if !typing {
            // Keep the edges current so a held key does not type at once.
            self.sync_keyboard();
            return changed;
        }
        let shift = crate::poll::down(0x10);
        for vk in (b'0'..=b'9').chain(b'A'..=b'Z') {
            if self.edge(vk) && !ctrl {
                let c = vk as char;
                changed |= app
                    .menu
                    .entry_char(if shift { c } else { c.to_ascii_lowercase() });
            }
        }
        if self.edge(Self::VK_SPACE) {
            changed |= app.menu.entry_char(' ');
        }
        if self.edge(Self::VK_MINUS) {
            changed |= app.menu.entry_char(if shift { '_' } else { '-' });
        }
        if self.edge(crate::input::VK_BACK) && !app.menu.entry_backspace() {
            changed |= app.handle(Input::Back);
        } else {
            changed |= app.menu.entry_typing() != typing;
        }
        if self.edge(Self::VK_ESCAPE) {
            changed |= app.menu.entry_cancel();
        }
        changed
    }
}

/// The thread: samples, moves, paints.
#[cfg(windows)]
fn run() {
    diag("menu thread up");
    diag_env();
    diag_hw();
    let mut app = App::new(system_fonts());
    if opens_at_start(std::env::var_os("CPTNTRAINER_MENU_OPEN").as_deref()) {
        app.handle(Input::Toggle);
    }
    let mut keys = Keys::default();
    let mut pads = crate::poll::Pads::default();
    let mut version = 0u64;
    let mut was_open = false;
    let mut last_preset_chord = None;
    let mut driver = crate::deck::win::Driver::default(); // ViceDeck
    let mut text = TextKeys::default();
    loop {
        if quit_requested() {
            // A pinned value changed in the debounce's last breath still
            // owes the file its write — the loop is leaving, do it now.
            crate::pins::flush_final();
            crate::game::flush_npc_shape_final();
            return;
        }
        let now = Instant::now();
        // The keyboard is read with one of our windows in front, and not
        // while something else of ours has it (the F1 settings menu).
        let focused = crate::poll::focused() && !knobs::keyboard_elsewhere();
        // ViceDeck: what is down, and the same with the button that is held
        // for the combinations in RB's place.
        let pad_down = crate::deck::pad::buttons(pads.buttons());
        let pad = crate::deck::pad::combine(
            pad_down,
            !app.menu.is_open() && !crate::emotewheel::wheel_open() && !crate::emotewheel::locker_open() && !crate::spooner::editor_on(),
        );
        let mut changed = false;
        // Losing the foreground means the player clicked or alt-tabbed away:
        // close the menu at once so the next click on the title belongs to
        // the game, rather than first having to dismiss a still-open overlay.
        if app.menu.is_open() && !crate::poll::focused() {
            changed |= app.menu.close();
        }
        // The text entry (search, rename): its keys first, kept from the
        // menu's own navigation — Backspace deletes instead of going back.
        // ViceDeck: a number being typed has the keys before anything else.
        let editing = app.deck.editing();
        changed |= driver.keys(&mut app.deck, &mut app.menu, &mut app.backend, focused);
        if app.menu.is_open() && !editing {
            changed |= text.step(&mut app, focused, pad);
        } else {
            text.unprime();
        }
        changed |= crate::deck::win::pads(&mut app.deck, &mut app.menu, &mut app.backend); // ViceDeck
        let preset_chord = focused
            .then(|| {
                preset_for_chord(
                    crate::poll::down(0x75), // F6
                    [
                        crate::poll::down(b'1'),
                        crate::poll::down(b'2'),
                        crate::poll::down(b'3'),
                    ],
                )
            })
            .flatten();
        if preset_chord != last_preset_chord {
            if !app.menu.is_open() && !knobs::keyboard_elsewhere() {
                if let Some(id) = preset_chord {
                    let notice = match app.backend.set(id, Value::None) {
                        Ok(Some(notice)) => notice,
                        Ok(None) => format!("{} preset applied.", &id[7..]),
                        Err(error) => error,
                    };
                    knobs::show_notice(notice);
                }
            }
            last_preset_chord = preset_chord;
        }
        let typing = app.menu.entry_typing() || app.deck.editing();
        knobs::set_typing(typing);
        // ViceDeck: unlock camera rotation while editing body shape.
        let body_cam = app.menu.is_open() && !typing && crate::deck::body::is_body_page(&app.menu);
        if !body_cam {
            crate::deck::end_body_look();
        }
        knobs::set_body_camera(body_cam);
        crate::deck::helper::tick(focused, app.menu.is_open() || crate::spooner::editor_on() || crate::emotewheel::wheel_open(), pad); // ViceDeck
        // ViceDeck: the autopilot's and the garage's keys.
        {
            let free = focused && !app.menu.is_open() && !typing && !crate::spooner::editor_on() && !crate::emotewheel::wheel_open();
            match crate::deck::pressed(free, app.backend.value("vehicle.autopilot") == Value::Bool(true)) {
                Some(crate::deck::drive::Press::Autopilot(on)) => {
                    let done = app.backend.available("vehicle.autopilot").and_then(|()| app.backend.set("vehicle.autopilot", Value::Bool(on)));
                    match done {
                        Err(why) => knobs::show_notice(why),
                        Ok(_) if !on => knobs::show_notice("Autopilot off."),
                        Ok(_) => {}
                    }
                }
                Some(crate::deck::drive::Press::CallCar) => crate::game::call_car(),
                None => {}
            }
        }
        if crate::emotewheel::take_close_menu_request() && app.menu.is_open() {
            changed |= app.menu.close();
        }
        {
            let (out_w, out_h) = output_size().unwrap_or((1920, 1080));
            crate::emotewheel::tick_input(
                app.menu.is_open() || typing || knobs::keyboard_elsewhere(),
                out_w as i32,
                out_h as i32,
                pad,
                pads.sticks(),
            );
        }
        let held = if focused {
            Held::of_keys(
                crate::poll::held_keys().filter(|&vk| !(typing && vk == crate::input::VK_BACK)),
            )
        } else if app.menu.is_open()
            && crate::poll::cursor_pos().is_some_and(|(cx, cy)| {
                knobs::in_game_rect(cx, cy).unwrap_or(false)
            })
        {
            // Another window has the keyboard, but the cursor is back on
            // the title: the toggle keys alone still answer, so F4 closes
            // the menu — everything else stays the foreign window's, so
            // typing there never navigates here.
            Held::of_keys(
                crate::poll::held_keys()
                    .filter(|&vk| vk == crate::input::VK_F4 || vk == crate::input::VK_INSERT),
            )
        } else {
            Held::default()
        };
        let held = held.union(Held::of_pad(crate::deck::pad::steer(pad, app.menu.is_open())));
        for input in keys.step(held, now) {
            changed |= crate::deck::win::navigate(
                &mut app.deck, &mut app.menu, &mut app.backend, input, editing,
            );
        }
        changed |= app.refresh_mods();
        if let Some(favs) = app.menu.take_favourites_changed() {
            crate::settings::write_through(|doc| {
                doc.set(
                    "menu.favourites",
                    toml::Value::Array(
                        favs.iter()
                            .map(|f| crate::settings::text(*f))
                            .collect(),
                    ),
                );
            });
        }
        // The shop follows the car only while one of its rows shows.
        crate::vehshop::VIEWING.store(
            is_open()
                && app.menu.selected().is_some_and(|i| {
                    i.id.starts_with("vshop.") || i.id.starts_with("go.vshop.")
                }),
            std::sync::atomic::Ordering::Relaxed,
        );
        // Entering the editor closes the menu: the keys are the editor's.
        if crate::spooner::take_close_menu() && app.menu.close() {
            changed = true;
        }
        // The visual changed: the tree's conditional items are rebuilt.
        if knobs::take_tree_stale()
            || crate::vehshop::DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed)
            || crate::spooner::DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            app.menu
                .refresh_pages(crate::tree::pages_with_mods(), MODS + 1);
            changed = true;
        }
        // The New PC layout's mouse, while it is open and the cursor is
        // on the title's window. The foreground focus does not matter:
        // the overlay is topmost, so hovering it always answers — even
        // after clicking another window and coming back, which never
        // returns the focus by itself. A click meant for a foreign
        // window covering the point is filtered inside the step by the
        // hook's z-order verdict.
        if app.menu.is_open() {
            let scale = scale_for(HEIGHT.load(Ordering::Relaxed));
            changed |= driver.mouse(&mut app.deck, &mut app.menu, &mut app.backend, scale);
        } else {
            app.deck.release(&mut app.menu);
            if !crate::emotewheel::wheel_open() && !crate::emotewheel::locker_open() {
                knobs::take_wheel();
            }
        }
        let open = app.menu.is_open();
        if open != was_open {
            // The menu-open slow motion engages or lets go (the world's
            // half/quarter/paused speed while the menu is up).
            crate::game::menu_visibility(open);
        }
        if open && !was_open {
            welcome_once(&mut app.menu);
            diag("menu open");
        } else if !open && was_open {
            diag("menu closed");
            // The pad buttons still down — RB + A — stay hidden
            // from the title until let go: the press that closed the
            // menu must not reach the game.
            crate::input::pad_closed(pad_down);
            crate::deck::pad::closed(); // ViceDeck
            crate::deck::keys::closed(); // ViceDeck
        }
        was_open = open;
        if !open {
            crate::input::pad_linger_tick(pad_down);
        }
        // Closed: presents stop drawing at once. Opened: once its picture
        // is painted (below), so no present shows the one from last time.
        if !open && is_open() {
            knobs::set_work(knobs::DRAW, false);
        }
        if open {
            // Things change behind the menu too (F3, a screenshot saved):
            // looked at twice a second.
            let stale = app
                .painted_at
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(500));
            if changed
                || stale
                || app.deck.needs_paint()
                || app
                    .last
                    .as_ref()
                    .is_some_and(|(_, s, _)| *s != scale_for(HEIGHT.load(Ordering::Relaxed)))
            {
                if let Some(layers) = app.repaint(scale_for(HEIGHT.load(Ordering::Relaxed))) {
                    version += 1;
                    *PAINTED.lock().unwrap_or_else(|e| e.into_inner()) =
                        (version, Some(Arc::new(layers)));
                } else {
                    app.painted_at = Some(Instant::now());
                }
            }
            if !is_open() {
                knobs::set_work(knobs::DRAW, true);
            }
        }
        // A pinned value that moved settles, then writes through once.
        crate::pins::flush();
        crate::game::flush_npc_shape();
        // The New PC menu follows the mouse: a faster beat while it is up.
        let beat = match (open, knobs::pc_layout()) {
            (true, true) => 4,
            (true, false) => 8,
            _ => 16,
        };
        std::thread::sleep(Duration::from_millis(beat));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn work_that_fails_is_taken_up_again() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static RUNS: AtomicU32 = AtomicU32::new(0);
        lasting("test", || {
            if RUNS.fetch_add(1, Ordering::Relaxed) < 2 {
                panic!("on purpose");
            }
        });
        assert_eq!(RUNS.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn a_long_log_starts_afresh_and_the_old_one_is_kept() {
        let dir = std::env::temp_dir().join(format!("vicedeck-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("ViceDeck.log");
        std::fs::write(&log, b"short").unwrap();
        trim_log(&log);
        assert!(log.exists());
        std::fs::write(&log, vec![b'x'; (2 << 20) + 1]).unwrap();
        trim_log(&log);
        assert!(!log.exists() && dir.join("ViceDeck.old.log").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn speedo_gear_labels_follow_the_vehicle_selector() {
        assert_eq!(speedo_gear_text(0), "R");
        assert_eq!(speedo_gear_text(-1), "N");
        assert_eq!(speedo_gear_text(crate::game::SPEEDO_GEAR_DRIVE), "D");
        assert_eq!(speedo_gear_text(1), "1");
        assert_eq!(speedo_gear_text(8), "8");
    }

    #[test]
    fn a_preview_is_painted_and_repaints_only_on_change() {
        let mut app = App::new(Box::new(crate::font::Dots));
        app.handle(Input::Toggle);
        assert!(app.repaint(1.0).is_some());
        assert!(app.repaint(1.0).is_none());
        app.handle(Input::Down);
        // ViceDeck paints whole pictures: no highlight band to describe.
        let l = app.repaint(1.0).unwrap();
        assert!(l.width > 0 && l.normal.len() == (l.width * l.height * 4) as usize);
        assert!(app.repaint(1.5).is_some(), "a new scale paints again");
    }

    #[test]
    fn only_one_asks_for_the_menu_open_at_start() {
        use std::ffi::OsStr;
        assert!(opens_at_start(Some(OsStr::new("1"))));
        assert!(!opens_at_start(Some(OsStr::new("0"))));
        assert!(!opens_at_start(Some(OsStr::new(""))));
        assert!(!opens_at_start(None));
        // What the thread does then: the first page, open, painted.
        let mut app = App::new(Box::new(crate::font::Dots));
        app.handle(Input::Toggle);
        assert!(app.menu.is_open() && app.menu.depth() == 0);
        assert_eq!(app.repaint(1.0).map(|l| l.page), Some(0));
    }

    #[test]
    fn closed_menu_preset_chords_require_f6_and_one_number() {
        assert_eq!(
            preset_for_chord(true, [true, false, false]),
            Some("preset.drive")
        );
        assert_eq!(
            preset_for_chord(true, [false, true, false]),
            Some("preset.chaos")
        );
        assert_eq!(
            preset_for_chord(true, [false, false, true]),
            Some("preset.calm")
        );
        assert_eq!(preset_for_chord(false, [true, false, false]), None);
        assert_eq!(preset_for_chord(true, [true, true, false]), None);
        assert_eq!(preset_for_chord(true, [false, false, false]), None);
    }

    #[test]
    fn scale_follows_the_picture() {
        let _one = knobs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        knobs::MENU_SCALE.set(1.0);
        assert_eq!(scale_for(2160), 2.0);
        assert_eq!(scale_for(1080), 1.0);
    }
}
