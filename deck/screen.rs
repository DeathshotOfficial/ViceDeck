// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The window, put together from the shared components.

use std::sync::Arc;

use super::board::Board;
use super::canvas::{Canvas, Rect};
use super::widgets::{self as w, Hit, Ui};
use super::{Deck, Drag, number, store, tokens as t};
use crate::model::{Backend, Item, Kind, Menu, Value, View};
use crate::paint::Layers;

/// What the window's empty surface depends on.
pub type BackdropKey = (i32, i32, u32, u32);

/// The parts of the content column.
struct Plan {
    nav: f32,
    list: Rect,
    /// The picture beside the list, when the row has one.
    side: Option<Rect>,
    inspector: Rect,
    head: f32,
}

fn plan(win: Rect, picture: bool) -> Plan {
    let nav = if win.w < t::COMPACT_AT { t::NAV_COMPACT } else { t::NAV };
    let x = nav + 4.0;
    let inner = win.w - x - t::PAD;
    let head = t::HEADER + 2.0;
    let top = head + t::PAGE_HEAD;
    let inspector = Rect::new(x, win.h - t::HINTS - 6.0 - t::INSPECTOR, inner, t::INSPECTOR);
    let tall = inspector.y - 10.0 - top;
    // The picture only takes room the rows can spare.
    let pic = (inner * 0.34).min(300.0);
    let side = (picture && inner - pic > 340.0).then(|| Rect::new(x + inner - pic, top, pic, tall));
    let list = Rect::new(x, top, side.map_or(inner, |s| s.x - 12.0 - x), tall);
    Plan { nav, list, side, inspector, head }
}

pub fn rows_that_fit(tall: f32) -> usize {
    (((tall + t::ROW_GAP) / (t::ROW + t::ROW_GAP)) as usize).max(1)
}

/// A row's label without the marks the trainer writes into it.
fn plain(label: &str) -> &str {
    label.trim_start_matches(['\u{2605}', '\u{2690}', ' '])
}

impl Deck {
    /// Before the view is read: how many rows it should hold.
    pub fn prepare(&mut self, menu: &mut Menu, b: &mut dyn Backend) {
        // The first page only repeats the sidebar: start inside a section.
        // Going back to it stays possible, for keyboards and pads.
        if menu.is_open() && !std::mem::replace(&mut self.entered, true) && menu.depth() == 0 {
            menu.mouse_category(1, b);
        }
        if !self.placed {
            self.set_area(self.area.0, self.area.1);
        }
        if menu.deck_searching() {
            menu.deck_search_everything();
        }
        menu.deck_fit(rows_that_fit(plan(self.window, false).list.h));
    }

