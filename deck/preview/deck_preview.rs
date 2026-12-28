// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The real menu in a browser tab, with pretend game values: a way to look
//! at a UI change without starting the game. Never part of the trainer.
//!
//! `cargo run --release --example deck_preview`, then http://127.0.0.1:5197

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use cptn_trainer_menu::deck::{self, Deck, Key, Pointer, win};
use cptn_trainer_menu::input::{Held, Keys};
use cptn_trainer_menu::font::{Atlas, Face, FontSource};
use cptn_trainer_menu::model::{Backend, Id, Input, Kind, Menu, Value};
use cptn_trainer_menu::overlay::Painter;

const PORT: u16 = 5197;
const PAGE: &str = include_str!("page.html");

struct Demo {
    values: HashMap<Id, Value>,
    log: Vec<String>,
}

impl Backend for Demo {
    fn label_suffix(&self, id: Id) -> Option<String> {
        deck::garage::suffix(id).or_else(|| deck::rows::suffix(id))
    }
    fn value(&self, id: Id) -> Value {
        deck::rows::value(id).or_else(|| self.values.get(id).copied()).unwrap_or(Value::None)
    }
    fn set(&mut self, id: Id, value: Value) -> Result<Option<String>, String> {
        self.log.push(format!("{id} = {value:?}"));
        if let Some(answer) = deck::rows::set(id, value, self) {
            return answer;
        }
        if value == Value::None {
            return Ok(Some("Done (pretend game).".into()));
        }
        self.values.insert(id, value);
        Ok(None)
    }
    fn available(&self, id: Id) -> Result<(), String> {
        deck::rows::available(id).unwrap_or(Ok(()))
    }
    fn confirm(&self, id: Id) -> bool {
        id.starts_with("gm.attr_") || matches!(id, "gm.relationship" | "player.cash" | "player.bank")
    }
}

/// A pretend account: books what is taken after a moment, as the game does.
struct DemoBank {
    have: i64,
    due: Option<(i64, std::time::Instant)>,
    looked: std::time::Instant,
}

impl deck::shop::Bank for DemoBank {
    fn balance(&mut self) -> Option<i64> {
        if let Some((n, at)) = self.due
            && at.elapsed().as_millis() > 1500
        {
            self.have -= n;
            self.due = None;
        }
        deck::shop::told(self.have);
        Some(self.have)
    }
    fn take(&mut self, amount: i64) -> Result<(), String> {
        self.due = Some((amount, std::time::Instant::now()));
        Ok(())
    }
    fn room(&mut self) -> Option<i64> {
        let room = (65_000 - self.have).max(0);
        deck::shop::told_room(room);
        Some(room)
    }
    fn give(&mut self, amount: i64) -> Result<(), String> {
        self.due = Some((-amount, std::time::Instant::now()));
        Ok(())
    }
}

impl DemoBank {
    fn beat(&mut self) {
        use deck::shop::{Bank, End};
        if self.looked.elapsed().as_millis() < 250 {
            return;
        }
        self.looked = std::time::Instant::now();
        self.balance();
        self.room();
        match deck::shop::tick(self) {
            Some(End::Bought { model, .. }) => drop(deck::garage::add(&model)),
            Some(End::Sold { model, .. }) => drop(deck::garage::remove_model(&model)),
            _ => {}
        }
    }
}

struct State {
    menu: Menu,
    deck: Deck,
    demo: Demo,
    layers: Option<Arc<cptn_trainer_menu::paint::Layers>>,
    sent: u64,
    painted: u64,
    fonts: HashMap<u32, Atlas>,
    painter: Painter,
    pad: deck::pad::Sample,
    held: Keys,
    last_paint: std::time::Duration,
    started: std::time::Instant,
    /// What the closed menu shows: 0-4 the key helper on foot, in a car and so
    /// on, 10 the emote wheel; and whether for a pad.
    extra: (usize, bool),
    /// Plug, while `extra` is 20; the flag shows it large.
    plug: (deck::plug::App, deck::canvas::Fonts),
    bank: DemoBank,
}

