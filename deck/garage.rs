// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The player's own cars, as ViceDeck keeps them: which models, and which of
//! them comes when called. Nothing of it goes into the game's save.

use super::{shop, store};
use crate::vehicles::{VEHICLES, Vehicle};

pub const SLOTS: usize = 12;
/// The kinds a driver can bring by road. Trains and trailers, the roster's
/// last kind, do not drive.
pub const KINDS: [&str; 3] = ["Cars", "Motorcycles & bicycles", "Trucks, vans & utility"];

/// The model whose picture belongs to one of the garage's rows.
pub fn pictured(id: &str) -> Option<String> {
    let row = id.strip_prefix("deck.car.")?;
    if let Some(model) = row.strip_prefix("get.") {
        return Some(model.to_owned());
    }
    if let Some(i) = row.strip_prefix("slot.") {
        return store::get().cars.get(i.parse::<usize>().ok()?).cloned();
    }
    matches!(row, "call" | "drop").then(chosen)?
}

/// Whether a car is offered in the lists: only with a picture, as nobody
/// knows them by name.
pub fn offered(v: &Vehicle) -> bool {
    crate::previews::has(&format!("spawn.model.{}", v.model))
}

pub fn find(model: &str) -> Option<&'static Vehicle> {
    VEHICLES.iter().find(|v| v.model == model)
}

fn name(model: &str) -> &str {
    find(model).map_or(model, |v| v.name)
}

/// How far the car that was called has come.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    Idle,
    Asked,
    /// The car and its driver are being made.
    Ready,
    /// Metres to go.
    Driving(f32),
    Here,
    Failed(String),
}

static PROGRESS: std::sync::Mutex<Progress> = std::sync::Mutex::new(Progress::Idle);

pub fn say(p: Progress) {
    *PROGRESS.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

pub fn progress() -> Progress {
    PROGRESS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The one that comes when called.
pub fn chosen() -> Option<String> {
    let p = store::get();
    p.cars.get(p.car).cloned()
}

/// The mark behind a slot's name in the menu.
pub fn suffix(id: &str) -> Option<String> {
    if let Some(model) = id.strip_prefix("deck.car.get.") {
        crate::game::want_balance();
        let price = shop::price(model);
        return if owned(model) { Some(": yours".into()) } else { (price > 0).then(|| format!(": {}", shop::money(price))) };
    }
    if id == "deck.car.drop" {
        crate::game::want_room();
        return chosen().map(|m| match shop::worth(&m) {
            0 => ": for nothing".into(),
            w => format!(": {}", shop::money(w)),
        });
    }
    let i: usize = id.strip_prefix("deck.car.slot.")?.parse().ok()?;
    let p = store::get();
    Some(match p.cars.get(i) {
        Some(m) if i == p.car => format!(": {} (comes when called)", name(m)),
        Some(m) => format!(": {}", name(m)),
        None => ": empty".into(),
    })
}

pub fn owned(model: &str) -> bool {
    store::get().cars.iter().any(|m| m == model)
}

/// Whether the same was asked for a moment ago, so that this press means it.
fn again(what: String) -> bool {
    static ASKED: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.take().is_some_and(|(w, at)| w == what && at.elapsed().as_secs() < 10) {
        return true;
    }
    *asked = Some((what, std::time::Instant::now()));
    false
}

/// One of the menu's cars is picked: what costs money asks once more first.
pub fn pick(model: &str) -> Result<String, String> {
    let price = shop::price(model);
    if price == 0 || owned(model) {
        return add(model);
    }
    if let Some(have) = shop::balance().filter(|b| *b <= price) {
        return Err(shop::short(have, price));
    }
    if again(format!("buy {model}")) {
        return shop::buy(model, false);
    }
    let have = shop::balance().map_or(String::new(), |b| format!(" You have {}.", shop::money(b)));
    Ok(format!("{} from your bank.{have} Press again to buy it.", shop::money(price)))
}

/// Puts a model in and chooses it; one that is there already is only chosen.
pub fn add(model: &str) -> Result<String, String> {
    let mut said = Err(format!("Your garage is full ({SLOTS}). Sell one first."));
    store::change(|p| {
        if let Some(i) = p.cars.iter().position(|m| m == model) {
            p.car = i;
            said = Ok(format!("{} is already yours, and it comes when called.", name(model)));
        } else if p.cars.len() < SLOTS {
            p.cars.push(model.to_owned());
            p.car = p.cars.len() - 1;
            said = Ok(format!("{} is in your garage.", name(model)));
        }
    });
    said
}

pub fn choose(i: usize) -> Result<String, String> {
    let model = store::get().cars.get(i).cloned().ok_or("This place is empty.")?;
    store::change(|p| p.car = i);
    Ok(format!("{} comes when you call.", name(&model)))
}

/// The menu sells the one that comes when called, on the second press.
pub fn sell_chosen() -> Result<String, String> {
    let model = chosen().ok_or("Your garage is empty.")?;
    let (worth, name) = (shop::worth(&model), name(&model));
    if let Some(room) = shop::room().filter(|r| *r < worth) {
        return Err(format!("{} With \"Car prices\" on Free you can remove it for nothing.", shop::full(room, worth)));
    }
    if again(format!("sell {model}")) {
        return shop::sell(&model);
    }
    Ok(match worth {
        0 => format!("Press again to remove {name}. Cars are free now, so you get nothing for it."),
        _ => format!("Press again to sell {name} for {}.", shop::money(worth)),
    })
}

pub fn remove_model(model: &str) -> Result<String, String> {
    store::change(|p| {
        let Some(i) = p.cars.iter().position(|m| m == model) else { return };
        p.cars.remove(i);
        // The chosen one stays chosen when another one goes.
        if p.car > i || p.car >= p.cars.len() {
            p.car = p.car.saturating_sub(1);
        }
    });
    Ok(format!("{} is no longer in your garage.", name(model)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_cars_and_every_car_a_name() {
        for k in KINDS {
            assert!(VEHICLES.iter().filter(|v| v.kind == k && offered(v)).count() > 20, "{k}");
        }
        assert!(crate::previews::has("deck.car.get.primo"));
        assert!(!crate::previews::has("deck.car.get.nothing_like_it") && !crate::previews::has("deck.car.take"));
        let v = VEHICLES[0];
        assert_eq!(name(v.model), v.name);
        assert_eq!(name("nothing_like_it"), "nothing_like_it");
        assert!(suffix("deck.car.call").is_none());
    }
}
