// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The mouse and the number field, on the trainer's real pages.

use std::collections::HashMap;

use super::*;
use crate::font::Dots;
use crate::model::Value;

#[derive(Default)]
struct Game {
    values: HashMap<Id, Value>,
    set: Vec<(Id, Value)>,
}

impl Backend for Game {
    fn value(&self, id: Id) -> Value {
        self.values.get(id).copied().unwrap_or(Value::None)
    }
    fn set(&mut self, id: Id, value: Value) -> Result<Option<String>, String> {
        self.set.push((id, value));
        self.values.insert(id, value);
        Ok(None)
    }
    fn available(&self, _: Id) -> Result<(), String> {
        Ok(())
    }
    fn confirm(&self, id: Id) -> bool {
        matches!(id, "player.cash" | "player.bank")
    }
}

struct Rig {
    menu: Menu,
    deck: Deck,
    game: Game,
}

impl Rig {
    /// The menu on the page that holds `id`, painted once.
    fn on(id: Id) -> Rig {
        let mut pages = crate::tree::pages();
        rows::install(&mut pages);
        let mut game = Game::default();
        for i in pages.iter().flat_map(|p| &p.items) {
            game.values.insert(i.id, match i.kind {
                Kind::Toggle => Value::Bool(false),
                Kind::Choice(_) => Value::Index(0),
                Kind::Number { min, .. } => Value::Number(min),
                _ => Value::None,
            });
        }
        let at = pages.iter().position(|p| p.items.iter().any(|i| i.id == id)).unwrap();
        let title = pages[at].title;
        // The page alone behind a front page: no walk through the tree.
        let page = pages.swap_remove(at);
        let front = crate::model::Page { title: "", items: vec![crate::model::Item::new("go", title, "", Kind::Submenu(1))] };
        let mut menu = Menu::new(vec![front, page], 8);
        menu.handle(Input::Toggle, &mut game);
        menu.handle(Input::Select, &mut game);
        let mut deck = Deck::new(Box::new(Dots));
        deck.set_area(1920.0, 1080.0);
        let mut r = Rig { menu, deck, game };
        r.deck.entered = true;
        r.paint();
        r
    }

    fn paint(&mut self) {
        self.deck.prepare(&mut self.menu, &mut self.game);
        let view = self.menu.view(&self.game);
        let l = self.deck.paint(&self.menu, &self.game, &view, 1.0);
        assert_eq!(l.normal.len(), (l.width * l.height * 4) as usize);
        assert!(l.normal.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "premultiplied");
    }

    fn at(&mut self, x: f32, y: f32, left: bool) {
        self.deck.pointer(&mut self.menu, &mut self.game, Pointer { x, y, left, ours: true, ..Pointer::default() });
    }

    fn click(&mut self, hit: Hit) {
        let r = self.deck.rect(hit).unwrap_or_else(|| panic!("{hit:?} is on screen"));
        let (x, y) = (self.deck.window.x + r.cx(), self.deck.window.y + r.cy());
        self.at(x, y, false);
        self.at(x, y, true);
        self.at(x, y, false);
        self.paint();
    }

    fn row(&self, id: Id) -> usize {
        self.menu.page().items.iter().position(|i| i.id == id).unwrap() - self.menu.deck_scroll()
    }

    fn type_in(&mut self, text: &str) {
        for c in text.chars() {
            self.deck.key(&mut self.menu, &mut self.game, Key::Char(c));
        }
        self.deck.key(&mut self.menu, &mut self.game, Key::Enter);
        self.paint();
    }
}

