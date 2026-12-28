// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The resource overlay: live PC usage over the game.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::canvas::Rect;
use super::sensors::{Reader, Sample};
use super::store::{self, Hud, METRICS};
use super::onscreen::{INK, SOFT, TRACK, write};
use super::tokens::{self as t, Rgba, alpha, mix};
use crate::overlay::Cmd;

const EVERY: Duration = Duration::from_millis(500);
/// Half a minute of samples.
const KEPT: usize = 60;
const EDGE: f32 = 18.0;

/// What the readings' own thread leaves for the drawing. Asking the graphics
/// card can take half a second: nothing that draws or answers the mouse may
/// ever wait for it, so no lock is held while reading.
struct State {
    now: Sample,
    past: [VecDeque<f32>; METRICS.len()],
    /// The longest text each reading was given room for.
    room: [String; METRICS.len()],
    ready: bool,
    /// The overlay was last drawn then.
    asked: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    now: Sample::NONE,
    past: [const { VecDeque::new() }; METRICS.len()],
    room: [const { String::new() }; METRICS.len()],
    ready: false,
    asked: None,
});
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

/// Keeps the readings coming while the overlay is drawn.
fn ask() {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).asked = Some(Instant::now());
    let mut thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
    if STOP.load(Ordering::Relaxed) || thread.as_ref().is_some_and(|t| !t.is_finished()) {
        return;
    }
    *thread = std::thread::Builder::new().name("deck readings".into()).spawn(watch).ok();
}

fn watch() {
    let mut reader = Reader::default();
    loop {
        let at = Instant::now();
        let s = reader.read();
        {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            // Nobody looks any more: the next look starts afresh.
            if st.asked.is_none_or(|a| a.elapsed() > EVERY * 4) {
                st.ready = false;
                return;
            }
            let of = |v: Option<(f32, f32)>| v.map(|(u, t)| u / t.max(0.1));
            let v = [
                s.fps, s.fps_game, s.cpu.map(|v| v / 100.0), s.gpu.map(|v| v / 100.0), of(s.ram), of(s.vram),
                s.gpu_temp.map(|v| v / 100.0), s.gpu_power, s.gpu_clock,
            ];
            for (past, v) in st.past.iter_mut().zip(v) {
                past.push_back(v.unwrap_or(0.0));
                if past.len() > KEPT {
                    past.pop_front();
                }
            }
            st.now = s;
            st.ready = true;
        }
        // Short naps: the trainer's unloading waits for this thread.
        while at.elapsed() < EVERY {
            if STOP.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        if STOP.load(Ordering::Relaxed) {
            return;
        }
    }
}

/// Ends the readings and waits for their thread: the trainer unloads next.
pub fn stop() {
    STOP.store(true, Ordering::Relaxed);
    let thread = THREAD.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(t) = thread {
        let _ = t.join();
    }
}

/// Where the overlay was last drawn, and the picture's size, 1080-line units.
static DRAWN: Mutex<Option<(Rect, (f32, f32))>> = Mutex::new(None);

/// One readout: its name, its text and how full it is (0 to 1).
struct Line {
    name: &'static str,
    value: String,
    share: Option<f32>,
    /// Which history its graph is.
    metric: usize,
}

fn lines(s: &Sample, h: &Hud) -> Vec<Line> {
    let gb = |v: Option<(f32, f32)>| {
        (v.map_or("-".into(), |(u, t)| format!("{u:.1} / {t:.0} GB")), v.map(|(u, t)| u / t.max(0.1)))
    };
    let pct = |v: Option<f32>| (v.map_or("-".into(), |v| format!("{v:.0}%")), v.map(|v| v / 100.0));
    let unit = |v: Option<f32>, u: &str| v.map_or("-".into(), |v| format!("{v:.0}{u}"));
    let (ram, vram, cpu, gpu) = (gb(s.ram), gb(s.vram), pct(s.cpu), pct(s.gpu));
    let all = [
        ("FPS", unit(s.fps, ""), None),
        ("Game FPS", unit(s.fps_game, ""), None),
        ("CPU", cpu.0, cpu.1),
        ("GPU", gpu.0, gpu.1),
        ("RAM", ram.0, ram.1),
        ("VRAM", vram.0, vram.1),
        ("GPU temp", unit(s.gpu_temp, "\u{b0}C"), s.gpu_temp.map(|v| v / 100.0)),
        ("GPU power", unit(s.gpu_power, " W"), None),
        ("GPU clock", unit(s.gpu_clock, " MHz"), None),
    ];
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| h.shown[*i])
        .map(|(metric, (name, value, share))| Line { name, value, share, metric })
        .collect()
}

