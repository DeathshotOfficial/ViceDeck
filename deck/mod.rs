// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! ViceDeck: the menu window. It reads the trainer's pages and rows and never
//! names one, so rows a new trainer version adds appear by themselves.
//!
//! * `tokens`  - colours, sizes, motion
//! * `canvas`  - shapes, text, pictures
//! * `widgets` - the components every screen uses
//! * `screen`  - the window put together from them
//! * `pad`     - controllers: whose symbols, and what each button does
//! * this file - what the mouse and keyboard do

pub mod canvas;
pub mod aim;
pub mod aircraft;
pub mod aircraft_hud;
pub mod missile;
pub mod gun;
pub mod sound;
pub mod board;
pub mod body;
pub mod drive;
pub mod garage;
mod emote_page;
pub mod helper;
pub mod home;
pub mod ink;
mod key_page;
pub mod keys;
pub mod hud;
pub mod loadout;
#[cfg(windows)]
pub mod look;
mod number;
pub mod onscreen;
pub mod pad;
mod pad_page;
pub mod padmap;
mod pictures;
#[cfg(windows)]
pub mod plug;
mod prices;
pub mod remember;
pub mod rows;
pub mod runtime;
mod screen;
mod sensors;
pub mod shop;
mod shown;
pub mod store;
pub mod tequila;
pub mod thrust;
pub mod tokens;
pub mod widgets;
pub mod wheel;
#[cfg(windows)]
pub mod win;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use canvas::{Fonts, Rect};
use widgets::{Hit, Motion};

use crate::font::FontSource;
use crate::model::{Backend, Id, Input, Kind, Menu, Value};

/// The window's corner on the picture, read by the thread that shows it.
static ORIGIN: AtomicU64 = AtomicU64::new(0);
static RESET: AtomicBool = AtomicBool::new(false);

/// The painted picture's top-left corner, in layout units.
pub fn origin() -> (f32, f32) {
    let v = ORIGIN.load(Ordering::Relaxed);
    (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32))
}

fn ask_reset() {
    RESET.store(true, Ordering::Relaxed);
}

/// The mouse now, in layout units from the picture's top-left corner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    /// Nothing else covers the game under the pointer.
    pub ours: bool,
    /// Wheel notches since the last sample, up positive.
    pub wheel: i32,
}

/// A key for the number field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Backspace,
    Enter,
    Escape,
}

#[derive(Clone, Copy, Debug)]
enum Drag {
    Move { dx: f32, dy: f32 },
    Size { edges: u8, from: Rect, x: f32, y: f32 },
    Track { row: usize, at: f64 },
    Scroll { grab: f32 },
    Hud { dx: f32, dy: f32 },
    Camera { right: bool },
}

fn begin_body_look() {
    #[cfg(windows)]
    win::begin_body_look();
    #[cfg(not(windows))]
    crate::knobs::set_body_looking(true);
}

pub fn end_body_look() {
    #[cfg(windows)]
    win::end_body_look();
    #[cfg(not(windows))]
    crate::knobs::set_body_looking(false);
}

/// The least time between two pictures of a moving window.
const FRAME: Duration = Duration::from_millis(14);

struct Edit {
    id: Id,
    text: String,
    /// Everything is selected: the first key replaces it.
    all: bool,
    /// Set by a pad instead: the digit it turns, as a power of ten.
    place: Option<i32>,
}

pub struct Deck {
    window: Rect,
    /// The size to come back to from the full picture.
    before: Option<Rect>,
    area: (f32, f32),
    placed: bool,
    fonts: Fonts,
    motion: Motion,
    painted: Instant,
    backdrop: Option<(screen::BackdropKey, Vec<u8>)>,
    hits: Vec<(Rect, Hit)>,
    hover: Hit,
    down: Hit,
    was: Pointer,
    drag: Option<Drag>,
    edit: Option<Edit>,
    title_click: Option<Instant>,
    page: Option<(usize, String)>,
    /// The items on screen, by place.
    shown: Vec<Id>,
    dirty: bool,
    /// The first section was opened once.
    entered: bool,
    /// The pad in hand; none while the mouse or keyboard is used.
    using: Option<pad::Style>,
    pad: pad::Pad,
    /// The on-screen keyboard's key (row, column).
    keyboard: Option<(usize, usize)>,
    /// It was closed for the text being typed now.
    keyboard_done: bool,
    /// The pad is in the sections on the left, not in the rows.
    side: bool,
    boards: board::Boards,
    /// The page of ours on show, as last painted.
    boards_on: Option<board::Board>,
}

