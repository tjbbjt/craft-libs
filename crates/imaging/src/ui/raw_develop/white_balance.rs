//! White balance from the picture: the Temperature and Tint that make a pixel neutral grey (the White Balance tool,
//! a click on something that should be grey), and Auto (the picture's average taken as grey). Both read the picture
//! before the settings, so the answer is where the sliders go, not a change on top of them.
//!
//! The develop balances in linear light with gains `1 + 0.35 t`, `1 − 0.25 n`, `1 − 0.35 t` for red, green and blue
//! (`t`, `n` = Temperature and Tint over 100); this inverts them.

use super::source::RawDevelopSource;
use crate::ui::scopes::ScopeReadout;

/// Below this (display-encoded) a channel is too dark to read a colour from; above it, clipped.
const DARK: f32 = 0.02;
const CLIPPED: f32 = 0.98;
/// The grid Auto reads the picture on, a side.
const AUTO_GRID: u32 = 24;

/// Display-encoded to linear light (the picture's encoding, near enough).
fn linear(v: f32) -> f32 {
    v.max(0.0).powf(2.2)
}

/// The Temperature and Tint (rounded to the sliders' steps) that make the linear colour `rgb` grey; `None` for one too
/// dark or with a channel at zero.
fn neutral_linear([r, g, b]: [f32; 3]) -> Option<(f32, f32)> {
    if r <= 0.0 || g <= 0.0 || b <= 0.0 {
        return None;
    }
    // Red and blue meet: (1 + 0.35 t) r = (1 − 0.35 t) b.
    let t = ((b - r) / (0.35 * (r + b))).clamp(-1.0, 1.0);
    // Green meets them: (1 − 0.25 n) g = (1 + 0.35 t) r.
    let n = ((1.0 - (1.0 + 0.35 * t) * r / g) / 0.25).clamp(-1.0, 1.0);
    Some(((t * 100.0).round(), (n * 100.0).round()))
}

/// The Temperature and Tint that make the display-encoded colour `rgb` grey; `None` when a channel is too dark or
/// clipped to say what colour it was.
pub(super) fn neutral(rgb: [f32; 3]) -> Option<(f32, f32)> {
    if rgb.iter().any(|v| !v.is_finite() || *v < DARK || *v > CLIPPED) {
        return None;
    }
    neutral_linear(rgb.map(linear))
}

/// The Temperature and Tint that make the picture before the settings at `at` grey (the White Balance tool's click).
pub(super) fn picked(source: &dyn RawDevelopSource, at: [f64; 2]) -> Option<(f32, f32)> {
    match source.sample(at, true, false) {
        Some(ScopeReadout::Rgb(rgb)) => neutral(rgb),
        _ => None,
    }
}

/// Auto: the Temperature and Tint that make the average of the picture before the settings (`width` × `height`) grey,
/// read on a grid of points and leaving out the dark and the clipped.
pub(super) fn auto(source: &dyn RawDevelopSource, [width, height]: [u32; 2]) -> Option<(f32, f32)> {
    let (mut sum, mut n) = ([0.0f32; 3], 0u32);
    for gy in 0..AUTO_GRID {
        for gx in 0..AUTO_GRID {
            let at =
                [(f64::from(gx) + 0.5) / f64::from(AUTO_GRID) * f64::from(width), (f64::from(gy) + 0.5) / f64::from(AUTO_GRID) * f64::from(height)];
            if let Some(ScopeReadout::Rgb(rgb)) = source.sample(at, true, false)
                && rgb.iter().all(|v| v.is_finite() && *v >= DARK && *v <= CLIPPED)
            {
                sum.iter_mut().zip(rgb.map(linear)).for_each(|(s, v)| *s += v);
                n += 1;
            }
        }
    }
    (n > 0).then(|| sum.map(|v| v / n as f32)).and_then(neutral_linear)
}

/// The white balance presets, by the light they suit, at the colour temperature (kelvin) each stands for.
pub(super) const PRESETS: [(WhitePreset, u32); 6] = [
    (WhitePreset::Daylight, 5500),
    (WhitePreset::Cloudy, 6500),
    (WhitePreset::Shade, 7500),
    (WhitePreset::Tungsten, 2850),
    (WhitePreset::Fluorescent, 3800),
    (WhitePreset::Flash, 5500),
];

/// A white balance preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum WhitePreset {
    Daylight,
    Cloudy,
    Shade,
    Tungsten,
    Fluorescent,
    Flash,
}

/// The chromaticity of a black body at `kelvin` (1667 … 25000), by the cubic fits of Kim et al. (2002) to the
/// Planckian locus.
fn planck_xy(kelvin: f32) -> [f64; 2] {
    let t = f64::from(kelvin.clamp(1667.0, 25_000.0));
    let (t2, t3) = (t * t, t * t * t);
    let x = if t <= 4000.0 {
        -0.266_123_9e9 / t3 - 0.234_358_9e6 / t2 + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / t3 + 2.107_037_9e6 / t2 + 0.222_634_7e3 / t + 0.240_390
    };
    let (x2, x3) = (x * x, x * x * x);
    let y = if t <= 2222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    };
    [x, y]
}