#[test]
fn a_button_given_away_on_the_pad_does_nothing_else() {
    // What a run that broke off left behind.
    let _ = std::fs::remove_dir_all(crate::settings::dir());
    use crate::input::*;
    use super::padmap as pm;
    let mut p = PadRig::new();
    let count = p.0.menu.view(&p.0.game).categories.len();
    p.press(PAD_DOWN);
    let at = (1..=count).find(|i| {
        p.0.deck.go(&mut p.0.menu, &mut p.0.game, *i);
        p.title() == super::board::KEYS
    });
    assert!(at.is_some());
    p.0.paint();
    let keys = |p: &PadRig| (p.0.deck.boards.keys.on_pad(), p.0.deck.boards.keys.waits_pad(), p.title());
    assert_eq!(keys(&p), (true, false, super::board::KEYS), "a pad in hand gets the pad's side");
    // Cross asks, Circle is the answer and not "back".
    p.press(PAD_A);
    assert!(keys(&p).1);
    p.press(PAD_B);
    assert_eq!(keys(&p), (true, false, super::board::KEYS));
    // On foot the first action is sprinting, on the left stick.
    let now = super::keys::active().pads[0];
    assert_eq!((now.at(pm::LS), now.at(pm::B)), (pm::B, pm::LS));
    // R1 neither changes the section when pressed nor when let go.
    p.press(PAD_A);
    p.press(PAD_RB);
    assert_eq!(keys(&p), (true, false, super::board::KEYS));
    assert_eq!(super::keys::active().pads[0].at(pm::LS), pm::RB);
    // Options gives up; Square puts it back.
    p.press(PAD_A);
    p.press(PAD_START);
    assert!(!keys(&p).1);
    assert_eq!(super::keys::active().pads[0].at(pm::LS), pm::RB);
    p.press(PAD_X);
    assert_eq!(super::keys::active().pads[0].at(pm::LS), pm::LS);
    // What moved along is marked in the list, until something else is done.
    p.press(PAD_A);
    p.press(PAD_B);
    let page = |p: &PadRig| (p.0.deck.boards.keys.zone, p.0.deck.boards.keys.focus);
    assert_eq!(p.0.deck.boards.keys.also.len(), 1);
    assert!(p.0.deck.boards.keys.note.as_ref().unwrap().also.as_ref().unwrap().contains("moved to "));
    // Up from the first row: Undo and Reset, then the tabs and the preset.
    use super::key_page::{RESET, UNDO, Zone};
    p.press(PAD_UP);
    assert_eq!(page(&p), (Zone::Line, UNDO));
    p.press(PAD_RIGHT);
    assert_eq!(page(&p), (Zone::Line, RESET));
    p.press(PAD_A);
    assert_eq!(super::keys::active().pads[0], pm::Map::default(), "reset without a mouse");
    assert!(p.0.deck.boards.keys.also.is_empty());
    p.press(PAD_LEFT);
    p.press(PAD_A);
    assert_eq!(super::keys::active().pads[0].at(pm::LS), pm::B, "and undone");
    // The last step back takes the button away: the next press is not Reset's.
    while !p.0.deck.boards.keys.undo.is_empty() {
        assert_eq!(page(&p), (Zone::Line, UNDO));
        p.press(PAD_A);
    }
    assert_eq!(page(&p).0, Zone::List);
    // The tabs: the one shown first, then along to the preset and into it.
    p.press(PAD_UP);
    assert_eq!(page(&p), (Zone::Line, RESET));
    p.press(PAD_UP);
    assert_eq!(page(&p), (Zone::Top, 0));
    p.press(PAD_RIGHT);
    p.press(PAD_A);
    assert_eq!((p.0.deck.boards.keys.mode(), page(&p)), (super::keys::Mode::Car, (Zone::Top, 1)));
    p.press(PAD_B);
    assert_eq!((page(&p).0, p.title()), (Zone::List, super::board::KEYS), "back is back to the list first");
    p.press(PAD_UP);
    p.press(PAD_UP);
    for _ in 0..9 {
        p.press(PAD_RIGHT);
    }
    p.press(PAD_A);
    // Below the presets is the button for a new one: a name is asked for.
    for _ in 0..super::keys::names().len() + 3 {
        p.press(PAD_DOWN);
    }
    p.press(PAD_A);
    assert!(p.0.deck.boards.keys.names(), "a new preset is being named");
    p.press(PAD_START);
    let made = super::keys::active().name;
    assert_ne!(made, super::keys::STOCK);
    // It is renamed and deleted from its row, twice asked.
    while !p.0.deck.boards.keys.chosen(&made) {
        p.press(PAD_UP);
    }
    p.press(PAD_RIGHT);
    p.press(PAD_A);
    assert!(p.0.deck.boards.keys.names());
    p.press(PAD_START);
    p.press(PAD_RIGHT);
    p.press(PAD_A);
    assert!(super::keys::names().contains(&made), "once is not enough");
    p.press(PAD_A);
    assert!(!super::keys::names().contains(&made));
    p.press(PAD_B);
    // The window large and back.
    let was = p.0.deck.window;
    p.press(PAD_BACK);
    assert!(p.0.deck.window.w > was.w);
    p.press(PAD_BACK);
    assert_eq!(p.0.deck.window.w, was.w);
    // Everything else on the pad works as before.
    p.press(PAD_B);
    assert!(p.0.deck.side);

    // The player's layout: Square and Cross open the menu and close it, and on
    // the way Square does not take a key away. That cost him his W.
    p.press(PAD_A);
    p.0.deck.boards.keys.change(|k| {
        k.pads[0].give(pm::LT, pm::RB);
        k.pads[0].give(pm::A, pm::B);
        k.pads[0].give(pm::RB, pm::X);
    });
    let walk = || super::keys::active().keys(super::keys::Mode::Foot, "MoveUp").to_vec();
    p.0.deck.boards.keys.press(16);
    p.0.deck.boards.keys.press(0);
    p.0.paint();
    assert!(!p.0.deck.boards.keys.on_pad() && walk() == [b'W']);
    let held = |buttons| pad::Sample { buttons, ..Default::default() };
    p.look(held(PAD_X));
    p.look(held(PAD_X | PAD_A));
    assert!(!p.0.menu.is_open(), "closed as it was opened");
    assert_eq!(walk(), [b'W']);
    // Open again: letting go of the two is no press either.
    p.0.menu.handle(Input::Toggle, &mut p.0.game);
    p.0.paint();
    p.look(held(PAD_X | PAD_A));
    p.look(held(PAD_X));
    p.look(held(0));
    p.look(held(0));
    p.0.deck.boards.keys.press(16);
    p.0.deck.boards.keys.press(0);
    p.0.paint();
    assert_eq!((p.title(), walk()), (super::board::KEYS, vec![b'W']));
    // Square alone asks first; pressed again it does it, and says so.
    p.press(PAD_X);
    assert_eq!(walk(), [b'W'], "asked first");
    assert!(p.0.deck.boards.keys.note.as_ref().unwrap().text.contains("again to take W away"));
    p.press(PAD_X);
    assert!(walk().is_empty(), "{:?} {:?}", walk(), p.0.deck.boards.keys.note.as_ref().map(|n| (&n.text, &n.also)));
    assert_eq!(p.0.deck.boards.keys.also, [0]);
    super::keys::switch(super::keys::STOCK);
}