impl Deck {
    pub fn new(source: Box<dyn FontSource + Send>) -> Deck {
        Deck {
            window: Rect::default(),
            before: None,
            area: (1920.0, 1080.0),
            placed: false,
            fonts: Fonts::new(source),
            motion: Motion::default(),
            painted: Instant::now(),
            backdrop: None,
            hits: Vec::new(),
            hover: Hit::None,
            down: Hit::None,
            was: Pointer::default(),
            drag: None,
            edit: None,
            title_click: None,
            page: None,
            shown: Vec::new(),
            dirty: true,
            entered: false,
            using: None,
            pad: pad::Pad::default(),
            keyboard: None,
            keyboard_done: false,
            side: false,
            boards: board::Boards::default(),
            boards_on: None,
        }
    }

    /// Whether a new picture is due though the trainer's rows did not change.
    ///
    /// Sixty a second is as smooth as it gets: the mouse is read far more
    /// often than that, and painting each time would only take from the game.
    /// (A changed row paints at once, whatever this says.)
    pub fn needs_paint(&self) -> bool {
        (self.dirty || self.motion.moving || self.board_moved()) && self.painted.elapsed() >= FRAME
    }

    pub fn editing(&self) -> bool {
        self.edit.is_some() || self.board_busy()
    }

    /// The game's picture in layout units; also puts the window on it.
    pub fn set_area(&mut self, w: f32, h: f32) {
        let area = (w.max(320.0), h.max(240.0));
        let reset = RESET.swap(false, Ordering::Relaxed);
        if self.placed && area == self.area && !reset {
            return;
        }
        self.area = area;
        if !self.placed || reset {
            self.placed = true;
            self.before = None;
            self.window = match store::get().window {
                Some([x, y, w, h]) => Rect::new(x, y, w, h),
                None => {
                    let (w, h) = tokens::DEFAULT_SIZE;
                    Rect::new(48.0, (area.1 - h) / 2.0, w, h)
                }
            };
        }
        self.settle();
    }

    /// Keeps the window usable: never smaller than its controls need, never
    /// larger than the picture, always wholly on it.
    fn settle(&mut self) {
        let r = &mut self.window;
        r.w = r.w.max(tokens::MIN_SIZE.0).min(self.area.0);
        r.h = r.h.max(tokens::MIN_SIZE.1).min(self.area.1);
        r.x = r.x.clamp(0.0, (self.area.0 - r.w).max(0.0));
        r.y = r.y.clamp(0.0, (self.area.1 - r.h).max(0.0));
        let at = (r.x - tokens::MARGIN, r.y - tokens::MARGIN);
        ORIGIN.store(u64::from(at.0.to_bits()) << 32 | u64::from(at.1.to_bits()), Ordering::Relaxed);
        self.dirty = true;
    }

    fn save_window(&self) {
        // A full-size window comes back at its own size next time.
        let r = self.before.unwrap_or(self.window);
        store::change(|p| p.window = Some([r.x, r.y, r.w, r.h]));
    }

    fn toggle_zoom(&mut self) {
        match self.before.take() {
            Some(r) => self.window = r,
            // Dragged out to the whole picture by hand: back to the usual.
            None if self.window.w >= self.area.0 && self.window.h >= self.area.1 => {
                store::change(|p| p.window = None);
                ask_reset();
                return self.set_area(self.area.0, self.area.1);
            }
            None => {
                self.before = Some(self.window);
                self.window = Rect::new(0.0, 0.0, self.area.0, self.area.1);
            }
        }
        self.settle();
        self.save_window();
    }

    fn find(&self, x: f32, y: f32) -> Hit {
        let (x, y) = (x - self.window.x, y - self.window.y);
        // Later targets lie on top: a row's stepper beats the row.
        self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map_or(Hit::None, |h| h.1)
    }