    pub fn paint(&mut self, menu: &Menu, b: &dyn Backend, view: &View, scale: f32) -> Layers {
        let prefs = store::get();
        let win = self.window;
        // A first picture after a pause starts at rest, not mid-glide.
        let dt = self.painted.elapsed().as_secs_f32();
        self.painted = std::time::Instant::now();
        self.motion.dt = if dt > 0.25 { 0.016 } else { dt };
        self.motion.moving = false;
        self.dirty = false;

        let page = (menu.deck_page(), menu.page().title.to_owned());
        if self.page.as_ref() != Some(&page) {
            let first = self.page.is_none();
            self.page = Some(page);
            self.motion.forget_rows();
            self.motion.set((Hit::None, 9), if first { 1.0 } else { 0.0 });
            self.board_rest();
            self.dirty = false;
        }
        self.boards_on = self.board(menu);

        // Scrolled, searched or re-sorted: the places hold other items.
        let at = menu.deck_scroll();
        let shown: Vec<_> = menu.page().items.iter().skip(at).take(view.rows.len()).map(|i| i.id).collect();
        for (i, id) in shown.iter().enumerate() {
            if self.shown.get(i) != Some(id) {
                self.motion.forget_row(i);
            }
        }
        self.shown = shown;

        let mut c = Canvas::new(win.w + 2.0 * t::MARGIN, win.h + 2.0 * t::MARGIN, scale);
        c.origin = (t::MARGIN, t::MARGIN);
        let key = (c.w, c.h, scale.to_bits(), prefs.opacity.to_bits() as u32 ^ (prefs.opacity * 16.0) as u32);
        match &self.backdrop {
            Some((k, px)) if *k == key => c.px.copy_from_slice(px),
            _ => {
                let all = Rect::new(0.0, 0.0, win.w, win.h);
                c.shadow(Rect::new(0.0, 6.0, win.w, win.h - 2.0), t::R_WINDOW, t::MARGIN - 6.0, [0, 0, 0, 120]);
                // The shade must not darken a see-through window's inside.
                clear_round(&mut c, all);
                c.round(all, t::R_WINDOW, t::alpha(t::WINDOW, prefs.opacity as f32 / 100.0));
                self.backdrop = Some((key, c.px.clone()));
            }
        }

        let said = self.hints(menu, b);
        let mut ui = Ui {
            c,
            f: &mut self.fonts,
            m: &mut self.motion,
            hits: Vec::with_capacity(96),
            hover: self.hover,
            down: self.down,
            accent: t::accent(prefs.accent),
        };
        // The window's own targets lie under everything else.
        ui.hit(Rect::new(0.0, 0.0, win.w, win.h), Hit::Inspector);
        ui.hit(Rect::new(0.0, 0.0, win.w, t::HEADER), Hit::Move);

        // The row the inspector describes: the one pointed at, else selected.
        let scroll = menu.deck_scroll();
        let pointed = match self.hover {
            Hit::Row(i) | Hit::Step(i, _) | Hit::Track(i) | Hit::Field(i) | Hit::Apply(i) => Some(i + scroll),
            _ => None,
        };
        let selected = menu.deck_selected();
        let items = &menu.page().items;
        let shown = pointed.filter(|&i| i < items.len()).unwrap_or(selected);
        let picture = items.get(shown).filter(|i| crate::previews::has(i.id)).map(|i| i.id);
        // The column stays while the page has pictures at all, so the rows
        // do not jump as the pointer passes one without.
        let has_pictures = items.iter().skip(scroll).take(menu.visible()).any(|i| crate::previews::has(i.id));
        let plan = plan(win, has_pictures);

        let pad = self.using.is_some();
        header(&mut ui, win, plan.nav, view, pad);
        // Where the pad is: one side is lit, the other only marked.
        let side = self.side && self.using.is_some();
        nav(&mut ui, win, plan.nav, menu, view, side);

        let list = plan.list;
        let title = if menu.deck_searching() {
            "Search results".to_owned()
        } else {
            view.caption.chars().take(1).chain(view.caption.chars().skip(1).flat_map(char::to_lowercase)).collect()
        };
        let mut x = list.x + 4.0;
        let cy = plan.head + t::PAGE_HEAD / 2.0 - 4.0;
        if menu.depth() > 1 || menu.deck_searching() {
            ui.icon_button(Rect::new(list.x, cy - 16.0, 32.0, 32.0), Hit::Back, false, w::back);
            x += 40.0;
        }
        let right = plan.inspector.right();
        let board = self.boards_on;
        let count = match items.len() {
            _ if board == Some(Board::Emotes) => self.boards.emotes.count(),
            _ if board.is_some() => String::new(),
            1 => "1 option".to_owned(),
            n => format!("{n} options"),
        };
        let cw = ui.width(&count, false, t::T_SMALL);
        ui.label(x, cy, right - x - cw - 16.0, &title, true, t::T_TITLE, t::TEXT);
        let mut end = right - 4.0;
        if let Some(b) = board {
            let words = if b == Board::Emotes { "Wheel and music" } else { "Key helper" };
            let w = ui.width(words, false, t::T_SMALL) + 26.0;
            ui.button(Rect::new(right - w, cy - 15.0, w, 30.0), Hit::Cell(super::board::OPTIONS), words, false);
            end = right - w - 14.0;
        }
        ui.label(end - cw, cy, cw + 1.0, &count, false, t::T_SMALL, t::FAINT);

        // A new page's rows rise into place.
        let enter = ui.m.ease((Hit::None, 9), 1.0);
        ui.c.fade = enter;
        let lift = (1.0 - enter) * 10.0;
        let more = items.len() > menu.visible();
        let width = list.w - if more { 14.0 } else { 0.0 };
        for (i, row) in view.rows.iter().enumerate() {
            let Some(item) = items.get(scroll + i) else { break };
            let r = Rect::new(list.x, list.y + i as f32 * (t::ROW + t::ROW_GAP) + lift, width, t::ROW);
            let held = matches!(self.drag, Some(Drag::Track { row, .. }) if row == i);
            let mine = self.edit.as_ref().filter(|e| e.id == item.id);
            // A pad's digit needs its place shown, zeros in front and all.
            let turned = mine.and_then(|e| Some((e.place?, number::read(&e.text)?))).map(|(place, v)| {
                let decimals = if let Kind::Number { decimals, .. } = item.kind { decimals } else { 0 };
                number::at_place(v, decimals, place)
            });
            let edit = match &turned {
                Some((text, at)) => Some((text.as_str(), false, Some(*at))),
                None => mine.map(|e| (e.text.as_str(), e.all, None)),
            };
            draw_row(&mut ui, r, i, item, Row {
                label: plain(&row.label),
                value: menu.deck_shown(item, b),
                live: row.enabled,
                selected: scroll + i == selected && !side,
                favourite: menu.deck_is_favourite(item.id),
                pending: menu.deck_pending(item.id),
                from: if menu.deck_searching() { menu.deck_found_on(scroll + i) } else { None },
                held,
                edit,
            });
        }
        if items.is_empty() && board.is_none() {
            let r = Rect::new(list.x, list.y + list.h * 0.36, list.w, 30.0);
            let empty = match &view.entry {
                Some(text) if !text.trim().is_empty() => "Nothing matches",
                Some(_) => "Type what you are looking for",
                None => "Nothing here yet",
            };
            ui.centred(r, empty, true, t::T_BODY, t::DIM);
        }
        ui.c.fade = 1.0;
        if more {
            let n = items.len();
            let spare = (n - menu.visible()).max(1) as f32;
            ui.scrollbar(
                Rect::new(list.right() - 11.0, list.y, 12.0, list.h - 4.0),
                (scroll as f32 / spare).min(1.0),
                menu.visible() as f32 / n as f32,
            );
        }
        if let Some(side) = plan.side {
            // The card hugs its picture.
            let pic = picture.and_then(crate::previews::get);
            let want = match &pic {
                Some(p) if p.w > 0 => (side.w - 20.0) * p.h as f32 / p.w as f32 + 20.0,
                _ => side.w * 0.6,
            };
            let card = Rect::new(side.x, side.y, side.w, ui.m.ease((Hit::Inspector, 7), want.min(side.h)));
            ui.c.round(card, t::R_CARD, t::CARD);
            match pic {
                Some(p) => ui.c.picture(card.inset(10.0), t::R_CONTROL, p.w, p.h, &p.rgba),
                None => ui.centred(card, "No picture", false, t::T_SMALL, t::FAINT),
            }
        }
        if let Some(board) = board {
            // The whole column is the page's; a pad's letters stand at its foot.
            let foot = if self.keyboard.is_some() { plan.inspector.y - 10.0 } else { plan.inspector.bottom() };
            let r = Rect::new(list.x, list.y - 4.0, plan.inspector.w, foot - list.y + 4.0);
            ui.c.fade = enter;
            match board {
                Board::Emotes => self.boards.emotes.paint(&mut ui, r, pad),
                Board::Keys => self.boards.keys.paint(&mut ui, r, pad),
            }
            ui.c.fade = 1.0;
        }
        match self.keyboard {
            Some(at) => keyboard(&mut ui, plan.inspector, at),
            None if board.is_some() => {}
            None => inspector(&mut ui, plan.inspector, menu, b, view, items.get(shown), shown == selected, pad),
        }
        let style = self.using.unwrap_or(super::pad::Style::Xbox);
        hints(&mut ui, plan.inspector.x + 4.0, right, win.h - 20.0, &said, style);
        edges(&mut ui, win);

        // The aim assist's reach shows on the game while it is set: the window
        // steps back, all but the row that sets it.
        let reach = super::hud::reach_shows();
        ui.m.moving |= reach;
        let back = ui.m.ease((Hit::None, 8), if reach { 1.0 } else { 0.0 });
        if back > 0.0 {
            let row = Rect::new(list.x, list.y + selected.saturating_sub(scroll) as f32 * (t::ROW + t::ROW_GAP), width, t::ROW);
            step_back(&mut ui.c, row, 1.0 - 0.82 * back);
        }

        self.hits = std::mem::take(&mut ui.hits);
        let c = ui.c;
        let px = Arc::new(c.px);
        Layers { width: c.w as u32, height: c.h as u32, normal: px.clone(), selected: px, scale, ..Layers::default() }
    }
}

