// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Natural body presets, balanced part helpers, and body-page detection for
//! camera orbiting while shaping the character.

use crate::model::Menu;

pub const PRESET_NAMES: [&str; 9] = [
    "Custom",
    "Natural Curvy",
    "Natural Busty",
    "Natural Ass & Hips",
    "Voluptuous",
    "Fit Hourglass",
    "Athletic / Muscular",
    "Full curves",
    "Default (0%)",
];

#[derive(Clone, Copy)]
enum PresetKind {
    Custom,
    Balanced { bust: f32, glutes: f32, waist: f32, extras: &'static [(&'static str, f32)] },
    Direct(&'static [(&'static str, f32)]),
    Reset,
}

const PRESETS: [PresetKind; PRESET_NAMES.len()] = [
    PresetKind::Custom,
    PresetKind::Balanced {
        bust: 85.0,
        glutes: 85.0,
        waist: 45.0,
        extras: &[("calf_fat", 8.0), ("calf_muscle", 10.0)],
    },
    PresetKind::Balanced {
        bust: 100.0,
        glutes: 40.0,
        waist: 40.0,
        extras: &[],
    },
    PresetKind::Balanced {
        bust: 30.0,
        glutes: 105.0,
        waist: 55.0,
        extras: &[("calf_fat", 10.0), ("calf_muscle", 12.0)],
    },
    PresetKind::Balanced {
        bust: 110.0,
        glutes: 115.0,
        waist: 30.0,
        extras: &[("calf_fat", 15.0), ("calf_muscle", 15.0)],
    },
    PresetKind::Balanced {
        bust: 55.0,
        glutes: 65.0,
        waist: 70.0,
        extras: &[("shoulder_muscle", 12.0), ("back_muscle", 15.0), ("calf_muscle", 15.0)],
    },
    PresetKind::Direct(&[
        ("chest_fat", -15.0),
        ("chest_muscle", 60.0),
        ("belly_fat", -20.0),
        ("belly_muscle", 55.0),
        ("love_handles", -15.0),
        ("love_handles_muscle", 35.0),
        ("hip_muscle", 25.0),
        ("butt_muscle", 35.0),
        ("thigh_muscle", 55.0),
        ("calf_muscle", 40.0),
        ("shoulder_muscle", 65.0),
        ("upper_arm_muscle", 55.0),
        ("biceps", 60.0),
        ("triceps", 55.0),
        ("forearm_muscle", 45.0),
        ("back_muscle", 60.0),
        ("neck_muscle", 30.0),
    ]),
    PresetKind::Balanced {
        bust: 150.0,
        glutes: 160.0,
        waist: 25.0,
        extras: &[("calf_fat", 15.0), ("calf_muscle", 15.0)],
    },
    PresetKind::Reset,
];

/// Whether the user is currently on the Body shape page, any of its part
/// subpages, or viewing a body control in search results.
pub fn is_body_page(menu: &Menu) -> bool {
    if !menu.is_open() {
        return false;
    }
    if menu.deck_searching() {
        return menu
            .selected()
            .is_some_and(|i| i.id.starts_with("player.body") || i.id.starts_with("deck.body."));
    }
    menu.page()
        .items
        .iter()
        .any(|i| i.id == "player.bodyfat" || i.id.starts_with("player.bodyctl.") || i.id.starts_with("deck.body."))
}

// The upper range restores volume while keeping height and spacing near neutral.
// Fullness is a trim on the curve, independent of the size slider.
fn round_base(size: f32) -> f32 {
    if size >= 0.0 { size * (0.56 / 0.62) } else { size * (0.25 / 0.85) }
}

fn fullness(get: impl Fn(&str) -> f32) -> f64 {
    let size = get("breast_size");
    let baseline = round_base(size);
    f64::from((get("breast_round") - baseline).round().clamp(-30., 30.))
}

