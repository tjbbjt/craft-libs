# craft-raw-denoise

Raw denoise before the demosaic, moved from LightCraft's `lightcraft-denoise-core` and `lightcraft-denoise`.

`denoise_builtin` cleans a Bayer mosaic (normalised, before white balance) and demosaics it in one step with the
built-in denoiser: the photo's noise is measured from the mosaic itself (variance = a · signal + b), the four planes
are cleaned together by block-matching collaborative filtering on variance-stabilised data, and the result is
demosaiced with edge-directed green and colour-difference red and blue. It needs no model and no download.

Around it: Bayer layouts and tile packing (`bayer`, `tiles`), the tiled run with scale matching, highlight
protection and blending (`run`), model manifests and licences (`manifest`, `licence`, `known`), bounded archives
(`archive`) and the cache file of a denoised picture (`product`).

With the `runtime` feature, `denoise_with_model` runs a denoise model instead: `onnx` reads the model file (bounded,
treated as hostile), `net` checks the network, and `runtime::CpuRunner` runs it on the processor with a pure-Rust
matrix backend (`faer-core`, MIT), each tile on threads of its own. No model is part of a Craft app: the user brings
one (an `.onnx` with a `denoise-model.json` beside it) or downloads one `known` lists after accepting its terms.
