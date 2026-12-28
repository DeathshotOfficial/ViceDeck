// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Plug, ViceDeck's app on the game's own phone: its pages, how the buttons
//! move through them and how they look. It is painted on a thread of its own;
//! what puts it onto the phone is `plug_game`.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::canvas::{Canvas, Fonts, Rect};
use super::garage::{self, KINDS, Progress};
use super::pad::Style;
use super::shop::{self, Status, money};
use super::store;
use super::tokens::{self as t, Rgba};
use crate::previews::Picture;
use crate::vector::Icon;
use crate::vehicles::VEHICLES;

pub const NAME: &str = "Plug";
/// The phone's glass in layout units, and its pixels.
pub const W: f32 = 345.0;
pub const H: f32 = 603.0;
const SCALE: f32 = 2.0;
pub const PIXELS: (u32, u32) = (690, 1206);

const SIDE: f32 = 16.0;
/// The phone's camera and clock are up there.
const TOP: f32 = 44.0;
const FOOT: f32 = 44.0;
const CARD: (f32, f32) = ((W - 2.0 * SIDE - 11.0) / 2.0, 122.0);
const GAP: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Home,
    /// One of the kinds, or the player's own cars behind them.
    List(usize),
    Car(&'static str),
    /// Sure? And whether it is to be brought as well.
    Pay(&'static str, bool),
    Coming(&'static str),
    /// Paid for and put into the garage only.
    Buying(&'static str),
    /// Sure? And whether the bank had room for the money on opening.
    Sell(&'static str, bool),
    Selling(&'static str),
}

const MINE: usize = KINDS.len();

pub struct App {
    page: Page,
    focus: usize,
    /// Where to go back to, and what was chosen there.
    past: Vec<(Page, usize)>,
    scroll: f32,
    /// How far the page has come in, 0 to 1.
    enter: f32,
    pictures: HashMap<&'static str, Option<Arc<Picture>>>,
    pad: Option<Style>,
}

impl Default for App {
    fn default() -> App {
        App { page: Page::Home, focus: 0, past: Vec::new(), scroll: 0.0, enter: 1.0, pictures: HashMap::new(), pad: None }
    }
}

fn mine() -> Vec<&'static str> {
    store::get().cars.iter().filter_map(|m| garage::find(m)).map(|v| v.model).collect()
}

fn chosen() -> Option<&'static str> {
    garage::chosen().and_then(|m| garage::find(&m)).map(|v| v.model)
}

fn cars(list: usize) -> Vec<&'static str> {
    match KINDS.get(list) {
        Some(kind) => VEHICLES.iter().filter(|v| v.kind == *kind && garage::offered(v)).map(|v| v.model).collect(),
        None => mine(),
    }
}

fn title(list: usize) -> &'static str {
    ["Cars", "Bikes", "Trucks and vans", "My garage"][list.min(MINE)]
}

/// The home page's rows after the car that comes.
const ROWS: [usize; 4] = [MINE, 0, 1, 2];

impl App {
    fn go(&mut self, to: Page) {
        // What went wrong with another car is no news here.
        if matches!((to, garage::progress()), (Page::Car(_), Progress::Failed(_))) {
            garage::say(Progress::Idle);
        }
        self.past.push((self.page, self.focus));
        self.show(to, 0);
    }

    fn show(&mut self, page: Page, focus: usize) {
        (self.page, self.focus, self.enter) = (page, focus, 0.0);
        self.scroll = self.aim();
    }

    /// False: the app is left.
    pub fn press(&mut self, p: Press) -> bool {
        if p == Press::Back {
            let Some((page, focus)) = self.past.pop() else { return false };
            self.show(page, focus.min(self.count_of(page).saturating_sub(1)));
            return true;
        }
        let n = self.count_of(self.page);
        self.focus = self.focus.min(n.saturating_sub(1));
        let wide = if matches!(self.page, Page::List(_)) { 2 } else { 1 };
        let at = self.focus;
        match p {
            Press::Up if at >= wide => self.focus -= wide,
            Press::Down if at + wide < n => self.focus += wide,
            // The last row may be a short one.
            Press::Down if wide == 2 && at / 2 < n.saturating_sub(1) / 2 => self.focus = n - 1,
            Press::Left if wide == 2 && at % 2 == 1 => self.focus -= 1,
            Press::Right if wide == 2 && at % 2 == 0 && at + 1 < n => self.focus += 1,
            Press::Ok if n > 0 => self.choose(),
            _ => {}
        }
        true
    }

    fn count_of(&self, page: Page) -> usize {
        match page {
            Page::Home => usize::from(chosen().is_some()) + ROWS.len(),
            Page::List(k) => cars(k).len(),
            Page::Car(_) | Page::Pay(..) | Page::Sell(..) => 2,
            Page::Coming(_) | Page::Buying(_) | Page::Selling(_) => 1,
        }
    }

    fn choose(&mut self) {
        match self.page {
            Page::Home => match (chosen(), self.focus) {
                (Some(car), 0) => self.order(car),
                (car, i) => self.go(Page::List(ROWS[(i - usize::from(car.is_some())).min(ROWS.len() - 1)])),
            },
            Page::List(k) => {
                if let Some(car) = cars(k).get(self.focus) {
                    self.go(Page::Car(car));
                }
            }
            Page::Car(car) => {
                let owned = mine().contains(&car);
                let price = shop::price(car);
                if !owned && price > 0 {
                    // What cannot be paid is said here, before anybody asks.
                    match shop::balance().filter(|b| *b <= price) {
                        Some(have) => garage::say(Progress::Failed(format!("It costs {}. You have {} in the bank.", money(price), money(have)))),
                        None => self.go(Page::Pay(car, self.focus == 0)),
                    }
                    return;
                }
                match (self.focus, owned) {
                    (0, _) => match garage::add(car) {
                        Ok(_) => self.order(car),
                        Err(why) => garage::say(Progress::Failed(why)),
                    },
                    (_, false) => {
                        if let Err(why) = garage::add(car) {
                            garage::say(Progress::Failed(why));
                        }
                    }
                    (_, true) if shop::worth(car) > 0 => {
                        self.go(Page::Sell(car, shop::room().is_none_or(|r| r >= shop::worth(car))));
                    }
                    (_, true) => {
                        let _ = garage::remove_model(car);
                    }
                }
            }
            Page::Pay(car, bring) => {
                if self.focus == 1 {
                    self.press(Press::Back);
                    return;
                }
                match shop::buy(car, bring) {
                    Ok(_) => {
                        garage::say(Progress::Idle);
                        self.past.clear();
                        self.show(if bring { Page::Coming(car) } else { Page::Buying(car) }, 0);
                    }
                    Err(why) => {
                        self.press(Press::Back);
                        garage::say(Progress::Failed(why));
                    }
                }
            }
            Page::Sell(car, true) if self.focus == 0 => match shop::sell(car) {
                Err(why) if shop::busy() => {
                    self.press(Press::Back);
                    garage::say(Progress::Failed(why));
                }
                sold => {
                    if let Err(why) = sold {
                        shop::say(Status::Failed(why));
                    }
                    garage::say(Progress::Idle);
                    self.past.clear();
                    self.show(Page::Selling(car), 0);
                }
            },
            // No room for the money: gone for nothing, as the button says.
            Page::Sell(car, false) if self.focus == 1 => {
                let _ = garage::remove_model(car);
                self.press(Press::Back);
            }
            Page::Sell(..) => {
                self.press(Press::Back);
            }
            Page::Coming(_) | Page::Buying(_) | Page::Selling(_) => {
                self.past.clear();
                self.show(Page::Home, 0);
            }
        }
    }

    fn order(&mut self, car: &'static str) {
        shop::say(Status::Idle);
        garage::say(Progress::Asked);
        crate::game::call_car();
        // From here one press leaves the app: the player wants to see it come.
        self.past.clear();
        self.show(Page::Coming(car), 0);
    }

    /// Where the list should stand for the chosen card to be seen whole.
    fn aim(&self) -> f32 {
        let Page::List(k) = self.page else { return 0.0 };
        let rows = cars(k).len().div_ceil(2) as f32;
        let (pitch, room) = (CARD.1 + GAP, H - FOOT - LIST_TOP);
        let most = (rows * pitch - GAP - room).max(0.0);
        // The chosen row in the middle.
        ((self.focus / 2) as f32 * pitch + CARD.1 / 2.0 - room / 2.0).clamp(0.0, most)
    }

    /// `dt` seconds on; whether something still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let to = self.aim();
        let k = 1.0 - (-dt * 14.0).exp();
        let was = (self.scroll, self.enter);
        self.scroll += (to - self.scroll) * k;
        if (to - self.scroll).abs() < 0.6 {
            self.scroll = to;
        }
        self.enter = (self.enter + dt / 0.18).min(1.0);
        was != (self.scroll, self.enter)
    }

    fn picture(&mut self, car: &'static str) -> Option<Arc<Picture>> {
        if self.pictures.len() > 60 && !self.pictures.contains_key(car) {
            self.pictures.clear();
        }
        self.pictures.entry(car).or_insert_with(|| crate::previews::load(&format!("spawn.model.{car}")).map(Arc::new)).clone()
    }

    pub fn paint(&mut self, f: &mut Fonts) -> Canvas {
        let accent = t::accent(store::get().accent);
        let mut c = Canvas::new(W, H, SCALE);
        c.round(Rect::new(-40.0, -40.0, W + 80.0, H + 80.0), 1.0, t::WINDOW);
        let ease = 1.0 - (1.0 - self.enter).powi(3);
        c.origin.1 = (1.0 - ease) * 18.0;
        c.fade = ease;
        match self.page {
            Page::Home => self.home(&mut c, f, accent),
            Page::List(k) => self.list(&mut c, f, accent, k),
            Page::Car(car) => self.car(&mut c, f, accent, car),
            Page::Pay(car, bring) => self.pay(&mut c, f, accent, car, bring),
            Page::Sell(car, room) => self.sell(&mut c, f, accent, car, room),
            Page::Coming(car) | Page::Buying(car) | Page::Selling(car) => self.coming(&mut c, f, accent, car),
        }
        c.origin.1 = 0.0;
        c.fade = 1.0;
        self.hints(&mut c, f);
        c
    }

    fn head(&self, c: &mut Canvas, f: &mut Fonts, text: &str, note: &str) {
        c.text(f, SIDE, TOP + 16.0, text, true, 25.0, t::TEXT);
        if !note.is_empty() {
            let w = f.width(note, false, 16.0, SCALE);
            c.text(f, W - SIDE - w, TOP + 18.0, note, false, 16.0, t::DIM);
        }
    }

    fn home(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba) {
        plug(c, SIDE + 13.0, TOP + 16.0, 26.0, accent);
        c.text(f, SIDE + 34.0, TOP + 16.0, NAME, true, 27.0, t::TEXT);
        let car = chosen();
        let hero = Rect::new(SIDE, TOP + 44.0, W - 2.0 * SIDE, 214.0);
        let on = car.is_some() && self.focus == 0;
        c.round(hero, 18.0, if on { accent } else { t::CARD });
        let pic = Rect::new(hero.x + 6.0, hero.y + 6.0, hero.w - 12.0, 150.0);
        if let Some(car) = car {
            self.photo(c, pic, 13.0, car);
            let (ink, soft) = if on { (t::ON_ACCENT, t::alpha(t::ON_ACCENT, 0.8)) } else { (t::TEXT, t::DIM) };
            line(c, f, hero.x + 16.0, hero.y + 174.0, hero.w - 32.0, name(car), true, 18.0, ink);
            line(c, f, hero.x + 16.0, hero.y + 196.0, hero.w - 32.0, "Bring it to me", false, 16.0, soft);
        } else {
            c.icon(Icon::Car, hero.cx(), hero.y + 74.0, 58.0, t::alpha(accent, 0.9));
            middle(c, f, hero.y + 142.0, "Need a ride?", true, 21.0, t::TEXT);
            middle(c, f, hero.y + 170.0, "Pick one and a valet brings it.", false, 16.0, t::DIM);
        }
        let first = usize::from(car.is_some());
        for (i, k) in ROWS.into_iter().enumerate() {
            let r = Rect::new(SIDE, hero.bottom() + 12.0 + i as f32 * 58.0, W - 2.0 * SIDE, 50.0);
            let on = self.focus == first + i;
            c.round(r, 14.0, if on { accent } else { t::CARD });
            let (ink, soft) = if on { (t::ON_ACCENT, t::ON_ACCENT) } else { (t::TEXT, t::DIM) };
            line(c, f, r.x + 16.0, r.cy(), 200.0, title(k), true, 18.0, ink);
            let n = cars(k).len().to_string();
            let w = f.width(&n, false, 17.0, SCALE);
            c.text(f, r.right() - 16.0 - w, r.cy(), &n, false, 17.0, soft);
        }
    }

    fn list(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba, k: usize) {
        let all = cars(k);
        let was = c.clip(Rect::new(0.0, LIST_TOP - 8.0, W, H - FOOT - LIST_TOP + 8.0));
        if all.is_empty() {
            c.icon(Icon::Car, W / 2.0, 250.0, 58.0, t::FAINT);
            middle(c, f, 304.0, "Nothing here yet", true, 20.0, t::TEXT);
            middle(c, f, 332.0, "Cars you pick show up here.", false, 16.0, t::DIM);
        }
        for (i, car) in all.iter().enumerate() {
            let r = Rect::new(
                SIDE + (i % 2) as f32 * (CARD.0 + GAP),
                LIST_TOP + (i / 2) as f32 * (CARD.1 + GAP) - self.scroll,
                CARD.0,
                CARD.1,
            );
            if r.bottom() < LIST_TOP - 20.0 || r.y > H {
                continue;
            }
            let on = i == self.focus;
            c.round(r, 14.0, if on { accent } else { t::CARD });
            self.photo(c, Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, 84.0), 10.0, car);
            let price = shop::price(car);
            let tag = if k == MINE || price == 0 { String::new() } else if garage::owned(car) { "Yours".into() } else { money(price) };
            if !tag.is_empty() {
                let w = f.width(&tag, true, 14.0, SCALE) + 14.0;
                let b = Rect::new(r.x + 10.0, r.y + 62.0, w, 22.0);
                c.round(b, 8.0, t::alpha(t::WINDOW, 0.86));
                c.text(f, b.x + 7.0, b.cy(), &tag, true, 14.0, t::TEXT);
            }
            line(c, f, r.x + 11.0, r.y + 106.0, r.w - 20.0, name(car), true, 15.0, if on { t::ON_ACCENT } else { t::TEXT });
        }
        c.unclip(was);
        let note = if all.is_empty() { String::new() } else { format!("{} of {}", self.focus.min(all.len() - 1) + 1, all.len()) };
        self.head(c, f, title(k), &note);
    }

    fn car(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba, car: &'static str) {
        let owned = mine().contains(&car);
        self.photo(c, Rect::new(SIDE, TOP + 6.0, W - 2.0 * SIDE, 176.0), 18.0, car);
        for (i, l) in f.wrap(name(car), 24.0, SCALE, W - 2.0 * SIDE, 2).iter().enumerate() {
            c.text(f, SIDE, TOP + 212.0 + i as f32 * 28.0, l, true, 23.0, t::TEXT);
        }
        let (price, worth) = (shop::price(car), money(shop::worth(car)));
        let sell = format!("Sell it for {worth}");
        if owned {
            crate::game::want_room();
        }
        let failed = matches!(garage::progress(), Progress::Failed(_));
        if price > 0 && !owned && !failed {
            c.text(f, SIDE, TOP + 278.0, &money(price), true, 27.0, accent);
            let have = shop::balance().map_or("Paid from your bank account.".into(), |b| format!("You have {} in the bank.", money(b)));
            c.text(f, SIDE, TOP + 308.0, &have, false, 16.0, t::DIM);
        }
        let said = match garage::progress() {
            Progress::Failed(why) => why,
            _ if price > 0 && !owned => String::new(),
            _ if owned => "It is in your garage.".into(),
            _ => "Free of charge. It stays in your garage.".into(),
        };
        for (i, l) in f.wrap(&said, 16.0, SCALE, W - 2.0 * SIDE, 3).iter().enumerate() {
            c.text(f, SIDE, TOP + 272.0 + i as f32 * 21.0, l, false, 16.0, t::DIM);
        }
        let words = match (owned, price > 0) {
            (true, true) => ["Bring it to me", sell.as_str()],
            (true, _) => ["Bring it to me", "Take it out of my garage"],
            (_, true) => ["Buy it, bring it to me", "Buy it for my garage"],
            _ => ["Get it, bring it to me", "Only put it in my garage"],
        };
        for (i, w) in words.iter().enumerate() {
            let r = Rect::new(SIDE, TOP + 356.0 + i as f32 * 62.0, W - 2.0 * SIDE, 52.0);
            button(c, f, r, w, i == self.focus, accent);
        }
    }

    fn pay(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba, car: &'static str, bring: bool) {
        let price = shop::price(car);
        self.photo(c, Rect::new(SIDE, TOP + 6.0, W - 2.0 * SIDE, 128.0), 18.0, car);
        middle(c, f, TOP + 166.0, &format!("Pay {}?", money(price)), true, 27.0, t::TEXT);
        let sort = f.fit(name(car), false, 16.0, SCALE, W - 2.0 * SIDE);
        middle(c, f, TOP + 194.0, &sort, false, 16.0, t::DIM);
        let have = shop::balance();
        sums(c, f, [("In your bank", have), ("After that", have.map(|b| b - price))]);
        let then = if bring { "Your save is copied first, then a valet sets off." } else { "Your save is copied first." };
        middle(c, f, TOP + 324.0, then, false, 14.0, t::FAINT);
        for (i, w) in ["Pay", "Not now"].into_iter().enumerate() {
            button(c, f, Rect::new(SIDE, TOP + 356.0 + i as f32 * 62.0, W - 2.0 * SIDE, 52.0), w, i == self.focus, accent);
        }
    }

    fn sell(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba, car: &'static str, fits: bool) {
        crate::game::want_room();
        let worth = shop::worth(car);
        self.photo(c, Rect::new(SIDE, TOP + 6.0, W - 2.0 * SIDE, 128.0), 18.0, car);
        let head = if fits { format!("Sell for {}?", money(worth)) } else { format!("No room for {}", money(worth)) };
        middle(c, f, TOP + 166.0, &head, true, 27.0, t::TEXT);
        let sort = f.fit(name(car), false, 16.0, SCALE, W - 2.0 * SIDE);
        middle(c, f, TOP + 194.0, &sort, false, 16.0, t::DIM);
        let have = shop::balance();
        let second = if fits { ("After that", have.map(|b| b + worth)) } else { ("Room for", shop::room()) };
        sums(c, f, [("In your bank", have), second]);
        let note = if fits { "Your save is copied first." } else { "Your bank's limit grows with the story." };
        middle(c, f, TOP + 324.0, note, false, 14.0, t::FAINT);
        let words = if fits { ["Sell", "Keep it"] } else { ["Keep it", "Remove it for nothing"] };
        for (i, w) in words.into_iter().enumerate() {
            button(c, f, Rect::new(SIDE, TOP + 356.0 + i as f32 * 62.0, W - 2.0 * SIDE, 52.0), w, i == self.focus, accent);
        }
    }

    /// On its way, and before that the paying; or the sale.
    fn coming(&mut self, c: &mut Canvas, f: &mut Fonts, accent: Rgba, car: &'static str) {
        let (bring, selling) = (matches!(self.page, Page::Coming(_)), matches!(self.page, Page::Selling(_)));
        self.photo(c, Rect::new(SIDE, TOP + 6.0, W - 2.0 * SIDE, 176.0), 18.0, car);
        let paying = match shop::status() {
            Status::Checking => Some(("Checking your bank", "One moment.".to_owned(), 0.04)),
            Status::Saving => Some(("Copying your save", "So that nothing can get lost.".to_owned(), 0.08)),
            Status::Paying(p) => Some(("Paying", format!("{} from your bank.", money(p)), 0.12)),
            Status::Selling(p) => Some(("Selling", format!("{} into your bank.", money(p)), 0.12)),
            Status::Sold(now) => Some(("Sold", format!("You have {} in the bank now.", money(now)), 1.0)),
            Status::Failed(why) => Some((if selling { "Not sold" } else { "Not bought" }, why, 0.0)),
            Status::Paid(left) if !bring => Some(("It's yours", format!("It waits in your garage. {} left in the bank.", money(left)), 1.0)),
            Status::Paid(_) | Status::Idle => None,
        };
        let (big, small, share) = if let Some(p) = paying { p } else { match garage::progress() {
            Progress::Idle | Progress::Asked => ("Finding a valet", "One moment.".to_owned(), 0.08),
            Progress::Ready => ("Getting it ready", "The valet picks up the keys.".to_owned(), 0.2),
            Progress::Driving(far) => ("On its way", format!("{far:.0} m away"), 0.25 + 0.75 * (1.0 - far / 190.0).clamp(0.0, 1.0)),
            Progress::Here => ("It's here", "The valet leaves the keys in it.".to_owned(), 1.0),
            Progress::Failed(why) => ("That didn't work", why, 0.0),
        } };
        middle(c, f, TOP + 220.0, big, true, 25.0, t::TEXT);
        for (i, l) in f.wrap(&small, 17.0, SCALE, W - 2.0 * SIDE - 10.0, 3).iter().enumerate() {
            middle(c, f, TOP + 252.0 + i as f32 * 22.0, l, false, 17.0, t::DIM);
        }
        if share > 0.0 {
            let r = Rect::new(SIDE + 24.0, TOP + 300.0, W - 2.0 * SIDE - 48.0, 10.0);
            c.round(r, 5.0, t::CONTROL);
            c.round(Rect { w: (r.w * share).max(10.0), ..r }, 5.0, accent);
        }
        button(c, f, Rect::new(SIDE, TOP + 418.0, W - 2.0 * SIDE, 52.0), "Done", true, accent);
    }

    fn photo(&mut self, c: &mut Canvas, r: Rect, radius: f32, car: &'static str) {
        match self.picture(car) {
            // As wide as the place is; what stands over is cut off.
            Some(p) => {
                let k = (r.w / p.w as f32).max(r.h / p.h as f32);
                let (w, h) = ((r.w / k).round() as usize, (r.h / k).round() as usize);
                let (w, h) = (w.clamp(1, p.w), h.clamp(1, p.h));
                let (x, y) = ((p.w - w) / 2, (p.h - h) / 2);
                let cut: Vec<u8> = (y..y + h).flat_map(|l| &p.rgba[(l * p.w + x) * 4..(l * p.w + x + w) * 4]).copied().collect();
                c.picture(r, radius, w, h, &cut);
            }
            None => {
                c.round(r, radius, t::WELL);
                c.icon(Icon::Car, r.cx(), r.cy(), 40.0, t::FAINT);
            }
        }
    }

    fn hints(&self, c: &mut Canvas, f: &mut Fonts) {
        let y = H - FOOT / 2.0 - 2.0;
        let mut x = SIDE + 2.0;
        let leave = if self.past.is_empty() { "Close" } else { "Back, hold to close" };
        for (i, word) in ["Select", leave].into_iter().enumerate() {
            match self.pad {
                None => {
                    let key = ["Enter", "R"][i];
                    let w = f.width(key, true, 14.0, SCALE) + 14.0;
                    c.round(Rect::new(x, y - 11.0, w, 22.0), 6.0, t::CONTROL);
                    c.text(f, x + 7.0, y, key, true, 14.0, t::TEXT);
                    x += w;
                }
                Some(style) => {
                    c.disc(x + 11.0, y, 11.0, t::CONTROL);
                    if style == Style::Xbox {
                        let s = ["A", "B"][i];
                        let w = f.width(s, true, 15.0, SCALE);
                        c.text(f, x + 11.0 - w / 2.0, y, s, true, 15.0, t::PAD_XBOX[i]);
                    } else if i == 0 {
                        for d in [-1.0, 1.0] {
                            c.stroke(&[(x + 11.0 - 4.5, y - 4.5 * d), (x + 11.0 + 4.5, y + 4.5 * d)], 2.0, t::PAD_SONY[0]);
                        }
                    } else {
                        c.disc(x + 11.0, y, 6.4, t::PAD_SONY[1]);
                        c.disc(x + 11.0, y, 4.4, t::CONTROL);
                    }
                    x += 22.0;
                }
            }
            c.text(f, x + 7.0, y, word, false, 15.0, t::DIM);
            x += f.width(word, false, 15.0, SCALE) + 25.0;
        }
    }
}