    fn rect(&self, hit: Hit) -> Option<Rect> {
        self.hits.iter().rev().find(|h| h.1 == hit).map(|h| h.0)
    }

    fn track_fraction(&self, row: usize, x: f32) -> Option<f64> {
        // The target is wider than the track by the knob's reach.
        let r = self.rect(Hit::Track(row))?;
        Some(f64::from(((x - self.window.x - r.x - 9.0) / (r.w - 18.0)).clamp(0.0, 1.0)))
    }

    /// Forgets presses and drags: the menu closed or the mouse left the game.
    pub fn release(&mut self, menu: &mut Menu) {
        if matches!(self.drag, Some(Drag::Move { .. } | Drag::Size { .. })) {
            self.save_window();
        }
        if matches!(self.drag, Some(Drag::Hud { .. })) {
            store::change(|_| {});
        }
        if matches!(self.drag, Some(Drag::Camera { .. })) || crate::knobs::body_looking() {
            end_body_look();
        }
        if self.drag.take().is_some() {
            menu.cancel_preview();
        }
        if self.hover != Hit::None || self.down != Hit::None {
            self.dirty = true;
        }
        (self.hover, self.down) = (Hit::None, Hit::None);
        if !menu.is_open() {
            self.edit = None;
            self.board_rest();
        }
        // Held when it comes back is not a click.
        (self.was.left, self.was.right, self.was.middle) = (true, true, true);
    }

    /// One mouse sample. Whether anything changed.
    pub fn pointer(&mut self, menu: &mut Menu, b: &mut dyn Backend, p: Pointer) -> bool {
        let was = std::mem::replace(&mut self.was, p);
        let moved = (was.x, was.y) != (p.x, p.y);
        if let Some(drag) = self.drag {
            return self.dragged(menu, b, p, drag, moved);
        }
        // A pointer that lies still says nothing while a pad is in use.
        if self.using.is_some() {
            if !moved && !p.left && !p.right && !p.middle && p.wheel == 0 {
                return false;
            }
            self.mouse_again();
        }
        let hit = if p.ours { self.find(p.x, p.y) } else { Hit::None };
        let mut changed = false;
        if hit != self.hover {
            self.hover = hit;
            self.dirty = true;
            changed = true;
        }
        if !p.left && self.down != Hit::None {
            self.down = Hit::None;
            self.dirty = true;
        }
        if let Some(done) = self.board_pointer(menu, p, was, hit) {
            return done | changed;
        }
        if p.ours && p.left && !was.left {
            self.down = hit;
            self.dirty = true;
            changed |= self.press(menu, b, p, hit);
        }
        if p.ours && p.right && !was.right {
            if hit != Hit::None {
                self.finish_edit(menu, b, false);
                if menu.depth() > 1 || menu.deck_searching() {
                    changed |= menu.handle(Input::Back, b);
                }
            } else if body::is_body_page(menu) && !self.editing() {
                self.finish_edit(menu, b, true);
                self.drag = Some(Drag::Camera { right: true });
                begin_body_look();
                changed = true;
            }
        }
        if p.ours
            && p.middle
            && !was.middle
            && let Hit::Row(i) | Hit::Field(i) | Hit::Track(i) | Hit::Step(i, _) = hit
        {
            menu.mouse_hover(i);
            changed |= menu.toggle_favourite();
        }
        if p.wheel != 0 && hit != Hit::None {
            self.finish_edit(menu, b, false);
            for _ in 0..p.wheel.unsigned_abs().min(10) {
                changed |= menu.mouse_wheel(p.wheel < 0);
            }
        }
        changed
    }

    /// The mouse or the keyboard is used again.
    pub fn mouse_again(&mut self) {
        if self.using.take().is_some() {
            (self.keyboard, self.dirty) = (None, true);
            if let Some(e) = &mut self.edit {
                e.place = None;
            }
        }
    }

