// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The emote wheel: eight soft tiles around the aimed one's name. It only
//! covers its own round, the game stays as bright as it is.

use super::onscreen::{INK, write_centred};
use super::pad::Style;
use super::tokens::{self as t, Rgba, alpha};
use super::{onscreen, store};
use crate::overlay::{Cmd, SpriteData};
use crate::wheelgfx;

type Measure<'a> = &'a dyn Fn(&str, f32) -> f32;

pub struct Tile {
    pub index: usize,
    pub name: &'static str,
    pub walks: bool,
    pub starred: bool,
    pub plays: bool,
}

pub struct Look<'a> {
    pub tiles: &'a [Option<Tile>],
    pub aimed: Option<usize>,
    /// The middle stops the emote that plays.
    pub stop: bool,
    pub favourites: bool,
    pub count: usize,
    pub page: usize,
    pub pages: usize,
    pub party: bool,
    /// x, y, w, h of the switch between the two lists.
    pub tab: [f32; 4],
    pub pad: bool,
}

/// `s` in at most two lines no wider than `max`.
fn lines(m: Measure, s: &str, size: f32, max: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split_whitespace() {
        let last = out.last_mut().unwrap();
        let next = if last.is_empty() { word.to_owned() } else { format!("{last} {word}") };
        if last.is_empty() || m(&next, size) <= max || out.len() == 2 {
            *out.last_mut().unwrap() = next;
        } else {
            out.push(word.to_owned());
        }
    }
    for l in &mut out {
        if m(l, size) > max {
            while !l.is_empty() && m(&format!("{l}\u{2026}"), size) > max {
                l.pop();
            }
            *l = format!("{}\u{2026}", l.trim_end());
        }
    }
    out
}

