//! Glow and Lens Blur, among the Effects.
//!
//! **Glow** spreads the bright parts of the picture into a soft light: what lies above the threshold (on display
//! light) is blurred wide and added back in linear light, keeping its colour.
//!
//! **Lens Blur** makes a shallow depth of field after the fact. With no depth in a photo, the focus (the subject the
//! app finds, or a point) is sharp and the blur's circle grows with the distance from it in the picture, reaching its
//! full size over Transition. The blur is gathered from a few Gaussian blurs of growing radius, each weighted by how
//! far out of focus each pixel is so the sharp subject doesn't bleed into the blur around it, and blended per pixel by
//! its circle; Boost brightens highlights before they spread, so bright points turn into discs. Sizes are fractions of
//! the whole picture's long edge, so the stand-in and the opened picture agree.

use super::spatial::gauss_radii;
use super::types::{BlurFocus, Glow, LensBlur};
use super::util::par_rows;
use super::{Area, Encoding, MaskPlane, box_means, luma, smoothstep};

/// The largest blur circle's radius at Amount 100, as a fraction of the long edge.
const MAX_BLUR: f64 = 0.015;
/// Blurs the circle is gathered from.
const LEVELS: usize = 4;
/// The weight even a sharp pixel keeps in a blur, so a blur is never empty.
const LEAST_WEIGHT: f32 = 0.04;

/// Glow over `px` (`w × h`, display-encoded in `enc`), the part `area` of the picture.
pub(super) fn glow(px: &mut [[f32; 4]], w: usize, h: usize, g: &Glow, enc: Encoding, area: Area) {
    let amount = g.amount.clamp(0.0, 100.0) / 100.0;
    if amount == 0.0 || w == 0 || h == 0 {
        return;
    }
    let threshold = 0.35 + 0.6 * g.threshold.clamp(0.0, 100.0) / 100.0;
    let sigma = ((0.004 + 0.05 * f64::from(g.size.clamp(0.0, 100.0)) / 100.0) * area.long()) as f32;
    let radii = gauss_radii(sigma.max(0.5));
    let bright: Vec<[f32; 3]> = px
        .iter()
        .map(|q| {
            let ramp = smoothstep(threshold, (threshold + 0.2).min(1.0), luma([q[0], q[1], q[2]]));
            [0, 1, 2].map(|c| enc.decode(q[c]) * ramp)
        })
        .collect();
    let spread: Vec<Vec<f32>> = (0..3).map(|c| box_means(&bright.iter().map(|b| b[c]).collect::<Vec<_>>(), w, h, &radii)).collect();
    let k = amount * 1.2;
    par_rows(px, w, 1, |y, row| {
        for (x, q) in row.iter_mut().enumerate() {
            let i = y * w + x;
            for c in 0..3 {
                q[c] = enc.encode(enc.decode(q[c]) + k * spread[c][i]);
            }
        }
    });
}

/// How far out of focus each pixel is, 0 (sharp) … 1 (the whole blur).
fn circles(w: usize, h: usize, b: &LensBlur, area: Area, focus: Option<&MaskPlane>) -> Vec<f32> {
    let reach = 0.05 + 0.6 * f64::from(b.transition.clamp(0.0, 100.0)) / 100.0;
    let long = area.long();
    match (b.focus, focus) {
        (BlurFocus::Subject, Some(plane)) => {
            let sharp: Vec<f32> =
                (0..w * h).map(|i| plane.at((area.x + (i % w) as f64 + 0.5) / area.width, (area.y + (i / w) as f64 + 0.5) / area.height)).collect();
            // Near the subject the blur is small: the subject's mask spread wide stands in for its distance.
            let near = box_means(&sharp, w, h, &gauss_radii((reach * long / 2.5) as f32));
            sharp.iter().zip(&near).map(|(s, n)| 1.0 - s.max((n * 2.0).min(1.0))).collect()
        }
        _ => {
            // A point: the subject's when the app found none.
            let [px, py] = if b.focus == BlurFocus::Point { b.point } else { [0.5, 0.5] };
            let (fx, fy) = (f64::from(px) * area.width, f64::from(py) * area.height);
            (0..w * h)
                .map(|i| {
                    let (x, y) = (area.x + (i % w) as f64 + 0.5, area.y + (i / w) as f64 + 0.5);
                    smoothstep(0.0, reach as f32, ((x - fx).hypot(y - fy) / long) as f32)
                })
                .collect()
        }
    }
}

