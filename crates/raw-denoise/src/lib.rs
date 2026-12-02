//! Raw denoise: a mosaic cleaned and demosaiced in one step, before the rest of the develop sees it. Model metadata,
//! bounded archive and cache formats, Bayer tiling and blending, and the built-in denoiser ([`builtin`]: block-matching
//! collaborative filtering with the noise measured from each photo) that runs out of the box with no model.
//!
//! With the `runtime` feature, a denoise model the user brings or downloads runs too: [`onnx`] reads its network
//! (bounded, hostile input), [`net`] checks it, and [`runtime::CpuRunner`] runs it on the processor with a pure-Rust
//! matrix backend ([`denoise_with_model`]). No model is part of a Craft app.
//!
//! Moved from LightCraft's `lightcraft-denoise-core` and `lightcraft-denoise`, so every Craft app denoises raws the
//! same way.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
pub mod archive;
pub mod bayer;
pub mod bm3d;
pub mod builtin;
#[cfg(feature = "runtime")]
pub mod cpu;
pub mod hash;
pub mod installed;
pub mod known;
pub mod licence;
pub mod manifest;
pub mod net;
pub mod nlm;
pub mod onnx;
mod onnx_proto;
pub mod product;
pub mod reference;
pub mod run;
#[cfg(feature = "runtime")]
pub mod runtime;
#[doc(hidden)]
pub mod synthetic;
mod synthetic_proto;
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

/// The stack each thread running a model gets: the runner recurses through the network's graph.
#[cfg(feature = "runtime")]
pub const MODEL_STACK: usize = 16 << 20;

/// Memory the tiles running at once may take together.
#[cfg(feature = "runtime")]
const MODEL_MEMORY: usize = 4 << 30;

/// Denoises and demosaics `mosaic` (`width × height` samples, normalised so white is 1, before white balance) laid
/// out as `layout` with the denoise `model`; samples at or above `clip` keep their value. The tiles run on threads of
/// the model's own (as many as the processor has, fewer when a tile needs much memory), so the caller's threads are
/// left free. Gives camera RGB at the mosaic's resolution.
#[cfg(feature = "runtime")]
pub fn denoise_with_model(
    mosaic: &[f32],
    width: usize,
    height: usize,
    layout: bayer::Layout,
    clip: Option<f32>,
    model: &runtime::CpuRunner,
    ctl: &Control<'_>,
) -> Result<craft_develop::raster::Rgb32f, Error> {
    let manifest = model.manifest();
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let parallel = (MODEL_MEMORY / model.bytes_per_tile().max(1)).clamp(1, threads);
    let params = Params { tile: manifest.tile as usize, overlap: manifest.overlap as usize, gain: manifest.gain, clip, parallel };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(parallel)
        .stack_size(MODEL_STACK)
        .thread_name(|i| format!("denoise-{i}"))
        .build()
        .map_err(|e| Error::Runtime(format!("could not start the denoise threads: {e}")))?;
    pool.install(|| denoise_bayer(mosaic, width, height, layout, model, &params, ctl))
}
