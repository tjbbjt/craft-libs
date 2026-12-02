//! Black and white's Auto mix: a mix of the eight colour bands chosen from the picture, so colours that would turn
//! the same grey come apart. Each band the picture holds is moved the way it already leans: a band lighter than the
//! picture's colours on average is made lighter, a darker one darker, as much as the picture holds of it. Bands the
//! picture hardly holds stay at zero.
//!
//! It reads the picture before the settings, on a grid of points, as white balance's Auto does.

use super::source::RawDevelopSource;
use crate::ui::scopes::ScopeReadout;

/// The grid the picture is read on, a side.
const GRID: u32 = 24;
/// The hue of each band's middle, in degrees: red, orange, yellow, green, aqua, blue, purple, magenta.
const BANDS: [f32; 8] = super::targeted::BAND_HUES;
/// Below this saturation a colour is grey and has no band.
const GREY: f32 = 0.08;
/// How far a band's lightness, against the average, moves its mix: a band 0.1 lighter than the rest goes to +40.
const SPREAD: f32 = 400.0;
/// The most Auto moves a band either way.
const MOST: f32 = 60.0;
/// A band holding less than this share of the picture's colour stays at zero.
const LEAST_SHARE: f32 = 0.02;

/// The mix Auto picks for the picture before the settings (`width` × `height`); `None` when the picture is all but
/// grey.
pub(super) fn auto(source: &dyn RawDevelopSource, [width, height]: [u32; 2]) -> Option<[f32; 8]> {
    let mut colours = Vec::with_capacity((GRID * GRID) as usize);
    for gy in 0..GRID {
        for gx in 0..GRID {
            let at = [(f64::from(gx) + 0.5) / f64::from(GRID) * f64::from(width), (f64::from(gy) + 0.5) / f64::from(GRID) * f64::from(height)];
            if let Some(ScopeReadout::Rgb(rgb)) = source.sample(at, true, false) {
                colours.push(rgb);
            }
        }
    }
    mix_for(&colours)
}

/// The mix for display-encoded `colours` (0 … 1); `None` when none of them has a colour.
pub(super) fn mix_for(colours: &[[f32; 3]]) -> Option<[f32; 8]> {
    let (mut weight, mut light) = ([0.0f32; 8], [0.0f32; 8]);
    for rgb in colours.iter().filter(|c| c.iter().all(|v| v.is_finite())) {
        let [r, g, b] = rgb.map(|v| v.clamp(0.0, 1.0));
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
        if saturation < GREY {
            continue;
        }
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        for (k, share) in shares(hue(r, g, b, max, min)).into_iter().enumerate() {
            weight[k] += share * saturation;
            light[k] += share * saturation * luma;
        }
    }
    let total: f32 = weight.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let mean = light.iter().sum::<f32>() / total;
    let mut mix = [0.0f32; 8];
    for (k, m) in mix.iter_mut().enumerate() {
        if weight[k] / total >= LEAST_SHARE {
            *m = ((light[k] / weight[k] - mean) * SPREAD).clamp(-MOST, MOST).round();
        }
    }
    Some(mix)
}

/// The hue of a colour with channels `r`, `g`, `b` (largest `max`, smallest `min`), in degrees.
fn hue(r: f32, g: f32, b: f32, max: f32, min: f32) -> f32 {
    let d = max - min;
    let h = if max == r {
        60.0 * ((g - b) / d)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    h.rem_euclid(360.0)
}

/// How much of a hue (degrees) belongs to each band: shared between the two bands whose middles it lies between, the
/// nearer taking more.
fn shares(h: f32) -> [f32; 8] {
    let mut out = [0.0f32; 8];
    for (k, &from) in BANDS.iter().enumerate() {
        let to = BANDS.get(k + 1).copied().unwrap_or(360.0);
        if h >= from && h < to {
            let t = (h - from) / (to - from);
            out[k] = 1.0 - t;
            out[(k + 1) % BANDS.len()] = t;
            break;
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use craft_ui::testing::trial;

    /// Two colours that turn nearly the same grey come apart: the lighter one's band goes up, the darker one's down;
    /// a grey picture gives no mix.
    #[trial]
    fn the_mix_spreads_colours_apart() {
        // A light red and a darker blue.
        let red = [0.95, 0.45, 0.3];
        let blue = [0.2, 0.3, 0.9];
        let colours: Vec<[f32; 3]> = std::iter::repeat_n(red, 50).chain(std::iter::repeat_n(blue, 50)).collect();
        let mix = mix_for(&colours).expect("a mix");
        assert!(mix[0] > 0.0 && mix[5] < 0.0, "red lighter, blue darker: {mix:?}");
        assert!(mix[3] == 0.0, "no green in the picture, no change to it: {mix:?}");
        assert!(mix_for(&[[0.5, 0.5, 0.5]; 10]).is_none(), "a grey picture has nothing to mix");
    }
}
