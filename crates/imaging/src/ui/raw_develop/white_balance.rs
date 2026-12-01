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

/// The develop's white balance gains for `temperature` and `tint` (−100..100).
pub(super) fn gains(temperature: f32, tint: f32) -> [f32; 3] {
    let (t, n) = (temperature / 100.0, tint / 100.0);
    [1.0 + 0.35 * t, 1.0 - 0.25 * n, 1.0 - 0.35 * t]
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// How far from grey the linear colour `c` is: its channels' spread over their mean.
    fn cast(c: [f32; 3]) -> f32 {
        let mean = (c[0] + c[1] + c[2]) / 3.0;
        (c.iter().fold(f32::MIN, |a, v| a.max(*v)) - c.iter().fold(f32::MAX, |a, v| a.min(*v))) / mean
    }

    /// A warm, a cool and a green-tinted patch each come out near grey under the settings picked on them, and a
    /// warm patch is cooled (Temperature down), a cool one warmed.
    #[test]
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

    /// A clipped or black pixel says nothing about the light: no settings.
    #[test]
    fn a_clipped_or_black_pixel_picks_nothing() {
        assert!(neutral([1.0, 0.9, 0.8]).is_none());
        assert!(neutral([0.0, 0.1, 0.2]).is_none());
    }
}
