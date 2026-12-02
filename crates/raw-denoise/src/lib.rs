//! Raw denoise: a mosaic cleaned and demosaiced in one step, before the rest of the develop sees it. Model metadata,
//! bounded archive and cache formats, Bayer tiling and blending, and the built-in denoiser ([`builtin`]: block-matching
//! collaborative filtering with the noise measured from each photo) that runs out of the box with no model.
//! No neural-network or matrix backend is linked.
//!
//! Moved from LightCraft's `lightcraft-denoise-core`, so every Craft app denoises raws the same way.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
pub mod archive;
pub mod bayer;
pub mod bm3d;
pub mod builtin;
pub mod hash;
pub mod known;
pub mod licence;
pub mod manifest;
pub mod nlm;
pub mod product;
pub mod run;
pub mod tiles;

pub use manifest::{DenoiserManifest, Domain, Gain, ManifestError};
pub use run::{Control, Error, Params, TileRunner, denoise_bayer};

/// Denoises and demosaics `mosaic` (`width × height` samples, normalised so white is 1, before white balance) laid
/// out as `layout`, with the built-in denoiser and the photo's noise measured from the mosaic itself; samples at or
/// above `clip` keep their value. Gives camera RGB at the mosaic's resolution.
pub fn denoise_builtin(
    mosaic: &[f32],
    width: usize,
    height: usize,
    layout: bayer::Layout,
    clip: Option<f32>,
    ctl: &Control<'_>,
) -> Result<craft_develop::raster::Rgb32f, Error> {
    let runner = match builtin::measure_noise(mosaic, width, height) {
        Some(noise) => builtin::Builtin::with_noise(noise),
        None => builtin::Builtin::default(),
    };
    let params = Params {
        tile: builtin::TILE as usize,
        overlap: builtin::OVERLAP as usize,
        gain: Gain::None,
        clip,
        parallel: rayon::current_num_threads().max(1),
    };
    denoise_bayer(mosaic, width, height, layout, &runner, &params, ctl)
}