#[test]
fn the_favourites_are_left_the_way_they_came() {
    use crate::input::*;
    let count = { let p = PadRig::new(); p.0.menu.view(&p.0.game).categories.len() };
    for from in 0..count {
        for (button, to) in [(PAD_RB, 1), (PAD_LB, count)] {
            let mut p = PadRig::new();
            let mut names = vec![String::new()];
            for i in 1..=count {
                p.0.deck.go(&mut p.0.menu, &mut p.0.game, i);
                names.push(p.title().to_owned());
            }
            p.0.deck.go(&mut p.0.menu, &mut p.0.game, from + 1);
            p.0.deck.go(&mut p.0.menu, &mut p.0.game, 0);
            assert!(p.0.menu.deck_favourites());
            p.press(button);
            assert!(!p.0.menu.deck_favourites(), "stuck in the favourites over {}", names[from + 1]);
            assert_eq!(p.title(), names[to]);
        }
    }
}

#[test]
fn every_spawn_list_starts_with_how_many() {
    let mut pages = crate::tree::pages();
    rows::install(&mut pages);
    let mut seen = 0;
    for p in &pages {
        if let Some(at) = p.items.iter().position(|i| i.id.starts_with("people.spawnped_")) {
            assert_eq!(at, 3, "{}", p.title);
            assert_eq!(p.items[2].label, "Remove everyone I spawned");
            assert_eq!((p.items[0].label, p.items[1].label), ("How many", "Spawned by you"));
            assert_eq!(rows::suffix(p.items[1].id).as_deref(), Some(": nobody"));
            assert!(matches!(rows::value(p.items[0].id), Some(Value::Number(_))));
            seen += 1;
        }
    }
    assert!(seen > 5, "{seen}");
    let mut ids: Vec<_> = pages.iter().flat_map(|p| &p.items).map(|i| i.id).filter(|i| i.starts_with("deck.people")).collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all);
}

