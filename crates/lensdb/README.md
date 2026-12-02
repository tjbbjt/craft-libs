# craft-lensdb

Lens correction profiles, moved from LightCraft so every Craft app reads them the same way.

- `LensDb::load_dir` reads lensfun-format XML files from a folder; `LensDb::lookup` finds a photo's profile from
  its EXIF (camera, lens, focal length) and gives the lens's name and its correction as DNG opcode polynomials
  (`craft_develop_model::EmbeddedLens`).
- `model`: the distortion (poly3, poly5, PTLens), lateral chromatic aberration (linear, poly3) and vignetting (pa)
  models, and their least-squares fit to the DNG polynomials.
- `download`: the database fetched at run time when the person asks, pinned to one lensfun commit by name, size
  and SHA-256, through the app's own HTTPS client; staged, then swapped in whole.

The lensfun database is CC BY-SA 3.0 and belongs to the lensfun contributors. It is never bundled with this crate,
an app or its repository: it is only read at run time from where the app downloaded it. The formats and formulas
come from lensfun's published documentation, the PanoTools wiki and the DNG specification; no lensfun code was
read.