const LIST_TOP: f32 = TOP + 42.0;

fn name(car: &str) -> &str {
    garage::find(car).map_or(car, |v| v.name)
}

#[allow(clippy::too_many_arguments)]
fn line(c: &mut Canvas, f: &mut Fonts, x: f32, cy: f32, max: f32, s: &str, bold: bool, size: f32, ink: Rgba) {
    let s = f.fit(s, bold, size, SCALE, max);
    c.text(f, x, cy, &s, bold, size, ink);
}

fn middle(c: &mut Canvas, f: &mut Fonts, cy: f32, s: &str, bold: bool, size: f32, ink: Rgba) {
    let w = f.width(s, bold, size, SCALE);
    c.text(f, (W - w) / 2.0, cy, s, bold, size, ink);
}

/// Two amounts on a card of their own.
fn sums(c: &mut Canvas, f: &mut Fonts, rows: [(&str, Option<i64>); 2]) {
    let card = Rect::new(SIDE, TOP + 218.0, W - 2.0 * SIDE, 84.0);
    c.round(card, 15.0, t::CARD);
    for (i, (word, sum)) in rows.into_iter().enumerate() {
        let y = card.y + 24.0 + i as f32 * 36.0;
        c.text(f, card.x + 16.0, y, word, false, 17.0, t::DIM);
        let sum = sum.map_or("...".to_owned(), money);
        let w = f.width(&sum, true, 17.0, SCALE);
        c.text(f, card.right() - 16.0 - w, y, &sum, true, 17.0, t::TEXT);
    }
}