#[test]
fn a_status_goes_round_the_four() {
    let real = |v| match rows::meant("gm.crim_status", v) {
        Value::Index(i) => i,
        _ => panic!(),
    };
    crate::game::status_picked(4);
    assert_eq!(real(Value::Index(0)), 1);
    crate::game::status_picked(1);
    assert_eq!(real(Value::Index(0)), 4);
    assert_eq!(real(Value::Index(3)), 3);
}

#[test]
fn the_two_arrows_go_two_ways() {
    let mut r = Rig::on("gm.crim_status");
    let i = r.row("gm.crim_status");
    r.click(Hit::Step(i, true));
    r.click(Hit::Step(i, true));
    assert_eq!(r.game.values["gm.crim_status"], Value::Index(2));
    r.click(Hit::Step(i, false));
    assert_eq!(r.game.values["gm.crim_status"], Value::Index(1));
    // The row beside them only selects.
    let n = r.game.set.len();
    r.click(Hit::Row(i));
    assert_eq!(r.game.set.len(), n);
}

#[test]
fn typed_money_arrives_exactly() {
    let mut r = Rig::on("player.cash");
    let i = r.row("player.cash");
    r.click(Hit::Field(i));
    assert!(r.deck.editing());
    r.type_in("13,337");
    // A comma is not typed; the digits are what counts.
    assert_eq!(r.game.values["player.cash"], Value::Number(13337.0));
    r.click(Hit::Field(i));
    r.type_in("99999999");
    assert_eq!(r.game.values["player.cash"], Value::Number(20_000.0), "the game's own limit");
    r.click(Hit::Field(i));
    r.type_in("5");
    assert_eq!(r.game.values["player.cash"], Value::Number(20_000.0), "never pretends to take money");
    assert!(r.menu.deck_message().is_some_and(|m| m.1));
    let b = r.row("player.bank");
    r.click(Hit::Field(b));
    r.type_in("1.5m");
    r.click(Hit::Chip(2));
    assert_eq!(r.game.values["player.bank"], Value::Number(2_500_000.0));
}

/// Scrolling moves the list only: nothing is set, and a switch that comes
/// into a place is drawn at its own state, not sliding from the last one's.
#[test]
fn scrolling_flips_no_switch() {
    let mut r = Rig::on("deck.hud.on");
    for i in 0..r.menu.page().items.len() {
        let item = r.menu.page().items[i].clone();
        if item.kind == Kind::Toggle {
            r.game.values.insert(item.id, Value::Bool(i % 2 == 0));
        }
    }
    r.deck.motion.forget_rows();
    r.paint();
    let w = r.deck.window;
    for wheel in [-1, -1, 1, 1] {
        let was = r.menu.deck_scroll();
        r.deck.pointer(&mut r.menu, &mut r.game, Pointer {
            x: w.x + w.w / 2.0, y: w.y + w.h / 2.0, wheel, ours: true, ..Pointer::default()
        });
        r.paint();
        assert_ne!(r.menu.deck_scroll(), was);
        for i in 0..r.menu.visible() {
            let item = &r.menu.page().items[r.menu.deck_scroll() + i];
            if let Value::Bool(on) = r.game.values[item.id] {
                assert_eq!(r.deck.motion.at((Hit::Row(i), 3)), Some(if on { 1.0 } else { 0.0 }), "{}", item.id);
            }
        }
    }
    assert!(r.game.set.is_empty());
}

#[test]
fn leaving_the_field_with_escape_changes_nothing() {
    let mut r = Rig::on("player.cash");
    let i = r.row("player.cash");
    r.click(Hit::Field(i));
    r.deck.key(&mut r.menu, &mut r.game, Key::Char('9'));
    r.deck.key(&mut r.menu, &mut r.game, Key::Escape);
    assert!(r.game.set.is_empty() && !r.deck.editing());
}