pub fn draw(out: &mut Vec<Cmd>, m: Measure, wide: f32, look: &Look) {
    let accent = t::accent(store::get().accent);
    let s = wheelgfx::scale(1080.0);
    let (cx, cy) = (wide / 2.0, 540.0);
    let centred = |out: &mut Vec<Cmd>, x: f32, mid: f32, text: &str, size: f32, c: Rgba| {
        super::hud::text(out, x - m(text, size) / 2.0, mid, text, size, size, c);
    };

    // Which list, and the key that changes it.
    let [x, y, w, h] = look.tab;
    out.push(Cmd::RoundRect { x, y, w, h, radius: h / 2.0, colour: alpha(t::WINDOW, 0.9) });
    for (i, (name, on)) in [("Favourites", look.favourites), ("All emotes", !look.favourites)].into_iter().enumerate() {
        let half = Cmd::RoundRect { x: x + 4.0 + i as f32 * (w / 2.0 - 4.0), y: y + 4.0, w: w / 2.0 - 4.0, h: h - 8.0, radius: h / 2.0 - 4.0, colour: accent };
        if on {
            out.push(half);
        }
        centred(out, x + w * (0.25 + 0.5 * i as f32), y + h / 2.0, name, 16.0, if on { t::ON_ACCENT } else { t::DIM });
    }

    for (i, tile) in look.tiles.iter().enumerate() {
        let (ox, oy) = wheelgfx::item_offset(i, s);
        let aimed = look.aimed == Some(i) && tile.is_some();
        let grow = if aimed { 1.06 } else { 1.0 };
        let (w, h) = (wheelgfx::TILE_W * s * grow, wheelgfx::TILE_H * s * grow);
        let (x, y) = (cx + ox - w / 2.0, cy + oy - h / 2.0);
        let ground = if aimed { accent } else { alpha(t::WINDOW, if tile.is_some() { 0.88 } else { 0.42 }) };
        out.push(Cmd::RoundRect { x, y, w, h, radius: 20.0, colour: ground });
        let Some(tile) = tile else { continue };
        let side = 72.0 * grow;
        let (px, py) = (x + (w - side) / 2.0, y + 10.0);
        let made = crate::emotewheel::deck_picture(tile.index);
        if let Some((sw, sh, rgba)) = made {
            let k = side / sw.max(sh) as f32;
            let (dw, dh) = (sw as f32 * k, sh as f32 * k);
            out.push(Cmd::Sprite {
                x: px + (side - dw) / 2.0, y: py + (side - dh) / 2.0, w: dw, h: dh,
                src_w: sw as u32, src_h: sh as u32, alpha: 255, pixels: SpriteData(rgba),
            });
        } else {
            centred(out, x + w / 2.0, y + 10.0 + side / 2.0, &tile.name.chars().take(1).collect::<String>(), 34.0, if aimed { t::ON_ACCENT } else { t::DIM });
        }
        let name = lines(m, tile.name, 15.0, w - 20.0).into_iter().next().unwrap_or_default();
        centred(out, x + w / 2.0, y + h - 19.0, &name, 15.0, if aimed { t::ON_ACCENT } else { t::TEXT });
        if tile.starred && !look.favourites {
            star(out, x + 20.0, y + 20.0, if aimed { t::ON_ACCENT } else { accent });
        }
        if tile.plays {
            out.push(Cmd::RoundRect { x: x + w - 26.0, y: y + 14.0, w: 12.0, h: 12.0, radius: 6.0, colour: if aimed { t::ON_ACCENT } else { accent } });
        }
    }

    // The middle says what is aimed at.
    let aimed = look.aimed.and_then(|i| look.tiles.get(i)?.as_ref());
    let (title, under): (&str, String) = if look.stop {
        ("Stop", "Ends the emote".into())
    } else if let Some(tile) = aimed {
        (tile.name, if tile.walks { "You can walk with it".into() } else { String::new() })
    } else if look.favourites && look.count == 0 {
        ("No favourites yet", "Star some under All emotes".into())
    } else {
        ("", String::new())
    };
    let all = lines(m, title, 23.0, 200.0);
    let top = cy - 6.0 * s - (all.len() as f32 - 1.0) * 14.0;
    for (i, l) in all.iter().enumerate() {
        write_centred(out, m, cx, top + i as f32 * 28.0, l, 23.0, INK);
    }
    let below = top + all.len() as f32 * 28.0 - 2.0;
    if !under.is_empty() {
        write_centred(out, m, cx, below, &under, 16.0, onscreen::SOFT);
    }

    // Pages, and the keys, in one line under it all.
    let foot = cy + (163.0 + wheelgfx::TILE_H / 2.0) * s + 30.0;
    if look.pages > 1 {
        write_centred(out, m, cx, foot, &format!("Page {} of {}", look.page + 1, look.pages), 15.0, INK);
    }
    let style = super::pad::style();
    let play = if look.stop { "Stop" } else { "Play" };
    let party = if look.party { "Party off" } else { "Party" };
    let star = if aimed.is_some_and(|t| t.starred) { "Unstar" } else { "Star" };
    let keys: Vec<(&str, &str)> = if look.pad {
        let sony = style == Style::PlayStation;
        vec![("#0", play), ("#2", star), ("#3", "Other list"), (if sony { "L1 R1" } else { "LB RB" }, "Page"), ("#1", "Close")]
    } else {
        vec![("Click", play), ("F", star), ("Tab", "Other list"), ("Q E", "Page"), ("Y", party), ("Esc", "Close")]
    };
    let size = 16.0;
    let one = |k: &str| if k.starts_with('#') { 20.0 } else { m(k, size) };
    let all: f32 = keys.iter().map(|(k, does)| one(k) + 7.0 + m(does, size)).sum::<f32>() + 26.0 * (keys.len() - 1) as f32;
    let (mut x, mid) = (cx - all / 2.0, foot + 30.0);
    for (k, does) in keys {
        match k.strip_prefix('#').and_then(|n| n.parse().ok()) {
            Some(n) => onscreen::button(out, m, x + 10.0, mid, n, style),
            None => onscreen::write(out, x, mid, k, size, size, INK),
        }
        x += one(k) + 7.0;
        onscreen::write(out, x, mid, does, size, size, alpha(INK, 0.72));
        x += m(does, size) + 26.0;
    }
}

fn star(out: &mut Vec<Cmd>, x: f32, y: f32, c: Rgba) {
    let at = |i: usize| {
        let r = if i.is_multiple_of(2) { 7.5 } else { 3.4 };
        let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
        (x + r * a.cos(), y + r * a.sin())
    };
    for i in 0..10 {
        let (a, b) = (at(i), at(i + 1));
        out.push(Cmd::Line { x1: a.0, y1: a.1, x2: b.0, y2: b.1, width: 1.8, colour: c });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_stay_in_their_room() {
        let m = |s: &str, size: f32| s.chars().count() as f32 * size * 0.5;
        for s in ["", "Floss", "The Most Unreasonably Long Name An Emote Ever Had", "Abcdefghijklmnopqrstuvwxyzabcdefghijklmn"] {
            let l = lines(&m, s, 20.0, 180.0);
            assert!(l.len() <= 2 && l.iter().all(|l| m(l, 20.0) <= 180.0), "{l:?}");
        }
    }

    /// `cargo test --release -- --ignored --nocapture how_long`
    #[test]
    #[ignore = "measures"]
    fn how_long_a_picture_takes() {
        let mut painter = crate::overlay::Painter::new(crate::app::system_fonts());
        for k in 0..6 {
            let at = std::time::Instant::now();
            let mut out = Vec::new();
            crate::emotewheel::deck_wheel_preview(&mut out, &|s, size| crate::app::text_w(s, size), 1920.0, k % 2 == 0);
            let made = at.elapsed();
            let at = std::time::Instant::now();
            painter.paint(&out, 1.0).unwrap();
            println!("wheel: put together {made:?}, painted {:?}", at.elapsed());
        }
    }
}
