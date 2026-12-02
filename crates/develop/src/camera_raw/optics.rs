//! Optics: what the lens did to the picture, undone before every other stage. A lens profile's distortion (per colour
//! plane, so its lateral chromatic aberration goes too) and vignetting, each scaled by its amount; red and blue
//! scaled to meet green when Remove Chromatic Aberration is on and the profile has no planes of its own (the scales
//! measured on the picture, [`estimate_ca`]); and the hand-set distortion and vignetting.
//!
//! Geometry is about the centre of the whole picture, in half-diagonals (1 at a corner), so the stand-in, a part
//! developed at full size ([`correct`] with its [`Area`]) and the opened picture all agree. A pixel reads the source
//! where the lens put it (an inverse map) with bilinear sampling, edges held. The vignetting gain applies in linear
//! light, at the radius the pixel came from.

use super::types::LensCorrection;
use super::util::par_rows;
use super::{Area, Encoding, smoothstep};

/// How far the hand-set distortion bends at ±100: the radius factor at a corner.
const HAND_DISTORTION: f64 = 0.15;
/// Stops the hand-set vignetting lightens or darkens a corner at ±100.
const HAND_VIGNETTE_STOPS: f32 = 1.5;
/// The red and blue scales [`estimate_ca`] tries, each side of 1.
const CA_REACH: f32 = 0.003;
/// Steps of the scales tried.
const CA_STEPS: usize = 25;
/// Most edge points the measure reads.
const CA_POINTS: usize = 20_000;

/// The radius factors and gains of one correction, ready per pixel.
struct Lens {
    /// Per plane, the profile's radial factor polynomial (in r²), scaled by its amount; `None`, no profile warp.
    warp: Option<[[f64; 4]; 3]>,
    /// The profile's gain polynomial (in r²) scaled by its amount.
    vignette: Option<[f64; 5]>,
    /// Red and blue scales.
    ca: [f64; 2],
    /// The hand-set distortion's r² coefficient and the scale that keeps the corners on the picture.
    hand: (f64, f64),
    /// The hand-set vignetting: stops at a corner and where it starts.
    hand_vignette: (f32, f32),
}

impl Lens {
    fn new(c: &LensCorrection, ca: Option<[f32; 2]>) -> Self {
        let profile = c.profile.as_ref().filter(|_| c.profile_on);
        let amount_d = f64::from(c.profile_distortion.clamp(0.0, 200.0)) / 100.0;
        let amount_v = f64::from(c.profile_vignetting.clamp(0.0, 200.0)) / 100.0;
        let warp = profile.and_then(|p| p.warp).map(|planes| {
            // Without Remove Chromatic Aberration every plane follows green's.
            let planes = if c.remove_ca { planes } else { [planes[1]; 3] };
            planes.map(|[k0, k1, k2, k3]| [1.0 + (k0 - 1.0) * amount_d, k1 * amount_d, k2 * amount_d, k3 * amount_d])
        });
        let vignette = profile.and_then(|p| p.vignette).map(|k| k.map(|v| v * amount_v));
        let own_planes = profile.and_then(|p| p.warp).is_some();
        let ca = match ca.filter(|_| c.remove_ca && !own_planes) {
            Some([r, b]) => [f64::from(r), f64::from(b)],
            None => [1.0, 1.0],
        };
        let k = -f64::from(c.distortion.clamp(-100.0, 100.0)) / 100.0 * HAND_DISTORTION;
        // A factor above 1 at a corner would read past the picture: the whole map is scaled so the corner reads the corner.
        let corner = 1.0 + k;
        let hand = (k, if corner > 1.0 { 1.0 / corner } else { 1.0 });
        let hand_vignette = (c.vignetting.clamp(-100.0, 100.0) / 100.0 * HAND_VIGNETTE_STOPS, c.vignette_midpoint.clamp(0.0, 100.0) / 100.0 * 0.9);
        Self { warp, vignette, ca, hand, hand_vignette }
    }

    /// The radius factor of plane `ch` at radius² `r2`.
    fn factor(&self, ch: usize, r2: f64) -> f64 {
        let profile = self.warp.map_or(1.0, |planes| {
            let [k0, k1, k2, k3] = planes[ch];
            k0 + r2 * (k1 + r2 * (k2 + r2 * k3))
        });
        let ca = match ch {
            0 => self.ca[0],
            2 => self.ca[1],
            _ => 1.0,
        };
        let (k, keep) = self.hand;
        profile * ca * (1.0 + k * r2) * keep
    }