/// The longest text reading `metric` can show; `value` is what it says now,
/// for the odd one that is longer still.
fn room(metric: usize, s: &Sample, value: &str) -> String {
    // Memory in use is at most all of it.
    let full = |v: Option<(f32, f32)>| v.map_or(String::new(), |(_, t)| format!("{t:.1} / {t:.0} GB"));
    let most = match metric {
        0 | 1 => "000".into(),
        2 | 3 => "100%".into(),
        4 => full(s.ram),
        5 => full(s.vram),
        6 => "100\u{b0}C".into(),
        7 => "000 W".into(),
        _ => "0000 MHz".into(),
    };
    let most = if value.chars().count() > most.chars().count() { value.to_owned() } else { most };
    most.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

/// Calm until something is nearly full, then warm, then red.
fn heat(share: Option<f32>, accent: Rgba) -> Rgba {
    match share {
        Some(s) if s >= 0.95 => t::DANGER,
        Some(s) if s >= 0.85 => t::WARN,
        _ => accent,
    }
}

fn corner(h: &Hud, w: f32, tall: f32, area: (f32, f32)) -> (f32, f32) {
    let (fx, fy) = match h.place {
        0 => (0.0, 0.0),
        1 => (1.0, 0.0),
        2 => (0.0, 1.0),
        3 => (1.0, 1.0),
        _ => (h.at.0 as f32, h.at.1 as f32),
    };
    let room = |a: f32, s: f32| (a - s - 2.0 * EDGE).max(0.0);
    (EDGE + fx * room(area.0, w), EDGE + fy * room(area.1, tall))
}

/// `text` with its capitals and digits centred on `mid`. `beside` is the size
/// of the text it shares a line with, so both sit on one baseline.
pub(super) fn text(out: &mut Vec<Cmd>, x: f32, mid: f32, text: &str, size: f32, beside: f32, colour: Rgba) {
    // Segoe UI: capitals are 0.7 of the size, the box starts 1.079 above
    // the baseline.
    let baseline = mid + 0.35 * beside;
    out.push(Cmd::Text { x, y: baseline - 1.079 * size, text: text.into(), size, colour });
}

/// When the aim assist's reach was last changed.
static REACH: Mutex<Option<Instant>> = Mutex::new(None);
const REACH_STAYS: f32 = 1.6;
const REACH_FADES: f32 = 0.5;

/// Shows how far the aim assist reaches, for a moment.
pub fn show_reach() {
    *REACH.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

/// The reach is on the picture now, not fading yet.
pub fn reach_shows() -> bool {
    REACH.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_secs_f32() < REACH_STAYS)
}

/// The reach as a circle round the crosshair, on a picture that shows
/// `height` degrees from top to bottom: its radius in 1080-line units.
fn reach_radius(zone: f32, height: f32) -> f32 {
    540.0 * zone.to_radians().tan() / (height.to_radians() / 2.0).tan()
}

fn draw_reach(out: &mut Vec<Cmd>, area: (f32, f32), measure: &dyn Fn(&str, f32) -> f32, age: f32, height: f32) {
    let k = 1.0 - ((age - REACH_STAYS) / REACH_FADES).clamp(0.0, 1.0);
    if k <= 0.001 {
        return;
    }
    let prefs = store::get();
    let accent = t::accent(prefs.accent);
    let (cx, cy) = (area.0 / 2.0, area.1 / 2.0);
    let r = reach_radius(prefs.aim.zone as f32, height);
    // A dark edge under the coloured one, to be seen on sky and sand alike.
    for (width, colour) in [(5.0, alpha(t::WINDOW, 0.55 * k)), (2.5, alpha(accent, k))] {
        out.push(Cmd::Circle { x: cx, y: cy, radius: r, width, colour });
    }
    let dot = 3.0;
    out.push(Cmd::RoundRect { x: cx - dot, y: cy - dot, w: dot * 2.0, h: dot * 2.0, radius: dot, colour: alpha(accent, k) });
    let says = if r > cy { "Reaches past the top and bottom of the screen" } else { "Picks people inside this circle" };
    let (size, pad) = (17.0, 16.0);
    let w = measure(says, size) + pad * 2.0;
    // Just under the circle, or near the bottom when that is off the screen.
    let y = (cy + r + 14.0).min(area.1 - 70.0);
    out.push(Cmd::RoundRect { x: cx - w / 2.0, y, w, h: 36.0, radius: 18.0, colour: alpha(t::WINDOW, 0.86 * k) });
    text(out, cx - w / 2.0 + pad, y + 18.0, says, size, size, alpha(t::TEXT, k));
}

/// Adds the overlay to `out`. `area` is the picture in 1080-line units;
/// `measure` answers how wide a text is at a size.
pub fn draw(out: &mut Vec<Cmd>, area: (f32, f32), measure: &dyn Fn(&str, f32) -> f32) {
    let reach = *REACH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = reach {
        // Ordinary play shows about 50 degrees; aiming zooms in, and the
        // people inside the circle stay the same.
        let height = crate::game::view_height().unwrap_or(50.0);
        draw_reach(out, area, measure, at.elapsed().as_secs_f32(), height);
        if at.elapsed().as_secs_f32() > REACH_STAYS + REACH_FADES {
            *REACH.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
    let mut marks = crate::game::missile_marks(area.0);
    let glass = super::aircraft_hud::ready(area.0, &mut marks);
    if let Some(marks) = marks {
        super::missile::draw(out, &marks, measure);
    }
    if let Some(glass) = glass {
        glass.draw(out);
    }
    let prefs = store::get();
    let h = &prefs.hud;
    let mut drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    if !h.on {
        *drawn = None;
        return;
    }
    ask();
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = &mut *state;
    if !st.ready {
        *drawn = None;
        return;
    }
    let ls = lines(&st.now, h);
    if ls.is_empty() {
        *drawn = None;
        return;
    }
    let k = h.size as f32 / 100.0;
    let accent = if h.clear { INK } else { t::accent(prefs.accent) };
    let glass = alpha(t::WINDOW, if h.clear { 0.0 } else { h.opacity as f32 / 100.0 });
    let (ink_of, name_of) = if h.clear { (INK, SOFT) } else { (t::TEXT, t::DIM) };
    let track = if h.clear { TRACK } else { mix(t::WELL, t::CONTROL, 0.6) };
    let say = if h.clear { write } else { text };
    let (small, body) = (14.0 * k, 17.0 * k);
    if h.strip {
        let gap = 20.0 * k;
        // Room for the longest text each reading can show: the strip stands
        // still while the numbers change.
        for l in &ls {
            let want = room(l.metric, &st.now, &l.value);
            if want.chars().count() > st.room[l.metric].chars().count() {
                st.room[l.metric] = want;
            }
        }
        let cells: Vec<(f32, f32)> =
            ls.iter().map(|l| (measure(l.name, small), measure(&st.room[l.metric], body))).collect();
        let w = cells.iter().map(|c| c.0 + 7.0 * k + c.1).sum::<f32>() + gap * (cells.len() as f32 + 1.0);
        let tall = 36.0 * k;
        let (x, y) = corner(h, w, tall, area);
        out.push(Cmd::RoundRect { x, y, w, h: tall, radius: tall / 2.0, colour: glass });
        let mut at = x + gap;
        for (l, c) in ls.iter().zip(&cells) {
            say(out, at, y + tall / 2.0, l.name, small, body, name_of);
            at += c.0 + 7.0 * k;
            let ink = if l.share.is_some_and(|s| s >= 0.85) { heat(l.share, accent) } else { ink_of };
            say(out, at, y + tall / 2.0, &l.value, body, body, ink);
            at += c.1 + gap;
        }
        *drawn = Some((Rect::new(x, y, w, tall), area));
        return;
    }
    let (w, pad) = (236.0 * k, 14.0 * k);
    let step = |l: &Line| if l.share.is_some() || (h.graphs && l.metric == 0) { 47.0 * k } else { 31.0 * k };
    let tall = ls.iter().map(step).sum::<f32>() + pad * 1.4;
    let (x, y) = corner(h, w, tall, area);
    out.push(Cmd::RoundRect { x, y, w, h: tall, radius: 16.0 * k, colour: glass });
    let mut top = y + pad * 0.8;
    for l in &ls {
        let ink = heat(l.share, accent);
        say(out, x + pad, top + 13.4 * k, l.name, small, body, name_of);
        let vw = measure(&l.value, body);
        say(out, x + w - pad - vw, top + 13.4 * k, &l.value, body, body, ink_of);
        let (gx, gw, base) = (x + pad, w - 2.0 * pad, top + 38.0 * k);
        if h.graphs && (l.share.is_some() || l.metric == 0) {
            let past = &st.past[l.metric];
            // Shares are drawn against full; the frame rate against its best.
            let full = if l.metric == 0 { past.iter().copied().fold(30.0, f32::max) } else { 1.0 };
            let bar = gw / KEPT as f32;
            for (i, v) in past.iter().enumerate() {
                let i = KEPT - past.len() + i;
                let tall = (v / full).clamp(0.04, 1.0) * 13.0 * k;
                out.push(Cmd::RoundRect {
                    x: gx + i as f32 * bar,
                    y: base - tall,
                    w: (bar * 0.72).max(1.0),
                    h: tall,
                    radius: bar * 0.36,
                    // Older samples fade out.
                    colour: alpha(ink, 0.25 + 0.75 * i as f32 / KEPT as f32),
                });
            }
        } else if let Some(s) = l.share {
            let (bh, by) = (5.0 * k, base - 8.0 * k);
            out.push(Cmd::RoundRect { x: gx, y: by, w: gw, h: bh, radius: bh / 2.0, colour: track });
            out.push(Cmd::RoundRect { x: gx, y: by, w: (gw * s.clamp(0.0, 1.0)).max(bh), h: bh, radius: bh / 2.0, colour: ink });
        }
        top += step(l);
    }
    *drawn = Some((Rect::new(x, y, w, tall), area));
}

pub fn drawn() -> Option<Rect> {
    DRAWN.lock().unwrap_or_else(|e| e.into_inner()).map(|d| d.0)
}

/// The overlay's place now, as shares of the free room.
pub fn place_now() -> (f64, f64) {
    match *DRAWN.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((r, area)) => share(r.x, r.y, r, area),
        None => store::get().hud.at,
    }
}

fn share(x: f32, y: f32, r: Rect, area: (f32, f32)) -> (f64, f64) {
    let one = |v: f32, a: f32, s: f32| {
        let room = a - s - 2.0 * EDGE;
        if room > 0.0 { f64::from(((v - EDGE) / room).clamp(0.0, 1.0)) } else { 0.0 }
    };
    (one(x, area.0, r.w), one(y, area.1, r.h))
}

/// Drags the overlay's corner to (`x`, `y`); written when the drag ends.
pub fn drag_to(x: f32, y: f32) {
    let Some((r, area)) = *DRAWN.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    let at = share(x, y, r, area);
    store::hold(|p| {
        p.hud.place = 4;
        p.hud.at = at;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_stays_on_the_picture_and_drags_where_asked() {
        let mut h = store::Prefs::default().hud;
        for place in 0..5 {
            h.place = place;
            h.at = (1.0, 1.0);
            let (x, y) = corner(&h, 236.0, 300.0, (1920.0, 1080.0));
            assert!(x >= 0.0 && y >= 0.0 && x + 236.0 <= 1920.0 && y + 300.0 <= 1080.0);
        }
        let r = Rect::new(0.0, 0.0, 236.0, 300.0);
        h.at = share(700.0, 400.0, r, (1920.0, 1080.0));
        let (x, y) = corner(&h, 236.0, 300.0, (1920.0, 1080.0));
        assert!((x - 700.0).abs() < 0.01 && (y - 400.0).abs() < 0.01);
    }

    /// Painted by the game's own painter: names and numbers sit in the
    /// middle of a line and on one baseline, at every overlay size.
    #[cfg(windows)]
    #[test]
    fn text_sits_in_the_middle() {
        let mut painter = crate::overlay::Painter::new(Box::new(crate::gdi::Gdi));
        for k in [0.7, 1.0, 1.35, 2.0] {
            let ink = |painter: &mut crate::overlay::Painter, s: &str, size: f32| {
                let mut out = Vec::new();
                text(&mut out, 10.0, 100.0, s, size * k, 17.0 * k, [255; 4]);
                let p = painter.paint(&out, 1.0).unwrap();
                let w = p.layers.width as usize * 4;
                let rows: Vec<usize> = p.layers.normal.chunks(w).enumerate()
                    .filter(|(_, r)| r.iter().skip(3).step_by(4).any(|a| *a > 100)).map(|(y, _)| y).collect();
                (p.origin.1 as f32 + rows[0] as f32, p.origin.1 as f32 + rows[rows.len() - 1] as f32 + 1.0)
            };
            let value = ink(&mut painter, "80", 17.0);
            assert!(((value.0 + value.1) / 2.0 - 100.0).abs() <= 1.0, "{k}: {value:?}");
            let name = ink(&mut painter, "CPU", 14.0);
            assert!((name.1 - value.1).abs() <= 1.0, "{k}: {name:?} {value:?}");
        }
    }

    /// The graphics card may take its time; the picture never does.
    #[test]
    fn drawing_never_waits_for_a_reading() {
        store::hold(|p| p.hud.on = true);
        let (mut worst, mut seen, from) = (Duration::ZERO, false, Instant::now());
        while from.elapsed() < Duration::from_millis(2500) {
            let at = Instant::now();
            let mut out = Vec::new();
            draw(&mut out, (1920.0, 1080.0), &|t, s| t.len() as f32 * s * 0.5);
            worst = worst.max(at.elapsed());
            seen |= !out.is_empty();
            std::thread::sleep(Duration::from_millis(5));
        }
        store::hold(|p| p.hud.on = false);
        assert!(seen, "readings arrive");
        assert!(worst < Duration::from_millis(60), "{worst:?}");
    }

    #[test]
    fn the_reach_is_shown_where_it_is_and_goes_away() {
        // Half of what the picture shows reaches its very edge.
        assert!((reach_radius(25.0, 50.0) - 540.0).abs() < 0.01);
        assert!(reach_radius(10.0, 36.0) > reach_radius(10.0, 50.0));
        let area = (1920.0, 1080.0);
        let shapes = |age: f32| {
            let mut out = Vec::new();
            draw_reach(&mut out, area, &|s, size| s.len() as f32 * size * 0.5, age, 50.0);
            out
        };
        let now = shapes(0.0);
        assert!(now.iter().any(|c| matches!(c, Cmd::Circle { x, y, .. } if (*x, *y) == (960.0, 540.0))));
        assert!(now.iter().all(|c| !matches!(c, Cmd::RoundRect { y, h, .. } if y + h > 1080.0)));
        assert!(shapes(REACH_STAYS + REACH_FADES).is_empty());
    }

    #[test]
    fn numbers_never_need_more_room() {
        let mut h = store::Prefs::default().hud;
        h.shown = [true; METRICS.len()];
        let sample = |k: f32| Sample {
            fps: Some(999.0 * k), fps_game: Some(999.0 * k), cpu: Some(100.0 * k), gpu: Some(100.0 * k), ram: Some((15.7 * k, 15.7)),
            vram: Some((6.0 * k, 6.0)), gpu_temp: Some(100.0 * k), gpu_power: Some(300.0 * k), gpu_clock: Some(2900.0 * k),
        };
        let rooms = |s: &Sample| lines(s, &h).iter().map(|l| room(l.metric, s, &l.value)).collect::<Vec<_>>();
        let full = rooms(&sample(1.0));
        for k in [0.0, 0.05, 0.3, 0.64, 0.99] {
            let s = sample(k);
            assert_eq!(rooms(&s), full, "{k}");
            for (l, r) in lines(&s, &h).iter().zip(&full) {
                assert!(l.value.chars().count() <= r.chars().count(), "{} {}", l.name, l.value);
            }
        }
    }

    #[test]
    fn unknown_readings_say_so() {
        let mut h = store::Prefs::default().hud;
        h.shown = [true; METRICS.len()];
        assert!(lines(&Sample::default(), &h).iter().all(|l| l.value == "-"));
        assert_eq!(heat(Some(0.99), t::accent(0)), t::DANGER);
    }
}
