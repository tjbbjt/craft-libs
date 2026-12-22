# craft-lensdb

Lens correction profiles, from LightCraft's `lightcraft-lensdb` at `6b74c302`.

- The radial models (distortion poly3 / poly5 / PTLens, transverse chromatic aberration linear / poly3, vignetting
  `pa`) and their conversion to the DNG opcode form a develop applies in one geometry resample: a radial warp
  polynomial (`WarpRectilinear`) and shading (`FixVignetteRadial`, or a lens's measured attenuation).
- `LensDb`: profiles read from lensfun-format XML files in a directory the user supplies, within this crate's
  limits. The lensfun database is CC-BY-SA; it is never bundled with the code or a binary, only read at run time
  from where the user put it.
- `LensDb::find_camera` / `LensDb::find_lens`: identification from Exif make, model and lens model, with mount and
  crop-factor handling.
- `Profile::correction`: the profile at a shot's focal length (and aperture and distance for vignetting) as a
  `craft_develop_model::EmbeddedLens`, which `craft_develop::optics` applies.

Sources are listed in the crate docs (`src/lib.rs`): the lensfun database format and formulas as lensfun documents
them (no lensfun code was read), the Panorama Tools distortion model, and the DNG specification.