fn shaped_bust(percent: f64, trim: f64) -> Vec<(&'static str, f32)> {
    let mut values = bust_updates(percent);
    for (key, value) in &mut values {
        if *key == "breast_round" { *value += trim.clamp(-30., 30.) as f32; }
    }
    values
}

pub fn bust_updates(percent: f64) -> Vec<(&'static str, f32)> {
    let v = (percent as f32).clamp(-50.0, 160.0);
    if v >= 0.0 {
        vec![
            ("breast_size", v * 0.62),
            ("breast_round", v * 0.56),
            ("breast_height", v.min(120.) * 0.055),
            ("breast_spacing", -v.min(120.) * 0.045),
            ("cleavage", v.min(120.) * 0.16),
            ("chest_fat", v * 0.24),
        ]
    } else {
        vec![
            ("breast_size", v * 0.85),
            ("breast_round", v * 0.25),
            ("breast_height", -v * 0.10),
            ("breast_spacing", 0.0),
            ("cleavage", v * 0.25),
            ("chest_fat", v * 0.25),
        ]
    }
}

/// Natural hips, glutes, and thigh blend: scales projection together with hip
/// width, glute lift/softness, and upper thighs so curves stay connected.
pub fn glutes_updates(percent: f64) -> Vec<(&'static str, f32)> {
    let v = (percent as f32).clamp(-40.0, 160.0);
    if v >= 0.0 {
        // Beyond the previous slider end, grow projection faster than width
        // and taper the extra volume through the upper leg.
        let size = v * 0.39 + (v - 120.).max(0.) * 0.45;
        let v = v.min(120.) + (v - 120.).max(0.) * 0.45;
        vec![
            ("butt_size", size),
            ("butt_fat", v * 0.32),
            ("butt_muscle", v * 0.16),
            ("hip_width", v * 0.32),
            ("hip_fat", v * 0.31),
            ("hip_muscle", v * 0.10),
            ("thigh_fat", v * 0.34),
            ("thigh_muscle", v * 0.16),
        ]
    } else {
        vec![
            ("butt_size", v * 0.45),
            ("butt_fat", v * 0.60),
            ("butt_muscle", 0.0),
            ("hip_width", v * 0.30),
            ("hip_fat", v * 0.50),
            ("hip_muscle", 0.0),
            ("thigh_fat", v * 0.40),
            ("thigh_muscle", 0.0),
        ]
    }
}

/// Natural waist taper: positive narrows love handles and softens belly fat
/// while keeping subtle core tone; negative softens/rounds the midsection.
pub fn waist_updates(percent: f64) -> Vec<(&'static str, f32)> {
    let v = (percent as f32).clamp(-40.0, 100.0);
    if v >= 0.0 {
        vec![
            ("love_handles", -v * 0.35),
            ("belly_fat", -v * 0.25),
            ("belly_muscle", v * 0.20),
            ("belly_round", 0.0),
            ("back_fat", -v * 0.15),
        ]
    } else {
        vec![
            ("love_handles", -v * 0.50),
            ("belly_fat", -v * 0.40),
            ("belly_muscle", 0.0),
            ("belly_round", -v * 0.25),
            ("back_fat", -v * 0.20),
        ]
    }
}

pub fn preset_updates(index: usize) -> Option<(Vec<(&'static str, f32)>, bool)> {
    match *PRESETS.get(index)? {
        PresetKind::Custom => None,
        PresetKind::Reset => Some((Vec::new(), true)),
        PresetKind::Direct(pairs) => Some((pairs.to_vec(), true)),
        PresetKind::Balanced { bust, glutes, waist, extras } => {
            let mut out = bust_updates(f64::from(bust));
            out.extend(glutes_updates(f64::from(glutes)));
            out.extend(waist_updates(f64::from(waist)));
            out.extend_from_slice(extras);
            Some((out, true))
        }
    }
}

pub fn infer_bust<'a>(get: impl Fn(&str) -> f32) -> f64 {
    let size = get("breast_size");
    f64::from((size / if size >= 0.0 { 0.62 } else { 0.85 }).round()).clamp(-50.0, 160.0)
}