#[test]
fn the_window_moves_sizes_and_stays_on_the_picture() {
    let mut r = Rig::on("player.cash");
    // From its usual place, wherever a run before this one left it: one that
    // reaches the picture's edges has nowhere to go.
    let (w, h) = tokens::DEFAULT_SIZE;
    r.deck.window = Rect::new(48.0, (1080.0 - h) / 2.0, w, h);
    r.deck.settle();
    r.paint();
    let was = r.deck.window;
    let (x, y) = (was.x + 120.0, was.y + 25.0);
    r.at(x, y, false);
    r.at(x, y, true);
    r.at(x + 200.0, y + 50.0, true);
    r.at(x + 200.0, y + 50.0, false);
    assert_eq!((r.deck.window.x, r.deck.window.y), (was.x + 200.0, was.y + 50.0));
    let w = r.deck.window;
    let corner = (w.right() - 2.0, w.bottom() - 2.0);
    r.at(corner.0, corner.1, false);
    r.at(corner.0, corner.1, true);
    r.at(0.0, 0.0, true);
    assert_eq!((r.deck.window.w, r.deck.window.h), tokens::MIN_SIZE);
    r.at(9999.0, 9999.0, true);
    r.at(9999.0, 9999.0, false);
    assert!(r.deck.window.right() <= 1920.0 && r.deck.window.bottom() <= 1080.0);
    // A smaller picture pulls it in; every size still paints.
    for (w, h) in [(1280.0, 720.0), (700.0, 520.0), (320.0, 240.0), (3840.0, 1080.0)] {
        r.deck.set_area(w, h);
        assert!(r.deck.window.right() <= w && r.deck.window.bottom() <= h);
        r.paint();
    }
}

/// Every page of the trainer paints at the smallest size, and no row's own
/// buttons lie over each other.
#[test]
fn every_page_paints_and_its_buttons_do_not_overlap() {
    let mut pages = crate::tree::pages();
    rows::install(&mut pages);
    let firsts: Vec<Id> = pages.iter().filter(|p| p.title != "").filter_map(|p| p.items.first()).map(|i| i.id).collect();
    // In a few hands: painting unoptimised is slow.
    std::thread::scope(|s| {
        for part in firsts.chunks(firsts.len().div_ceil(6)) {
            s.spawn(move || {
                for &id in part {
                let mut r = Rig::on(id);
                for size in [tokens::MIN_SIZE, tokens::DEFAULT_SIZE] {
                    (r.deck.window.w, r.deck.window.h) = size;
                    r.deck.settle();
                    r.paint();
                    let own: Vec<_> = r.deck.hits.iter()
                        .filter(|h| matches!(h.1, Hit::Step(..) | Hit::Field(_) | Hit::Track(_) | Hit::Apply(_)))
                        .collect();
                    for (k, a) in own.iter().enumerate() {
                        assert!(a.0.x >= 0.0 && a.0.right() <= r.deck.window.w, "{id}: {a:?}");
                        for b in &own[k + 1..] {
                            let apart = a.0.right() <= b.0.x + 0.6 || b.0.right() <= a.0.x + 0.6
                                || a.0.bottom() <= b.0.y + 0.6 || b.0.bottom() <= a.0.y + 0.6;
                            assert!(apart, "{id}: {a:?} over {b:?}");
                        }
                    }
                }
                }
            });
        }
    });
}

/// The trainer's whole menu, a pad in hand.
struct PadRig(Rig);

impl PadRig {
    fn new() -> PadRig {
        let mut r = Rig::on("player.cash");
        let mut pages = crate::tree::pages();
        rows::install(&mut pages);
        r.menu = Menu::new(pages, 8);
        r.menu.handle(Input::Toggle, &mut r.game);
        r.deck.entered = false;
        r.paint();
        let mut p = PadRig(r);
        p.look(pad::Sample::default());
        p
    }

    fn look(&mut self, s: pad::Sample) {
        self.0.deck.pad(&mut self.0.menu, &mut self.0.game, s);
    }

    /// A press and its release, as the trainer's loop would see them.
    fn press(&mut self, buttons: u16) {
        self.look(pad::Sample { buttons, ..Default::default() });
        for input in crate::input::Keys::default().step(crate::input::Held::of_pad(buttons), Instant::now()) {
            win::navigate(&mut self.0.deck, &mut self.0.menu, &mut self.0.game, input, false);
        }
        self.look(pad::Sample::default());
        self.0.paint();
    }