fn button(c: &mut Canvas, f: &mut Fonts, r: Rect, s: &str, on: bool, accent: Rgba) {
    c.round(r, 15.0, if on { accent } else { t::CARD });
    let w = f.width(s, true, 18.0, SCALE);
    c.text(f, r.cx() - w / 2.0, r.cy(), s, true, 18.0, if on { t::ON_ACCENT } else { t::TEXT });
}

/// A plug on its cord, `size` high.
fn plug(c: &mut Canvas, cx: f32, cy: f32, size: f32, ink: Rgba) {
    let u = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    for x in [8.4, 15.6] {
        c.stroke(&[p(x, 2.6), p(x, 7.0)], 2.5 * u, ink);
    }
    let (x, y) = p(4.6, 7.4);
    c.round(Rect::new(x, y, 14.8 * u, 4.6 * u), 1.6 * u, ink);
    let (x, y) = p(5.8, 9.0);
    c.round(Rect::new(x, y, 12.4 * u, 8.6 * u), 6.0 * u, ink);
    c.stroke(&[p(12.0, 16.4), p(12.0, 21.6)], 2.5 * u, ink);
}

/// The app's icon: its side in pixels, straight RGBA.
pub fn icon() -> (u32, Vec<u8>) {
    const SIDE: u32 = 192;
    let n = SIDE as f32;
    let mut c = Canvas::new(n, n, 1.0);
    c.round(Rect::new(0.0, 0.0, n, n), n * 0.225, [255, 255, 255, 255]);
    let (top, low) = ([255, 158, 92, 255], [232, 74, 122, 255]);
    for (i, p) in c.px.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % SIDE) as f32 / n, (i as u32 / SIDE) as f32 / n);
        let ink = t::mix(top, low, x * 0.25 + y * 0.75);
        for k in 0..3 {
            p[k] = (u32::from(ink[k]) * u32::from(p[3]) / 255) as u8;
        }
    }
    plug(&mut c, n / 2.0, n / 2.0 + 2.0, n * 0.62, [255, 255, 255, 255]);
    for p in c.px.chunks_exact_mut(4) {
        let a = u32::from(p[3]).max(1);
        for k in 0..3 {
            p[k] = (u32::from(p[k]) * 255 / a).min(255) as u8;
        }
    }
    (SIDE, c.px)
}

