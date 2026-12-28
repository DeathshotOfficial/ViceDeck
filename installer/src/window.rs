// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The installer's window: its picture, its title bar inside the window, and
//! the work done beside it so it never freezes.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cptn_trainer_menu::deck::canvas::{Canvas, Fonts, Rect};
use cptn_trainer_menu::deck::tokens as t;
use cptn_trainer_menu::deck::widgets::{self as w, Hit, Motion, Ui};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::setup::{Setup, State};

const SIZE: (f32, f32) = (640.0, 500.0);
const MIN: (f32, f32) = (560.0, 470.0);
const CHANGE: Hit = Hit::Chip(0);
const INSTALL: Hit = Hit::Chip(1);
const RESTORE: Hit = Hit::Chip(2);
const REMOVE: Hit = Hit::Chip(3);
const BACK: Hit = Hit::Chip(4);
const TICK: usize = 1;

type Answer = Result<&'static str, String>;

struct App {
    setup: Arc<Mutex<Setup>>,
    state: State,
    original: bool,
    folder: Option<PathBuf>,
    /// What is being done now, and since when.
    busy: Option<&'static str>,
    since: Instant,
    /// Whether `state` holds, if only from a quick look: its buttons show
    /// while the folder is looked at properly.
    known: bool,
    /// Pressed during that look, and done right after it.
    next: Hit,
    /// The folder picked last, when the game is not in it. Nothing can be
    /// installed until another is picked.
    wrong: Option<PathBuf>,
    /// A folder picked during that look.
    chosen: Option<PathBuf>,
    done: Arc<Mutex<Option<(Option<Answer>, State, bool)>>>,
    said: Option<Answer>,
    fonts: Fonts,
    motion: Motion,
    painted: Instant,
    hits: Vec<(Rect, Hit)>,
    hover: Hit,
    down: Hit,
    ticking: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the window's state. `None` when it is already being used (a
/// message sent from inside a call) or gone.
fn app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn scale(hwnd: HWND) -> f32 {
    // SAFETY: a plain query.
    unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0
}

pub fn run(setup: Setup) {
    let guess = setup.guess();
    APP.set(Some(App {
        state: guess.unwrap_or(State::Nothing),
        original: setup.has_original(),
        folder: setup.folder.clone(),
        setup: Arc::new(Mutex::new(setup)),
        busy: None,
        since: Instant::now(),
        known: guess.is_some(),
        next: Hit::None,
        wrong: None,
        chosen: None,
        done: Arc::default(),
        said: None,
        fonts: Fonts::new(Box::new(cptn_trainer_menu::gdi::Gdi)),
        motion: Motion::default(),
        painted: Instant::now(),
        hits: Vec::new(),
        hover: Hit::None,
        down: Hit::None,
        ticking: false,
    }));
    // SAFETY: the window, its class and its messages live on this thread.
    unsafe {
        let me = GetModuleHandleW(std::ptr::null());
        let class = wide("ViceDeckSetup");
        let icon = LoadIconW(me, 1 as _);
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: me,
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let k = GetDpiForSystem().max(96) as f32 / 96.0;
        let (cw, ch) = ((SIZE.0 * k) as i32, (SIZE.1 * k) as i32);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let title = wide("ViceDeck Setup");
        let hwnd = CreateWindowExW(
            0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW,
            (sw - cw) / 2, (sh - ch) / 2, cw, ch,
            std::ptr::null_mut(), std::ptr::null_mut(), me, std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        // The system's shadow, rounded corners and snapping, without its bar
        // or its outline.
        let set = |what: i32, v: u32| {
            DwmSetWindowAttribute(hwnd, what as u32, (&raw const v).cast(), 4);
        };
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32);
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
        DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        work(hwnd, None, |_| None);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn redraw(hwnd: HWND) {
    // SAFETY: the window is this thread's.
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

fn tick(hwnd: HWND, on: bool) {
    app(|a| {
        if a.ticking != on {
            a.ticking = on;
            // SAFETY: the window is this thread's.
            unsafe {
                if on {
                    SetTimer(hwnd, TICK, 10, None);
                } else {
                    KillTimer(hwnd, TICK);
                }
            }
        }
    });
}

const INSTALLING: &str = "Installing ViceDeck";
const RESTORING: &str = "Putting the original back";
const REMOVING: &str = "Removing";
const LOOKING: &str = "Looking at your game's folder";

impl App {
    /// Only looking, and what to show is known already.
    fn quiet(&self) -> bool {
        self.known && self.next == Hit::None && self.busy.is_none_or(|b| b == LOOKING)
    }
}

/// Does `what` beside the window, then looks at the folder again.
fn work(hwnd: HWND, saying: Option<&'static str>, what: impl FnOnce(&mut Setup) -> Option<Answer> + Send + 'static) {
    let started = app(|a| {
        if a.busy.is_some() {
            return false;
        }
        a.busy = Some(saying.unwrap_or(LOOKING));
        a.since = Instant::now();
        if saying.is_some() {
            a.said = None;
        }
        let (setup, done) = (a.setup.clone(), a.done.clone());
        std::thread::spawn(move || {
            let mut s = setup.lock().unwrap_or_else(|e| e.into_inner());
            let answer = what(&mut s);
            let (state, original) = (s.state(), s.has_original());
            *done.lock().unwrap_or_else(|e| e.into_inner()) = Some((answer, state, original));
        });
        true
    });
    if started == Some(true) {
        tick(hwnd, true);
        redraw(hwnd);
    }
}

fn act(hwnd: HWND, hit: Hit) {
    // A look at the folder can take Windows seconds: the press waits for it.
    let later = matches!(hit, INSTALL | RESTORE | REMOVE)
        && app(|a| {
            let looking = a.busy == Some(LOOKING);
            if looking {
                a.next = hit;
                a.said = None;
                a.since = Instant::now();
            }
            looking
        }) == Some(true);
    if later {
        return redraw(hwnd);
    }
    match hit {
        // SAFETY: the window is this thread's.
        Hit::Close => unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        },
        Hit::Minimize => unsafe {
            ShowWindow(hwnd, SW_MINIMIZE);
        },
        Hit::Zoom => unsafe {
            ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
        },
        INSTALL => work(hwnd, Some(INSTALLING), |s| {
            Some(s.install().map(|()| if s.uses_ctrl_m() {
                "Done. Start the game and press Ctrl+M to open ViceDeck."
            } else {
                "Done. Start the game and press F4 to open ViceDeck."
            }))
        }),
        RESTORE => work(hwnd, Some(RESTORING), |s| {
            Some(s.restore().map(|()| "The original trainer is back."))
        }),
        REMOVE => work(hwnd, Some(REMOVING), |s| {
            Some(s.remove().map(|()| "ViceDeck was removed."))
        }),
        BACK => {
            app(|a| (a.wrong, a.said) = (None, None));
            redraw(hwnd);
        }
        CHANGE => {
            if let Some(dir) = pick(hwnd) {
                app(|a| a.chosen = Some(dir));
                choose(hwnd);
            }
        }
        _ => {}
    }
}

/// Takes the folder picked, once nobody is looking at the one before.
fn choose(hwnd: HWND) {
    let taken = app(|a| {
        if a.busy.is_some() {
            return false;
        }
        let Some(dir) = a.chosen.take() else { return false };
        let mut s = a.setup.lock().unwrap_or_else(|e| e.into_inner());
        let r = s.choose(dir.clone());
        a.wrong = r.is_err().then_some(dir);
        a.folder = s.folder.clone();
        let guess = s.guess();
        drop(s);
        a.known = guess.is_some();
        a.state = guess.unwrap_or(State::Nothing);
        a.said = r.err().map(Err);
        true
    });
    if taken == Some(true) {
        work(hwnd, None, |_| None);
    }
}

/// Windows' own folder picker.
fn pick(hwnd: HWND) -> Option<PathBuf> {
    // To look at the window without a hand on the mouse.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("VICEDECK_PICK") {
        return Some(dir.into());
    }
    use windows::Win32::Foundation::HWND as Owner;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    // SAFETY: COM is started on this thread and every pointer is owned here.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let picked = (|| {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            d.SetTitle(windows::core::w!("Choose the Suspect, LarpMoreBetter, Tequila or Vodka folder")).ok()?;
            d.Show(Some(Owner(hwnd))).ok()?;
            let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as _));
            path.map(PathBuf::from)
        })();
        if com.is_ok() {
            CoUninitialize();
        }
        picked
    }
}

