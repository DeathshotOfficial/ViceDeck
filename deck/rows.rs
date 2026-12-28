// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The deck's own rows, placed on the trainer's settings pages in place of
//! the ones that styled its old look.

use super::store::{self, METRICS};
use super::{hud, tokens};
use crate::model::{Item, Kind, Page, Value};

pub const VERSION: &str = "1.69";

const CREDIT: &str = "github.com/CptnMathh/CptnTrainer - free software under the AGPLv3 with additional terms, without warranty.";

type Answer = Result<Option<String>, String>;

/// Rows of the replaced look: they would do nothing now.
const GONE: [&str; 9] = [
    "menu.visual", "menu.toggle_style", "menu.colors", "menu.banner", "menu.density", "menu.opacity",
    "menu.preview_size", "menu.pos_top", "menu.pos_side",
];
const METRIC_ROWS: [(&str, &str, &str); METRICS.len()] = [
    ("deck.hud.fps", "Show frame rate", "Frames per second that reach your screen, with the ones frame generation adds."),
    ("deck.hud.fps_game", "Show game frame rate", "Only the frames the game makes itself. Controls react at this speed, frame generation does not change that."),
    ("deck.hud.cpu", "Show processor", "How busy the whole processor is."),
    ("deck.hud.gpu", "Show graphics card", "How busy the graphics card is."),
    ("deck.hud.ram", "Show memory", "Memory in use on the whole PC."),
    ("deck.hud.vram", "Show video memory", "Memory in use on the graphics card."),
    ("deck.hud.gpu_temp", "Show graphics temperature", "Needs an NVIDIA card. Processor temperature is left out: reading it needs a risky system driver."),
    ("deck.hud.gpu_power", "Show graphics power", "Watts the card draws, when it reports them."),
    ("deck.hud.gpu_clock", "Show graphics clock", "The card's current speed, when it reports it."),
];

fn fit(f: impl FnOnce(&mut super::onscreen::Fit)) {
    store::change(|p| f(&mut p.speed));
    super::onscreen::show();
}

const fn percent(min: f64, max: f64, step: f64) -> Kind {
    Kind::Number { min, max, step, decimals: 0, suffix: "%" }
}

/// A tab of its own beside the one called `beside`, `after` places on.
fn tab(pages: &mut [Page], beside: &str, after: usize, item: Item) {
    if let Some(p) = pages.first_mut()
        && let Some(at) = p.items.iter().position(|i| i.id == beside)
    {
        p.items.insert(at + after, item);
    }
}

/// The garage's pages, behind all others, and the row that opens them.
fn garage(pages: &mut Vec<Page>) {
    use super::garage::{KINDS, SLOTS};
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let home = pages.len();
    for i in pages.iter_mut().flat_map(|p| &mut p.items).filter(|i| i.id == "go.deck_garage") {
        i.kind = Kind::Submenu(home);
    }
    let mut items = vec![
        Item::new("deck.car.call", "Call my car", "A valet drives it to you from a road nearby, gets out and leaves.", Kind::Action),
        Item::new("deck.garage.key", "Call key", "Calls your car without the menu.", Kind::Choice(&super::drive::KEYS)),
        Item::new("deck.plug", "Plug on the phone", "An app on the game's own phone: pick a car by its picture and have it brought to you.", Kind::Toggle),
        Item::new("deck.shop.prices", "Car prices", "What a car costs, in Plug and below. It is paid from your bank account in the game, after your save has been copied. Cars you have stay yours.", Kind::Choice(&super::shop::LEVELS)),
        Item::new("deck.car.take", "Add the car I'm in", "Puts the model you sit in into your garage.", Kind::Action),
    ];
    for (n, kind) in KINDS.iter().enumerate() {
        items.push(Item::new(leak(format!("go.deck_cars{n}")), leak(format!("Get one: {kind}")), "Each with its price. Pick one, and once more to buy it.", Kind::Submenu(home + 1 + n)));
    }
    for i in 0..SLOTS {
        items.push(Item::new(leak(format!("deck.car.slot.{i}")), leak(format!("Place {}", i + 1)), "Select it to have this one come when you call.", Kind::Action));
    }
    items.push(Item::new("deck.car.drop", "Sell the chosen car", "Sells the one that comes when called: press twice. You get three fifths of its price, paid into your bank account in the game.", Kind::Action));
    pages.push(Page { title: "My garage", items });
    for kind in KINDS {
        let items = crate::vehicles::VEHICLES
            .iter()
            .filter(|v| v.kind == kind && super::garage::offered(v))
            .map(|v| Item::new(leak(format!("deck.car.get.{}", v.model)), v.name, "Buys it for your garage: press twice. After that it comes when you call.", Kind::Action))
            .collect();
        pages.push(Page { title: kind, items });
    }
}

/// How many come at a time, how many there are, and away with them: on top of every list
/// people are spawned from.
fn people(pages: &mut [Page]) {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let lists = |p: &&mut Page| p.items.iter().any(|i| i.id.starts_with("people.spawnped_") || i.id == "go.spawn_models_people");
    for (n, p) in pages.iter_mut().filter(lists).enumerate() {
        let end = if n == 0 { String::new() } else { format!(".{n}") };
        p.items.splice(0..0, [
            Item::new(leak(format!("deck.people.count{end}")), "How many", "How many come each time you pick somebody. More than ten or so at once is hard on your PC.", Kind::Number { min: 1.0, max: PEOPLE, step: 1.0, decimals: 0, suffix: "" }),
            Item::new(leak(format!("deck.people.here{end}")), "Spawned by you", "Who you put into the world and is still there, alive.", Kind::Action),
            Item::new(leak(format!("deck.people.clear{end}")), "Remove everyone I spawned", "Takes away everybody you spawned, bodies too, and stops those still on the way. Townspeople, bodyguards and whoever you play as stay.", Kind::Action),
        ]);
    }
    for i in pages.iter_mut().flat_map(|p| &mut p.items).filter(|i| i.id.starts_with("gm.weapon_")) {
        i.help = "Yours for good: the game keeps it in your save, like one you bought. With no room for it, one of the same kind makes way. During a mission it is only lent.";
    }
    for i in pages.iter_mut().flat_map(|p| &mut p.items).filter(|i| i.id == "people.guards") {
        (i.label, i.help) = ("Bodyguards", "Left and Right pick how many, Enter takes that many of the people nearest to you, up to 30 m away. They are armed and follow you, into your car too.");
    }
}

