//! Profiles: the picture's starting look, laid over the raw as decoded before the tone and colour sliders. Each is a
//! contrast curve, a change of colour purity and a few bands' turns, in PhotoCraft's own measures, scaled by Amount
//! (100 as made, 200 twice as strong). Camera leaves the picture as decoded.

use super::types::{Look, LookProfile};
use super::util::par_rows;
use super::{band_weights, hsv_to_rgb, luma, rgb_to_hsv};

/// What one profile does at Amount 100.
#[derive(Clone, Copy, Default)]
struct Recipe {
    /// The contrast curve's strength, −1 … 1.
    contrast: f32,
    /// Purity, as a share added (−1 greys out, 0 keeps).
    saturation: f32,
    /// Purity added to the less pure colours only.
    vibrance: f32,
    /// Per Color Mixer band (red, orange, yellow, green, aqua, blue, purple, magenta): purity added and light (a
    /// share, multiplied).
    bands: [(f32, f32); 8],
    /// Black and white, with each band's grey lighter or darker by this share.
    mono: Option<[f32; 8]>,
}

fn recipe(profile: LookProfile) -> Recipe {
    let mut r = Recipe::default();
    match profile {
        LookProfile::Camera => {}
        LookProfile::Neutral => {
            r.contrast = -0.3;
            r.saturation = -0.12;
        }
        LookProfile::Vivid => {
            r.contrast = 0.25;
            r.saturation = 0.2;
            r.vibrance = 0.15;
        }
        LookProfile::Landscape => {
            r.contrast = 0.18;
            r.saturation = 0.06;
            // Yellows to blues purer, blues a little deeper.
            r.bands[2] = (0.1, 0.0);
            r.bands[3] = (0.22, -0.03);
            r.bands[4] = (0.18, -0.04);
            r.bands[5] = (0.2, -0.08);
        }
        LookProfile::Portrait => {
            r.contrast = -0.12;
            r.saturation = -0.04;
            // Reds and oranges (skin) a little quieter and lighter.
            r.bands[0] = (-0.08, 0.03);
            r.bands[1] = (-0.1, 0.05);
        }
        LookProfile::Monochrome => {
            r.contrast = 0.12;
            r.mono = Some([0.08, 0.1, 0.06, -0.04, -0.06, -0.12, -0.08, 0.0]);
        }
    }
    r
}

/// Lays `look` over `px` (`w` wide, display-encoded).
pub(super) fn apply(px: &mut [[f32; 4]], w: usize, look: &Look) {
    let k = look.amount.clamp(0.0, 200.0) / 100.0;
    let r = recipe(look.profile);
    if k == 0.0 || look.profile == LookProfile::Camera {
        return;
    }
    par_rows(px, w, 1, |_, row| {
        for q in row.iter_mut() {
            let c = one([q[0], q[1], q[2]], &r, k);
            q[..3].copy_from_slice(&c);
        }
    });
}

/// One colour through recipe `r` at strength `k`.
fn one(c: [f32; 3], r: &Recipe, k: f32) -> [f32; 3] {
    let mut c = c;
    if let Some(mix) = r.mono {
        let [hue, s, _] = rgb_to_hsv(c.map(|v| v.max(0.0)));
        let weights = band_weights(hue);
        let lift: f32 = weights.iter().zip(&mix).map(|(w, m)| w * m).sum::<f32>() * s;
        let grey = luma(c) * (1.0 + lift * k);
        // At Amount below 100 some colour stays; above it, the grey's own contrast grows.
        let keep = (1.0 - k).max(0.0);
        c = c.map(|v| grey + (v - grey) * keep);
    } else {
        let l = luma(c);
        let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let purity = if mx > 1e-6 { (mx - mn) / mx } else { 0.0 };
        let gain = 1.0 + k * (r.saturation + r.vibrance * (1.0 - purity));
        c = c.map(|v| l + (v - l) * gain.max(0.0));
        if r.bands.iter().any(|b| *b != (0.0, 0.0)) {
            let [hue, s, v] = rgb_to_hsv(c.map(|x| x.max(0.0)));
            if s > 1e-4 {
                let weights = band_weights(hue);
                let (mut ds, mut dl) = (0.0f32, 0.0f32);
                for (w, (bs, bl)) in weights.iter().zip(&r.bands) {
                    ds += w * bs;
                    dl += w * bl;
                }
                let turned = hsv_to_rgb(hue, (s * (1.0 + ds * k)).clamp(0.0, 1.0), v);
                let lift = 1.0 + dl * k * s;
                c = turned.map(|x| x * lift);
            }
        }
    }
    if r.contrast != 0.0 {
        c = c.map(|v| {
            let t = v.clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            v + r.contrast * k * (s - t)
        });
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vivid makes a colour purer and Neutral quieter; Monochrome leaves no colour; Camera changes nothing.
    #[test]
    fn profiles_move_purity_their_own_way() {
        let colour = [0.7, 0.4, 0.3, 1.0];
        let purity = |q: [f32; 4]| q[0].max(q[1]).max(q[2]) - q[0].min(q[1]).min(q[2]);
        let through = |profile| {
            let mut px = vec![colour];
            apply(&mut px, 1, &Look { profile, amount: 100.0 });
            px[0]
        };
        assert!(purity(through(LookProfile::Vivid)) > purity(colour));
        assert!(purity(through(LookProfile::Neutral)) < purity(colour));
        assert!(purity(through(LookProfile::Monochrome)) < 1e-4);
        assert_eq!(through(LookProfile::Camera), colour);
    }
}
