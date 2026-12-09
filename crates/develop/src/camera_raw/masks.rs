//! Masks: parts of the picture with their own change. Each mask's selection is a plane of 0 … 1 over the pixels; its
//! change is the develop's own controls at the mask's values, run over the picture as the global settings left it,
//! and mixed in by the selection (times the mask's Amount). Masks apply in order, each over what the ones before it
//! left.
//!
//! Shapes are in fractions of the whole picture's width and height, so the stand-in, a part developed at full size
//! and the opened picture select the same place. Luminance and Color Range read the picture before the settings; the
//! subject and the sky are the app's ([`PictureMasks`]), and select nothing when it found none. The app finds them on a
//! small copy, so their edges are drawn again on the picture itself: a guided filter fits the selection to the
//! picture's own edges (a skyline, branches, hair) at the buffer's resolution.

use super::types::{BrushDab, LocalAdjust, LocalMask, MaskShape};
use super::util::par_rows;
use super::{AiMask, Area, CameraRaw, DevelopJob, luma, smoothstep};

/// The settings a mask's change develops with: its controls at their values, everything else at rest.
fn local_settings(a: &LocalAdjust) -> CameraRaw {
    CameraRaw {
        temperature: a.temperature,
        tint: a.tint,
        exposure: a.exposure,
        contrast: a.contrast,
        highlights: a.highlights,
        shadows: a.shadows,
        whites: a.whites,
        blacks: a.blacks,
        texture: a.texture,
        clarity: a.clarity,
        dehaze: a.dehaze,
        saturation: a.saturation,
        sharpen_amount: a.sharpness.clamp(0.0, 100.0) * 1.5,
        noise_luminance: a.noise.clamp(0.0, 100.0),
        ..CameraRaw::default()
    }
}

/// Applies the masks of `p` over `px` (`w × h`), the picture as the global settings left it; `before` is the picture
/// before the settings, for the ranges. `false` when `stop` asked the develop to stop.
pub(super) fn apply(
    px: &mut [[f32; 4]],
    w: usize,
    h: usize,
    (p, job): (&CameraRaw, &DevelopJob<'_>),
    before: Option<&[[f32; 4]]>,
    stop: &dyn Fn() -> bool,
) -> bool {
    for mask in p.masks.iter().filter(|m| m.is_active()) {
        let Some(alpha) = selection(mask, w, h, job, before) else { continue };
        let amount = mask.amount.clamp(0.0, 100.0) / 100.0;
        let mut changed = px.to_vec();
        if !super::core(&mut changed, w, h, &local_settings(&mask.adjust), job, stop) {
            return false;
        }
        par_rows(px, w, 1, |y, row| {
            for (x, q) in row.iter_mut().enumerate() {
                let i = y * w + x;
                let a = alpha[i] * amount;
                if a > 0.0 {
                    for c in 0..3 {
                        q[c] += (changed[i][c] - q[c]) * a;
                    }
                }
            }
        });
    }
    true
}

/// The selection of `mask` over the part `job.area` (`w × h`), inverted when the mask says; `None` when it selects
/// nothing (a subject or sky the app didn't find, a range with nothing to read).
pub fn selection(mask: &LocalMask, w: usize, h: usize, job: &DevelopJob<'_>, before: Option<&[[f32; 4]]>) -> Option<Vec<f32>> {
    let area = job.area;
    let at = |i: usize| ((area.x + (i % w) as f64 + 0.5) / area.width, (area.y + (i / w) as f64 + 0.5) / area.height);
    let mut alpha: Vec<f32> = match &mask.shape {
        MaskShape::Subject | MaskShape::Sky => {
            let kind = if mask.shape == MaskShape::Subject { AiMask::Subject } else { AiMask::Sky };
            let plane = job.masks.mask(kind)?;
            let coarse: Vec<f32> = (0..w * h).map(at).map(|(fx, fy)| plane.at(fx, fy)).collect();
            match before {
                Some(before) => fit_edges(&coarse, before, w, h, area.width / plane.width as f64),
                None => coarse,
            }
        }
        MaskShape::Linear { start, end } => (0..w * h).map(|i| linear(at(i), *start, *end, area)).collect(),
        MaskShape::Radial { center, radius, angle, feather } => (0..w * h).map(|i| radial(at(i), *center, *radius, *angle, *feather, area)).collect(),
        MaskShape::Brush { dabs } => brush(dabs, w, h, area),
        MaskShape::Luminance { low, high, feather } => {
            let before = before?;
            let (lo, hi, f) = (low.clamp(0.0, 1.0), high.clamp(0.0, 1.0), feather.clamp(0.0, 1.0).max(1e-3));
            before.iter().map(|q| luminance(luma([q[0], q[1], q[2]]), lo, hi, f)).collect()
        }
        MaskShape::Color { samples, range } => {
            let before = before?;
            if samples.is_empty() {
                return None;
            }
            let reach = 0.04 + 0.4 * range.clamp(0.0, 100.0) / 100.0;
            before.iter().map(|q| colour(q, samples, reach)).collect()
        }
    };
    if mask.invert {
        for a in &mut alpha {
            *a = 1.0 - *a;
        }
    }
    Some(alpha)
}

/// The selection `coarse` (`w × h`) fitted to the edges of the picture `before`: a guided filter on the picture's light,
/// as wide as a few of the plane's cells (`cell`, in the buffer's pixels), so the selection's edge follows the
/// picture's within that reach and stays as it was where the picture is flat.
fn fit_edges(coarse: &[f32], before: &[[f32; 4]], w: usize, h: usize, cell: f64) -> Vec<f32> {
    if before.len() != w * h {
        return coarse.to_vec();
    }
    let radius = (cell * 1.5).round().clamp(2.0, 48.0) as usize;
    let light: Vec<f32> = before.iter().map(|q| luma([q[0], q[1], q[2]]).clamp(0.0, 1.0)).collect();
    super::guided_fast(&light, coarse, w, h, radius, 1e-3).into_iter().map(|a| a.clamp(0.0, 1.0)).collect()
}

/// A linear gradient at the point `(fx, fy)`: whole at `start`, gone at `end`, measured in pixels so it isn't
/// stretched by the picture's shape.
fn linear((fx, fy): (f64, f64), start: [f32; 2], end: [f32; 2], area: Area) -> f32 {
    let (sx, sy) = (f64::from(start[0]) * area.width, f64::from(start[1]) * area.height);
    let (ex, ey) = (f64::from(end[0]) * area.width, f64::from(end[1]) * area.height);
    let (dx, dy) = (ex - sx, ey - sy);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return 0.0;
    }
    let t = ((fx * area.width - sx) * dx + (fy * area.height - sy) * dy) / len2;
    1.0 - smoothstep(0.0, 1.0, t as f32)
}

