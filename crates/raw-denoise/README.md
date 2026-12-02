# craft-raw-denoise

Raw denoise before the demosaic, moved from LightCraft's `lightcraft-denoise-core`.

`denoise_builtin` cleans a Bayer mosaic (normalised, before white balance) and demosaics it in one step with the
built-in denoiser: the photo's noise is measured from the mosaic itself (variance = a · signal + b), the four planes
are cleaned together by block-matching collaborative filtering on variance-stabilised data, and the result is
demosaiced with edge-directed green and colour-difference red and blue. It needs no model and no download.

Around it: Bayer layouts and tile packing (`bayer`, `tiles`), the tiled run with scale matching, highlight
protection and blending (`run`), model manifests and licences (`manifest`, `licence`, `known`), bounded archives
(`archive`) and the cache file of a denoised picture (`product`). No neural-network or matrix backend is linked.