/// Lets the game show through everything but `keep`, a card.
fn step_back(c: &mut Canvas, keep: Rect, share: f32) {
    let s = c.scale;
    let (x0, y0) = ((keep.x + c.origin.0) * s, (keep.y + c.origin.1) * s);
    let (x1, y1, rad) = (x0 + keep.w * s, y0 + keep.h * s, t::R_CARD * s);
    let share = share.clamp(0.0, 1.0);
    let row = (c.w * 4) as usize;
    for (y, line) in c.px.chunks_exact_mut(row).enumerate() {
        let fy = y as f32 + 0.5;
        let dy = (y0 + rad - fy).max(fy - (y1 - rad)).max(0.0);
        for (x, p) in line.chunks_exact_mut(4).enumerate() {
            // How much of the pixel lies on the card, its corners round.
            let mut on = 0.0;
            if dy <= rad {
                let fx = x as f32 + 0.5;
                let dx = (x0 + rad - fx).max(fx - (x1 - rad)).max(0.0);
                on = (rad + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
            }
            let k = ((share + (1.0 - share) * on) * 256.0) as u32;
            // The colours are multiplied by their alpha already.
            p.iter_mut().for_each(|v| *v = (u32::from(*v) * k >> 8) as u8);
        }
    }
}

fn clear_round(c: &mut Canvas, r: Rect) {
    let s = c.scale;
    let (x0, y0) = ((r.x + c.origin.0) * s, (r.y + c.origin.1) * s);
    let (x1, y1) = (x0 + r.w * s, y0 + r.h * s);
    let rad = t::R_WINDOW * s;
    for y in (y0.ceil() as i32).max(0)..(y1.floor() as i32).min(c.h) {
        for x in (x0.ceil() as i32).max(0)..(x1.floor() as i32).min(c.w) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (x0 + rad - fx).max(fx - (x1 - rad)).max(0.0);
            let dy = (y0 + rad - fy).max(fy - (y1 - rad)).max(0.0);
            if dx * dx + dy * dy <= (rad - 0.5).powi(2) {
                let i = ((y * c.w + x) * 4) as usize;
                c.px[i..i + 4].fill(0);
            }
        }
    }
}

