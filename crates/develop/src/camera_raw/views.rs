//! What the preview shows in place of the picture while a Detail slider is dragged with Alt held, or while a mask is
//! picked: a grey picture of what the slider acts on, or the mask over the picture.
//!
//! - Sharpening's Amount and luminance noise reduction: the picture in grey, so the detail shows without its colour.
//! - Radius and Detail: the edges sharpening adds, on middle grey.
//! - Masking: where sharpening applies, white, and where Masking holds it back, black.
//! - A mask: its selection laid over the picture in a colour.

use super::spatial::gauss_radii;
use super::types::LocalMask;
use super::util::par_rows;
use super::{CameraRaw, DevelopJob, box_means, luma, smoothstep};

/// What the preview shows in place of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DevelopView {
    /// Sharpening's Amount: the picture in grey.
    SharpenAmount,
    /// Sharpening's Radius: the edges it adds.
    SharpenRadius,
    /// Sharpening's Detail: the edges it adds.
    SharpenDetail,
    /// Sharpening's Masking: where it applies.
    SharpenMasking,
    /// Luminance noise reduction: the picture in grey.
    NoiseLuminance,
    /// The mask at this index laid over the picture.
    Mask(usize),
}

/// Turns the developed picture `px` (`w × h`) into `view` of it, with the settings `p`.
pub fn show(px: &mut [[f32; 4]], w: usize, h: usize, p: &CameraRaw, job: &DevelopJob<'_>, view: DevelopView) {
    if w == 0 || h == 0 {
        return;
    }
    match view {
        DevelopView::SharpenAmount | DevelopView::NoiseLuminance => grey(px),
        DevelopView::SharpenRadius | DevelopView::SharpenDetail => edges(px, w, h, p, job),
        DevelopView::SharpenMasking => masking(px, w, h, p, job),
        DevelopView::Mask(at) => {
            if let Some(mask) = p.masks.get(at) {
                overlay(px, w, h, mask, job);
            }
        }
    }
}

fn grey(px: &mut [[f32; 4]]) {
    for q in px {
        let l = luma([q[0], q[1], q[2]]);
        q[..3].fill(l);
    }
}

/// The edges sharpening adds at its radius and detail, on middle grey.
fn edges(px: &mut [[f32; 4]], w: usize, h: usize, p: &CameraRaw, job: &DevelopJob<'_>) {
    let ps = job.inputs.pixel_scale.clamp(0.01, 1.0);
    let y: Vec<f32> = px.iter().map(|q| luma([q[0], q[1], q[2]])).collect();
    let blur = box_means(&y, w, h, &gauss_radii((p.sharpen_radius.clamp(0.5, 3.0) * ps).max(0.3)));
    let det = super::sharpening_detail(p.sharpen_detail);
    let (limit, scale) = (0.03 + det * 0.3, 0.5 + 0.5 * det);
    par_rows(px, w, 1, |row_y, row| {
        for (x, q) in row.iter_mut().enumerate() {
            let i = row_y * w + x;
            let v = 0.5 + (y[i] - blur[i]).clamp(-limit, limit) * scale * 4.0;
            q[..3].fill(v.clamp(0.0, 1.0));
        }
    });
}

/// Where sharpening applies: its Masking's edge mask, white where it sharpens.
fn masking(px: &mut [[f32; 4]], w: usize, h: usize, p: &CameraRaw, job: &DevelopJob<'_>) {
    let ps = job.inputs.pixel_scale.clamp(0.01, 1.0);
    let y: Vec<f32> = px.iter().map(|q| luma([q[0], q[1], q[2]])).collect();
    let t = p.sharpen_masking.clamp(0.0, 100.0) / 100.0 * 0.08;
    if t <= 0.0 {
        for q in px.iter_mut() {
            q[..3].fill(1.0);
        }
        return;
    }
    let s = box_means(&y, w, h, &gauss_radii(ps.max(0.5)));
    par_rows(px, w, 1, |yy, row| {
        for (x, q) in row.iter_mut().enumerate() {
            let gx = s[yy * w + (x + 1).min(w - 1)] - s[yy * w + x.saturating_sub(1)];
            let gy = s[(yy + 1).min(h - 1) * w + x] - s[yy.saturating_sub(1) * w + x];
            q[..3].fill(smoothstep(t * 0.5, t + 1e-4, gx.hypot(gy)));
        }
    });
}

/// The selection of `mask` laid over the picture in red, half strength.
fn overlay(px: &mut [[f32; 4]], w: usize, h: usize, mask: &LocalMask, job: &DevelopJob<'_>) {
    let Some(alpha) = super::masks::selection(mask, w, h, job, Some(&px.to_vec())) else { return };
    const TINT: [f32; 3] = [0.95, 0.15, 0.2];
    for (q, a) in px.iter_mut().zip(alpha) {
        let k = a * 0.5;
        for c in 0..3 {
            q[c] += (TINT[c] - q[c]) * k;
        }
    }
}