    fn title(&self) -> &'static str {
        self.0.menu.page().title
    }

    fn select(&mut self, id: Id) {
        let at = self.0.menu.page().items.iter().position(|i| i.id == id).unwrap();
        while self.0.menu.deck_selected() != at {
            self.press(PAD_DOWN);
        }
    }
}

use crate::input::*;

#[test]
fn a_pad_reaches_every_section_and_comes_round() {
    let mut p = PadRig::new();
    let start = p.title();
    let sections = p.0.menu.view(&p.0.game).categories.len() + 1;
    let mut seen = vec![(start, p.0.menu.deck_favourites())];
    for _ in 1..sections {
        p.press(PAD_RB);
        seen.push((p.title(), p.0.menu.deck_favourites()));
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), sections, "{seen:?}");
    p.press(PAD_RB);
    assert_eq!(p.title(), start);
    for (title, fav) in seen.iter().skip(1).rev() {
        p.press(PAD_LB);
        assert_eq!((p.title(), p.0.menu.deck_favourites()), (*title, *fav));
    }
}

#[test]
fn the_opening_chord_is_not_a_section_change() {
    let mut p = PadRig::new();
    let start = p.title();
    p.look(pad::Sample { buttons: PAD_RB, ..Default::default() });
    p.press(PAD_RB | PAD_A);
    assert!(!p.0.menu.is_open());
    p.look(pad::Sample { buttons: PAD_RB, ..Default::default() });
    p.press(PAD_RB | PAD_A);
    assert!(p.0.menu.is_open());
    assert_eq!(p.title(), start);
}

#[test]
fn a_pad_sets_exact_cash_digit_by_digit() {
    let mut p = PadRig::new();
    p.select("go.player_wanted");
    p.press(PAD_A);
    p.select("player.cash");
    p.0.game.values.insert("player.cash", Value::Number(1250.0));
    p.press(PAD_A);
    assert!(p.0.deck.editing());
    // 1,250: up on the thousands twice, one place left, up once, then the
    // last digit seven times.
    p.press(PAD_UP);
    p.press(PAD_UP);
    p.press(PAD_LEFT);
    p.press(PAD_UP);
    for _ in 0..4 {
        p.press(PAD_RIGHT);
    }
    for _ in 0..7 {
        p.press(PAD_UP);
    }
    p.press(PAD_A);
    assert_eq!(p.0.game.values["player.cash"], Value::Number(13_257.0));
    // B leaves it as it was.
    p.press(PAD_A);
    p.press(PAD_UP);
    p.press(PAD_B);
    assert_eq!(p.0.game.values["player.cash"], Value::Number(13_257.0));
    assert!(p.0.menu.is_open() && !p.0.deck.editing());
}

#[test]
fn a_pad_searches_with_the_keyboard_on_screen() {
    let mut p = PadRig::new();
    p.press(PAD_X);
    for c in "cash".chars() {
        let (row, col) = pad::KEYBOARD.iter().enumerate().find_map(|(r, k)| k.find(c).map(|c| (r, c))).unwrap();
        while p.0.deck.keyboard.unwrap().0 != row {
            p.press(PAD_DOWN);
        }
        while p.0.deck.keyboard.unwrap().1 != col {
            p.press(PAD_RIGHT);
        }
        p.press(PAD_A);
    }
    p.press(PAD_START);
    assert!(p.0.deck.keyboard.is_none() && p.0.menu.deck_searching());
    assert_eq!(p.0.menu.selected().unwrap().id, "player.cash");
    p.press(PAD_DOWN);
    assert_eq!(p.0.menu.selected().unwrap().id, "player.lock_cash");
    // Out of the search, then out of the menu.
    p.press(PAD_B);
    assert!(p.0.menu.is_open() && !p.0.menu.deck_searching());
}