/// Between the phone's side and the painting thread.
struct Stage {
    /// Grows with each opening; a thread of an older one ends.
    run: u64,
    open: bool,
    presses: VecDeque<Press>,
    pad: Option<Style>,
    /// The newest picture, until it is fetched.
    frame: Option<Vec<u8>>,
    left: bool,
}

static STAGE: Mutex<Stage> = Mutex::new(Stage { run: 0, open: false, presses: VecDeque::new(), pad: None, frame: None, left: false });
static WAKE: Condvar = Condvar::new();

fn stage() -> std::sync::MutexGuard<'static, Stage> {
    STAGE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the app; false when it cannot.
pub fn open(pad: Option<Style>) -> bool {
    let run = {
        let mut s = stage();
        let run = s.run + 1;
        *s = Stage { run, open: true, presses: VecDeque::new(), pad, frame: None, left: false };
        run
    };
    match std::thread::Builder::new().name("ViceDeck-plug".into()).spawn(move || work(run)) {
        Ok(th) => {
            crate::app::mind(th);
            true
        }
        Err(_) => {
            stage().open = false;
            false
        }
    }
}

pub fn close() {
    let mut s = stage();
    (s.open, s.frame) = (false, None);
    WAKE.notify_all();
}

pub fn press(p: Press, pad: Option<Style>) {
    let mut s = stage();
    if s.presses.len() < 8 {
        s.presses.push_back(p);
    }
    s.pad = pad;
    WAKE.notify_all();
}