    fn press(&mut self, menu: &mut Menu, b: &mut dyn Backend, p: Pointer, hit: Hit) -> bool {
        // A click anywhere else keeps what was typed, like any form.
        let kept = match hit {
            Hit::Field(i) if self.edits_row(menu, i) => {
                if let Some(e) = &mut self.edit {
                    e.all = !e.all;
                }
                return true;
            }
            // The chips and steppers replace the number: the text is dropped.
            Hit::Chip(_) | Hit::Step(..) => self.finish_edit(menu, b, false),
            _ => self.finish_edit(menu, b, true),
        };
        let (wx, wy) = (p.x - self.window.x, p.y - self.window.y);
        if self.board(menu).is_some() {
            match hit {
                Hit::Cell(n) => return self.board_press(menu, n),
                Hit::Scroll => return self.board_drag(menu, wy, None),
                // Anywhere else ends what was being asked or typed.
                _ => self.board_rest_soft(),
            }
        }
        kept | match hit {
            Hit::None => {
                if let Some(r) = hud::drawn() {
                    // The overlay lives in 1080-line units, the window in
                    // units that follow the menu's size setting.
                    let k = self.hud_scale();
                    if r.has(p.x * k, p.y * k) {
                        self.drag = Some(Drag::Hud { dx: p.x * k - r.x, dy: p.y * k - r.y });
                        return true;
                    }
                }
                if body::is_body_page(menu) && !self.editing() {
                    self.drag = Some(Drag::Camera { right: false });
                    begin_body_look();
                    return true;
                }
                false
            }
            Hit::Move => {
                if self.title_click.replace(Instant::now()).is_some_and(|t| t.elapsed().as_millis() < 380) {
                    self.title_click = None;
                    self.toggle_zoom();
                } else {
                    self.drag = Some(Drag::Move { dx: wx, dy: wy });
                }
                true
            }
            Hit::Size(edges) => {
                self.before = None;
                self.drag = Some(Drag::Size { edges, from: self.window, x: p.x, y: p.y });
                true
            }
            Hit::Zoom => {
                self.toggle_zoom();
                true
            }
            Hit::Close => menu.close(),
            Hit::Back => menu.handle(Input::Back, b),
            Hit::Search => menu.search_open(),
            Hit::Favourites => self.go(menu, b, 0),
            Hit::Category(i) => self.go(menu, b, i + 1),
            Hit::Row(i) => match menu.page().items.get(menu.deck_scroll() + i).map(|it| &it.kind) {
                // A click on a value's row only selects it: just its own
                // buttons change it.
                Some(Kind::Choice(_) | Kind::Number { .. }) => {
                    menu.mouse_hover(i);
                    true
                }
                Some(_) => menu.mouse_click(i, b),
                None => false,
            },
            Hit::Step(i, up) => {
                menu.mouse_hover(i);
                menu.handle(if up { Input::Right } else { Input::Left }, b);
                true
            }
            Hit::Field(i) => {
                menu.mouse_hover(i);
                self.begin_edit(menu, b)
            }
            Hit::Track(i) => {
                let Some(at) = self.track_fraction(i, p.x) else { return true };
                self.drag = Some(Drag::Track { row: i, at });
                menu.mouse_slider_preview(i, at);
                true
            }
            Hit::Apply(i) => {
                menu.mouse_hover(i);
                self.guarded_select(menu, b)
            }
            Hit::Chip(k) => self.chip(menu, b, k),
            Hit::Star => menu.toggle_favourite(),
            Hit::Scroll => {
                let start = self.thumb(menu);
                let grab = if start.has(wx, wy) { wy - start.y } else { start.h / 2.0 };
                self.drag = Some(Drag::Scroll { grab });
                self.scroll_to(menu, wy - grab);
                true
            }
            Hit::Inspector | Hit::Minimize | Hit::Cell(_) => false,
        }
    }