impl State {
    fn new() -> State {
        let pages = cptn_trainer_menu::tree::pages_with_mods();
        let mut values = HashMap::new();
        for it in pages.iter().flat_map(|p| &p.items) {
            let v = match it.kind {
                Kind::Toggle => Value::Bool(false),
                Kind::Choice(_) => Value::Index(0),
                Kind::Number { min, max, .. } => Value::Number(if (min..=max).contains(&1.0) { 1.0 } else { min }),
                _ => continue,
            };
            values.insert(it.id, v);
        }
        values.insert("player.cash", Value::Number(1250.0));
        values.insert("player.bank", Value::Number(48_300.0));
        let mut menu = Menu::new(pages, 10);
        let mut demo = Demo { values, log: Vec::new() };
        menu.handle(Input::Toggle, &mut demo);
        State {
            menu,
            deck: Deck::new(Box::new(cptn_trainer_menu::gdi::Gdi)),
            demo,
            layers: None,
            sent: 0,
            painted: 0,
            fonts: HashMap::new(),
            painter: Painter::new(Box::new(cptn_trainer_menu::gdi::Gdi)),
            pad: Default::default(),
            held: Keys::default(),
            last_paint: Default::default(),
            started: std::time::Instant::now(),
            extra: (99, false),
            plug: (deck::plug::App::default(), deck::canvas::Fonts::new(Box::new(cptn_trainer_menu::gdi::Gdi))),
            bank: DemoBank { have: 52_300, due: None, looked: std::time::Instant::now() },
        }
    }

    fn key(&mut self, name: &str) {
        if self.extra.0 == 20 && !self.menu.is_open() {
            use deck::plug::Press;
            let press = match name {
                "ArrowUp" => Press::Up,
                "ArrowDown" => Press::Down,
                "ArrowLeft" => Press::Left,
                "ArrowRight" => Press::Right,
                "Enter" => Press::Ok,
                "Backspace" => Press::Back,
                _ => return,
            };
            self.plug.0.press(press);
            return;
        }
        let (menu, deck, b) = (&mut self.menu, &mut self.deck, &mut self.demo);
        if deck.waits_for_key() {
            let vk = match name {
                "Escape" => 0x1B, "Delete" => 0x2E, "Enter" => 0x0D, "Backspace" => 8, "Tab" => 9, "Shift" => 0x10,
                "Control" => 0x11, " " => 0x20, "F5" => 0x74, "ArrowUp" => 0x26,
                n if n.len() == 1 => n.to_ascii_uppercase().as_bytes()[0],
                _ => return,
            };
            return deck.caught(vk);
        }
        if deck.board_types() {
            return deck.board_key(match name {
                "Enter" => Key::Enter,
                "Escape" => Key::Escape,
                "Backspace" => Key::Backspace,
                n if n.chars().count() == 1 => Key::Char(n.chars().next().unwrap()),
                _ => return,
            });
        }
        if deck.editing() {
            let k = match name {
                "Enter" => Key::Enter,
                "Escape" => Key::Escape,
                "Backspace" => Key::Backspace,
                n if n.chars().count() == 1 => Key::Char(n.chars().next().unwrap()),
                _ => return,
            };
            deck.key(menu, b, k);
            return;
        }
        if name == "F" {
            menu.search_open();
            return;
        }
        if menu.entry_typing() {
            match name {
                "Backspace" => { menu.entry_backspace(); return }
                "Escape" => { menu.entry_cancel(); return }
                n if n.chars().count() == 1 => { menu.entry_char(n.chars().next().unwrap()); return }
                _ => {}
            }
        }
        let input = match name {
            "F5" => Input::Toggle,
            "ArrowUp" => Input::Up,
            "ArrowDown" => Input::Down,
            "ArrowLeft" => Input::Left,
            "ArrowRight" => Input::Right,
            "Enter" => Input::Select,
            "Backspace" | "Escape" => Input::Back,
            _ => return,
        };
        deck.mouse_again();
        win::navigate(deck, menu, b, input, false);
    }