/// A radial gradient at the point `(fx, fy)`.
fn radial((fx, fy): (f64, f64), center: [f32; 2], radius: [f32; 2], angle: f32, feather: f32, area: Area) -> f32 {
    let (dx, dy) = ((fx - f64::from(center[0])) * area.width, (fy - f64::from(center[1])) * area.height);
    let (sin, cos) = (-f64::from(angle)).to_radians().sin_cos();
    let (u, v) = (dx * cos - dy * sin, dx * sin + dy * cos);
    let (rx, ry) = ((f64::from(radius[0]) * area.width).max(1e-6), (f64::from(radius[1]) * area.height).max(1e-6));
    let e = ((u / rx).powi(2) + (v / ry).powi(2)).sqrt() as f32;
    let f = feather.clamp(0.0, 100.0) / 100.0;
    if f <= 0.0 { if e <= 1.0 { 1.0 } else { 0.0 } } else { 1.0 - smoothstep(1.0 - f, 1.0, e) }
}

/// The dabs of a brush laid down in order over the part `area` (`w × h`).
fn brush(dabs: &[BrushDab], w: usize, h: usize, area: Area) -> Vec<f32> {
    let mut alpha = vec![0.0f32; w * h];
    let long = area.long();
    for dab in dabs {
        let r = f64::from(dab.radius.max(0.0)) * long;
        if r < 0.25 {
            continue;
        }
        let (cx, cy) = (f64::from(dab.at[0]) * area.width - area.x, f64::from(dab.at[1]) * area.height - area.y);
        let (x0, x1) = (((cx - r).floor().max(0.0)) as usize, ((cx + r).ceil().max(0.0) as usize).min(w));
        let (y0, y1) = (((cy - r).floor().max(0.0)) as usize, ((cy + r).ceil().max(0.0) as usize).min(h));
        let feather = dab.feather.clamp(0.0, 100.0) / 100.0;
        let flow = dab.flow.clamp(0.0, 100.0) / 100.0;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = ((x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy) / r) as f32;
                if d >= 1.0 {
                    continue;
                }
                let k = flow * if feather <= 0.0 { 1.0 } else { 1.0 - smoothstep(1.0 - feather, 1.0, d) };
                let a = &mut alpha[y * w + x];
                *a = if dab.erase { *a * (1.0 - k) } else { *a + (1.0 - *a) * k };
            }
        }
    }
    alpha
}