fn header(ui: &mut Ui, win: Rect, nav: f32, view: &View, pad: bool) {
    let cy = t::HEADER / 2.0 + 2.0;
    let compact = nav < t::NAV;
    let accent = ui.accent;
    if compact {
        ui.centred(Rect::new(0.0, 0.0, nav + 8.0, t::HEADER + 4.0), "V", true, t::T_BRAND + 3.0, accent);
    } else {
        ui.label(24.0, cy, 80.0, "Vice", true, t::T_BRAND, accent);
        let vw = ui.width("Vice", true, t::T_BRAND);
        ui.label(24.0 + vw, cy, 80.0, "Deck", true, t::T_BRAND, t::TEXT);
    }
    let right = win.w - t::PAD;
    ui.icon_button(Rect::new(right - 34.0, cy - 17.0, 34.0, 34.0), Hit::Close, false, w::cross);
    ui.icon_button(Rect::new(right - 74.0, cy - 17.0, 34.0, 34.0), Hit::Zoom, false, w::zoom);

    let x = nav + 4.0;
    // A gap beside the field stays free to drag the window by.
    let r = Rect::new(x, cy - 18.0, (right - 74.0 - 60.0 - x).min(460.0), 36.0);
    let g = ui.glow(Hit::Search);
    let open = view.entry.is_some();
    ui.c.round(r, 18.0, t::mix(t::WELL, t::CARD, if open { 1.0 } else { g }));
    ui.hit(r, Hit::Search);
    let ink = if open { accent } else { t::DIM };
    ui.c.icon(crate::vector::Icon::Search, r.x + 20.0, cy, 16.0, ink);
    let (tx, max) = (r.x + 38.0, r.w - 54.0);
    match &view.entry {
        Some(text) if !text.is_empty() => {
            ui.label(tx, cy, max, text, false, t::T_BODY, t::TEXT);
            let tw = ui.width(text, false, t::T_BODY).min(max);
            ui.c.round(Rect::new(tx + tw + 2.0, cy - 9.0, 2.0, 18.0), 1.0, accent);
        }
        Some(_) => {
            ui.c.round(Rect::new(tx - 1.0, cy - 9.0, 2.0, 18.0), 1.0, accent);
            let hint = match (view.entry_rename, pad) {
                (true, false) => "Type a name, then Enter",
                (true, true) => "Pick the letters of a name",
                (false, false) => "Type to search",
                (false, true) => "Pick letters to search",
            };
            ui.label(tx + 6.0, cy, max, hint, false, t::T_BODY, t::FAINT);
        }
        None => ui.label(tx, cy, max, if pad { "Search everything" } else { "Search everything   Ctrl+F" }, false, t::T_BODY, t::FAINT),
    }
}