    /// The gain at source radius² `r2`.
    fn gain(&self, r2: f64) -> f32 {
        let profile = self.vignette.map_or(1.0, |[k0, k1, k2, k3, k4]| 1.0 + r2 * (k0 + r2 * (k1 + r2 * (k2 + r2 * (k3 + r2 * k4)))));
        let (stops, start) = self.hand_vignette;
        let hand = if stops == 0.0 { 1.0 } else { (stops * smoothstep(start, 1.0, r2.sqrt() as f32)).exp2() };
        (profile.max(0.05) as f32) * hand
    }

    fn moves(&self) -> bool {
        self.warp.is_some() || self.ca != [1.0, 1.0] || self.hand.0 != 0.0
    }
}

/// Undoes the lens on the whole picture `px` (`w × h`, display-encoded in `enc`).
pub(super) fn apply(px: &mut [[f32; 4]], w: usize, h: usize, c: &LensCorrection, enc: Encoding) {
    if w < 2 || h < 2 {
        return;
    }
    let ca = if c.remove_ca && c.ca_scale.is_none() { Some(estimate_ca(px, w, h)) } else { c.ca_scale };
    let lens = Lens::new(c, ca);
    let source = px.to_vec();
    let read = |x: f32, y: f32, ch: usize| sample(&source, w, h, x, y, ch);
    run(px, w, h, Area::whole(w, h), &lens, enc, &read);
}

/// Undoes the lens on `out`, the part `area` of a picture (`w × h` of it), reading the source through `read` (a point
/// in the part's own pixels, centres at whole numbers, often past its edges; and the channel): a part developed at
/// full size reads past its own edges.
pub fn correct(out: &mut [[f32; 4]], w: usize, h: usize, area: Area, c: &LensCorrection, gamma: f32, read: &(dyn Fn(f32, f32, usize) -> f32 + Sync)) {
    if w == 0 || h == 0 || c.is_neutral() {
        return;
    }
    let lens = Lens::new(c, c.ca_scale);
    run(out, w, h, area, &lens, Encoding::of(gamma), read);
}

fn run(out: &mut [[f32; 4]], w: usize, h: usize, area: Area, lens: &Lens, enc: Encoding, read: &(dyn Fn(f32, f32, usize) -> f32 + Sync)) {
    let (cx, cy) = (area.width / 2.0, area.height / 2.0);
    let radius = (area.width.hypot(area.height) / 2.0).max(1.0);
    let moves = lens.moves();
    par_rows(out, w, 1, |y, row| {
        for (x, q) in row.iter_mut().enumerate() {
            let (fx, fy) = (area.x + x as f64 + 0.5, area.y + y as f64 + 0.5);
            let (dx, dy) = ((fx - cx) / radius, (fy - cy) / radius);
            let r2 = dx * dx + dy * dy;
            for ch in 0..3 {
                if moves {
                    let f = lens.factor(ch, r2);
                    let (sx, sy) = (cx + dx * f * radius - area.x - 0.5, cy + dy * f * radius - area.y - 0.5);
                    q[ch] = read(sx as f32, sy as f32, ch);
                }
            }
            let source_r2 = r2 * lens.factor(1, r2).powi(2);
            let gain = lens.gain(source_r2);
            if gain != 1.0 {
                for v in q.iter_mut().take(3) {
                    *v = enc.encode(enc.decode(*v) * gain);
                }
            }
        }
    });
}

/// Bilinear sample of channel `ch` of `px` (`w × h`) at `x`, `y` (pixel centres at whole numbers), edges held.
pub(super) fn sample(px: &[[f32; 4]], w: usize, h: usize, x: f32, y: f32, ch: usize) -> f32 {
    let x = if x.is_finite() { x.clamp(0.0, (w - 1) as f32) } else { 0.0 };
    let y = if y.is_finite() { y.clamp(0.0, (h - 1) as f32) } else { 0.0 };
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let at = |xx: usize, yy: usize| px[yy * w + xx][ch];
    let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
    let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
    top + (bottom - top) * ty
}