    fn dragged(&mut self, menu: &mut Menu, b: &mut dyn Backend, p: Pointer, drag: Drag, moved: bool) -> bool {
        let held = match drag {
            Drag::Camera { right: true } => p.right,
            _ => p.left,
        };
        if !held {
            self.drag = None;
            self.down = Hit::None;
            self.dirty = true;
            match drag {
                Drag::Track { row, at } => {
                    menu.mouse_slider(row, at, b);
                }
                Drag::Move { .. } | Drag::Size { .. } => self.save_window(),
                Drag::Hud { .. } => store::change(|_| {}),
                Drag::Camera { .. } => end_body_look(),
                Drag::Scroll { .. } => {}
            }
            return true;
        }
        if matches!(drag, Drag::Camera { .. }) {
            return false;
        }
        if !moved {
            return false;
        }
        match drag {
            Drag::Move { dx, dy } => {
                // Pulling a full-size window brings its own size back.
                if let Some(r) = self.before.take() {
                    let share = dx / self.window.w;
                    self.window = Rect::new(p.x - r.w * share, p.y - dy, r.w, r.h);
                    self.drag = Some(Drag::Move { dx: r.w * share, dy });
                } else {
                    (self.window.x, self.window.y) = (p.x - dx, p.y - dy);
                }
                self.settle();
            }
            Drag::Size { edges, from, x, y } => {
                let (dx, dy) = (p.x - x, p.y - y);
                let (minw, minh) = tokens::MIN_SIZE;
                let mut r = from;
                if edges & 1 != 0 {
                    // The far edge stays put when the near one is dragged.
                    r.x = (from.x + dx).clamp(0.0, (from.right() - minw).max(0.0));
                    r.w = from.right() - r.x;
                }
                if edges & 2 != 0 {
                    r.w = (from.w + dx).min(self.area.0 - from.x).max(minw);
                }
                if edges & 4 != 0 {
                    r.y = (from.y + dy).clamp(0.0, (from.bottom() - minh).max(0.0));
                    r.h = from.bottom() - r.y;
                }
                if edges & 8 != 0 {
                    r.h = (from.h + dy).min(self.area.1 - from.y).max(minh);
                }
                self.window = r;
                self.settle();
            }
            Drag::Track { row, .. } => {
                if let Some(at) = self.track_fraction(row, p.x) {
                    self.drag = Some(Drag::Track { row, at });
                    menu.mouse_slider_preview(row, at);
                }
            }
            Drag::Scroll { grab } if self.board(menu).is_some() => {
                self.board_drag(menu, p.y - self.window.y, Some(grab));
            }
            Drag::Scroll { grab } => self.scroll_to(menu, p.y - self.window.y - grab),
            Drag::Hud { dx, dy } => {
                let k = self.hud_scale();
                hud::drag_to(p.x * k - dx, p.y * k - dy);
            }
            Drag::Camera { .. } => {}
        }
        true
    }

    /// 1080-line units in one layout unit.
    fn hud_scale(&self) -> f32 {
        1080.0 / self.area.1
    }

    /// The scrollbar's thumb.
    fn thumb(&self, menu: &Menu) -> Rect {
        let Some(r) = self.rect(Hit::Scroll) else { return Rect::default() };
        let (count, shown) = (menu.page().items.len().max(1), menu.visible());
        let h = (r.h * shown as f32 / count as f32).max(34.0);
        let start = menu.deck_scroll() as f32 / count.saturating_sub(shown).max(1) as f32;
        Rect::new(r.x, r.y + (r.h - h) * start, r.w, h)
    }

    fn scroll_to(&mut self, menu: &mut Menu, top: f32) {
        let (Some(r), t) = (self.rect(Hit::Scroll), self.thumb(menu)) else { return };
        let spare = menu.page().items.len().saturating_sub(menu.visible());
        let share = ((top - r.y) / (r.h - t.h).max(1.0)).clamp(0.0, 1.0);
        if menu.deck_scroll_to((share * spare as f32).round() as usize) {
            self.dirty = true;
        }
    }

    fn edits_row(&self, menu: &Menu, row: usize) -> bool {
        let id = menu.page().items.get(menu.deck_scroll() + row).map(|i| i.id);
        self.edit.as_ref().is_some_and(|e| Some(e.id) == id)
    }

    /// Opens the selected number row for typing.
    pub fn begin_edit(&mut self, menu: &mut Menu, b: &mut dyn Backend) -> bool {
        let Some(item) = menu.selected().cloned() else { return false };
        let Kind::Number { decimals, .. } = item.kind else { return false };
        if let Err(why) = b.available(item.id) {
            menu.deck_say(why, true);
            return true;
        }
        b.wake(item.id);
        let Value::Number(v) = b.value(item.id) else { return false };
        self.edit = Some(Edit { id: item.id, text: number::show(v, decimals, ""), all: true, place: None });
        self.dirty = true;
        true
    }

