// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What the pilot's glass shows, read from the game. Once a frame on a script
//! thread how the aircraft moves, by the title's own answers; how it lies and
//! where the camera is, at the moment it is drawn. Nothing is written.

use super::*;
use crate::deck::aircraft_hud::{Eye, Feel, Flight};
use crate::deck::keys::Mode;
use crate::deck::missile::{self, V};
use crate::deck::store;
use std::time::Instant;

/// Whether the engine runs, as the missiles ask it.
const ENGINE_RUNNING: u64 = 0xD336_13CF_E552_CF8A;
/// How far down the ground is looked for, metres.
const DEEP: f32 = 1500.0;
/// A vehicle's parts, and which of them its landing gear is; in there which
/// vehicle it belongs to and how far its legs are down. (Seen in the player's
/// flights: 1 on the ground, 0 folded.)
const PARTS: [usize; 3] = [0x0ABB_DFE4, 0x0ABB_DFF0, 0x0ABB_E000];
const GEAR: usize = 0x1A;
const OWNER: usize = 0x08;
const LEGS: usize = 0x3C;

/// The aircraft flown now.
#[derive(Clone, Copy)]
struct Seen {
    craft: usize,
    /// The hash of its model.
    kind: u32,
    name: &'static str,
    heli: Option<bool>,
    armed: bool,
    guns: bool,
    runs: bool,
    clock: u32,
    v: V,
    feel: Feel,
    /// The ground's height under it, and when it was last found.
    ground: Option<(f32, u64)>,
    /// How high its middle is when it stands.
    stands: f32,
    gear: Option<f32>,
    first_person: bool,
    at: Instant,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn seen() -> Option<Seen> {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn keep(s: Option<Seen>) {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

fn kind(craft: usize) -> Option<u32> {
    mem::read_u64(craft + 0x20).filter(|m| mem::plausible_ptr(*m as usize)).and_then(|m| mem::read_u32(m as usize + 0x68))
}

/// Its name in capitals, as the glass writes: ours, or the menu's.
fn name(kind: u32) -> &'static str {
    static NAMES: Mutex<Vec<(u32, &'static str)>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.iter().find(|n| n.0 == kind) {
        return n.1;
    }
    let ours = super::super::aircraft_game::offered().into_iter().find(|o| joaat(&o.name) == kind).map(|o| o.title.to_string());
    let theirs = || crate::vehicles::VEHICLES.iter().find(|v| joaat(v.model) == kind).map(|v| v.name.to_owned());
    let name = short(&ours.or_else(theirs).unwrap_or_default());
    let name: &'static str = Box::leak(name.into_boxed_str());
    names.push((kind, name));
    name
}

/// No more than fits, without its paint, and only letters the glass has.
fn short(name: &str) -> String {
    let name: String = name.split('(').next().unwrap_or("").to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric() || " -./".contains(*c)).collect();
    let mut out = String::new();
    for word in name.split_whitespace() {
        if out.len() + word.len() > 24 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// How far its wheels are down, of a vehicle that has that part.
pub(super) fn gear(base: usize, craft: usize) -> Option<f32> {
    if !super::super::aircraft_game::gear::enabled(base) {
        return None;
    }
    let ptr = |at: usize| mem::read_u64(at).map(|v| v as usize).filter(|p| mem::plausible_ptr(*p));
    let number = mem::read_u32(craft + 0x9C)?;
    if number & 0x3E_0000 != 0x4_0000 {
        return None;
    }
    let parts = mem::read_u32(base + PARTS[0])? as usize;
    let part = deck_mode::part((number & 0x1_FFFF) as usize, parts, ptr(base + PARTS[1])?, ptr(base + PARTS[2])?, GEAR)?;
    if mem::read_u64(part + OWNER)? as usize & !15 != craft {
        return None;
    }
    Some(f32::from_bits(mem::read_u32(part + LEGS)?)).filter(|l| (-0.01..=1.01).contains(l)).map(|l| l.clamp(0.0, 1.0))
}

/// The aircraft the player flies and the camera, for a picture `wide` units
/// wide. None on foot, in a car, as a passenger, and while the game stands.
pub fn flight(wide: f32) -> Option<(Flight, Eye)> {
    let base = deck_aim::base()?;
    let s = seen().filter(|s| s.at.elapsed().as_secs_f32() < 0.4)?;
    let (at, axes) = (deck_aim::place(s.craft)?, deck_missile::axes(s.craft)?);
    let (view, height) = (deck_aim::view_at(base)?, deck_aim::view_height()?);
    let eye = Eye { at: view.pos, axes: [view.right, view.ahead, view.up], height, wide };
    let flight = Flight {
        heli: s.heli == Some(true),
        name: s.name.to_owned(),
        at,
        axes,
        v: s.v,
        g: s.feel.g,
        most: s.feel.most,
        ground: s.ground.map(|g| g.0 + s.stands),
        throttle: super::super::aircraft_game::nozzle::throttle(s.craft),
        gear: s.gear,
        missiles: s.armed && s.runs && store::get().missiles,
        guns: s.guns && s.runs,
        first_person: s.first_person,
    };
    Some((flight, eye))
}

impl Game {
    /// # Safety
    /// On a script thread, once a frame.
    pub(super) unsafe fn flight_tick(&self, frame: u64) {
        let Some(base) = deck_aim::base() else { return };
        let craft = store::get().flight.on.then(deck_mode::doing).flatten().filter(|m| *m == Mode::Air)
            .and_then(|_| mem::read_u64(base + LOCAL_PED_RVA))
            .and_then(|me| deck_mode::vehicle_of(base, me as usize));
        let Some((craft, model)) = craft.and_then(|c| Some((c, kind(c)?))) else { return keep(None) };
        let clock = mem::read_u32(base + deck_aim::CLOCK_RVA).unwrap_or(0);
        let mut s = seen().filter(|s| s.craft == craft && s.kind == model).unwrap_or_else(|| Seen {
            craft,
            kind: model,
            name: name(model),
            heli: None,
            armed: deck_missile::armed(base, craft),
            guns: deck_missile::arms(craft).is_some(),
            runs: false,
            clock,
            v: [0.0; 3],
            feel: Feel::NEW,
            ground: None,
            stands: 0.0,
            gear: None,
            first_person: false,
            at: Instant::now(),
        });
        // The same frame of the game again: it stands still, and after a
        // moment the glass goes with the rest of what is on the picture.
        let dt = clock.wrapping_sub(std::mem::replace(&mut s.clock, clock)) as f32 / 1000.0;
        let new = dt > 0.0 || s.heli.is_none();
        if !new {
            return;
        }
        s.at = Instant::now();
        // What only a helicopter has.
        if s.heli.is_none() && let Some(bones) = deck_aim::skeleton_of(base, craft) {
            let heli = deck_aim::bone(bones, "rotor_main").is_some();
            s.heli = Some(heli);
            s.gear = gear(base, craft).or_else(|| super::super::aircraft_game::nozzle::wheels(craft));
            log(&format!("glass: in {}, a helicopter: {heli}, weapons: {}, wheels: {:?}", if s.name.is_empty() { "an aircraft" } else { s.name }, s.armed, s.gear));
        }
        // SAFETY: forwarded from this function's contract; every reference
        // below is one the title just gave.
        let own = unsafe { self.entity_guid(craft) };
        // SAFETY: as above.
        if let Some(v) = unsafe { self.ent_velocity(own) }.filter(|v| v.iter().all(|c| c.is_finite() && c.abs() < 1500.0)) {
            s.v = v;
        }
        if let Some(axes) = deck_missile::axes(craft) {
            s.feel.see(s.v, axes[2], dt);
        }
        if frame.is_multiple_of(15) {
            // SAFETY: as above; they only answer.
            unsafe {
                s.first_person = self.native(IS_FIRST_PERSON_CAMERA_ACTIVE, &[1, 0, 0]).is_ok_and(|r| r[0] & 0xFF != 0);
                s.runs = self.native(ENGINE_RUNNING, &own).map_or(true, |r| r[0] & 0xFF != 0);
            }
        }
        if frame.is_multiple_of(4) {
            s.gear = gear(base, craft).or_else(|| super::super::aircraft_game::nozzle::wheels(craft));
        }
        if frame.is_multiple_of(3) && let Some(at) = deck_aim::place(craft) {
            let me = mem::read_u64(base + LOCAL_PED_RVA).map_or(0, |p| p as usize);
            // SAFETY: as above; the player, who sits in it.
            let me = if me == 0 { [0; 2] } else { unsafe { self.entity_guid(me) } };
            // SAFETY: as above. Whoever sits right under its middle is not the
            // ground.
            let hit = unsafe { self.sbx_probe_past(at, [at[0], at[1], at[2] - DEEP], own) }.filter(|h| me[0] == 0 || h.1 != me);
            // Water does not stop the look: the sea lies at nought.
            match hit.map(|h| h.0[2].max(0.0)).filter(|z| z.is_finite() && *z <= at[2] + 1.0) {
                Some(z) => {
                    s.ground = Some((z, frame));
                    // Standing: this is how high its middle is over its wheels.
                    if missile::long(s.v) < 0.5 && at[2] - z < 6.0 {
                        s.stands = at[2] - z;
                    }
                }
                None => s.ground = s.ground.filter(|g| frame.saturating_sub(g.1) < 12),
            }
        }
        keep(Some(s));
    }
}

#[test]
fn names_fit_the_glass() {
    assert_eq!(short("Hauners P-996 LAZER"), "HAUNERS P-996 LAZER");
    assert_eq!(short("AH-64E Apache (City grey)"), "AH-64E APACHE");
    assert_eq!(short("Something with a very long name indeed"), "SOMETHING WITH A VERY");
    assert_eq!(short("F-22A Raptor"), "F-22A RAPTOR");
    assert_eq!(short(""), "");
}