/// The newest picture, once.
pub fn frame() -> Option<Vec<u8>> {
    let f = stage().frame.take();
    if f.is_some() {
        WAKE.notify_all();
    }
    f
}

/// The player went back out of the first page.
pub fn left() -> bool {
    stage().left
}

/// The phone's glass shines: what is dark on it looks washed out unless it
/// is made darker, by 1.3 of a power.
static GLASS: std::sync::LazyLock<[u8; 256]> =
    std::sync::LazyLock::new(|| std::array::from_fn(|i| ((i as f32 / 255.0).powf(1.3) * 255.0).round() as u8));

fn work(run: u64) {
    // A panic ends the app, not the game.
    if std::panic::catch_unwind(|| run_app(run)).is_err() {
        let mut s = stage();
        if s.run == run {
            s.left = true;
        }
    }
}

fn run_app(run: u64) {
    let mut fonts = Fonts::new(Box::new(crate::gdi::Gdi));
    let mut app = App { enter: 0.0, ..App::default() };
    let news = || (garage::progress(), shop::status(), shop::balance(), shop::room());
    let (mut dirty, mut told, mut last) = (true, news(), Instant::now());
    loop {
        let (presses, full) = {
            let mut s = stage();
            if s.run != run || !s.open || crate::app::quit_requested() {
                return;
            }
            dirty |= app.pad != s.pad;
            app.pad = s.pad;
            (std::mem::take(&mut s.presses), s.frame.is_some())
        };
        for p in presses {
            dirty = true;
            if !app.press(p) {
                stage().left = true;
                return;
            }
        }
        crate::game::want_balance();
        let now = news();
        if now != told {
            (told, dirty) = (now, true);
        }
        let mut moving = false;
        if !full {
            moving = app.step(last.elapsed().as_secs_f32().min(0.08));
            last = Instant::now();
            if dirty || moving {
                let mut px = app.paint(&mut fonts).px;
                for p in px.chunks_exact_mut(4) {
                    for v in &mut p[..3] {
                        *v = GLASS[usize::from(*v)];
                    }
                }
                let mut s = stage();
                if s.run == run && s.open {
                    s.frame = Some(px);
                }
                dirty = false;
            }
        }
        let s = stage();
        if s.presses.is_empty() && s.run == run && s.open {
            let wait = if moving || dirty || s.frame.is_some() { 30 } else { 200 };
            drop(WAKE.wait_timeout(s, Duration::from_millis(wait)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_reached_and_left_again() {
        let mut a = App::default();
        // The first row that is a kind of car, whatever is owned.
        a.focus = usize::from(chosen().is_some()) + 1;
        assert!(a.press(Press::Ok));
        assert_eq!(a.page, Page::List(0));
        assert!(a.press(Press::Right) && a.press(Press::Down));
        assert_eq!(a.focus, 3);
        assert!(a.press(Press::Ok));
        assert_eq!(a.page, Page::Car(cars(0)[3]));
        assert!(a.press(Press::Back));
        assert_eq!((a.page, a.focus), (Page::List(0), 3), "back to where it was");
        for _ in 0..200 {
            a.press(Press::Down);
        }
        assert_eq!(a.focus, cars(0).len() - 1, "never past the last");
        for _ in 0..200 {
            a.step(0.05);
        }
        assert!(!a.step(0.05), "it comes to rest");
        assert!(a.press(Press::Back) && !a.press(Press::Back), "out of the first page is out");
    }

    #[test]
    fn a_car_is_paid_for_on_purpose_only() {
        let mut a = App::default();
        let price = shop::price("primo");
        assert_eq!(price, 16_500, "realistic unless told otherwise");
        shop::told(price);
        a.show(Page::Car("primo"), 0);
        a.press(Press::Ok);
        assert_eq!(a.page, Page::Car("primo"), "not with the last dollar");
        assert!(matches!(garage::progress(), Progress::Failed(w) if w.contains("$16,500")));
        shop::told(50_000);
        a.press(Press::Ok);
        assert_eq!(a.page, Page::Pay("primo", true));
        a.press(Press::Down);
        a.press(Press::Ok);
        assert_eq!((a.page, shop::busy()), (Page::Car("primo"), false), "not now is not now");
        a.press(Press::Down);
        a.press(Press::Ok);
        assert_eq!(a.page, Page::Pay("primo", false));
        a.press(Press::Back);
        assert_eq!((a.page, shop::busy()), (Page::Car("primo"), false));

        // Selling: kept unless "Sell" is what is pressed, and nobody sells
        // what is not theirs.
        for (fits, keep) in [(true, 1), (false, 0)] {
            a.show(Page::Car("primo"), 1);
            a.go(Page::Sell("primo", fits));
            a.focus = keep;
            a.press(Press::Ok);
            assert_eq!((a.page, a.focus, shop::busy()), (Page::Car("primo"), 1, false), "kept is kept");
        }
        a.go(Page::Sell("primo", true));
        a.press(Press::Ok);
        assert_eq!((a.page, shop::busy()), (Page::Selling("primo"), false));
        assert!(matches!(shop::status(), Status::Failed(w) if w.contains("not in your garage")));
        shop::say(Status::Idle);
    }

    #[test]
    fn it_fills_the_glass_and_shows_only_cars_with_pictures() {
        let mut f = Fonts::new(Box::new(crate::gdi::Gdi));
        let mut a = App::default();
        for page in [Page::Home, Page::List(0), Page::List(MINE), Page::Car("primo"), Page::Pay("primo", true), Page::Coming("primo"), Page::Buying("primo"), Page::Sell("primo", true), Page::Sell("primo", false), Page::Selling("primo")] {
            a.show(page, 0);
            a.enter = 1.0;
            let c = a.paint(&mut f);
            assert_eq!((c.w as u32, c.h as u32), PIXELS);
            assert!(c.px.chunks_exact(4).all(|p| p[3] == 255), "{page:?} is see-through");
        }
        for k in 0..MINE {
            assert!(cars(k).iter().all(|m| crate::previews::has(&format!("spawn.model.{m}"))));
        }
        let (n, px) = icon();
        assert_eq!(px.len(), (n * n * 4) as usize);
        assert!(px[3] == 0 && px[((n * n / 2 + n / 2) * 4 + 3) as usize] == 255);
    }
}