pub fn infer_glutes(get: impl Fn(&str) -> f32) -> f64 {
    let bs = get("butt_size");
    let bf = get("butt_fat");
    let v = if bs < 0.0 || bf < 0.0 { bf / 0.60 } else if bs <= 46.8 { bs / 0.39 } else { 120. + (bs - 46.8) / 0.84 };
    f64::from(v.round()).clamp(-40.0, 160.0)
}

pub fn infer_waist(get: impl Fn(&str) -> f32) -> f64 {
    let lh = get("love_handles");
    let v = if lh > 0.0 { -lh / 0.50 } else { -lh / 0.35 };
    f64::from(v.round()).clamp(-40.0, 100.0)
}

pub fn infer_preset(ctl: &[f32; 36], key_at: impl Fn(&str) -> Option<usize>) -> usize {
    if ctl.iter().all(|&v| v.abs() < 0.01) {
        return PRESET_NAMES.len() - 1;
    }
    for (idx, _) in PRESETS.iter().enumerate() {
        let Some((pairs, true)) = preset_updates(idx) else { continue };
        if pairs.is_empty() {
            continue;
        }
        let mut expected = [0.0f32; 36];
        for (k, v) in pairs {
            if let Some(pos) = key_at(k) {
                expected[pos] = v;
            }
        }
        if ctl.iter().zip(expected.iter()).all(|(a, b)| (a - b).abs() < 0.25) {
            return idx;
        }
    }
    0
}

#[cfg(windows)]
fn read_ctl(key: &str) -> f32 {
    let Some(ctl) = crate::game::body_controls() else { return 0.0 };
    crate::game::bodyshape::CONTROLS
        .iter()
        .position(|c| c.key == key)
        .map_or(0.0, |i| ctl[i])
}