/// The linear sRGB colour of a white of chromaticity `xy` (Y = 1).
fn xy_rgb([x, y]: [f64; 2]) -> [f64; 3] {
    let (cx, cz) = (x / y, (1.0 - x - y) / y);
    [
        3.240_454_2 * cx - 1.537_138_5 - 0.498_531_4 * cz,
        -0.969_266_0 * cx + 1.876_010_8 + 0.041_556_0 * cz,
        0.055_643_4 * cx - 0.204_025_9 + 1.057_225_2 * cz,
    ]
}

/// The Temperature and Tint that turn a picture balanced for light at `as_shot` kelvin into one balanced for
/// `kelvin`, held to the sliders' range.
pub(super) fn kelvin_shift(as_shot: f32, kelvin: f32) -> (f32, f32) {
    let (from, to) = (xy_rgb(planck_xy(as_shot)), xy_rgb(planck_xy(kelvin)));
    let g: [f64; 3] = std::array::from_fn(|c| (from[c] / to[c].max(1e-6)).max(1e-6));
    let (gr, gb) = (g[0] / g[1], g[2] / g[1]);
    let q = gr / gb;
    let t = ((q - 1.0) / (0.35 * (q + 1.0))).clamp(-1.0, 1.0);
    let green = ((1.0 + 0.35 * t) * (1.0 - 0.35 * t)).sqrt() / (gr * gb).sqrt();
    let n = ((1.0 - green) / 0.25).clamp(-1.0, 1.0);
    (((t * 100.0).round()) as f32, ((n * 100.0).round()) as f32)
}

/// The colour temperature, in kelvin, that Temperature `temperature` balances for in a picture shot at `as_shot`
/// kelvin: the inverse of [`kelvin_shift`], to the nearest 50.
pub(super) fn kelvin_of(as_shot: f32, temperature: f32) -> f32 {
    let (mut lo, mut hi) = (2000.0f32, 12_000.0f32);
    // Which way Temperature moves as the kelvin rises, by the shift itself.
    let rising = kelvin_shift(as_shot, hi).0 > kelvin_shift(as_shot, lo).0;
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        let t = kelvin_shift(as_shot, mid).0;
        if (t < temperature) == rising { lo = mid } else { hi = mid }
    }
    ((lo + hi) / 2.0 / 50.0).round() * 50.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use craft_ui::testing::trial;

    /// The develop's white balance gains for `temperature` and `tint` (−100..100).
    fn gains(temperature: f32, tint: f32) -> [f32; 3] {
        let (t, n) = (temperature / 100.0, tint / 100.0);
        [1.0 + 0.35 * t, 1.0 - 0.25 * n, 1.0 - 0.35 * t]
    }

    /// How far from grey the linear colour `c` is: its channels' spread over their mean.
    fn cast(c: [f32; 3]) -> f32 {
        let mean = (c[0] + c[1] + c[2]) / 3.0;
        (c.iter().fold(f32::MIN, |a, v| a.max(*v)) - c.iter().fold(f32::MAX, |a, v| a.min(*v))) / mean
    }

    /// A warm, a cool and a green-tinted patch each come out near grey under the settings picked on them, and a
    /// warm patch is cooled (Temperature down), a cool one warmed.
    #[trial]
    fn a_picked_colour_comes_out_grey() {
        for rgb in [[0.60, 0.55, 0.50], [0.50, 0.55, 0.60], [0.50, 0.56, 0.50]] {
            let (temperature, tint) = neutral(rgb).expect("a readable colour");
            let lin = rgb.map(linear);
            let after: [f32; 3] = std::array::from_fn(|i| lin[i] * gains(temperature, tint)[i]);
            assert!(cast(after) < cast(lin) / 4.0, "{rgb:?}: cast {} then {}", cast(lin), cast(after));
        }
        assert!(neutral([0.60, 0.55, 0.50]).is_some_and(|(t, _)| t < 0.0), "warm is cooled");
        assert!(neutral([0.50, 0.55, 0.60]).is_some_and(|(t, _)| t > 0.0), "cool is warmed");
    }

    /// Balancing a daylight shot for tungsten cools it, for shade warms it; the same light changes nothing, and the
    /// kelvin a shift stands for comes back.
    #[trial]
    fn presets_move_the_balance_the_right_way() {
        assert!(kelvin_shift(5500.0, 2850.0).0 < 0.0, "tungsten cools a daylight shot");
        assert!(kelvin_shift(5500.0, 7500.0).0 > 0.0, "shade warms it");
        assert_eq!(kelvin_shift(5500.0, 5500.0), (0.0, 0.0));
        let (t, _) = kelvin_shift(5000.0, 6000.0);
        assert!((kelvin_of(5000.0, t) - 6000.0).abs() <= 300.0, "{}", kelvin_of(5000.0, t));
    }

    /// A clipped or black pixel says nothing about the light: no settings.
    #[trial]
    fn a_clipped_or_black_pixel_picks_nothing() {
        assert!(neutral([1.0, 0.9, 0.8]).is_none());
        assert!(neutral([0.0, 0.1, 0.2]).is_none());
    }
}