    /// Enter: a plain number row opens for typing, one with a pick waiting
    /// applies it. `None`: the row is not a number, or there is no keyboard to
    /// type it with; the trainer answers.
    pub fn enter(&mut self, menu: &mut Menu, b: &mut dyn Backend, keyboard: bool) -> Option<bool> {
        let item = menu.selected()?;
        if !matches!(item.kind, Kind::Number { .. }) || b.renamable(item.id) {
            return None;
        }
        if menu.deck_pending(item.id) {
            return Some(self.guarded_select(menu, b));
        }
        keyboard.then(|| self.begin_edit(menu, b))
    }

    /// Applies the selected row's waiting pick, unless it cannot happen.
    fn guarded_select(&mut self, menu: &mut Menu, b: &mut dyn Backend) -> bool {
        if let Some(item) = menu.selected().cloned()
            && let Value::Number(asked) = menu.deck_shown(&item, b)
            && self.refused(menu, b, item.id, asked)
        {
            menu.deck_drop_pending(item.id);
            return true;
        }
        menu.handle(Input::Select, b)
    }

    fn refused(&self, menu: &mut Menu, b: &dyn Backend, id: Id, asked: f64) -> bool {
        let Value::Number(now) = b.value(id) else { return false };
        match number::refusal(id, now, asked) {
            Some(why) => {
                menu.deck_say(why, true);
                true
            }
            None => false,
        }
    }

    /// Closes the number field; `keep` applies what it says.
    fn finish_edit(&mut self, menu: &mut Menu, b: &mut dyn Backend, keep: bool) -> bool {
        let Some(e) = self.edit.take() else { return false };
        self.dirty = true;
        // Untouched, or the row is not the selected one any more.
        if !keep || e.all || menu.selected().is_none_or(|i| i.id != e.id) {
            return true;
        }
        match number::read(&e.text) {
            Some(v) => {
                if !self.refused(menu, b, e.id, v) {
                    menu.deck_set_number(v, b);
                }
            }
            None => menu.deck_say("That is not a number, so nothing changed.".into(), true),
        }
        true
    }

    fn chip(&mut self, menu: &mut Menu, b: &mut dyn Backend, k: usize) -> bool {
        let Some(item) = menu.selected().cloned() else { return false };
        let (Kind::Number { max, .. }, Some((_, add))) = (&item.kind, number::chips(item.id).get(k)) else {
            return false;
        };
        let Value::Number(now) = b.value(item.id) else { return false };
        menu.deck_set_number(add.map_or(*max, |a| (now + a).min(*max)), b)
    }

    /// A key while the number field is open.
    pub fn key(&mut self, menu: &mut Menu, b: &mut dyn Backend, key: Key) -> bool {
        let Some(e) = &mut self.edit else { return false };
        self.dirty = true;
        match key {
            Key::Escape => return self.finish_edit(menu, b, false),
            Key::Enter => return self.finish_edit(menu, b, true),
            Key::Backspace => {
                if std::mem::take(&mut e.all) {
                    e.text.clear();
                } else {
                    e.text.pop();
                }
            }
            Key::Char(c) => {
                let c = c.to_ascii_lowercase();
                let (decimals, negative) = match menu.selected().map(|i| &i.kind) {
                    Some(Kind::Number { decimals, min, .. }) => (*decimals, *min < 0.0),
                    _ => (0, false),
                };
                let text = if e.all { "" } else { e.text.as_str() };
                if number::accepts(text, c, decimals, negative) {
                    if std::mem::take(&mut e.all) {
                        e.text.clear();
                    }
                    e.text.push(c);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;

/// What the player's keys ask of the autopilot and the garage; once a beat.
pub fn pressed(free: bool, on: bool) -> Option<drive::Press> {
    static KEYS: std::sync::Mutex<Option<(drive::Keys, std::time::Instant)>> = std::sync::Mutex::new(None);
    let now = std::time::Instant::now();
    let mut keys = KEYS.lock().unwrap_or_else(|e| e.into_inner());
    let (keys, at) = keys.get_or_insert_with(|| (Default::default(), now));
    let dt = now.duration_since(*at).as_secs_f32().min(0.2);
    *at = now;
    let p = store::get();
    keys.look(dt, &p.drive, p.car_key, free, on, crate::poll::down)
}