pub const PEOPLE: f64 = 20.0;

/// What the "Spawned by you" row says behind its name.
pub fn suffix(id: &str) -> Option<String> {
    id.strip_prefix("deck.people.here")?;
    Some(match crate::game::spawned() {
        (0, 0) => ": nobody".into(),
        (here, 0) => format!(": {here} alive"),
        (here, coming) => format!(": {here} alive, {coming} on the way"),
    })
}

/// An aircraft's name and its paint: `Su-57 Felon (Night)`.
fn painted(title: &str) -> (&str, Option<&str>) {
    match title.split_once(" (").and_then(|(name, rest)| Some((name, rest.strip_suffix(')')?))) {
        Some((name, paint)) if !name.is_empty() && !paint.is_empty() => (name, Some(paint)),
        _ => (title, None),
    }
}

/// Aircraft of the player's own, each on the page of the one it is made after.
/// One that comes in several paints is one row there, with a page of them.
#[cfg(windows)]
fn aircraft(pages: &mut Vec<Page>) {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let offered = crate::game::aircraft_game::offered();
    let page = |pages: &[Page], id: &str| pages.iter().position(|p| p.items.iter().any(|i| i.id == id));
    let Some(jets) = page(pages, "spawn.model.lazer").filter(|_| !offered.is_empty()) else { return };
    let mut rows: Vec<Item> = Vec::new();
    let mut elsewhere: Vec<(usize, Item)> = Vec::new();
    let mut told: Vec<String> = Vec::new();
    for o in &offered {
        let help = format!("Added by ViceDeck, next to the game's own. {}.", o.credit);
        let (name, _) = painted(&o.title);
        let same: Vec<_> = offered.iter().filter(|x| x.like == o.like && painted(&x.title).0 == name && painted(&x.title).1.is_some()).collect();
        let row = if same.len() > 1 && painted(&o.title).1.is_some() {
            if told.iter().any(|t| t == name) {
                continue;
            }
            told.push(name.to_string());
            let items = same.iter().map(|x| {
                let paint = painted(&x.title).1.unwrap_or(&x.title);
                Item::new(leak(format!("spawn.model.{}", x.name)), leak(paint.to_string()), leak(help.clone()), Kind::Action)
            });
            let items = items.collect();
            pages.push(Page { title: leak(name.to_string()), items });
            let help = format!("Pick its paint. {help}");
            Item::new(leak(format!("go.deck_air.{}", o.name)), leak(name.to_string()), leak(help), Kind::Submenu(pages.len() - 1))
        } else {
            Item::new(leak(format!("spawn.model.{}", o.name)), leak(o.title.to_string()), leak(help), Kind::Action)
        };
        match page(pages, &format!("spawn.model.{}", o.like)).filter(|&p| p != jets) {
            Some(p) => elsewhere.push((p, row)),
            None => rows.push(row),
        }
    }
    for (p, row) in elsewhere.into_iter().rev() {
        pages[p].items.insert(0, row);
    }
    let help = "Loads your added aircraft with the game. Takes effect the next time you start the game.";
    rows.push(Item::new("deck.aircraft", "Added aircraft", help, Kind::Toggle));
    pages[jets].items.splice(0..0, rows);
}

