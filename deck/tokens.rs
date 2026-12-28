// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial

//! Every colour, size and motion constant of the UI. Change the look here;
//! no screen carries its own numbers for these.

pub type Rgba = [u8; 4];

// Surfaces separate by tone and softness only: there are no border tokens.
pub const WINDOW: Rgba = [15, 23, 27, 255];
pub const CARD: Rgba = [23, 34, 39, 255];
pub const CARD_HOVER: Rgba = [30, 44, 50, 255];
pub const CARD_ON: Rgba = [36, 53, 60, 255];
pub const WELL: Rgba = [11, 17, 20, 255];
pub const CONTROL: Rgba = [45, 64, 71, 255];
pub const CONTROL_HOVER: Rgba = [59, 82, 90, 255];
pub const TEXT: Rgba = [234, 241, 239, 255];
pub const DIM: Rgba = [150, 170, 170, 255];
pub const FAINT: Rgba = [101, 121, 123, 255];
pub const WARN: Rgba = [255, 190, 104, 255];
pub const DANGER: Rgba = [240, 104, 96, 255];
pub const KNOB: Rgba = [246, 250, 249, 255];

pub const ACCENT_NAMES: [&str; 4] = ["Sunset", "Lagoon", "Citrus", "Orchid"];
const ACCENTS: [Rgba; 4] = [
    [255, 138, 92, 255],
    [70, 208, 182, 255],
    [242, 192, 76, 255],
    [229, 145, 210, 255],
];
// The pads' own colours: south, east, west, north.
pub const PAD_XBOX: [Rgba; 4] = [[118, 201, 104, 255], [240, 110, 98, 255], [98, 166, 240, 255], [242, 200, 84, 255]];
pub const PAD_SONY: [Rgba; 4] = [[140, 170, 236, 255], [240, 118, 122, 255], [228, 148, 204, 255], [94, 208, 172, 255]];
/// Text laid on an accent fill.
pub const ON_ACCENT: Rgba = [28, 18, 14, 255];

pub fn accent(i: usize) -> Rgba {
    ACCENTS[i.min(ACCENTS.len() - 1)]
}

/// `a` towards `b` by `t`.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

pub fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], (f32::from(c[3]) * a.clamp(0.0, 1.0)).round() as u8]
}

// Type, in pixels of a 1080-line picture.
pub const T_SMALL: f32 = 14.0;
pub const T_BODY: f32 = 16.0;
pub const T_TITLE: f32 = 24.0;
pub const T_BRAND: f32 = 19.0;

// Shape.
pub const R_WINDOW: f32 = 22.0;
pub const R_CARD: f32 = 13.0;
pub const R_CONTROL: f32 = 9.0;
pub const MARGIN: f32 = 34.0;
pub const PAD: f32 = 16.0;
pub const HEADER: f32 = 60.0;
pub const PAGE_HEAD: f32 = 46.0;
pub const ROW: f32 = 46.0;
pub const ROW_GAP: f32 = 6.0;
pub const INSPECTOR: f32 = 104.0;
/// The line of button hints under everything.
pub const HINTS: f32 = 34.0;
pub const NAV: f32 = 192.0;
pub const NAV_COMPACT: f32 = 66.0;
/// Below this width the navigation shows icons alone.
pub const COMPACT_AT: f32 = 800.0;

pub const MIN_SIZE: (f32, f32) = (640.0, 534.0);
pub const DEFAULT_SIZE: (f32, f32) = (960.0, 694.0);

// Motion (Assets/Animations/motion-tokens.json): the toggle's spring, and
// the rate every hover and fade eases at.
pub const SPRING: (f32, f32) = (420.0, 24.0);
pub const EASE: f32 = 20.0;
