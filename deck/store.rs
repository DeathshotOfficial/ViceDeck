// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the deck itself remembers, in the trainer's own settings file under
//! `[deck]`.

use std::sync::{Mutex, MutexGuard};

use crate::settings::{self, Settings};

/// The overlay's readouts, in the order they are shown.
pub const METRICS: [&str; 9] =
    ["fps", "fps_game", "cpu", "gpu", "ram", "vram", "gpu_temp", "gpu_power", "gpu_clock"];

#[derive(Clone, Debug, PartialEq)]
pub struct Hud {
    pub on: bool,
    pub strip: bool,
    /// No panel behind it, white text straight on the game.
    pub clear: bool,
    pub graphs: bool,
    pub shown: [bool; METRICS.len()],
    /// Percent.
    pub size: f64,
    pub opacity: f64,
    /// 0-3 the corners, 4 where it was dragged (`at`, 0 to 1 of the free room).
    pub place: usize,
    pub at: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// x, y, w, h in layout units; none until the window was moved.
    pub window: Option<[f32; 4]>,
    pub accent: usize,
    pub opacity: f64,
    pub remember: bool,
    /// The rows remembered by the switch, not pinned by hand.
    pub auto: Vec<String>,
    /// Whose button symbols: found out, Xbox, PlayStation.
    pub pad_icons: usize,
    pub aim: super::aim::Prefs,
    pub speed: super::onscreen::Fit,
    pub help: super::helper::Prefs,
    pub keys: Keys,
    pub drive: super::drive::Prefs,
    pub story: Story,
    /// The radio stays quiet when a vehicle is entered.
    pub player_lod: bool,
    pub body_motion: f64,
    pub radio_off: bool,
    /// The player's cars by model, the one that comes, and the key for it.
    pub cars: Vec<String>,
    pub car: usize,
    pub car_key: usize,
    /// Plug on the game's phone.
    pub plug: bool,
    /// What cars cost: a place in [`super::shop::LEVELS`].
    pub prices: usize,
    /// How many people come at a time.
    pub people: usize,
    /// What Jason and Lucia carry comes back after a load, and what that was.
    pub keep_weapons: bool,
    /// Missiles that follow aircraft, and which key fires them.
    pub missiles: bool,
    pub missile_key: usize,
    pub missile_button: usize,
    /// Those that stand on the ground are targets too.
    pub missile_parked: bool,
    /// The Apache's gun and rockets, and its quicker tail rotor.
    pub gun_key: usize,
    pub gun_button: usize,
    pub rocket_key: usize,
    pub rocket_button: usize,
    pub heli_turn: bool,
    /// How fast the added aircraft fly: gun::SPEEDS.
    pub craft_speed: usize,
    /// Whether the jets' nozzles steer them for real.
    pub craft_steer: bool,
    /// The pilot's glass.
    pub flight: super::aircraft_hud::Prefs,
    pub weapons: [Vec<super::loadout::Kept>; 2],
    pub hud: Hud,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys {
    /// The preset in use; empty until one was picked or made.
    pub preset: String,
    pub tequila_preset: String,
    pub suspect_preset: String,
    pub lmb_preset: String,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            window: None,
            accent: 0,
            opacity: 97.0,
            remember: true,
            auto: Vec::new(),
            pad_icons: 0,
            aim: Default::default(),
            speed: Default::default(),
            help: Default::default(),
            keys: Default::default(),
            drive: Default::default(),
            story: Default::default(),
            player_lod: false,
            body_motion: 40.0,
            radio_off: true,
            plug: true,
            prices: 2,
            people: 1,
            keep_weapons: true,
            missiles: true,
            missile_key: 0,
            missile_button: 0,
            missile_parked: true,
            gun_key: 0,
            gun_button: 0,
            rocket_key: 0,
            rocket_button: 0,
            heli_turn: true,
            craft_speed: 1,
            craft_steer: true,
            flight: Default::default(),
            weapons: Default::default(),
            cars: Vec::new(),
            car: 0,
            car_key: 1,
            hud: Hud {
                on: false,
                strip: false,
                clear: false,
                graphs: true,
                shown: [true, false, true, true, true, true, true, false, false],
                size: 100.0,
                opacity: 82.0,
                place: 1,
                at: (0.0, 0.0),
            },
        }
    }
}