pub fn install(pages: &mut Vec<Page>) {
    people(pages);
    #[cfg(windows)]
    aircraft(pages);
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "fun.emote_wheel")) {
        for i in &mut p.items {
            match i.id {
                "fun.emote_wheel" => i.help = "A quick wheel for your favourites. Z on the keyboard, or R1 with Circle (RB with B), opens and closes it.",
                "fun.emote_music" => i.help = "Plays each emote's own music.",
                "fun.emote_party" => (i.label, i.help) = ("Party mode", "People near you dance along. Y switches it while the wheel is on."),
                "fun.emote_party_radius" => (i.label, i.help) = ("Party reach", "How far away people may be to join in."),
                "fun.emote_party_max" => (i.label, i.help) = ("Party guests", "How many people join in at most. Fewer is easier on your PC."),
                "fun.emote_download_pack" => i.help = "Gets the other 1,276 emotes with their music and pictures, about 569 MB.",
                _ => {}
            }
        }
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "vehicle.autopilot"))
        && let Some(at) = p.items.iter().position(|i| i.id == "vehicle.autopilot")
    {
        p.items[at].help = "The car follows the GPS route to your waypoint and stops there, while you are free to aim and shoot. Press again to take the wheel back.";
        p.items.splice(at + 1..at + 1, [
            Item::new("deck.drive.speed", "Autopilot speed", "The most it drives. It still slows down for corners and before the end. You can change it on the way.", Kind::Number { min: 60.0, max: 300.0, step: 10.0, decimals: 0, suffix: " km/h" }),
            Item::new("deck.drive.style", "Autopilot driving", "Careful stops at red lights and stop signs. Fast goes round traffic and through both. Rush also uses the wrong side of the road: quickest, and it crashes the most.", Kind::Choice(&super::drive::STYLES)),
            Item::new("deck.drive.key", "Autopilot key", "Switches the autopilot on and off without the menu.", Kind::Choice(&super::drive::KEYS)),
            Item::new("deck.drive.brake", "Brake takes over", "Holding S for a moment switches the autopilot off, so you can take the wheel at once.", Kind::Toggle),
            Item::new("deck.radio_off", "Radio off when I get in", "The radio stays quiet in every vehicle you enter. You can still switch it on yourself.", Kind::Toggle),
            Item::new("go.deck_garage", "My garage", "Your own cars, and a valet who brings one to you.", Kind::Submenu(0)),
        ]);
        garage(pages);
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "gm.crim_status")) {
        for i in &mut p.items {
            if i.id == "gm.crim_status" {
                i.help = "Shows what the game counts for who you play. Pick another and stop there: it is set for Jason and Lucia, even out of irredeemable. Killing people moves it towards Psycho by itself.";
                i.kind = Kind::Choice(&STATUSES);
            } else if i.id == "gm.relationship" {
                i.help = "Shows the game's own points. Pick a number and press Enter. From 86 the heart is on fire, from 61 it is the third step, from 21 the second.";
            }
        }
        for (after, item) in [
            ("gm.crim_status", Item::new("deck.story.keep_status", "Keep criminal status", "Holds the status you picked, or the one you have now if you picked none. When the game moves it, it is put back within seconds.", Kind::Toggle)),
            ("gm.relationship", Item::new("deck.story.keep_love", "Keep relationship", "Puts the points you last set back whenever the game moves them.", Kind::Toggle)),
        ] {
            if let Some(at) = p.items.iter().position(|i| i.id == after) {
                p.items.insert(at + 1, item);
            }
        }
    }
    // Pages of the deck's own come last, so no other page's number moves.
    let emotes = pages.iter().position(|p| p.items.iter().any(|i| i.id == "fun.emote_locker"));
    if let Some(at) = emotes {
        pages[at].title = "Emote options";
        pages[at].items.retain(|i| i.id != "fun.emote_locker");
        for p in pages.iter_mut() {
            p.items.retain(|i| i.id != "go.emote_hud");
        }
        let to = pages.len();
        tab(pages, "go.fun", 1, Item::new("go.deck_emotes", "Emotes", "Every emote with its picture: search, play, and star the ones you want on the wheel.", Kind::Submenu(to)));
        pages.push(Page { title: super::board::EMOTES, items: vec![] });
    }
    let to = pages.len();
    tab(pages, "go.settings", 0, Item::new("go.deck_keyboard", "Keys", "Your own keys and controller buttons for walking, cars, bikes, boats and aircraft, kept as presets.", Kind::Submenu(to)));
    pages.push(Page { title: super::board::KEYS, items: vec![] });
    pages.push(Page { title: "Key helper", items: vec![
        Item::new("deck.help.on", "Key helper", "Shows what the buttons do in the lower right corner when you start walking, driving, sailing or flying, then fades. R1 with Create (RB with View) brings it back.", Kind::Toggle),
        Item::new("deck.help.stay", "Stay for", "How long the key helper stays before it fades.", Kind::Number { min: 3.0, max: 30.0, step: 1.0, decimals: 0, suffix: " s" }),
        Item::new("deck.help.size", "Helper size", "How large the key helper is.", percent(70.0, 160.0, 5.0)),
        Item::new("deck.help.lift", "From the bottom edge", "How high the key helper stands, so that the game's messages and hints below it stay free.", Kind::Number { min: 34.0, max: 600.0, step: 20.0, decimals: 0, suffix: "" }),
        Item::new("deck.help.aside", "From the right edge", "How far from the right edge the key helper stands.", Kind::Number { min: 34.0, max: 1000.0, step: 20.0, decimals: 0, suffix: "" }),
        Item::new("deck.help.hotkey", "Helper key", "Brings the key helper back, or sends it away.", Kind::Choice(&super::helper::HOTKEYS)),
    ] });
    // Its own page, one step inside the weapons: last in the list, so no
    // other page's number moves.
    let aim = pages.len();
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "weapons.infinite_ammo")) {
        p.items.insert(0, Item::new("deck.loadout.on", "Keep my weapons", "What you carry is back on you after you restart the game or load a save, bought or from this menu, with its ammo. What you drop, sell or put away stays away, and missions are left alone.", Kind::Toggle));
        p.items.insert(0, Item::new("deck.heli.turn", "Quicker helicopters", "The Apache and the Ka-52 turn faster than the game lets helicopters of their size, on the spot and in a curve when they lean. Off: as the game has it.", Kind::Toggle));
        p.items.insert(0, Item::new("deck.craft.steer", "Nozzles steer", "The moving nozzles and front panels of the F-22 and Su-57 really turn them: tighter turns, most of all slow and with the afterburner lit. The F-22's nozzles only go up and down, the Su-57's every way. Off: they only look good.", Kind::Toggle));
        p.items.insert(0, Item::new("deck.craft.speed", "Speed of added aircraft", "How fast the F-22, Su-57, Apache and Ka-52 can go. Jets need full throttle and the landing gear in; helicopters need the nose down.", Kind::Choice(&super::gun::SPEEDS)));
        p.items.insert(0, Item::new("deck.rocket.button", "Helicopter rockets, button", "Fires the rockets of the Apache and the Ka-52 from a controller. Hold it for a salvo.", Kind::Choice(&super::gun::ROCKET_BUTTONS)));
        p.items.insert(0, Item::new("deck.rocket.key", "Helicopter rockets, key", "Fires the rockets of the Apache and the Ka-52. They go where the nose points: the wide cross. Hold it for a salvo.", Kind::Choice(&super::gun::ROCKET_KEYS)));
        p.items.insert(0, Item::new("deck.gun.button", "Helicopter gun, button", "Fires the gun of the Apache and the Ka-52 from a controller while you hold it.", Kind::Choice(&super::gun::GUN_BUTTONS)));
        p.items.insert(0, Item::new("deck.gun.key", "Helicopter gun, key", "Fires the gun of the Apache and the Ka-52 while you hold it. The gun turns to where you look. Its mark is red on somebody it hits, and faint when it cannot turn that far.", Kind::Choice(&super::gun::GUN_KEYS)));
        p.items.insert(0, Item::new("deck.missile.parked", "Lock onto parked planes", "Missiles lock onto planes and helicopters on the ground too, when none is flying in front of you.", Kind::Toggle));
        p.items.insert(0, Item::new("deck.missile.button", "Missile button", "Fires the missile from a controller while you fly. The left stick is not offered: its click is the landing gear.", Kind::Choice(&super::missile::BUTTONS)));
        p.items.insert(0, Item::new("deck.missile.key", "Missile key", "Fires the missile while you fly.", Kind::Choice(&super::missile::KEYS)));
        p.items.insert(0, Item::new("deck.missile.on", "Auto-lock missiles", "In aircraft that have weapons: look at a plane or helicopter until the frame turns red, then fire. The missile follows it.", Kind::Toggle));
        p.items.insert(0, Item::new("go.deck_aim", "Aim assist", "Follows people for you while you aim, on foot and from a vehicle.", Kind::Submenu(aim)));
        pages.push(Page { title: "Aim assist", items: vec![
            Item::new("deck.aim.on", "Aim assist", "Aim a weapon near someone and the crosshair goes to them and stays on them, however they run or drive. Your partner is never picked. Push the stick to switch to somebody else. In a vehicle it works with a weapon out, while you hold a shoulder button or shoot; the left trigger then keeps the one you have.", Kind::Toggle),
            Item::new("deck.aim.steady", "Hold recoil", "The view stays put while you shoot instead of climbing.", Kind::Toggle),
            Item::new("deck.aim.part", "Aim at", "Where on the body.", Kind::Choice(&["Chest", "Head"])),
            Item::new("deck.aim.who", "Targets", "Everyone puts whoever fights you and the police first.", Kind::Choice(&["Everyone", "Only threats and police"])),
            Item::new("deck.aim.pick", "Lock on to", "Which of the people within reach it takes: the one by the crosshair, the one closest to you, or the one farthest away. Pushing the stick still switches to whoever you steer at.", Kind::Choice(&["Closest to crosshair", "Closest to me", "Farthest away"])),
            Item::new("deck.aim.next", "After a kill", "Whether it goes on to the next one by itself while you keep aiming.", Kind::Choice(&["Go to the next one", "Wait until I aim again"])),
            Item::new("deck.aim.zone", "Reach", "How far from the crosshair someone may be to be picked. A circle shows it while you change it.", Kind::Number { min: 4.0, max: 40.0, step: 2.0, decimals: 0, suffix: "\u{b0}" }),
            Item::new("deck.aim.range", "Range", "How many metres away someone may be to be picked. Pilots are picked from five times as far. Lower keeps it to people close by.", Kind::Number { min: 10.0, max: 600.0, step: 10.0, decimals: 0, suffix: " m" }),
            Item::new("deck.aim.strength", "Strength", "How quickly the crosshair gets there. 100 is instant.", percent(10.0, 100.0, 5.0)),
Item::new("deck.aim.hits", "Shots always hit", "On the body: every shot counts while the crosshair is on them, however the weapon scatters. Always: every shot counts while somebody is locked on, even if it looks like a miss.", Kind::Choice(&["Off", "On the body", "Always"])),
        ] });
    }
    // The pilot's glass: a page of its own beside the speedometer's.
    if let Some(at) = pages.iter().position(|p| p.items.iter().any(|i| i.id == "vehicle.speedo_style")) {
        use super::aircraft_hud::{STYLES, UNITS, VIEWS};
        let to = pages.len();
        for p in pages.iter_mut() {
            if let Some(i) = p.items.iter().position(|i| matches!(i.kind, Kind::Submenu(n) if n == at)) {
                p.items.insert(i + 1, Item::new("go.deck_flight", "Aircraft HUD", "Speed, height, heading and where you are really going, over the game while you fly.", Kind::Submenu(to)));
            }
        }
        pages.push(Page { title: "Flight display", items: vec![
            Item::new("deck.flight.on", "Aircraft HUD", "A pilot's display over the game while you fly a plane or helicopter. Never on foot or in a car. The missile, gun and rocket sights become part of it.", Kind::Toggle),
            Item::new("deck.flight.style", "HUD style", "VICE-35 is a modern jet's mint green helmet display. IHADSS is a gunship's green screen with a frame. The first choice gives planes the one and helicopters the other.", Kind::Choice(&STYLES)),
            Item::new("deck.flight.size", "HUD size", "Smaller also brings the scales on the left and right closer to the middle.", percent(70.0, 140.0, 5.0)),
            Item::new("deck.flight.view", "Show HUD in", "In which camera view it is there.", Kind::Choice(&VIEWS)),
            Item::new("deck.flight.units", "HUD units", "What speed, height and distance are written in.", Kind::Choice(&UNITS)),
        ] });
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "vehicle.speedo_style")) {
        p.items.retain(|i| i.id != "vehicle.speedo_style");
        let units = |min: f64, max: f64| Kind::Number { min, max, step: 1.0, decimals: 0, suffix: "" };
        p.items.extend([
            Item::new("deck.speed.size", "Map size", "Match it to the Minimap Size in the game's own settings: the line should run just outside the map.", percent(60.0, 160.0, 1.0)),
            Item::new("deck.speed.right", "Move right", "Nudges the line sideways until it sits on the map.", units(-30.0, 300.0)),
            Item::new("deck.speed.up", "Move up", "Nudges the line up or down until it sits on the map.", units(-30.0, 300.0)),
            Item::new("deck.speed.gap", "Distance from map", "Room between the map and the line for the signs the game puts on the map's edge, such as low fuel.", Kind::Number { min: 6.0, max: 40.0, step: 1.0, decimals: 0, suffix: "" }),
        ]);
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "menu.visual")) {
        p.items.retain(|i| !GONE.contains(&i.id));
        p.items.splice(0..0, [
            Item::new("deck.accent", "Accent colour", "The colour of switches, sliders and highlights.", Kind::Choice(&tokens::ACCENT_NAMES)),
            Item::new("deck.opacity", "Window opacity", "Lower lets the game show through the menu.", percent(50.0, 100.0, 5.0)),
            Item::new("deck.reset", "Reset window", "Puts the menu back to its first size and place. Drag its top to move it, any edge or corner to resize it.", Kind::Action),
        ]);
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "display.details")) {
        let mut rows = vec![
            Item::new("deck.hud.on", "Resource overlay", "Live PC usage over the game. With this menu open you can drag it anywhere.", Kind::Toggle),
            Item::new("deck.hud.clear", "Overlay look", "Classic has its dark panel and colours. Clear is plain white text straight on the game.", Kind::Choice(&["Classic", "Clear"])),
            Item::new("deck.hud.strip", "Overlay layout", "A panel with graphs, or one slim strip.", Kind::Choice(&["Panel", "Strip"])),
            Item::new("deck.hud.place", "Overlay position", "A corner, or wherever you drag it.", Kind::Choice(&["Top left", "Top right", "Bottom left", "Bottom right", "Custom"])),
            Item::new("deck.hud.size", "Overlay size", "How large the overlay is.", percent(70.0, 200.0, 5.0)),
            Item::new("deck.hud.opacity", "Overlay background", "How solid the panel of the classic look is.", percent(0.0, 100.0, 5.0)),
            Item::new("deck.hud.graphs", "Live graphs", "The last half minute, drawn behind the panel's numbers.", Kind::Toggle),
        ];
        rows.extend(METRIC_ROWS.iter().map(|&(id, label, help)| Item::new(id, label, help, Kind::Toggle)));
        p.title = "Resource overlay";
        p.items.splice(0..0, rows);
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "player.bodyfat")) {
        p.items.splice(0..0, [
            Item::new("deck.body.preset", "Natural presets", "Balanced one-click body shapes — pick a preset, then fine-tune with the helpers below or the part pages. Hold left or right click outside the menu (or use the right stick) to rotate the camera.", Kind::Choice(&super::body::PRESET_NAMES)),
            Item::new("deck.player_lod", "Extend player LOD", "Experimental. Request a longer detail distance for your character only. Close-up texture resolution may stay the same. Switch off to restore the original distance.", Kind::Toggle),
            Item::new("deck.body.bust", "Bust size", "Adjust size while keeping your Fullness setting. The Chest page has individual controls.", percent(-50.0, 160.0, 5.0)),
            Item::new("deck.body.fullness", "Fullness", "Change the contour without changing size. Start at zero. Move left for a gentler slope or right for more roundness.", percent(-30.0, 30.0, 2.0)),
            Item::new("deck.body.motion", "Soft motion", "Adds a small spring response to vertical chest movement on an enhanced bust. Set to zero to use only the game animation.", percent(0.0, 100.0, 5.0)),
            Item::new("deck.body.glutes", "Hips and thighs", "Adjust the hips, seat and upper thighs together for a gradual transition.", percent(-40.0, 160.0, 5.0)),
            Item::new("deck.body.waist", "Waist taper", "Positive slims love handles and belly with subtle core tone for a natural hourglass waist. Fine-tune under Belly & Waist.", percent(-40.0, 100.0, 5.0)),
        ]);
    }
    for p in pages.iter_mut() {
        if p.items.iter().any(|i| i.id == "menu.scale") {
            p.title = "Menu look";
        }
        for i in &mut p.items {
            match i.id {
                "go.bodyshape" => i.help = "Body presets, contour and motion controls, and per-part sliders. Hold left or right click outside the menu (or use the right stick) to move the camera while editing.",
                "go.display" => (i.label, i.help) = ("Resource overlay", "Processor, graphics, memory, frame rate and more over the game, and the trainer's own readouts."),
                "go.menu" => (i.label, i.help) = ("Menu look", "Colour, size, see-through, language, and what the game does while the menu is open."),
                "menu.favourites" => i.help = "Every option you starred, in one page.",
                "menu.favourites_clear" => i.help = "Takes the star off every option, so each page is back in its own order.",
                "settings.about" => i.help = "Your in-game trainer.",
                "settings.logs" => i.help = "Writes what happens to ViceDeck.log in its own folder, to find out what went wrong.",
                _ => {}
            }
        }
    }
    // The licence asks for this credit where people can see it.
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "settings.about")) {
        p.items.push(Item::new("deck.credit", "Based on CptnTrainer by CptnMath", CREDIT, Kind::Action));
    }
    if let Some(p) = pages.iter_mut().find(|p| p.items.iter().any(|i| i.id == "go.menu")) {
        p.items.insert(0, Item::new("deck.remember", "Remember my options", "Options you change come back the next time you play. One-time actions, money, wanted level and chaos toys never do, and an option the game crashed right after stays off.", Kind::Toggle));
        let after = p.items.iter().position(|i| i.id == "menu.pad_input").map_or(1, |i| i + 1);
        p.items.insert(after, Item::new("deck.pad_icons", "Controller buttons", "Whose button symbols are shown. Automatic looks at the controller in your hands, even behind a virtual Xbox pad; pick one if it guesses wrong.", Kind::Choice(&["Automatic", "Xbox", "PlayStation"])));
    }
}