fn draw(a: &mut App, cw: i32, ch: i32, k: f32, zoomed: bool) -> Vec<u8> {
    let quiet = a.quiet();
    let dt = a.painted.elapsed().as_secs_f32();
    a.painted = Instant::now();
    a.motion.dt = if dt > 0.25 { 0.016 } else { dt };
    a.motion.moving = false;
    let (ww, wh) = (cw as f32 / k, ch as f32 / k);
    let mut ui = Ui {
        c: Canvas::new(ww, wh, k),
        f: &mut a.fonts,
        m: &mut a.motion,
        hits: Vec::new(),
        hover: a.hover,
        down: a.down,
        accent: t::accent(0),
    };
    // Past the edges: the system rounds the window's own corners.
    ui.c.round(Rect::new(-40.0, -40.0, ww + 80.0, wh + 80.0), 1.0, t::WINDOW);

    let cy = 32.0;
    ui.label(24.0, cy, 80.0, "Vice", true, t::T_BRAND, ui.accent);
    let vw = ui.width("Vice", true, t::T_BRAND);
    ui.label(24.0 + vw, cy, 80.0, "Deck", true, t::T_BRAND, t::TEXT);
    let dw = ui.width("Deck", true, t::T_BRAND);
    ui.label(24.0 + vw + dw + 10.0, cy + 1.0, 80.0, "Setup", false, t::T_BODY, t::FAINT);
    let bar = ww - 16.0;
    ui.icon_button(Rect::new(bar - 34.0, cy - 17.0, 34.0, 34.0), Hit::Close, false, w::cross);
    ui.icon_button(Rect::new(bar - 74.0, cy - 17.0, 34.0, 34.0), Hit::Zoom, zoomed, w::zoom);
    ui.icon_button(Rect::new(bar - 114.0, cy - 17.0, 34.0, 34.0), Hit::Minimize, false, w::dash);

    // Centred and no wider than it reads well.
    let cw = (ww - 48.0).min(720.0);
    let x = (ww - cw) / 2.0;
    let (accent, good) = (ui.accent, t::accent(1));
    let (title, text, dot) = match a.state {
        State::NoFolder => (
            "Where is the game?",
            "Choose the Suspect launcher folder or your LarpMoreBetter, Tequila or Vodka install folder.",
            t::WARN,
        ),
        State::Nothing => ("Ready to install", "Close the game, then press Install.", accent),
        State::Original => (
            "Ready to install",
            "Close the game, then press Install. ViceDeck takes the place of the trainer you have now. A copy of it is kept, so you can go back any time.",
            accent,
        ),
        State::Outdated => ("Update ready", "Another version of ViceDeck is installed. Close the game, then press Update.", accent),
        State::Installed => ("ViceDeck is installed", "Press Ctrl+M in Suspect or native LarpMoreBetter. In Tequila and Vodka, press F4 or Insert.", good),
    };
    let (title, text, dot) = if a.wrong.is_some() { ("The game is not in that folder", "", t::DANGER) } else { (title, text, dot) };
    let card = Rect::new(x, 72.0, cw, 128.0);
    ui.c.round(card, t::R_CARD, t::CARD);
    ui.c.disc(card.x + 24.0, card.y + 30.0, 5.0, dot);
    // What a press waits for is as good as begun.
    let doing = match (a.busy, a.next) {
        _ if quiet || a.wrong.is_some() => None,
        (Some(LOOKING), INSTALL) => Some(INSTALLING),
        (Some(LOOKING), RESTORE) => Some(RESTORING),
        (Some(LOOKING), REMOVE) => Some(REMOVING),
        (busy, _) => busy,
    };
    let title = doing.unwrap_or(title);
    ui.label(card.x + 40.0, card.y + 29.0, cw - 56.0, title, true, t::T_TITLE - 3.0, t::TEXT);
    let (text, ink) = match &a.said {
        _ if doing.is_some() => ("This can take a few seconds. Windows checks each file for viruses.", t::DIM),
        Some(Ok(s)) => (*s, good),
        Some(Err(s)) => (s.as_str(), t::WARN),
        None => (text, t::DIM),
    };
    for (i, l) in ui.f.wrap(text, t::T_BODY, k, cw - 40.0, 3).iter().enumerate() {
        ui.label(card.x + 20.0, card.y + 62.0 + i as f32 * 21.0, cw - 40.0, l, false, t::T_BODY, ink);
    }

    let place = Rect::new(x, card.bottom() + 12.0, cw, 68.0);
    ui.c.round(place, t::R_CARD, t::CARD);
    let found = a.folder.as_ref().filter(|_| a.wrong.is_none());
    let button = if found.is_some() { "Change" } else { "Choose" };
    let br = Rect::new(place.right() - 104.0, place.cy() - 17.0, 88.0, 34.0);
    ui.button(br, CHANGE, button, found.is_none());
    let (what, ink) = if a.wrong.is_some() { ("Runtime not found", t::DANGER) } else { ("Game folder", t::FAINT) };
    ui.label(place.x + 20.0, place.y + 22.0, 200.0, what, false, t::T_SMALL, ink);
    let room = br.x - place.x - 36.0;
    let path = a.wrong.as_ref().or(found).map_or("Not found yet".into(), |p| p.to_string_lossy().into_owned());
    // The end of a path says more than its beginning.
    let mut shown = path.clone();
    while ui.width(&shown, false, t::T_BODY) > room && shown.chars().count() > 4 {
        let rest: String = shown.trim_start_matches('\u{2026}').chars().skip(1).collect();
        shown = format!("\u{2026}{rest}");
    }
    ui.label(place.x + 20.0, place.y + 45.0, room, &shown, false, t::T_BODY, t::TEXT);

    let ready = doing.is_none() && found.is_some();
    let y = place.bottom() + 16.0;
    if doing.is_some() {
        // Where the buttons were: something that moves for as long as it lasts.
        let track = Rect::new(x, y + 19.0, cw, 6.0);
        ui.c.round(track, 3.0, t::CARD);
        let at = a.since.elapsed().as_secs_f32() / 1.5;
        let (from, to) = (at.fract() * 1.35 - 0.35, at.fract() * 1.35);
        let (from, to) = (from.max(0.0) * cw, to.min(1.0) * cw);
        if to - from > 6.0 {
            ui.c.round(Rect::new(x + from, track.y, to - from, 6.0), 3.0, accent);
        }
    }
    if a.wrong.is_some() && a.folder.is_some() {
        ui.button(Rect::new(x, y, 240.0, 44.0), BACK, "Back to the last game folder", false);
    }
    if ready {
        let main = match a.state {
            State::Outdated => "Update",
            State::Installed => "Install again",
            _ => "Install",
        };
        let mut at = x;
        ui.button(Rect::new(at, y, 170.0, 44.0), INSTALL, main, a.state != State::Installed);
        at += 182.0;
        let ours = matches!(a.state, State::Outdated | State::Installed);
        if a.original && a.state != State::Original {
            ui.button(Rect::new(at, y, 176.0, 44.0), RESTORE, "Go back to original", false);
            at += 188.0;
        }
        if ours || a.state == State::Original {
            ui.button(Rect::new(at, y, 104.0, 44.0), REMOVE, "Remove", false);
        }
    }

    // What it is, in the room under the buttons.
    let top = place.bottom() + 16.0 + 44.0;
    let tall = 100.0;
    if wh - top > tall + 24.0 {
        let y = top + ((wh - top - tall) / 2.0).min(60.0);
        let first = "Your city. ";
        ui.label(x, y + 14.0, cw, first, true, t::T_TITLE, t::TEXT);
        let w = ui.width(first, true, t::T_TITLE);
        ui.label(x + w, y + 14.0, cw - w, "Your deck.", true, t::T_TITLE, accent);
        let about = "Everything in one menu, right inside the game: cars and a valet, weapons, weather, emotes, aim assist, autopilot and your own keys.";
        for (i, l) in ui.f.wrap(about, t::T_BODY, k, cw, 3).iter().enumerate() {
            ui.label(x, y + 50.0 + i as f32 * 21.0, cw, l, false, t::T_BODY, t::DIM);
        }
    }

    a.hits = std::mem::take(&mut ui.hits);
    let mut px = ui.c.px;
    // The picture is RGBA, a Windows bitmap BGRA.
    px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    px
}