#[test]
fn b_walks_back_and_then_closes_and_the_mouse_takes_over() {
    let mut p = PadRig::new();
    p.select("go.player_wanted");
    p.press(PAD_A);
    p.press(PAD_B);
    assert!(p.0.menu.is_open() && p.0.menu.depth() == 1);
    assert!(p.0.deck.using.is_some());
    p.0.at(500.0, 400.0, false);
    p.0.at(520.0, 410.0, false);
    assert!(p.0.deck.using.is_none(), "a moved mouse brings its own hints back");
    p.press(PAD_B);
    // The sections on the left first, then out.
    assert!(p.0.deck.side && p.0.menu.is_open());
    p.press(PAD_B);
    assert!(!p.0.menu.is_open());
}

/// Out of the rows to the left, up and down the sections, and back in.
#[test]
fn a_pad_walks_the_sections_on_the_left() {
    let mut p = PadRig::new();
    let start = p.title();
    p.press(PAD_LEFT);
    assert!(p.0.deck.side, "left goes to the sections");
    p.press(PAD_DOWN);
    let next = p.title();
    assert_ne!(next, start);
    assert!(p.0.deck.side);
    p.press(PAD_UP);
    assert_eq!(p.title(), start);
    p.press(PAD_DOWN);
    p.press(PAD_A);
    assert!(!p.0.deck.side && p.0.menu.is_open());
    assert_eq!(p.title(), next);
    // Up and down are the rows' again.
    p.press(PAD_DOWN);
    assert_eq!(p.title(), next);
    // Back: the sections, then out.
    p.press(PAD_B);
    assert!(p.0.deck.side && p.0.menu.is_open());
    p.press(PAD_B);
    assert!(!p.0.menu.is_open());
}

#[test]
fn body_shape_installs_natural_helpers_and_allows_camera_drag_outside_menu() {
    let mut pages = crate::tree::pages();
    rows::install(&mut pages);
    let mut game = Game::default();
    for i in pages.iter().flat_map(|p| &p.items) {
        game.values.insert(i.id, match i.kind {
            Kind::Toggle => Value::Bool(false),
            Kind::Choice(_) => Value::Index(0),
            Kind::Number { min, .. } => Value::Number(min),
            _ => Value::None,
        });
    }
    let mut menu = Menu::new(pages, 8);
    menu.handle(Input::Toggle, &mut game);
    assert!(menu.deck_open("player.bodyfat"));
    let mut deck = Deck::new(Box::new(Dots));
    deck.set_area(1920.0, 1080.0);
    deck.entered = true;
    let mut r = Rig { menu, deck, game };
    r.paint();

    assert!(body::is_body_page(&r.menu));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.preset"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.bust"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.player_lod"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.fullness"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.motion"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.glutes"));
    assert!(r.menu.page().items.iter().any(|i| i.id == "deck.body.waist"));

    assert!(r.menu.deck_open("player.bodyctl.breast_size"));
    r.paint();
    assert!(body::is_body_page(&r.menu));
    assert_eq!(r.menu.page().title, "Chest");
    assert_eq!(r.menu.depth(), 2);

    // Outside the menu window: right-click drag starts Camera orbit without backing out.
    let out_x = r.deck.window.right() + 80.0;
    let out_y = r.deck.window.cy();
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: out_x, y: out_y, ours: true, ..Pointer::default() });
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: out_x, y: out_y, right: true, ours: true, ..Pointer::default() });
    assert!(matches!(r.deck.drag, Some(Drag::Camera { right: true })));
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: out_x + 40.0, y: out_y, right: false, ours: true, ..Pointer::default() });
    assert!(r.deck.drag.is_none());
    assert_eq!(r.menu.page().title, "Chest");

    // Outside the menu window: left-click drag also starts Camera orbit.
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: out_x, y: out_y, left: true, ours: true, ..Pointer::default() });
    assert!(matches!(r.deck.drag, Some(Drag::Camera { right: false })));
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: out_x + 20.0, y: out_y, left: false, ours: true, ..Pointer::default() });
    assert!(r.deck.drag.is_none());

    // Inside the menu window: right-click still navigates Back instead of starting Camera orbit.
    let in_x = r.deck.window.cx();
    let in_y = r.deck.window.cy();
    r.deck.pointer(&mut r.menu, &mut r.game, Pointer { x: in_x, y: in_y, right: true, ours: true, ..Pointer::default() });
    assert!(r.deck.drag.is_none());
    assert_eq!(r.menu.page().title, "Body shape");
}