static PREFS: Mutex<Option<Prefs>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Prefs>> {
    PREFS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn player_lod() -> bool {
    lock().get_or_insert_with(|| read(&Settings::load())).player_lod
}

pub fn body_motion() -> f32 {
    (lock().get_or_insert_with(|| read(&Settings::load())).body_motion * 0.01) as f32
}

pub fn get() -> Prefs {
    lock().get_or_insert_with(|| read(&Settings::load())).clone()
}

/// What the story counts, as last set in the menu, and whether it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Story {
    pub status: usize,
    pub keep_status: bool,
    pub love: f64,
    pub keep_love: bool,
}

impl Default for Story {
    fn default() -> Story {
        Story { status: 0, keep_status: false, love: 100.0, keep_love: false }
    }
}

/// Changes the preferences without writing them: a drag in progress.
pub fn hold(f: impl FnOnce(&mut Prefs)) {
    f(lock().get_or_insert_with(|| read(&Settings::load())));
}

/// Changes the preferences and writes them.
pub fn change(f: impl FnOnce(&mut Prefs)) {
    hold(f);
    let now = get();
    settings::write_through(|doc| write(doc, &now));
}

fn read(s: &Settings) -> Prefs {
    let d = Prefs::default();
    let flag = |path: &str, or: bool| if s.get(path).is_some() { s.boolean(path) } else { or };
    // A hand-edited file can hold anything: every number is brought back
    // into its range, and one that is not a number falls to the default.
    let num = |path: &str, or: f64, lo: f64, hi: f64| {
        s.number(path).filter(|v| v.is_finite()).unwrap_or(or).clamp(lo, hi)
    };
    let pick = |path: &str, or: usize, n: usize| {
        s.integer(path).and_then(|v| usize::try_from(v).ok()).filter(|v| *v < n).unwrap_or(or)
    };
    let w = s.numbers("deck.window");
    Prefs {
        window: (w.len() == 4 && w.iter().all(|v| v.is_finite() && v.abs() < 1e5))
            .then(|| std::array::from_fn(|i| w[i] as f32)),
        accent: pick("deck.accent", d.accent, super::tokens::ACCENT_NAMES.len()),
        opacity: num("deck.opacity", d.opacity, 50.0, 100.0),
        remember: flag("deck.remember", d.remember),
        auto: s.strings("deck.auto"),
        pad_icons: pick("deck.pad_icons", 0, 3),
        missiles: flag("deck.missile.on", d.missiles),
        missile_parked: flag("deck.missile.parked", d.missile_parked),
        missile_button: pick("deck.missile.button", d.missile_button, super::missile::BUTTONS.len()),
        missile_key: pick("deck.missile.key", d.missile_key, super::missile::KEYS.len()),
        gun_key: pick("deck.gun.key", d.gun_key, super::gun::GUN_KEYS.len()),
        gun_button: pick("deck.gun.button", d.gun_button, super::gun::GUN_BUTTONS.len()),
        rocket_key: pick("deck.rocket.key", d.rocket_key, super::gun::ROCKET_KEYS.len()),
        rocket_button: pick("deck.rocket.button", d.rocket_button, super::gun::ROCKET_BUTTONS.len()),
        heli_turn: flag("deck.heli.turn", d.heli_turn),
        craft_speed: pick("deck.craft.speed", d.craft_speed, super::gun::SPEEDS.len()),
        craft_steer: flag("deck.craft.steer", d.craft_steer),
        flight: super::aircraft_hud::Prefs {
            on: flag("deck.flight.on", d.flight.on),
            style: pick("deck.flight.style", d.flight.style, super::aircraft_hud::STYLES.len()),
            view: pick("deck.flight.view", d.flight.view, super::aircraft_hud::VIEWS.len()),
            units: pick("deck.flight.units", d.flight.units, super::aircraft_hud::UNITS.len()),
            size: num("deck.flight.size", d.flight.size, 70.0, 140.0),
        },
        aim: super::aim::Prefs {
            on: flag("deck.aim.on", d.aim.on),
            // Not the first version's "sure": that one hit from afar, and
            // whoever had it on is not to have this one by surprise.
            // From 1.16 on a shot counts with the crosshair on the body, as
            // asked for; once, so that "Off" can be chosen again.
            hits: pick("deck.aim.hits", d.aim.hits, 3).max(usize::from(s.get("deck.aim.since").is_none())),
            steady: flag("deck.aim.steady", d.aim.steady),
            part: pick("deck.aim.part", d.aim.part, 2),
            who: pick("deck.aim.who", d.aim.who, 2),
            zone: num("deck.aim.zone", d.aim.zone, 4.0, 40.0),
            range: num("deck.aim.range", d.aim.range, 10.0, 600.0),
            strength: num("deck.aim.strength", d.aim.strength, 10.0, 100.0),
            next: pick("deck.aim.next", d.aim.next, 2),
            pick: pick("deck.aim.pick", d.aim.pick, 3),
        },
        speed: super::onscreen::Fit {
            size: num("deck.speed.size", d.speed.size, 60.0, 160.0),
            right: num("deck.speed.right", d.speed.right, -30.0, 300.0),
            up: num("deck.speed.up", d.speed.up, -30.0, 300.0),
            gap: num("deck.speed.gap", d.speed.gap, 6.0, 40.0),
        },
        help: super::helper::Prefs {
            on: flag("deck.help.on", d.help.on),
            stay: num("deck.help.stay", d.help.stay, 3.0, 30.0),
            size: num("deck.help.size", d.help.size, 70.0, 160.0),
            hotkey: pick("deck.help.hotkey", d.help.hotkey, super::helper::HOTKEYS.len()),
            // Until 1.16 it stood in the corner itself and could only move left.
            aside: if s.get("deck.help.lift").is_some() { num("deck.help.aside", d.help.aside, 34.0, 1000.0) } else { d.help.aside },
            lift: num("deck.help.lift", d.help.lift, 34.0, 600.0),
        },
        drive: super::drive::Prefs {
            style: pick("deck.drive.style", d.drive.style, super::drive::STYLES.len()),
            speed: num("deck.drive.speed", d.drive.speed, 60.0, 300.0),
            key: pick("deck.drive.key", d.drive.key, super::drive::KEYS.len()),
            brake: flag("deck.drive.brake", d.drive.brake),
        },
        story: Story {
            status: pick("deck.story.status", 0, 5),
            keep_status: flag("deck.story.keep_status", false),
            love: num("deck.story.love", 100.0, 0.0, 100.0),
            keep_love: flag("deck.story.keep_love", false),
        },
        player_lod: flag("deck.player_lod", d.player_lod),
        body_motion: num("deck.body_motion", d.body_motion, 0., 100.),
        radio_off: flag("deck.radio_off", d.radio_off),
        plug: flag("deck.plug", d.plug),
        prices: pick("deck.shop.prices", d.prices, super::shop::LEVELS.len()),
        people: num("deck.people.count", 1.0, 1.0, super::rows::PEOPLE) as usize,
        keep_weapons: flag("deck.loadout.on", d.keep_weapons),
        weapons: ["deck.loadout.jason", "deck.loadout.lucia"].map(|p| super::loadout::read_all(s.strings(p))),
        cars: s.strings("deck.garage.cars").into_iter().filter(|m| super::garage::find(m).is_some()).take(super::garage::SLOTS).collect(),
        car: pick("deck.garage.chosen", 0, super::garage::SLOTS),
        car_key: pick("deck.garage.key", d.car_key, super::drive::KEYS.len()),
        keys: Keys {
            preset: s.text("deck.keys.preset").unwrap_or_default().to_owned(),
            tequila_preset: s.text("deck.keys.tequila_preset").unwrap_or_default().to_owned(),
            suspect_preset: s.text("deck.keys.suspect_preset").unwrap_or_default().to_owned(),
            lmb_preset: s.text("deck.keys.lmb_preset").unwrap_or_default().to_owned(),
        },
        hud: Hud {
            on: flag("deck.hud.on", d.hud.on),
            strip: flag("deck.hud.strip", d.hud.strip),
            clear: flag("deck.hud.clear", d.hud.clear),
            graphs: flag("deck.hud.graphs", d.hud.graphs),
            shown: std::array::from_fn(|i| flag(&format!("deck.hud.{}", METRICS[i]), d.hud.shown[i])),
            size: num("deck.hud.size", d.hud.size, 70.0, 200.0),
            opacity: num("deck.hud.panel", d.hud.opacity, 0.0, 100.0),
            place: pick("deck.hud.place", d.hud.place, 5),
            at: (num("deck.hud.x", 0.0, 0.0, 1.0), num("deck.hud.y", 0.0, 0.0, 1.0)),
        },
    }
}