pub fn value(id: &str) -> Option<Value> {
    // What the game has, not what was last asked for.
    match id {
        "gm.crim_status" => return Some(Value::Index(crate::game::status())),
        "gm.relationship" => return Some(Value::Number(crate::game::love().unwrap_or(0.0))),
        _ => {}
    }
    id.strip_prefix("deck.")?;
    if id.starts_with("deck.body.") {
        return Some(super::body::value(id));
    }
    let p = store::get();
    let (h, a) = (&p.hud, &p.aim);
    Some(match id {
        "deck.remember" => Value::Bool(p.remember),
        "deck.accent" => Value::Index(p.accent),
        "deck.pad_icons" => Value::Index(p.pad_icons),
        "deck.opacity" => Value::Number(p.opacity),
        "deck.aim.on" => Value::Bool(a.on),
        "deck.missile.on" => Value::Bool(store::get().missiles),
        "deck.missile.key" => Value::Index(store::get().missile_key),
        "deck.missile.parked" => Value::Bool(store::get().missile_parked),
        "deck.missile.button" => Value::Index(store::get().missile_button),
        "deck.gun.key" => Value::Index(store::get().gun_key),
        "deck.gun.button" => Value::Index(store::get().gun_button),
        "deck.rocket.key" => Value::Index(store::get().rocket_key),
        "deck.rocket.button" => Value::Index(store::get().rocket_button),
        "deck.heli.turn" => Value::Bool(store::get().heli_turn),
        "deck.craft.speed" => Value::Index(store::get().craft_speed),
        "deck.craft.steer" => Value::Bool(store::get().craft_steer),
        "deck.flight.on" => Value::Bool(p.flight.on),
        "deck.flight.style" => Value::Index(p.flight.style),
        "deck.flight.size" => Value::Number(p.flight.size),
        "deck.flight.view" => Value::Index(p.flight.view),
        "deck.flight.units" => Value::Index(p.flight.units),
        "deck.aim.hits" => Value::Index(a.hits),
        "deck.aim.part" => Value::Index(a.part),
        "deck.aim.who" => Value::Index(a.who),
        "deck.aim.zone" => Value::Number(a.zone),
        "deck.aim.range" => Value::Number(a.range),
        "deck.aim.strength" => Value::Number(a.strength),
        "deck.aim.steady" => Value::Bool(a.steady),
        "deck.aim.next" => Value::Index(a.next),
        "deck.aim.pick" => Value::Index(a.pick),
        "deck.speed.size" => Value::Number(store::get().speed.size),
        "deck.speed.right" => Value::Number(store::get().speed.right),
        "deck.speed.up" => Value::Number(store::get().speed.up),
        "deck.speed.gap" => Value::Number(store::get().speed.gap),
        "deck.drive.speed" => Value::Number(p.drive.speed),
        "deck.drive.style" => Value::Index(p.drive.style),
        "deck.drive.key" => Value::Index(p.drive.key),
        "deck.drive.brake" => Value::Bool(p.drive.brake),
        "deck.player_lod" => Value::Bool(p.player_lod),
        "deck.radio_off" => Value::Bool(p.radio_off),
        "deck.plug" => Value::Bool(p.plug),
        #[cfg(windows)]
        "deck.aircraft" => Value::Bool(crate::game::aircraft_game::on()),
        "deck.loadout.on" => Value::Bool(p.keep_weapons),
        "deck.shop.prices" => Value::Index(p.prices),
        id if id.starts_with("deck.people.count") => Value::Number(p.people as f64),
        "deck.story.keep_status" => Value::Bool(p.story.keep_status),
        "deck.story.keep_love" => Value::Bool(p.story.keep_love),
        "deck.garage.key" => Value::Index(p.car_key),
        "deck.help.on" => Value::Bool(p.help.on),
        "deck.help.stay" => Value::Number(p.help.stay),
        "deck.help.size" => Value::Number(p.help.size),
        "deck.help.hotkey" => Value::Index(p.help.hotkey),
        "deck.help.aside" => Value::Number(p.help.aside),
        "deck.help.lift" => Value::Number(p.help.lift),
        "deck.hud.on" => Value::Bool(h.on),
        "deck.hud.clear" => Value::Index(usize::from(h.clear)),
        "deck.hud.strip" => Value::Index(usize::from(h.strip)),
        "deck.hud.place" => Value::Index(h.place),
        "deck.hud.size" => Value::Number(h.size),
        "deck.hud.opacity" => Value::Number(h.opacity),
        "deck.hud.graphs" => Value::Bool(h.graphs),
        _ => match METRIC_ROWS.iter().position(|m| m.0 == id) {
            Some(i) => Value::Bool(h.shown[i]),
            None => Value::None,
        },
    })
}