/// How much a light `l` lies within `lo` … `hi`, fading over `f` past them.
fn luminance(l: f32, lo: f32, hi: f32, f: f32) -> f32 {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    smoothstep(lo - f, lo, l) * (1.0 - smoothstep(hi, hi + f, l))
}

/// How like the nearest of `samples` the colour `q` is, within `reach`.
fn colour(q: &[f32; 4], samples: &[[f32; 3]], reach: f32) -> f32 {
    let d = samples
        .iter()
        .map(|s| {
            let (dr, dg, db) = (q[0] - s[0], q[1] - s[1], q[2] - s[2]);
            (dr * dr + dg * dg + db * db).sqrt()
        })
        .fold(f32::MAX, f32::min);
    1.0 - smoothstep(reach * 0.5, reach, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_raw::types::LocalAdjust;
    use crate::camera_raw::{DevelopInputs, MaskPlane, NoPictureMasks, PictureMasks};

    /// An app that found the right half of the picture as the subject, on a plane 8 × 4.
    struct RightHalf;

    impl PictureMasks for RightHalf {
        fn mask(&self, _: AiMask) -> Option<MaskPlane> {
            MaskPlane::new((0..32).map(|i| if i % 8 < 4 { 0.0 } else { 1.0 }).collect(), 8, 4)
        }
    }

    /// The subject found on a small plane, blurred across the picture's edge when stretched to it, comes out sharp
    /// again at the edge: the guided filter fits it to the picture.
    #[test]
    fn a_found_subject_follows_the_pictures_edge() {
        let (w, h) = (64, 32);
        let picture: Vec<[f32; 4]> = (0..w * h).map(|i| if i % w < w / 2 { [0.1, 0.1, 0.1, 1.0] } else { [0.9, 0.9, 0.9, 1.0] }).collect();
        let mask = LocalMask::new("Subject", MaskShape::Subject);
        let job = DevelopJob { inputs: DevelopInputs::default(), float: false, masks: &RightHalf, area: Area::whole(w, h) };
        let coarse = selection(&mask, w, h, &job, None).expect("found");
        let fitted = selection(&mask, w, h, &job, Some(&picture)).expect("found");
        let row = (h / 2) * w;
        assert!(fitted[row + w / 2 - 2] < coarse[row + w / 2 - 2], "less selected just outside the edge");
        assert!(fitted[row + w / 2 + 1] > coarse[row + w / 2 + 1], "more selected just inside it");
    }

    /// A radial mask lifting exposure lightens inside its ellipse and leaves the corners; inverted, the other way;
    /// a brush dab erased again leaves nothing.
    #[test]
    fn a_radial_mask_changes_its_inside_only() {
        let (w, h) = (60, 40);
        let shape = MaskShape::Radial { center: [0.5, 0.5], radius: [0.2, 0.2], angle: 0.0, feather: 20.0 };
        let mut mask = LocalMask::new("Lighter", shape);
        mask.adjust = LocalAdjust { exposure: 1.0, ..LocalAdjust::default() };
        let mut p = CameraRaw { masks: vec![mask.clone()], ..CameraRaw::default() };
        let job = DevelopJob { inputs: DevelopInputs::default(), float: false, masks: &NoPictureMasks, area: Area::whole(w, h) };
        let grey = vec![[0.3f32, 0.3, 0.3, 1.0]; w * h];
        let mut px = grey.clone();
        apply(&mut px, w, h, (&p, &job), Some(&grey), &|| false);
        let (centre, corner) = ((h / 2) * w + w / 2, 0);
        assert!(px[centre][0] > grey[centre][0] + 0.05 && (px[corner][0] - grey[corner][0]).abs() < 1e-4);
        mask.invert = true;
        p.masks = vec![mask];
        let mut inverted = grey.clone();
        apply(&mut inverted, w, h, (&p, &job), Some(&grey), &|| false);
        assert!(inverted[corner][0] > grey[corner][0] + 0.05 && (inverted[centre][0] - grey[centre][0]).abs() < 1e-4);

        let painted =
            brush(&[BrushDab::new([0.5, 0.5], 0.1, 0.0, 100.0, false), BrushDab::new([0.5, 0.5], 0.1, 0.0, 100.0, true)], w, h, Area::whole(w, h));
        assert!(painted.iter().all(|a| *a == 0.0));
    }
}