fn nav(ui: &mut Ui, win: Rect, width: f32, menu: &Menu, view: &View, lit: bool) {
    let compact = width < t::NAV;
    let n = view.categories.len() + 1;
    let top = t::HEADER + 6.0;
    let pitch = ((win.h - top - t::PAD) / n as f32).min(46.0);
    let at = |i: usize| Rect::new(12.0, top + i as f32 * pitch, width - 20.0, pitch - 4.0);
    let fav = menu.deck_favourites();
    let on = if fav { Some(0) } else { view.categories.iter().position(|c| c.active).map(|i| i + 1) };
    // One pill glides between the sections.
    if let Some(i) = on {
        let y = ui.m.spring((Hit::Favourites, 8), at(i).y);
        let r = at(i);
        let g = ui.m.ease((Hit::Favourites, 9), if lit { 1.0 } else { 0.0 });
        let accent = t::mix(t::CARD_ON, ui.accent, 0.34 * g);
        ui.c.round(Rect::new(r.x, y, r.w, r.h), t::R_CARD, accent);
    }
    ui.nav(at(0), Hit::Favourites, None, "Favourites", fav, compact);
    for (i, c) in view.categories.iter().enumerate() {
        ui.nav(at(i + 1), Hit::Category(i), Some(c.icon), &c.label, c.active && !fav, compact);
    }
}

struct Row<'a> {
    label: &'a str,
    value: Value,
    live: bool,
    selected: bool,
    favourite: bool,
    pending: bool,
    from: Option<&'static str>,
    held: bool,
    edit: Option<(&'a str, bool, Option<usize>)>,
}