    /// One exchange: events in, a description line and maybe pixels out.
    fn step(&mut self, body: &str) -> Vec<u8> {
        let (mut w, mut h, mut full) = (1920.0f32, 1080.0f32, false);
        for line in body.lines() {
            let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
            let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
            match kind {
                "size" if n.len() == 2 => (w, h) = (n[0].clamp(320.0, 7680.0), n[1].clamp(240.0, 4320.0)),
                "full" => full = true,
                "extra" if n.len() == 2 => self.extra = (n[0] as usize, n[1] != 0.0),
                "key" => self.key(rest),
                // A controller: whether it is a PlayStation one, its XInput
                // buttons, left stick, triggers.
                "pad" if n.len() == 6 => {
                    self.pad = deck::pad::Sample { buttons: n[1] as u16, x: n[2], y: n[3], left: n[4], right: n[5] };
                    let axes = [f64::from(n[2]) / 2.0 + 0.5, 0.5 - f64::from(n[3]) / 2.0, 0.5, 0.5, n[4].into(), n[5].into(), 0.0, 0.0];
                    if n[0] != 0.0 {
                        deck::pad::raw(&[(0x054C, n[1] as u16, axes)]);
                    }
                    deck::pad::xinput(&[self.pad]);
                }
                "mouse" if n.len() == 7 => {
                    let s = h / 1080.0;
                    self.deck.set_area(w / s, h / s);
                    let p = Pointer {
                        x: n[0] / s, y: n[1] / s,
                        left: n[2] != 0.0, right: n[3] != 0.0, middle: n[4] != 0.0,
                        wheel: n[5] as i32, ours: n[6] != 0.0,
                    };
                    if self.menu.is_open() {
                        self.deck.pointer(&mut self.menu, &mut self.demo, p);
                    } else {
                        self.deck.release(&mut self.menu);
                    }
                }
                _ => {}
            }
        }
        self.deck.pad(&mut self.menu, &mut self.demo, self.pad);
        let held = Held::of_pad(deck::pad::steer(self.pad.buttons, self.menu.is_open()));
        for input in self.held.step(held, std::time::Instant::now()) {
            win::navigate(&mut self.deck, &mut self.menu, &mut self.demo, input, false);
        }
        let scale = h / 1080.0;
        self.deck.set_area(w / scale, h / scale);
        if self.menu.is_open() {
            self.deck.prepare(&mut self.menu, &mut self.demo);
            let at = std::time::Instant::now();
            let view = self.menu.view(&self.demo);
            self.layers = Some(Arc::new(self.deck.paint(&self.menu, &self.demo, &view, scale)));
            self.last_paint = at.elapsed();
            self.painted += 1;
        } else {
            self.layers = None;
        }
        let glass = (self.extra.0 == 20 && !self.menu.is_open()).then(|| {
            self.bank.beat();
            self.plug.0.step(0.03);
            let c = self.plug.0.paint(&mut self.plug.1);
            if self.extra.1 {
                return (c.w, c.h, c.px);
            }
            // As small as the phone is in the game.
            let (w, h) = (c.w / 2, c.h / 2);
            let px = (0..w * h).flat_map(|i| {
                let (x, y) = (i % w * 2, i / w * 2);
                std::array::from_fn::<u8, 4, _>(|k| {
                    let at = |x: i32, y: i32| u32::from(c.px[((y * c.w + x) * 4) as usize + k]);
                    ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4) as u8
                })
            });
            (w, h, px.collect())
        });
        let mut cmds = Vec::new();
        let fonts = Mutex::new(&mut self.fonts);
        // Not under the pretended flight: that has the picture to itself.
        let own = deck::store::get().hud.on && matches!(self.extra.0, 30 | 31);
        if own {
            deck::store::hold(|p| p.hud.on = false);
        }
        deck::hud::draw(&mut cmds, (1080.0 * w / h, 1080.0), &|t, size| {
            let px = (size * scale).round().max(6.0) as u32;
            let mut f = fonts.lock().unwrap();
            f.entry(px).or_insert_with(|| cptn_trainer_menu::gdi::Gdi.atlas(Face::Body, px)).measure(t) as f32 / scale
        });
        let measure = |t: &str, size: f32| {
            let px = (size * scale).round().max(6.0) as u32;
            let mut f = fonts.lock().unwrap();
            f.entry(px).or_insert_with(|| cptn_trainer_menu::gdi::Gdi.atlas(Face::Body, px)).measure(t) as f32 / scale
        };
        // The pilot's glass over a pretended flight: 30 the jet, 31 the
        // helicopter, seen from behind or from inside.
        let mut fly = String::new();
        if self.extra.0 == 30 || self.extra.0 == 31 {
            use deck::aircraft_hud as glass;
            let (s, wide, prefs) = (self.started.elapsed().as_secs_f32(), 1080.0 * w / h, deck::store::get().flight);
            let (flight, eye) = glass::pretend(self.extra.0 == 31, self.extra.1, s, wide);
            fly = format!(",\"fly\":{:?}", [&[flight.at][..], &flight.axes, &[eye.at], &eye.axes].concat().concat());
            if prefs.on {
                glass::draw(&mut cmds, &flight, &eye, &glass::pretend_sights(&flight, &eye, s), &glass::Look::of(&prefs, &flight, 1.0, 1.0, s));
            }
            cmds.push(cptn_trainer_menu::overlay::Cmd::RoundRect { x: 33.5, y: 884.0, w: 300.5, h: 167.0, radius: 13.0, colour: [120, 132, 140, 170] });
        } else if !self.menu.is_open() || deck::onscreen::trying() {
            // Where the game has its minimap.
            cmds.push(cptn_trainer_menu::overlay::Cmd::RoundRect { x: 33.5, y: 884.0, w: 300.5, h: 167.0, radius: 13.0, colour: [120, 132, 140, 170] });
            let s = self.started.elapsed().as_secs_f32();
            // A pretend chase: a lock closing in, and a missile on its way.
            let (wide, k) = (1080.0 * w / h, s % 5.0);
            let eye = |p| deck::missile::spot(p, [0.0, 0.0, 6.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], 50.0, wide);
            let plane = |t: f32| [40.0 + 45.0 * t, 620.0, 140.0];
            let mut m = deck::missile::Missile::new([-3.0, 22.0, 2.0], [0.0, 1.0, 0.06], 60.0);
            let mut on = k > 1.2;
            for i in 0..((k - 1.2).max(0.0) * 50.0) as usize {
                on = on && m.fly(0.02, Some((plane(1.2 + i as f32 * 0.02), [45.0, 0.0, 0.0]))) == deck::missile::Flight::On;
            }
            let shots = if on { vec![m.seen(&eye)] } else { Vec::new() };
            let target = eye(plane(k)).map(|p| (p, (k / deck::missile::LOCK).min(1.0)));
            deck::missile::draw(&mut cmds, &deck::missile::Marks {
                target,
                shots,
                // The Apache's gun and rockets.
                nose: eye([0.0, 700.0, 6.0]),
                gun: eye([-70.0 + 20.0 * (s * 0.7).sin(), 480.0, -14.0]).map(|g| (g, match (s * 0.3).fract() { f if f < 0.4 => cptn_trainer_menu::deck::missile::Gun::Free, f if f < 0.7 => cptn_trainer_menu::deck::missile::Gun::On, _ => cptn_trainer_menu::deck::missile::Gun::Past })),
                streaks: (0..4).filter_map(|i| { let y = 60.0 + ((s * 1.9 + i as f32 * 0.25).fract()) * 420.0; let at = |y: f32| eye([-70.0 * y / 480.0, y, -2.0 - 12.0 * y / 480.0]); Some((at(y - 13.0)?, at(y)?)) }).collect(),
            }, &measure);
            let gear = (s / 2.6) as i32 % 5;
            let share = 0.42 + 0.58 * (s / 2.6).fract();
            deck::onscreen::draw(&mut cmds, &measure, scale, &deck::onscreen::Look {
                speed: 34.0 * gear as f32 + 52.0 * share, unit: "km/h", share, gear: Some((gear + 1).to_string()),
                line: deck::onscreen::INK, ink: deck::onscreen::INK, fade: 1.0,
            });
            if !self.menu.is_open() && self.extra.0 == 10 {
                cptn_trainer_menu::set_height(h as u32);
                cptn_trainer_menu::emotewheel::deck_wheel_preview(&mut cmds, &measure, 1080.0 * w / h, self.extra.1);
            } else if !self.menu.is_open() && self.extra.0 < 5 {
                let pad = self.extra.1.then_some(deck::pad::Style::PlayStation);
                // An Apache, for the helper's sake.
                deck::helper::PRETEND.store(11, std::sync::atomic::Ordering::Relaxed);
                deck::helper::rows(&mut cmds, &measure, 1080.0 * w / h, deck::keys::MODES[self.extra.0], 1.0, pad);
            } else if !self.menu.is_open() {
                deck::onscreen::message(&mut cmds, &measure, 1080.0 * w / h, "Vehicle repaired");
                deck::onscreen::noclip(&mut cmds, &measure, 1080.0 * w / h);
            }
        }
        let (ox, oy) = deck::origin();
        let (lw, lh) = self.layers.as_ref().map_or((0, 0), |l| (l.width, l.height));
        let (ox, oy, lw, lh) = match &glass {
            Some(g) => (w / scale - g.0 as f32 / scale - 60.0, 1040.0 - g.1 as f32 / scale, g.0 as u32, g.1 as u32),
            None => (ox, oy, lw, lh),
        };
        // Painted by the painter the game shows it with.
        let from = std::time::Instant::now();
        let hud = self.painter.paint(&cmds, scale);
        let hud_ms = from.elapsed().as_secs_f64() * 1e3;
        let at = hud.as_ref().map_or((0, 0, 0, 0), |p| (p.origin.0, p.origin.1, p.layers.width as i32, p.layers.height as i32));
        let log = self.demo.log.iter().rev().take(12).map(|l| format!("{l:?}")).collect::<Vec<_>>().join(",");
        let head = format!(
            "{{\"x\":{},\"y\":{},\"w\":{lw},\"h\":{lh},\"ms\":{:.2},\"hud_ms\":{hud_ms:.2},\"parts\":{},\"editing\":{},\"hud\":[{},{},{},{}],\"log\":[{log}]{fly}}}\n",
            (ox * scale).round(), (oy * scale).round(), self.last_paint.as_secs_f64() * 1e3, cmds.len(), self.deck.editing(), at.0, at.1, at.2, at.3,
        );
        let _ = (full, &mut self.sent);
        let mut out = head.into_bytes();
        if let Some(g) = &glass {
            straight(&mut out, &g.2);
        } else if let Some(l) = &self.layers {
            straight(&mut out, &l.normal);
        }
        if let Some(p) = &hud {
            straight(&mut out, &p.layers.normal);
        }
        out
    }
}