pub fn available(id: &str) -> Option<Result<(), String>> {
    let hud = id.strip_prefix("deck.")?;
    // The overlay's settings wait for the overlay: no switch without effect.
    if hud.starts_with("aim.") && let Some(why) = super::aim::trouble() {
        return Some(Err(format!("Aim assist does not fit this version of the game: {why}.")));
    }
    if hud.starts_with("aim.") && id != "deck.aim.on" && !store::get().aim.on {
        return Some(Err("Turn on Aim assist first.".into()));
    }
    if hud.starts_with("flight.") && id != "deck.flight.on" && !store::get().flight.on {
        return Some(Err("Turn on Aircraft HUD first.".into()));
    }
    if hud.starts_with("help.") && id != "deck.help.on" && !store::get().help.on {
        return Some(Err("Turn on Key helper first.".into()));
    }
    Some(if hud.starts_with("hud.") && id != "deck.hud.on" && !store::get().hud.on {
        Err("Turn on Resource overlay first.".into())
    } else {
        Ok(())
    })
}

pub const STATUSES: [&str; 5] = ["Another", "Psycho (worst)", "Violent", "Hardened (as you start)", "Professional (best)"];

/// What a pick means: the status goes round among the four that can be set.
pub fn meant(id: &str, value: Value) -> Value {
    match (id, value) {
        ("gm.crim_status", Value::Index(0)) => Value::Index(if crate::game::status() == 1 { 4 } else { 1 }),
        ("deck.body.preset", Value::Index(i)) => Value::Index(super::body::meant_preset(i)),
        (_, value) => value,
    }
}