fn find(a: &App, x: f32, y: f32) -> Hit {
    a.hits.iter().rev().find(|h| h.0.has(x, y)).map_or(Hit::None, |h| h.1)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (lx, ly) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    // SAFETY: called by Windows for this thread's window with the message's
    // own arguments.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => {
                // No system bar: all of the window is ours. Maximised, the
                // system hangs its frame past the screen; stay on it.
                if IsZoomed(hwnd) != 0 {
                    let dpi = GetDpiForWindow(hwnd);
                    let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let (fx, fy) = (GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad, GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad);
                    let r = &mut (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                    r.left += fx;
                    r.right -= fx;
                    r.top += fy;
                    r.bottom -= fy;
                }
                return 0;
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: lx, y: ly };
                ScreenToClient(hwnd, &mut p);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut r);
                let k = scale(hwnd);
                let e = (6.0 * k) as i32;
                if IsZoomed(hwnd) == 0 {
                    let (l, rt) = (p.x < e, p.x >= r.right - e);
                    let (t, b) = (p.y < e, p.y >= r.bottom - e);
                    let edge = match (l, rt, t, b) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, ..) => HTLEFT,
                        (_, true, ..) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => HTNOWHERE,
                    };
                    if edge != HTNOWHERE {
                        return edge as LRESULT;
                    }
                }
                let hit = app(|a| find(a, p.x as f32 / k, p.y as f32 / k)).unwrap_or(Hit::None);
                return match hit {
                    // Windows 11 shows its snap layouts over this one.
                    Hit::Zoom => HTMAXBUTTON,
                    Hit::None if (p.y as f32) < 64.0 * k => HTCAPTION,
                    _ => HTCLIENT,
                } as LRESULT;
            }
            // The maximise button counts as the system's, so its presses
            // arrive here.
            WM_NCMOUSEMOVE => {
                let hit = if wp == HTMAXBUTTON as usize { Hit::Zoom } else { Hit::None };
                if app(|a| std::mem::replace(&mut a.hover, hit) != hit) == Some(true) {
                    let mut e = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };
                    TrackMouseEvent(&mut e);
                    redraw(hwnd);
                }
            }
            WM_NCLBUTTONDOWN if wp == HTMAXBUTTON as usize => {
                app(|a| a.down = Hit::Zoom);
                redraw(hwnd);
                return 0;
            }
            WM_NCLBUTTONUP if wp == HTMAXBUTTON as usize => {
                if app(|a| std::mem::replace(&mut a.down, Hit::None)) == Some(Hit::Zoom) {
                    act(hwnd, Hit::Zoom);
                }
                redraw(hwnd);
                return 0;
            }
            WM_MOUSEMOVE => {
                let k = scale(hwnd);
                let new = app(|a| {
                    let hit = find(a, lx as f32 / k, ly as f32 / k);
                    std::mem::replace(&mut a.hover, hit) != hit
                });
                if new == Some(true) {
                    let mut e = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    TrackMouseEvent(&mut e);
                    redraw(hwnd);
                }
                return 0;
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                app(|a| a.hover = Hit::None);
                redraw(hwnd);
            }
            WM_LBUTTONDOWN => {
                // From the point itself: a touch arrives without a move first.
                let k = scale(hwnd);
                app(|a| {
                    a.down = find(a, lx as f32 / k, ly as f32 / k);
                    a.hover = a.down;
                });
                SetCapture(hwnd);
                redraw(hwnd);
                return 0;
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                let k = scale(hwnd);
                let hit = app(|a| {
                    let down = std::mem::replace(&mut a.down, Hit::None);
                    if down == find(a, lx as f32 / k, ly as f32 / k) { down } else { Hit::None }
                });
                redraw(hwnd);
                act(hwnd, hit.unwrap_or(Hit::None));
                return 0;
            }
            WM_TIMER => {
                let mut next = Hit::None;
                let ended = app(|a| {
                    let end = a.done.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if let Some((answer, state, original)) = end {
                        (a.busy, a.state, a.original, a.known) = (None, state, original, true);
                        next = std::mem::replace(&mut a.next, Hit::None);
                        if answer.is_some() {
                            a.said = answer;
                        }
                    }
                    a.busy.is_none() && !a.motion.moving
                });
                redraw(hwnd);
                if ended == Some(true) {
                    tick(hwnd, false);
                }
                act(hwnd, next);
                choose(hwnd);
                return 0;
            }
            // Something may have changed while the player was elsewhere.
            WM_ACTIVATE if wp & 0xFFFF != 0 => work(hwnd, None, |_| None),
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut r);
                if r.right > 0 && r.bottom > 0 {
                    let zoomed = IsZoomed(hwnd) != 0;
                    let k = scale(hwnd);
                    let px = app(|a| (draw(a, r.right, r.bottom, k, zoomed), a.motion.moving || a.busy.is_some()));
                    if let Some((px, moving)) = px {
                        // The canvas rounds its size up to whole pixels.
                        let (pw, ph) = (Canvas::new(r.right as f32 / k, r.bottom as f32 / k, k).w, px.len() as i32 / 4);
                        let ph = ph / pw.max(1);
                        let mut bi: BITMAPINFO = std::mem::zeroed();
                        bi.bmiHeader = BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: pw,
                            biHeight: -ph,
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB,
                            ..std::mem::zeroed()
                        };
                        SetDIBitsToDevice(dc, 0, 0, pw as u32, ph as u32, 0, 0, 0, ph as u32, px.as_ptr().cast(), &bi, DIB_RGB_COLORS);
                        if moving {
                            EndPaint(hwnd, &ps);
                            tick(hwnd, true);
                            return 0;
                        }
                    }
                }
                EndPaint(hwnd, &ps);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_GETMINMAXINFO => {
                let k = scale(hwnd);
                let m = &mut *(lp as *mut MINMAXINFO);
                m.ptMinTrackSize = POINT { x: (MIN.0 * k) as i32, y: (MIN.1 * k) as i32 };
                return 0;
            }
            WM_DPICHANGED => {
                let r = &*(lp as *const RECT);
                SetWindowPos(hwnd, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return 0;
            }
            // Never closed halfway through a swap.
            WM_CLOSE if app(|a| a.busy.is_some_and(|b| b != LOOKING)) == Some(true) => return 0,
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