/// Lens Blur over `px` (`w × h`, display-encoded in `enc`), the part `area` of the picture, its focus the subject's
/// mask `focus` when the app found one.
pub(super) fn lens_blur(px: &mut [[f32; 4]], w: usize, h: usize, b: &LensBlur, enc: Encoding, area: Area, focus: Option<&MaskPlane>) {
    let largest = MAX_BLUR * area.long() * f64::from(b.amount.clamp(0.0, 100.0)) / 100.0;
    if largest < 0.75 || w == 0 || h == 0 {
        return;
    }
    let coc = circles(w, h, b, area, focus);
    let boost = b.boost.clamp(0.0, 100.0) / 100.0 * 3.0;
    let weight: Vec<f32> = coc.iter().map(|c| c + LEAST_WEIGHT).collect();
    let linear: Vec<[f32; 3]> = px
        .iter()
        .map(|q| {
            let lift = 1.0 + boost * smoothstep(0.75, 1.0, luma([q[0], q[1], q[2]]));
            [0, 1, 2].map(|c| enc.decode(q[c]) * lift)
        })
        .collect();
    // Level 0 is the picture itself; each level after it a blur, every pixel taking the two levels its circle lies
    // between.
    let mut sum: Vec<[f32; 3]> = px.iter().zip(&coc).map(|(q, c)| [0, 1, 2].map(|k| enc.decode(q[k]) * hat(*c, 0))).collect();
    for level in 1..=LEVELS {
        let radius = largest * level as f64 / LEVELS as f64;
        let radii = gauss_radii((radius / 2.0) as f32);
        let wsum = box_means(&weight, w, h, &radii);
        for c in 0..3 {
            let weighted: Vec<f32> = linear.iter().zip(&weight).map(|(l, wt)| l[c] * wt).collect();
            let blurred = box_means(&weighted, w, h, &radii);
            for i in 0..w * h {
                let k = hat(coc[i], level);
                if k > 0.0 {
                    sum[i][c] += k * blurred[i] / wsum[i].max(1e-6);
                }
            }
        }
    }
    for (q, s) in px.iter_mut().zip(&sum) {
        for c in 0..3 {
            q[c] = enc.encode(s[c]);
        }
    }
}

/// How much of blur level `level` a pixel whose circle is `coc` (0 … 1) takes.
fn hat(coc: f32, level: usize) -> f32 {
    (1.0 - (coc * LEVELS as f32 - level as f32).abs()).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripes(w: usize, h: usize) -> Vec<[f32; 4]> {
        (0..w * h).map(|i| if (i % w) % 4 < 2 { [0.9, 0.9, 0.9, 1.0] } else { [0.1, 0.1, 0.1, 1.0] }).collect()
    }

    /// Lens Blur keeps its focus point sharp and blurs far from it; Glow lifts what lies near a bright part.
    #[test]
    fn the_focus_stays_sharp_and_the_far_parts_blur() {
        let (w, h) = (240, 80);
        let mut px = stripes(w, h);
        let b = LensBlur { amount: 100.0, focus: BlurFocus::Point, point: [0.1, 0.5], transition: 10.0, boost: 0.0 };
        lens_blur(&mut px, w, h, &b, Encoding::of(0.0), Area::whole(w, h), None);
        let swing = |x0: usize| {
            let row = &px[(h / 2) * w..(h / 2 + 1) * w];
            let v: Vec<f32> = row[x0..x0 + 4].iter().map(|q| q[0]).collect();
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(swing(22) > 0.6, "sharp at the focus");
        assert!(swing(220) < swing(22) * 0.5, "blurred far from it");

        let mut dark = vec![[0.1f32, 0.1, 0.1, 1.0]; w * h];
        dark[(h / 2) * w + w / 2] = [1.0, 1.0, 1.0, 1.0];
        let before = dark[(h / 2) * w + w / 2 + 3][0];
        glow(&mut dark, w, h, &Glow { amount: 100.0, size: 20.0, threshold: 50.0 }, Encoding::of(0.0), Area::whole(w, h));
        assert!(dark[(h / 2) * w + w / 2 + 3][0] > before, "light spreads beside the bright point");
    }
}