/// `backend` is only read, for what is switched on when remembering starts.
pub fn set(id: &str, value: Value, backend: &dyn crate::model::Backend) -> Option<Answer> {
    if id == "settings.about" {
        return Some(Ok(Some(format!("ViceDeck {VERSION}"))));
    }
    if id == "deck.credit" {
        return Some(Ok(Some(CREDIT.into())));
    }
    // Kept for "keep", and then set by the trainer as ever.
    match (id, value) {
        ("gm.crim_status", Value::Index(i)) => {
            store::change(|p| p.story.status = i.min(4));
            crate::game::status_picked(i.min(4));
            return Some(Ok(Some(format!("{}: set as soon as you stop here.", STATUSES[i.min(4)]))));
        }
        ("gm.relationship", Value::Number(v)) => store::change(|p| p.story.love = v.clamp(0.0, 100.0)),
        _ => {}
    }
    id.strip_prefix("deck.")?;
    if id.starts_with("deck.body.") {
        return Some(super::body::set(id, value));
    }
    if let Some(car) = id.strip_prefix("deck.car.") {
        return Some(match car {
            "call" => {
                crate::game::call_car();
                Ok("Calling your car.".into())
            }
            "take" => {
                crate::game::take_car();
                Ok("Looking at the car you are in.".into())
            }
            "drop" => super::garage::sell_chosen(),
            _ => match (car.strip_prefix("get."), car.strip_prefix("slot.").and_then(|i| i.parse().ok())) {
                (Some(model), _) => super::garage::pick(model),
                (_, Some(i)) => super::garage::choose(i),
                _ => Err("Unknown setting.".into()),
            },
        }.map(Some));
    }
    match (id, value) {
        ("deck.missile.on", Value::Bool(on)) => store::change(|p| p.missiles = on),
        ("deck.missile.parked", Value::Bool(on)) => store::change(|p| p.missile_parked = on),
        ("deck.missile.button", Value::Index(i)) => store::change(|p| p.missile_button = i),
        ("deck.missile.key", Value::Index(i)) => store::change(|p| p.missile_key = i),
        ("deck.gun.key", Value::Index(i)) => store::change(|p| p.gun_key = i),
        ("deck.gun.button", Value::Index(i)) => store::change(|p| p.gun_button = i),
        ("deck.rocket.key", Value::Index(i)) => store::change(|p| p.rocket_key = i),
        ("deck.rocket.button", Value::Index(i)) => store::change(|p| p.rocket_button = i),
        ("deck.heli.turn", Value::Bool(on)) => store::change(|p| p.heli_turn = on),
        ("deck.craft.speed", Value::Index(i)) => store::change(|p| p.craft_speed = i),
        ("deck.craft.steer", Value::Bool(on)) => store::change(|p| p.craft_steer = on),
        ("deck.flight.on", Value::Bool(on)) => store::change(|p| p.flight.on = on),
        ("deck.flight.style", Value::Index(i)) => store::change(|p| p.flight.style = i),
        ("deck.flight.size", Value::Number(v)) => store::change(|p| p.flight.size = v),
        ("deck.flight.view", Value::Index(i)) => store::change(|p| p.flight.view = i),
        ("deck.flight.units", Value::Index(i)) => store::change(|p| p.flight.units = i),
        ("deck.aim.on", Value::Bool(on)) => store::change(|p| p.aim.on = on),
        ("deck.aim.hits", Value::Index(i)) => store::change(|p| p.aim.hits = i),
        ("deck.aim.part", Value::Index(i)) => store::change(|p| p.aim.part = i),
        ("deck.aim.who", Value::Index(i)) => store::change(|p| p.aim.who = i),
        ("deck.aim.zone", Value::Number(v)) => {
            store::change(|p| p.aim.zone = v);
            hud::show_reach();
        }
        ("deck.aim.range", Value::Number(v)) => store::change(|p| p.aim.range = v),
        ("deck.aim.strength", Value::Number(v)) => store::change(|p| p.aim.strength = v),
        ("deck.aim.steady", Value::Bool(on)) => store::change(|p| p.aim.steady = on),
        ("deck.aim.next", Value::Index(i)) => store::change(|p| p.aim.next = i),
        ("deck.aim.pick", Value::Index(i)) => store::change(|p| p.aim.pick = i),
        ("deck.remember", Value::Bool(on)) => {
            super::remember::set(on, &crate::tree::pages_with_mods(), backend);
            return Some(Ok(Some(
                if on { "Your options will come back next time." } else { "Options start fresh next time." }.into(),
            )));
        }
        ("deck.accent", Value::Index(i)) => store::change(|p| p.accent = i),
        ("deck.pad_icons", Value::Index(i)) => store::change(|p| p.pad_icons = i),
        ("deck.opacity", Value::Number(v)) => store::change(|p| p.opacity = v),
        ("deck.reset", _) => {
            store::change(|p| p.window = None);
            super::ask_reset();
        }
        ("deck.speed.size", Value::Number(v)) => fit(|f| f.size = v),
        ("deck.speed.right", Value::Number(v)) => fit(|f| f.right = v),
        ("deck.speed.up", Value::Number(v)) => fit(|f| f.up = v),
        ("deck.speed.gap", Value::Number(v)) => fit(|f| f.gap = v),
        ("deck.drive.speed", Value::Number(v)) => store::change(|p| p.drive.speed = v),
        ("deck.drive.style", Value::Index(i)) => store::change(|p| p.drive.style = i),
        ("deck.drive.key", Value::Index(i)) => store::change(|p| p.drive.key = i),
        ("deck.drive.brake", Value::Bool(on)) => store::change(|p| p.drive.brake = on),
        ("deck.player_lod", Value::Bool(on)) => store::change(|p| p.player_lod = on),
        ("deck.radio_off", Value::Bool(on)) => store::change(|p| p.radio_off = on),
        ("deck.plug", Value::Bool(on)) => store::change(|p| p.plug = on),
        #[cfg(windows)]
        ("deck.aircraft", Value::Bool(on)) => crate::game::aircraft_game::switch(on),
        // Off forgets: what was carried then says nothing about later.
        ("deck.loadout.on", Value::Bool(on)) => store::change(|p| (p.keep_weapons, p.weapons) = (on, Default::default())),
        ("deck.shop.prices", Value::Index(i)) => store::change(|p| p.prices = i.min(super::shop::LEVELS.len() - 1)),
        (id, Value::Number(v)) if id.starts_with("deck.people.count") => store::change(|p| p.people = v.clamp(1.0, PEOPLE) as usize),
        (id, _) if id.starts_with("deck.people.clear") => return Some(crate::game::clear_people().map(Some)),
        (id, _) if id.starts_with("deck.people.here") => {
            let (here, coming) = crate::game::spawned();
            return Some(Ok(Some(format!("{here} alive, {coming} on the way."))));
        }
        ("deck.story.keep_status", Value::Bool(on)) => {
            // The one that was picked, else the one there is.
            let picked = Some(store::get().story.status).filter(|s| *s > 0).unwrap_or_else(crate::game::status);
            if on && picked == 0 {
                return Some(Err("The game has not said your status yet. Pick one above.".into()));
            }
            store::change(|p| (p.story.keep_status, p.story.status) = (on, if on { picked } else { p.story.status }));
            if on {
                return Some(Ok(Some(format!("Kept at {}.", STATUSES[picked.min(4)]))));
            }
        }
        ("deck.story.keep_love", Value::Bool(on)) => store::change(|p| {
            p.story.keep_love = on;
            // What is there now, unless something was set.
            if let Some(v) = crate::game::love().filter(|_| on) {
                p.story.love = v.min(100.0);
            }
        }),
        ("deck.garage.key", Value::Index(i)) => store::change(|p| p.car_key = i),
        ("deck.help.on", Value::Bool(on)) => {
            store::change(|p| p.help.on = on);
            if on {
                super::helper::show();
            }
        }
        ("deck.help.stay", Value::Number(v)) => store::change(|p| p.help.stay = v),
        ("deck.help.size", Value::Number(v)) => {
            store::change(|p| p.help.size = v);
            super::helper::show();
        }
        ("deck.help.lift", Value::Number(v)) => {
            store::change(|p| p.help.lift = v);
            super::helper::show();
        }
        ("deck.help.aside", Value::Number(v)) => {
            store::change(|p| p.help.aside = v);
            super::helper::show();
        }
        ("deck.help.hotkey", Value::Index(i)) => store::change(|p| p.help.hotkey = i),
        ("deck.hud.on", Value::Bool(on)) => store::change(|p| p.hud.on = on),
        ("deck.hud.clear", Value::Index(i)) => store::change(|p| p.hud.clear = i == 1),
        ("deck.hud.strip", Value::Index(i)) => store::change(|p| p.hud.strip = i == 1),
        ("deck.hud.place", Value::Index(i)) => {
            // Custom starts from where the overlay is, not from a corner.
            let at = hud::place_now();
            store::change(|p| {
                if i == 4 {
                    p.hud.at = at;
                }
                p.hud.place = i;
            });
        }
        ("deck.hud.size", Value::Number(v)) => store::change(|p| p.hud.size = v),
        ("deck.hud.opacity", Value::Number(v)) => store::change(|p| p.hud.opacity = v),
        ("deck.hud.graphs", Value::Bool(on)) => store::change(|p| p.hud.graphs = on),
        (id, Value::Bool(on)) => match METRIC_ROWS.iter().position(|m| m.0 == id) {
            Some(i) => store::change(|p| p.hud.shown[i] = on),
            None => return Some(Err("Unknown setting.".into())),
        },
        _ => return Some(Err("Unknown setting.".into())),
    }
    Some(Ok(None))
}

#[test]
fn a_paint_is_told_from_a_name() {
    assert_eq!(painted("Su-57 Felon (Night)"), ("Su-57 Felon", Some("Night")));
    assert_eq!(painted("AH-64 Apache (City grey)"), ("AH-64 Apache", Some("City grey")));
    for plain in ["F-22A Raptor", "Odd (one", "(Night)", "Empty ()"] {
        assert_eq!(painted(plain), (plain, None));
    }
}