fn draw_row(ui: &mut Ui, r: Rect, i: usize, item: &Item, row: Row) {
    let hit = Hit::Row(i);
    ui.card(r, hit, row.selected);
    let cy = r.cy();
    let mut right = r.right() - 13.0;
    match (&item.kind, row.value) {
        (Kind::Submenu(_), _) => {
            let g = ui.glow(hit);
            let x = right - 6.0 + 2.0 * g;
            ui.c.stroke(&[(x - 2.5, cy - 5.0), (x + 2.5, cy), (x - 2.5, cy + 5.0)], 1.9, t::mix(t::FAINT, t::TEXT, g));
            right -= 20.0;
        }
        (Kind::Action, _) => {
            // Shown where it can be pressed, not on two hundred rows at once.
            let g = ui.glow(hit).max(if row.selected { 0.75 } else { 0.0 });
            if g > 0.0 && row.live {
                let a = Rect::new(right - 40.0, cy - 13.0, 40.0, 26.0);
                ui.c.round(a, t::R_CONTROL, t::alpha(ui.accent, 0.2 * g));
                let x = a.cx();
                let ink = t::alpha(ui.accent, g);
                ui.c.stroke(&[(x - 6.0, cy), (x + 6.0, cy)], 1.9, ink);
                ui.c.stroke(&[(x + 2.0, cy - 4.0), (x + 6.0, cy), (x + 2.0, cy + 4.0)], 1.9, ink);
            }
            right -= 50.0;
        }
        (Kind::Toggle, v) => {
            ui.toggle(right, cy, hit, v == Value::Bool(true), row.live);
            right -= 56.0;
        }
        (Kind::Choice(options), v) => {
            let text = match v {
                Value::Index(n) => options.get(n).copied().unwrap_or("-"),
                _ => "-",
            };
            // As wide as the longest option, so the arrows never move away
            // from the pointer between clicks.
            let widest = options.iter().map(|o| ui.width(o, false, t::T_BODY)).fold(0.0, f32::max);
            let wide = (widest + 92.0).clamp(150.0, (r.w * 0.55).max(150.0));
            let s = Rect::new(right - wide, cy - 16.0, wide, 32.0);
            ui.stepper(s, i, text, false, None, false, row.live);
            right = s.x - 12.0;
        }
        (&Kind::Number { min, max, step, decimals, suffix }, v) => {
            let v = if let Value::Number(v) = v { v } else { min };
            let longest = number::show(max, decimals, suffix).len().max(number::show(min, decimals, suffix).len());
            let wide = (longest as f32 * 9.4 + 88.0).clamp(140.0, 226.0);
            let s = Rect::new(right - wide, cy - 16.0, wide, 32.0);
            ui.stepper(s, i, &number::show(v, decimals, suffix), true, row.edit, row.pending, row.live);
            right = s.x - 14.0;
            if row.pending && row.edit.is_none() {
                ui.button(Rect::new(right - 62.0, cy - 15.0, 62.0, 30.0), Hit::Apply(i), "Apply", true);
                right -= 76.0;
            } else if suffix != "$" && (max - min) / step <= 160.0 && right - r.x > 300.0 {
                // A track only where every step has room on it, and never for
                // money: that is typed.
                let tr = Rect::new(right - 128.0, cy - 14.0, 120.0, 28.0);
                ui.slider(tr, i, ((v - min) / (max - min)) as f32, row.held, row.live);
                right = tr.x - 16.0;
            }
        }
    }
    let mut x = r.x + 16.0;
    if row.favourite {
        let a = ui.accent;
        w::star(&mut ui.c, x + 6.0, cy, a);
        x += 22.0;
    }
    let ink = if row.live { t::TEXT } else { t::FAINT };
    let label = plain(item.label);
    // The trainer appends marks (a collected spot) and, in a search, the
    // page's name: the first belongs to the label, the second beside it.
    let suffix = row.label.strip_prefix(label).unwrap_or("").split("   \u{b7} ").next().unwrap_or("");
    let label = format!("{label}{suffix}");
    ui.label(x, cy, right - x, &label, row.selected, t::T_BODY, ink);
    if let Some(from) = row.from {
        let lw = ui.width(&label, row.selected, t::T_BODY) + 12.0;
        if right - x - lw > 60.0 {
            ui.label(x + lw, cy, right - x - lw, from, false, t::T_SMALL, t::FAINT);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn inspector(ui: &mut Ui, r: Rect, menu: &Menu, b: &dyn Backend, view: &View, item: Option<&Item>, selected: bool, pad: bool) {
    ui.c.round(r, t::R_CARD, t::CARD);
    ui.hit(r, Hit::Inspector);
    let (x, max) = (r.x + 16.0, r.w - 32.0);
    let Some(item) = item else {
        let text = match &view.entry {
            Some(_) if pad => "Results show up here as you pick letters.",
            None if menu.deck_favourites() => "Star any option and it is kept here, and leads its own page too.",
            _ => view.footer.as_str(),
        };
        for (k, l) in ui.f.wrap(text, t::T_SMALL, ui.c.scale, max, 3).iter().enumerate() {
            ui.label(x, r.y + 24.0 + k as f32 * 19.0, max, l, false, t::T_SMALL, t::DIM);
        }
        return;
    };
    // The trainer's answer to the last press stays until the next one.
    let (text, warns) = match menu.deck_message() {
        Some((line, warns)) => (line.clone(), *warns),
        None => match b.available(item.id) {
            Ok(()) => (number::hint(item.id, pad).unwrap_or(item.help).to_owned(), false),
            Err(why) => (why, true),
        },
    };
    let star = selected && !item.id.starts_with("menu.");
    ui.label(x, r.y + 22.0, max - 44.0, plain(item.label), true, t::T_BODY, t::TEXT);
    let chips = if selected { number::chips(item.id) } else { &[] };
    let lines = if chips.is_empty() { 3 } else { 1 };
    let ink = if warns { t::WARN } else { t::DIM };
    for (k, l) in ui.f.wrap(&text, t::T_SMALL, ui.c.scale, max - 44.0, lines).iter().enumerate() {
        ui.label(x, r.y + 44.0 + k as f32 * 19.0, max, l, false, t::T_SMALL, ink);
    }
    let mut at = x;
    for (k, (label, _)) in chips.iter().enumerate() {
        let wide = ui.width(label, false, t::T_SMALL) + 24.0;
        if at + wide > r.right() - 12.0 {
            break;
        }
        ui.button(Rect::new(at, r.bottom() - 40.0, wide, 28.0), Hit::Chip(k), label, false);
        at += wide + 8.0;
    }
    if star {
        let on = menu.deck_is_favourite(item.id);
        ui.icon_button(Rect::new(r.right() - 46.0, r.y + 12.0, 34.0, 34.0), Hit::Star, on, w::star);
    }
}

/// The buttons and what they do, as many as there is room for.
fn hints(ui: &mut Ui, x: f32, right: f32, cy: f32, said: &[(Vec<super::pad::Hint>, &str)], style: super::pad::Style) {
    let mut at = x;
    for (buttons, what) in said {
        // Measured first: a hint is whole or not there.
        let wide = ui.width(what, false, t::T_SMALL);
        let caps: f32 = buttons.iter().map(|b| match b {
            super::pad::Hint::Key(k) => (ui.width(k, true, t::T_SMALL - 1.0) + 14.0).max(24.0),
            super::pad::Hint::Pad(_) => 32.0,
        }).sum::<f32>() + 4.0 * buttons.len() as f32;
        if at + caps + wide > right - 14.0 {
            break;
        }
        for b in buttons {
            at += ui.glyph(at, cy, *b, style) + 4.0;
        }
        ui.label(at + 3.0, cy, wide + 2.0, what, false, t::T_SMALL, t::DIM);
        at += wide + 21.0;
    }
}

/// The on-screen keyboard, in the inspector's place.
fn keyboard(ui: &mut Ui, r: Rect, at: (usize, usize)) {
    ui.c.round(r, t::R_CARD, t::CARD);
    ui.hit(r, Hit::Inspector);
    let (w, h) = ((r.w - 20.0) / 13.0, (r.h - 16.0) / 3.0);
    for (row, keys) in super::pad::KEYBOARD.iter().enumerate() {
        for (col, key) in keys.char_indices() {
            let k = Rect::new(r.x + 10.0 + col as f32 * w + 2.0, r.y + 8.0 + row as f32 * h + 2.0, w - 4.0, h - 4.0);
            let g = ui.m.ease((Hit::Chip(100 + row * 13 + col), 6), if (row, col) == at { 1.0 } else { 0.0 });
            ui.c.round(k, t::R_CONTROL - 2.0, t::mix(t::CONTROL, ui.accent, g));
            let ink = t::mix(t::TEXT, t::ON_ACCENT, g);
            let (cx, cy) = (k.cx(), k.cy());
            match key {
                ' ' => ui.c.stroke(&[(cx - 7.0, cy), (cx - 7.0, cy + 4.0), (cx + 7.0, cy + 4.0), (cx + 7.0, cy)], 1.7, ink),
                '<' => {
                    ui.c.stroke(&[(cx - 7.0, cy), (cx + 7.0, cy)], 1.8, ink);
                    ui.c.stroke(&[(cx - 2.5, cy - 4.5), (cx - 7.0, cy), (cx - 2.5, cy + 4.5)], 1.8, ink);
                }
                '>' => ui.c.stroke(&[(cx - 5.5, cy + 0.4), (cx - 1.6, cy + 4.2), (cx + 5.8, cy - 4.2)], 2.0, ink),
                c => ui.centred(k, &c.to_uppercase().to_string(), true, t::T_SMALL, ink),
            }
        }
    }
}

/// The window's edges, on top of everything: a band a few units wide, and
/// larger corners.
fn edges(ui: &mut Ui, win: Rect) {
    let (e, k) = (6.0, 18.0);
    for (r, bits) in [
        (Rect::new(-4.0, k, e + 4.0, win.h - 2.0 * k), 1),
        (Rect::new(win.w - e, k, e + 4.0, win.h - 2.0 * k), 2),
        (Rect::new(k, -4.0, win.w - 2.0 * k, e + 4.0), 4),
        (Rect::new(k, win.h - e, win.w - 2.0 * k, e + 4.0), 8),
        (Rect::new(-4.0, -4.0, k, k), 5),
        (Rect::new(win.w - k + 4.0, -4.0, k, k), 6),
        (Rect::new(-4.0, win.h - k + 4.0, k, k), 9),
        (Rect::new(win.w - k + 4.0, win.h - k + 4.0, k, k), 10),
    ] {
        ui.hit(r, Hit::Size(bits));
    }
    // The pointed edge lights up softly: there is no system cursor to turn.
    for bits in [1u8, 2, 4, 8] {
        let on = matches!(ui.hover, Hit::Size(h) if h & bits != 0) || matches!(ui.down, Hit::Size(h) if h & bits != 0);
        let g = ui.m.ease((Hit::Size(bits), 5), if on { 1.0 } else { 0.0 });
        if g > 0.0 {
            let c = t::alpha(ui.accent, 0.85 * g);
            let (w, h, m) = (win.w, win.h, 0.18);
            let r = match bits {
                1 => Rect::new(2.0, h * m, 3.0, h * (1.0 - 2.0 * m)),
                2 => Rect::new(w - 5.0, h * m, 3.0, h * (1.0 - 2.0 * m)),
                4 => Rect::new(w * m, 2.0, w * (1.0 - 2.0 * m), 3.0),
                _ => Rect::new(w * m, h - 5.0, w * (1.0 - 2.0 * m), 3.0),
            };
            ui.c.round(r, 1.5, c);
        }
    }
    // A resting hint in the corner most people reach for.
    for (dx, dy) in [(8.0, 8.0), (13.5, 8.0), (8.0, 13.5)] {
        ui.c.disc(win.w - dx, win.h - dy, 1.3, t::CONTROL_HOVER);
    }
}