/// The red and blue scales about the centre that best meet green on the picture `px` (`w × h`): at the strongest
/// edges away from the centre, the radial slope of each plane is compared with green's at a range of scales, and the
/// scale whose slopes follow green's most closely wins. `[1, 1]` for a picture with no edges to read.
pub fn estimate_ca(px: &[[f32; 4]], w: usize, h: usize) -> [f32; 2] {
    if w < 16 || h < 16 {
        return [1.0, 1.0];
    }
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let radius = (w as f32).hypot(h as f32) / 2.0;
    // The edge points: a grid, keeping those away from the centre whose green changes most along the radius.
    let step = ((w * h) as f32 / (CA_POINTS as f32 * 4.0)).sqrt().max(1.0) as usize;
    let mut points: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    for y in (2..h - 2).step_by(step) {
        for x in (2..w - 2).step_by(step) {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let r = dx.hypot(dy);
            if r < radius * 0.3 {
                continue;
            }
            let (ux, uy) = (dx / r, dy / r);
            let g = radial_slope((px, w, h), [x as f32, y as f32], [ux, uy], 1);
            if g.abs() > 0.02 {
                points.push((x as f32, y as f32, ux, uy, g));
            }
        }
    }
    if points.len() < 32 {
        return [1.0, 1.0];
    }
    points.sort_by(|a, b| b.4.abs().total_cmp(&a.4.abs()));
    points.truncate(CA_POINTS);
    let best = |ch: usize| {
        let mut best = (1.0f32, f32::MIN);
        for k in 0..CA_STEPS {
            let s = 1.0 - CA_REACH + 2.0 * CA_REACH * k as f32 / (CA_STEPS - 1) as f32;
            let score = correlation(points.iter().map(|&(x, y, ux, uy, g)| {
                let (sx, sy) = (cx + (x - cx) * s, cy + (y - cy) * s);
                (g, radial_slope((px, w, h), [sx, sy], [ux, uy], ch))
            }));
            if score > best.1 {
                best = (s, score);
            }
        }
        // A plane drawn larger than green is read from further out: the scale is its factor.
        best.0
    };
    [best(0), best(2)]
}

/// The slope of channel `ch` of the picture `(px, w, h)` along the unit direction `[ux, uy]` at `[x, y]`.
fn radial_slope((px, w, h): (&[[f32; 4]], usize, usize), [x, y]: [f32; 2], [ux, uy]: [f32; 2], ch: usize) -> f32 {
    sample(px, w, h, x + ux, y + uy, ch) - sample(px, w, h, x - ux, y - uy, ch)
}

/// The correlation of the pairs.
fn correlation(pairs: impl Iterator<Item = (f32, f32)>) -> f32 {
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (a, b) in pairs {
        let (a, b) = (f64::from(a), f64::from(b));
        n += 1.0;
        sa += a;
        sb += b;
        saa += a * a;
        sbb += b * b;
        sab += a * b;
    }
    if n < 2.0 {
        return 0.0;
    }
    let cov = sab - sa * sb / n;
    let var = (saa - sa * sa / n) * (sbb - sb * sb / n);
    if var <= 0.0 { 0.0 } else { (cov / var.sqrt()) as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_raw::types::LensProfile;

    fn grid(w: usize, h: usize) -> Vec<[f32; 4]> {
        (0..w * h).map(|i| if ((i % w) / 8 + (i / w) / 8) % 2 == 0 { [0.8, 0.8, 0.8, 1.0] } else { [0.2, 0.2, 0.2, 1.0] }).collect()
    }

    /// A profile that pulls the corners in moves them and leaves the centre; its vignetting lightens the corners more
    /// than the centre; at no amount nothing changes.
    #[test]
    fn a_profile_moves_the_corners_and_lightens_them() {
        let (w, h) = (64, 48);
        let before = grid(w, h);
        let profile = LensProfile::new("Test 12mm", Some([[1.0, -0.05, 0.0, 0.0]; 3]), Some([0.4, 0.0, 0.0, 0.0, 0.0]));
        let c = LensCorrection { profile_on: true, profile: Some(profile), ..LensCorrection::default() };
        let mut after = before.clone();
        apply(&mut after, w, h, &c, Encoding::of(0.0));
        let centre = (h / 2) * w + w / 2;
        assert!((after[centre][0] - before[centre][0]).abs() < 0.05, "the centre stays");
        let flat = vec![[0.5, 0.5, 0.5, 1.0]; w * h];
        let mut lit = flat.clone();
        apply(&mut lit, w, h, &c, Encoding::of(0.0));
        assert!(lit[0][0] > lit[centre][0] + 0.02, "the corner is lifted more than the centre");
        let off = LensCorrection { profile_distortion: 0.0, profile_vignetting: 0.0, ..c };
        let mut same = flat.clone();
        apply(&mut same, w, h, &off, Encoding::of(0.0));
        assert!(same.iter().zip(&flat).all(|(a, b)| (a[0] - b[0]).abs() < 1e-4));
    }

    /// A red plane drawn a little larger than green is found larger.
    #[test]
    fn the_measure_finds_red_drawn_larger() {
        let (w, h) = (240, 160);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let at = |x: f32, y: f32| if ((x / 9.0).floor() + (y / 9.0).floor()) as i64 % 2 == 0 { 0.85 } else { 0.15 };
        let px: Vec<[f32; 4]> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                let s = 1.0 / 1.002;
                [at(cx + (x - cx) * s, cy + (y - cy) * s), at(x, y), at(x, y), 1.0]
            })
            .collect();
        let [r, b] = estimate_ca(&px, w, h);
        assert!(r > 1.0005, "red read from further out: {r}");
        assert!((b - 1.0).abs() < 0.001, "blue as green: {b}");
    }
}