fn write(doc: &mut Settings, p: &Prefs) {
    use settings::{boolean, float, integer, text};
    match p.window {
        Some(w) => doc.set("deck.window", toml::Value::Array(w.iter().map(|v| float(f64::from(*v))).collect())),
        None => doc.remove("deck.window"),
    }
    doc.set("deck.accent", integer(p.accent as i64));
    doc.set("deck.opacity", float(p.opacity));
    doc.set("deck.remember", boolean(p.remember));
    doc.set("deck.auto", toml::Value::Array(p.auto.iter().map(text).collect()));
    doc.set("deck.pad_icons", integer(p.pad_icons as i64));
    doc.set("deck.missile.on", boolean(p.missiles));
    doc.set("deck.missile.key", integer(p.missile_key as i64));
    doc.set("deck.missile.parked", boolean(p.missile_parked));
    doc.set("deck.missile.button", integer(p.missile_button as i64));
    doc.set("deck.gun.key", integer(p.gun_key as i64));
    doc.set("deck.gun.button", integer(p.gun_button as i64));
    doc.set("deck.rocket.key", integer(p.rocket_key as i64));
    doc.set("deck.rocket.button", integer(p.rocket_button as i64));
    doc.set("deck.heli.turn", boolean(p.heli_turn));
    doc.set("deck.craft.speed", integer(p.craft_speed as i64));
    doc.set("deck.craft.steer", boolean(p.craft_steer));
    doc.set("deck.flight.on", boolean(p.flight.on));
    doc.set("deck.flight.style", integer(p.flight.style as i64));
    doc.set("deck.flight.view", integer(p.flight.view as i64));
    doc.set("deck.flight.units", integer(p.flight.units as i64));
    doc.set("deck.flight.size", float(p.flight.size));
    let a = &p.aim;
    doc.set("deck.aim.on", boolean(a.on));
    doc.remove("deck.aim.sure");
    doc.remove("deck.aim.always_hit");
    doc.set("deck.aim.hits", integer(a.hits as i64));
    doc.set("deck.aim.since", integer(116));
    doc.set("deck.aim.steady", boolean(a.steady));
    doc.set("deck.aim.part", integer(a.part as i64));
    doc.set("deck.aim.who", integer(a.who as i64));
    doc.set("deck.aim.zone", float(a.zone));
    doc.set("deck.aim.range", float(a.range));
    doc.set("deck.aim.strength", float(a.strength));
    doc.remove("deck.aim.car");
    doc.set("deck.aim.next", integer(a.next as i64));
    doc.set("deck.aim.pick", integer(a.pick as i64));
    doc.set("deck.speed.size", float(p.speed.size));
    doc.set("deck.speed.right", float(p.speed.right));
    doc.set("deck.speed.up", float(p.speed.up));
    doc.remove("deck.speed.stay");
    doc.set("deck.speed.gap", float(p.speed.gap));
    doc.set("deck.help.on", boolean(p.help.on));
    doc.set("deck.help.stay", float(p.help.stay));
    doc.set("deck.help.size", float(p.help.size));
    doc.set("deck.help.aside", float(p.help.aside));
    doc.set("deck.help.lift", float(p.help.lift));
    doc.set("deck.help.hotkey", integer(p.help.hotkey as i64));
    doc.set("deck.drive.style", integer(p.drive.style as i64));
    doc.set("deck.drive.speed", float(p.drive.speed));
    doc.set("deck.drive.key", integer(p.drive.key as i64));
    doc.set("deck.drive.brake", boolean(p.drive.brake));
    doc.set("deck.story.status", integer(p.story.status as i64));
    doc.set("deck.story.keep_status", boolean(p.story.keep_status));
    doc.set("deck.story.love", float(p.story.love));
    doc.set("deck.story.keep_love", boolean(p.story.keep_love));
    doc.set("deck.player_lod", boolean(p.player_lod));
    doc.set("deck.body_motion", float(p.body_motion));
    doc.set("deck.radio_off", boolean(p.radio_off));
    doc.set("deck.plug", boolean(p.plug));
    doc.set("deck.shop.prices", integer(p.prices as i64));
    doc.set("deck.people.count", integer(p.people as i64));
    doc.set("deck.loadout.on", boolean(p.keep_weapons));
    for (path, all) in ["deck.loadout.jason", "deck.loadout.lucia"].iter().zip(&p.weapons) {
        doc.set(path, toml::Value::Array(all.iter().map(|k| text(k.text())).collect()));
    }
    doc.set("deck.garage.cars", toml::Value::Array(p.cars.iter().map(text).collect()));
    doc.set("deck.garage.chosen", integer(p.car as i64));
    doc.set("deck.garage.key", integer(p.car_key as i64));
    doc.set("deck.keys.preset", text(&p.keys.preset));
    doc.set("deck.keys.tequila_preset", text(&p.keys.tequila_preset));
    doc.set("deck.keys.suspect_preset", text(&p.keys.suspect_preset));
    doc.set("deck.keys.lmb_preset", text(&p.keys.lmb_preset));
    let h = &p.hud;
    doc.set("deck.hud.on", boolean(h.on));
    doc.set("deck.hud.strip", boolean(h.strip));
    doc.set("deck.hud.clear", boolean(h.clear));
    doc.remove("deck.hud.backing");
    doc.set("deck.hud.graphs", boolean(h.graphs));
    for (name, on) in METRICS.iter().zip(h.shown) {
        doc.set(&format!("deck.hud.{name}"), boolean(on));
    }
    doc.set("deck.hud.size", float(h.size));
    doc.remove("deck.hud.opacity");
    doc.set("deck.hud.panel", float(h.opacity));
    doc.set("deck.hud.place", integer(h.place as i64));
    doc.set("deck.hud.x", float(h.at.0));
    doc.set("deck.hud.y", float(h.at.1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_and_bad_ones_are_tamed() {
        let mut p = Prefs { window: Some([10.0, 20.0, 900.0, 600.0]), accent: 2, remember: false, ..Prefs::default() };
        p.auto = vec!["player.god".into()];
        p.weapons[1] = super::super::loadout::read_all(vec!["5DD5E66D own 120".into(), "3DB03763 borrowed 7".into()]);
        p.keep_weapons = false;
        assert_eq!(p.weapons[1].len(), 2);
        p.hud.on = true;
        p.hud.shown[7] = true;
        p.hud.at = (0.25, 0.75);
        p.player_lod = true;
        p.body_motion = 65.;
        p.flight = super::super::aircraft_hud::Prefs { on: false, style: 2, view: 1, units: 1, size: 85.0 };
        let mut doc = Settings::empty();
        write(&mut doc, &p);
        assert_eq!(read(&doc), p);
        doc.set("deck.accent", settings::integer(99));
        doc.set("deck.hud.size", settings::float(f64::NAN));
        doc.set("deck.hud.panel", settings::float(1e9));
        let bad = read(&doc);
        assert_eq!((bad.accent, bad.hud.size, bad.hud.opacity), (0, 100.0, 100.0));
    }
}