/// A canvas wants straight colours; the painters make premultiplied ones.
fn straight(out: &mut Vec<u8>, px: &[u8]) {
    out.reserve(px.len());
    for p in px.chunks_exact(4) {
        let a = u32::from(p[3]).max(1);
        let un = |c: u8| (u32::from(c) * 255 / a).min(255) as u8;
        out.extend_from_slice(&[un(p[0]), un(p[1]), un(p[2]), p[3]]);
    }
}

fn serve(stream: TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut out = stream.try_clone()?;
    let mut input = BufReader::new(stream);
    loop {
        let mut first = String::new();
        if input.read_line(&mut first)? == 0 {
            return Ok(());
        }
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; len.min(1 << 16)];
        input.read_exact(&mut body)?;
        let (kind, reply) = if first.starts_with("POST /step") {
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            ("application/octet-stream", s.step(&String::from_utf8_lossy(&body)))
        } else if first.starts_with("GET / ") || first.starts_with("GET /?") {
            ("text/html; charset=utf-8", PAGE.as_bytes().to_vec())
        } else {
            ("text/plain", Vec::new())
        };
        write!(out, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n", reply.len())?;
        out.write_all(&reply)?;
    }
}

fn main() {
    // Its own settings folder: the real trainer's file is never touched.
    let home = std::env::temp_dir().join("vicedeck-preview");
    let _ = std::fs::create_dir_all(&home);
    // SAFETY: nothing else runs yet.
    unsafe { std::env::set_var("LOCALAPPDATA", &home) };
    let port: String = deck::keys::VODKA.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
    // Something to copy before a pretend car is paid for.
    let saves = home.join("larp/data/demo/saves");
    let _ = std::fs::create_dir_all(&saves).and_then(|()| std::fs::write(saves.join("0"), b"pretend"));
    let _ = std::fs::write(home.join("bindings.ini"), format!("AutoPadLayout = 1\n{port}"));
    // SAFETY: as above.
    unsafe { std::env::set_var("LARP_MNK_BINDINGS", home.join("bindings.ini")) };
    let ids = HashSet::<Id>::from_iter(cptn_trainer_menu::tree::pages().iter().flat_map(|p| p.items.iter().map(|i| i.id)));
    println!("{} rows; settings in {}", ids.len(), home.display());
    let state = Arc::new(Mutex::new(State::new()));
    let server = TcpListener::bind(("127.0.0.1", PORT)).expect("the preview's port is free");
    println!("http://127.0.0.1:{PORT}");
    for stream in server.incoming().flatten() {
        let state = state.clone();
        std::thread::spawn(move || {
            let _ = serve(stream, &state);
        });
    }
}