pub fn value(id: &str) -> crate::model::Value {
    use crate::model::Value;
    #[cfg(windows)]
    {
        match id {
            "deck.body.preset" => {
                let idx = crate::game::body_controls().map_or(0, |ctl| {
                    infer_preset(&ctl, |k| crate::game::bodyshape::CONTROLS.iter().position(|c| c.key == k))
                });
                Value::Index(idx)
            }
            "deck.body.motion" => Value::Number(super::store::get().body_motion),
            "deck.body.fullness" => Value::Number(fullness(read_ctl)),
            "deck.body.bust" => Value::Number(infer_bust(read_ctl)),
            "deck.body.glutes" => Value::Number(infer_glutes(read_ctl)),
            "deck.body.waist" => Value::Number(infer_waist(read_ctl)),
            _ => Value::None,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        Value::None
    }
}

/// Skips the passive "Custom" index (0) when stepping the choice row so
/// forward/backward arrows cycle cleanly between real presets and Default (0%).
pub fn meant_preset(asked: usize) -> usize {
    if asked != 0 {
        return asked;
    }
    let current = match value("deck.body.preset") {
        crate::model::Value::Index(i) => i,
        _ => 0,
    };
    if current == 1 { PRESET_NAMES.len() - 1 } else { 1 }
}

pub fn set(id: &str, val: crate::model::Value) -> Result<Option<String>, String> {
    use crate::model::Value;
    #[cfg(windows)]
    {
        match (id, val) {
            ("deck.body.preset", Value::Index(i)) => {
                let i = i.min(PRESET_NAMES.len() - 1);
                let Some((updates, reset)) = preset_updates(i) else {
                    return Ok(Some("Keeping your custom sliders.".into()));
                };
                crate::game::set_body_controls(&updates, reset)?;
                Ok(Some(format!("Body preset: {}.", PRESET_NAMES[i])))
            }
            ("deck.body.motion", Value::Number(v)) if v.is_finite() => {
                super::store::change(|p| p.body_motion = v.clamp(0., 100.));
                Ok(None)
            }
            ("deck.body.fullness", Value::Number(v)) if v.is_finite() => {
                let size = read_ctl("breast_size");
                let baseline = round_base(size);
                crate::game::set_body_controls(&[("breast_round", baseline + v.clamp(-30., 30.) as f32)], false)?;
                Ok(None)
            }
            ("deck.body.bust", Value::Number(v)) => {
                let v = v.clamp(-50.0, 160.0);
                crate::game::set_body_controls(&shaped_bust(v, fullness(read_ctl)), false)?;
                Ok(Some(format!("Bust size {v:+.0}%. Adjust Fullness to change the contour.")))
            }
            ("deck.body.glutes", Value::Number(v)) => {
                let v = v.clamp(-40.0, 160.0);
                crate::game::set_body_controls(&glutes_updates(v), false)?;
                Ok(Some(format!("Hips and thighs {v:+.0}% — fine-tune under Hips & Butt or Legs.")))
            }
            ("deck.body.waist", Value::Number(v)) => {
                let v = v.clamp(-40.0, 100.0);
                crate::game::set_body_controls(&waist_updates(v), false)?;
                Ok(Some(format!("Natural waist taper {v:+.0}% — fine-tune under Belly & Waist.")))
            }
            _ => Err("Unknown body helper.".into()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (id, val);
        Err("Only available on Windows.".into())
    }
}

/// Damped displacement relative to the animated upper spine. No pose offsets
/// are persisted. Discard discontinuities on pause, teleport or body swap.
#[derive(Default)]
pub(crate) struct Motion {
    sample: Option<(std::time::Instant, f32)>,
    speed: Option<f32>,
    displacement: f32,
    velocity: f32,
}

impl Motion {
    pub(crate) fn step(&mut self, now: std::time::Instant, height: Option<f32>) -> f32 {
        let Some(z) = height.filter(|z| z.is_finite()) else {
            *self = Self::default();
            return 0.;
        };
        let Some((last, old)) = self.sample else {
            self.sample = Some((now, z));
            return 0.;
        };
        let dt = now.saturating_duration_since(last).as_secs_f32();
        if dt < 0.004 { return self.displacement; }
        if dt > 0.16 || (z - old).abs() > 0.6 {
            *self = Self::default();
            return 0.;
        }
        self.sample = Some((now, z));
        let speed = ((z - old) / dt).clamp(-3., 3.);
        let Some(previous) = self.speed.replace(speed) else { return 0. };
        // Integrate acceleration in small steps even at 15 real frames/s.
        let force = -((speed - previous) / dt).clamp(-22., 22.);
        let n = (dt * 120.).ceil() as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            self.velocity += h * (force - 324. * self.displacement - 20. * self.velocity);
            self.displacement = (self.displacement + h * self.velocity).clamp(-0.055, 0.055);
        }
        self.displacement
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 36] = [
        "chest_fat", "chest_muscle", "breast_size", "breast_height", "breast_spacing", "breast_round",
        "cleavage", "chest_height", "belly_fat", "belly_muscle", "belly_round", "love_handles",
        "love_handles_muscle", "hip_fat", "hip_muscle", "hip_width", "hip_height", "butt_fat",
        "butt_muscle", "butt_size", "thigh_fat", "thigh_muscle", "calf_fat", "calf_muscle",
        "shoulder_fat", "shoulder_muscle", "upper_arm_fat", "upper_arm_muscle", "biceps", "triceps",
        "forearm_fat", "forearm_muscle", "back_fat", "back_muscle", "neck_fat", "neck_muscle",
    ];

    fn apply_to(ctl: &mut [f32; 36], pairs: &[(&str, f32)], reset: bool) {
        if reset {
            *ctl = [0.0; 36];
        }
        for &(k, v) in pairs {
            if let Some(i) = KEYS.iter().position(|&x| x == k) {
                ctl[i] = v;
            }
        }
    }

    fn read(ctl: &[f32; 36], k: &str) -> f32 {
        KEYS.iter().position(|&x| x == k).map_or(0.0, |i| ctl[i])
    }

    #[test]
    fn motion_opposes_acceleration_settles_and_resets() {
        for fps in [15., 20., 30., 60., 120.] {
            let mut m = Motion::default();
            let start = std::time::Instant::now();
            let mut step = |i: usize, z| m.step(start + std::time::Duration::from_secs_f32(i as f32 / fps), Some(z));
            assert_eq!(step(0, 0.), 0.);
            assert_eq!(step(1, 0.), 0.);
            assert!(step(2, 0.03) < 0.);
            for i in 3..250 { assert!(step(i, 0.03).abs() <= 0.055); }
            assert!(step(250, 0.03).abs() < 0.00001);
            assert_eq!(step(251, 20.), 0.);
            assert_eq!(step(252, f32::NAN), 0.);
            assert_eq!(step(300, 0.), 0.);
        }
    }

    #[test]
    fn fullness_survives_resizing_without_changing_projection() {
        let mut ctl = [0.; 36];
        for trim in [-30., 0., 18., 30.] {
            for size in [-50., 0., 55., 110., 120., 150., 160.] {
                apply_to(&mut ctl, &shaped_bust(size, trim), false);
                assert_eq!(infer_bust(|k| read(&ctl, k)), size);
                assert_eq!(fullness(|k| read(&ctl, k)), trim);
            }
        }
    }

    #[test]
    fn full_curves_restores_projection_without_the_original_hip_width() {
        let mut ctl = [0.; 36];
        let (pairs, _) = preset_updates(7).unwrap();
        apply_to(&mut ctl, &pairs, true);
        assert!((read(&ctl, "breast_size") - 93.5).abs() < 1.);
        assert!((read(&ctl, "butt_size") - 80.5).abs() < 1.);
        assert!(read(&ctl, "hip_width") < 51.75);
        for size in [115., 120., 125., 150., 160.] {
            apply_to(&mut ctl, &glutes_updates(size), false);
            assert_eq!(infer_glutes(|k| read(&ctl, k)), size);
        }
    }

    #[test]
    fn helpers_round_trip_and_stay_anatomically_balanced() {
        let mut ctl = [0.0f32; 36];
        apply_to(&mut ctl, &bust_updates(85.0), false);
        assert_eq!(infer_bust(|k| read(&ctl, k)), 85.0);
        // Keep height near neutral as size grows.
        assert!(read(&ctl, "breast_height").abs() < 6.0);
        assert!(read(&ctl, "breast_round") > 20.0);

        apply_to(&mut ctl, &glutes_updates(90.0), false);
        assert_eq!(infer_glutes(|k| read(&ctl, k)), 90.0);
        // Thighs and hips scale with glutes so lower body connects naturally.
        assert!(read(&ctl, "hip_width") > 25.0 && read(&ctl, "thigh_fat") > 25.0);

        apply_to(&mut ctl, &waist_updates(50.0), false);
        assert_eq!(infer_waist(|k| read(&ctl, k)), 50.0);
        assert!(read(&ctl, "love_handles") < 0.0);
    }

    #[test]
    fn presets_round_trip_and_custom_falls_back_to_zero() {
        let mut ctl = [0.0f32; 36];
        let key_at = |k: &str| KEYS.iter().position(|&x| x == k);
        assert_eq!(infer_preset(&ctl, key_at), PRESET_NAMES.len() - 1);

        for idx in 1..PRESET_NAMES.len() {
            let (pairs, reset) = preset_updates(idx).unwrap();
            apply_to(&mut ctl, &pairs, reset);
            assert_eq!(infer_preset(&ctl, key_at), idx, "preset {}", PRESET_NAMES[idx]);
        }

        // Nudging one slider moves out of preset into Custom (0).
        apply_to(&mut ctl, &[("breast_size", 42.0)], false);
        assert_eq!(infer_preset(&ctl, key_at), 0);
    }
}
