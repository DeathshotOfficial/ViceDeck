// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! "Remember my options": every safe option changed in the menu comes back at
//! the next start. It rides the trainer's own pins, so its crash guard still
//! leaves out a row the game closed right after.

use super::store;
use crate::model::{Backend, Item, Kind, Page, Value};
use crate::pins;

/// Whether the switch may keep `item`: a lasting setting, never an act, a
/// one-moment state, something tied to one car, or money.
pub fn eligible(item: &Item) -> bool {
    let id = item.id;
    let groups = [
        "deck.", "vshop.", "time.", "camera.", "sbx.", "gm.", "teleport.", "people.guards", "people.toggle",
        "people.save_bodyswap", "player.body", "player.lock_", "vehicle.speedo", "preset.",
    ];
    let moments = [
        "player.wanted", "player.cash", "player.bank", "player.wip_panic", "people.riot", "vehicle.autopilot",
        "vehicle.burnout", "vehicle.dirt", "vehicle.lock_doors", "world.pause", "world.slow_motion",
        "world.clear_area_loop", "world.gravity", "world.sea_level", "world.moon_gravity",
    ];
    matches!(item.kind, Kind::Toggle | Kind::Number { .. } | Kind::Choice(_))
        && !pins::denied(id)
        && !pins::restore_denied(id)
        && !pins::locked(id)
        && !groups.iter().any(|g| id.starts_with(g))
        && !moments.contains(&id)
}

fn keep(ids: Vec<(&'static str, Value)>) {
    let mut added = Vec::new();
    for (id, value) in ids {
        if !pins::is_pinned(id) {
            pins::pin(id, value);
            added.push(id.to_owned());
        }
    }
    if !added.is_empty() {
        store::change(|p| p.auto.extend(added));
    }
}

/// The menu applied `value` to `item`. (A row already kept is followed by
/// the pins themselves.)
pub fn applied(item: &Item, value: Value) {
    if value != Value::None && eligible(item) && store::get().remember {
        keep(vec![(item.id, value)]);
    }
}

/// The switch itself. On: what is switched on right now is kept too. Off:
/// what the switch kept is forgotten; rows pinned by hand stay.
pub fn set(on: bool, pages: &[Page], backend: &dyn Backend) {
    store::change(|p| p.remember = on);
    if on {
        let live = pages
            .iter()
            .flat_map(|p| &p.items)
            .filter(|i| eligible(i) && backend.available(i.id).is_ok())
            .filter_map(|i| match backend.value(i.id) {
                v @ Value::Bool(true) => Some((i.id, v)),
                v @ Value::Index(n) if n > 0 => Some((i.id, v)),
                _ => None,
            })
            .collect();
        keep(live);
    } else {
        for id in store::get().auto {
            pins::unpin(&id);
        }
        store::change(|p| p.auto.clear());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lasting_settings_are_kept() {
        let pages = crate::tree::pages();
        let find = |id: &str| pages.iter().flat_map(|p| &p.items).find(|i| i.id == id).cloned();
        for id in ["player.god", "weapons.infinite_ammo", "weapons.dmg_mult", "vehicle.god", "display.esp"] {
            assert!(eligible(&find(id).unwrap_or_else(|| panic!("{id} is gone"))), "{id}");
        }
        for id in ["player.cash", "player.bank", "player.wanted", "sbx.tornado", "world.pause", "gm.noclip", "camera.freecam"] {
            assert!(!eligible(&find(id).unwrap_or_else(|| panic!("{id} is gone"))), "{id}");
        }
        assert!(pages.iter().flat_map(|p| &p.items).filter(|i| i.kind == Kind::Action).all(|i| !eligible(i)));
    }
}
