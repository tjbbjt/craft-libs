//! The RAW Develop settings: the typed session of the Camera Raw filter, without egui.

use serde::{Deserialize, Serialize};

/// One colour grading wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GradeWheel {
    /// Degrees 0..360.
    pub hue: f32,
    /// 0..=100.
    pub sat: f32,
    /// -100..=100.
    pub lum: f32,
}

/// What the vignette protects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VignetteStyle {
    /// Colour priority.
    ColorPriority,
    /// Paint overlay.
    PaintOverlay,
    /// Highlight priority; a stored name outside the three reads as this one (serde's fallback is the last variant).
    #[default]
    #[serde(other)]
    HighlightPriority,
}

/// Most points a point curve accepts from commands and the control channel.
pub const MAX_CURVE_POINTS: usize = 16;

/// The demosaic algorithm a raw is opened with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Demosaic {
    /// Adaptive homogeneity-directed.
    Ahd,
    /// Modified high-contrast.
    Mhc,
    /// Bilinear.
    Bilinear,
    /// Denoised while demosaicing: the sensor's noise measured and cleaned before the colours are filled in. Slower.
    Denoise,
}

/// One Point Color sample: the colour picked on the picture and what it does to the colours like it. The colour is
/// kept as picked (display RGB, 0 … 1), so the develop finds it the way it finds every colour; the shifts and the
/// variance are −100 … 100, the range 0 … 100 (how far from the colour the change reaches).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct PointColorSample {
    /// The colour picked.
    pub rgb: [f32; 3],
    /// Turns the colours' hue.
    pub hue_shift: f32,
    /// Makes them purer or greyer.
    pub sat_shift: f32,
    /// Makes them lighter or darker.
    pub lum_shift: f32,
    /// Spreads the colours within the range apart (+) or draws them towards the colour picked (−), evening it out.
    pub variance: f32,
    /// How far from the colour picked the change reaches.
    pub range: f32,
}

impl Default for PointColorSample {
    fn default() -> Self {
        Self { rgb: [0.5; 3], hue_shift: 0.0, sat_shift: 0.0, lum_shift: 0.0, variance: 0.0, range: 50.0 }
    }
}

impl PointColorSample {
    /// A sample of the colour `rgb` that changes nothing yet.
    pub fn new(rgb: [f32; 3]) -> Self {
        Self { rgb, ..Self::default() }
    }

    /// Whether it changes nothing.
    pub fn is_neutral(&self) -> bool {
        self.hue_shift == 0.0 && self.sat_shift == 0.0 && self.lum_shift == 0.0 && self.variance == 0.0
    }
}

/// Most Point Color samples the settings hold.
pub const MAX_POINT_COLORS: usize = 8;

/// The settings the RAW Develop workspace edits and the develop reads: the field set and serde names of PhotoCraft's
/// `CameraRaw`, without its three develop inputs (`seed`, `pixel_scale`, `encoding_gamma`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct RawDevelopSettings {
    // Basic
    /// The temperature.
    pub temperature: f32,
    /// The tint.
    pub tint: f32,
    /// The exposure.
    pub exposure: f32,
    /// The contrast.
    pub contrast: f32,
    /// The highlights.
    pub highlights: f32,
    /// The shadows.
    pub shadows: f32,
    /// The whites.
    pub whites: f32,
    /// The blacks.
    pub blacks: f32,
    /// The texture.
    pub texture: f32,
    /// The clarity.
    pub clarity: f32,
    /// The dehaze.
    pub dehaze: f32,
    /// The vibrance.
    pub vibrance: f32,
    /// The saturation.
    pub saturation: f32,
    // Tone curve
    /// The curve highlights.
    pub curve_highlights: f32,
    /// The curve lights.
    pub curve_lights: f32,
    /// The curve darks.
    pub curve_darks: f32,
    /// The curve shadows.
    pub curve_shadows: f32,
    /// Region splits (percent).
    pub curve_splits: [f32; 3],
    /// Point curves as `[input, output]` in 0..=255 (empty = linear).
    pub point_curve: Vec<[f32; 2]>,
    /// The point curve red.
    pub point_curve_red: Vec<[f32; 2]>,
    /// The point curve green.
    pub point_curve_green: Vec<[f32; 2]>,
    /// The point curve blue.
    pub point_curve_blue: Vec<[f32; 2]>,
    // Color mixer: red, orange, yellow, green, aqua, blue, purple, magenta.
    /// The hsl hue.
    pub hsl_hue: [f32; 8],
    /// The hsl sat.
    pub hsl_sat: [f32; 8],
    /// The hsl lum.
    pub hsl_lum: [f32; 8],
    // Color grading
    /// The grade shadows.
    pub grade_shadows: GradeWheel,
    /// The grade midtones.
    pub grade_midtones: GradeWheel,
    /// The grade highlights.
    pub grade_highlights: GradeWheel,
    /// The grade global.
    pub grade_global: GradeWheel,
    /// The grade blending.
    pub grade_blending: f32,
    /// The grade balance.
    pub grade_balance: f32,
    // Detail
    /// The sharpen amount.
    pub sharpen_amount: f32,
    /// The sharpen radius.
    pub sharpen_radius: f32,
    /// The sharpen detail.
    pub sharpen_detail: f32,
    /// The sharpen masking.
    pub sharpen_masking: f32,
    /// The noise luminance.
    pub noise_luminance: f32,
    /// The noise luminance detail.
    pub noise_luminance_detail: f32,
    /// The noise color.
    pub noise_color: f32,
    /// The noise color detail.
    pub noise_color_detail: f32,
    /// Luminance noise reduction's contrast: how much of the mid-sized contrast the smoothing takes away comes back
    /// (0 … 100, 0 none).
    pub noise_luminance_contrast: f32,
    /// Colour noise reduction's smoothness: above the middle (50) larger colour blotches are evened out too, below it
    /// more of the colour's own variation stays (0 … 100).
    pub noise_color_smoothness: f32,
    // Effects
    /// The grain amount.
    pub grain_amount: f32,
    /// The grain size.
    pub grain_size: f32,
    /// The grain roughness.
    pub grain_roughness: f32,
    /// The vignette amount.
    pub vignette_amount: f32,
    /// The vignette midpoint.
    pub vignette_midpoint: f32,
    /// The vignette roundness.
    pub vignette_roundness: f32,
    /// The vignette feather.
    pub vignette_feather: f32,
    /// The vignette highlights.
    pub vignette_highlights: f32,
    /// The vignette style.
    pub vignette_style: VignetteStyle,
    // Calibration
    /// Shadows › Tint: −100 (green) … 100 (magenta), strongest in the darkest tones.
    pub shadow_tint: f32,
    /// Red, Green and Blue Primary › Hue: −100 … 100, the primary turned towards its neighbours.
    pub calibration_hue: [f32; 3],
    /// Red, Green and Blue Primary › Saturation: −100 (grey) … 100 (purer).
    pub calibration_sat: [f32; 3],
    // Black and white
    /// The picture is turned grey after the Color Mixer, each colour's grey set by `gray_mix`.
    pub convert_to_grayscale: bool,
    /// How light each band turns in black and white (red, orange, yellow, green, aqua, blue, purple, magenta):
    /// −100 (darker) … 100 (lighter).
    pub gray_mix: [f32; 8],
    /// Point Color: up to [`MAX_POINT_COLORS`] colours picked on the picture, each with its own change, applied after
    /// the Color Mixer (not in black and white).
    pub point_colors: Vec<PointColorSample>,
    /// The part of the picture a raw opens as: left, top, right and bottom as fractions of the straightened frame's
    /// width and height (`[0, 0, 1, 1]` keeps it all). Applied when the raw opens; a filter has none.
    pub crop: [f32; 4],
    /// Straighten: the degrees the picture turns clockwise inside the frame before the crop, −45 … 45.
    pub straighten: f32,
    /// Quarter turns clockwise of the cropped picture, 0 … 3.
    pub quarter_turns: u8,
    /// Optics: the lens profile's corrections and the hand-set ones.
    pub lens: LensCorrection,
    /// The profile the picture starts from.
    pub look: Look,
    /// Glow.
    pub glow: Glow,
    /// Lens Blur.
    pub lens_blur: LensBlur,
    /// The masks, each a part of the picture with its own change, in the order they apply.
    pub masks: Vec<LocalMask>,
}

/// A lens profile found for one photo: the lens's name, its distortion per colour plane (so it carries the lens's
/// lateral chromatic aberration too) and its vignetting, as radial polynomials about the picture's centre. Radii are
/// in half-diagonals of the picture (1 at a corner). The app finds it (a lens database looked up by the lens the
/// photo names) and fills it in before each develop; the settings people keep don't carry it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct LensProfile {
    /// The lens, as the database names it.
    pub name: String,
    /// Per plane (red, green, blue) `[k0, k1, k2, k3]`: the pixel at radius `r` is read from radius
    /// `r · (k0 + k1 r² + k2 r⁴ + k3 r⁶)`.
    pub warp: Option<[[f64; 4]; 3]>,
    /// The gain that undoes the vignetting, `1 + k0 r² + k1 r⁴ + k2 r⁶ + k3 r⁸ + k4 r¹⁰`, in linear light.
    pub vignette: Option<[f64; 5]>,
}

impl LensProfile {
    /// A profile named `name` with the given distortion and vignetting.
    pub fn new(name: impl Into<String>, warp: Option<[[f64; 4]; 3]>, vignette: Option<[f64; 5]>) -> Self {
        Self { name: name.into(), warp, vignette }
    }
}

/// The Optics section: the lens profile's corrections and the hand-set ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct LensCorrection {
    /// Use Profile Corrections: the profile found for the lens straightens its distortion and evens its vignetting.
    pub profile_on: bool,
    /// The profile, as the app found it for this photo (`None`: none found, or not looked up).
    pub profile: Option<LensProfile>,
    /// How much of the profile's distortion correction applies, 0 … 200 (100 all of it).
    pub profile_distortion: f32,
    /// How much of the profile's vignetting correction applies, 0 … 200.
    pub profile_vignetting: f32,
    /// Remove Chromatic Aberration: red and blue are scaled to meet green, by the profile's planes when it has them,
    /// else by the scales the picture shows.
    pub remove_ca: bool,
    /// The red and blue scales about the centre that meet green, as the picture shows them (the app measures them
    /// once; `None` measures them on the pixels developed).
    pub ca_scale: Option<[f32; 2]>,
    /// Distortion by hand, −100 … 100: above 0 straightens barrel distortion, below 0 pincushion.
    pub distortion: f32,
    /// Vignetting by hand, −100 … 100: above 0 lightens the corners, below 0 darkens them.
    pub vignetting: f32,
    /// Where the hand-set vignetting starts, 0 … 100 of the way from the centre to a corner.
    pub vignette_midpoint: f32,
}

impl Default for LensCorrection {
    fn default() -> Self {
        Self {
            profile_on: false,
            profile: None,
            profile_distortion: 100.0,
            profile_vignetting: 100.0,
            remove_ca: false,
            ca_scale: None,
            distortion: 0.0,
            vignetting: 0.0,
            vignette_midpoint: 50.0,
        }
    }
}

impl LensCorrection {
    /// Whether it leaves the picture as it is.
    pub fn is_neutral(&self) -> bool {
        let profile = self.profile_on && self.profile.as_ref().is_some_and(|p| p.warp.is_some() || p.vignette.is_some());
        !profile && !self.remove_ca && self.distortion == 0.0 && self.vignetting == 0.0
    }
}

/// A profile: the picture's starting look, before the sliders. Camera is the raw as it was decoded (matched to the
/// camera's own rendering where the file allows); the others are PhotoCraft's own looks over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum LookProfile {
    /// The raw as decoded.
    #[default]
    Camera,
    /// Lower contrast and quieter colour, for a flat start.
    Neutral,
    /// More contrast and purer colour.
    Vivid,
    /// Greens and blues deepened, more contrast.
    Landscape,
    /// Softer contrast, skin tones kept warm and even.
    Portrait,
    /// Black and white, with a little more contrast.
    Monochrome,
}

impl LookProfile {
    /// Every profile, in the select's order.
    pub const ALL: [Self; 6] = [Self::Camera, Self::Neutral, Self::Vivid, Self::Landscape, Self::Portrait, Self::Monochrome];
}

/// The profile and how strongly it applies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct Look {
    /// The profile.
    pub profile: LookProfile,
    /// Its strength, 0 … 200 (100 as made).
    pub amount: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self { profile: LookProfile::Camera, amount: 100.0 }
    }
}

impl Look {
    /// Whether it leaves the picture as it is.
    pub fn is_neutral(&self) -> bool {
        self.profile == LookProfile::Camera || self.amount == 0.0
    }
}

/// Glow: the bright parts of the picture spread into a soft light around them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct Glow {
    /// How strong, 0 … 100.
    pub amount: f32,
    /// How far it spreads, 0 … 100.
    pub size: f32,
    /// How bright a part must be to glow, 0 … 100.
    pub threshold: f32,
}

impl Default for Glow {
    fn default() -> Self {
        Self { amount: 0.0, size: 50.0, threshold: 70.0 }
    }
}

/// What Lens Blur keeps sharp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum BlurFocus {
    /// The picture's subject, as the app finds it.
    #[default]
    Subject,
    /// A point of the picture ([`LensBlur::point`]).
    Point,
}

/// Lens Blur: a shallow depth of field made after the fact. With no depth in a photo, the focus is sharp and the
/// blur grows with the distance from it in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct LensBlur {
    /// How much blur, 0 … 100 (100: a disc 3 % of the long edge across).
    pub amount: f32,
    /// What stays sharp.
    pub focus: BlurFocus,
    /// The point in focus when `focus` is [`BlurFocus::Point`], as fractions of the width and height.
    pub point: [f32; 2],
    /// How far from the focus the blur reaches its full size, 0 … 100.
    pub transition: f32,
    /// How much brighter the highlights spread, 0 … 100: bright points become discs.
    pub boost: f32,
}

impl Default for LensBlur {
    fn default() -> Self {
        Self { amount: 0.0, focus: BlurFocus::Subject, point: [0.5, 0.5], transition: 30.0, boost: 50.0 }
    }
}

/// One dab of a brush mask: where, how big and how it paints.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct BrushDab {
    /// The centre, as fractions of the width and height.
    pub at: [f32; 2],
    /// The radius, as a fraction of the long edge.
    pub radius: f32,
    /// The soft edge, 0 … 100 of the radius.
    pub feather: f32,
    /// How much one dab adds, 0 … 100.
    pub flow: f32,
    /// The dab takes away instead of adding.
    pub erase: bool,
}

impl Default for BrushDab {
    fn default() -> Self {
        Self { at: [0.5, 0.5], radius: 0.05, feather: 50.0, flow: 100.0, erase: false }
    }
}

impl BrushDab {
    /// A dab at `at` of `radius`, `feather` and `flow`, adding or (`erase`) taking away.
    pub fn new(at: [f32; 2], radius: f32, feather: f32, flow: f32, erase: bool) -> Self {
        Self { at, radius, feather, flow, erase }
    }
}

/// Most dabs a brush mask keeps.
pub const MAX_BRUSH_DABS: usize = 20_000;
/// Most masks the settings keep.
pub const MAX_MASKS: usize = 16;
/// Most colours a Color Range mask samples.
pub const MAX_RANGE_COLORS: usize = 5;

/// What a mask selects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[non_exhaustive]
pub enum MaskShape {
    /// The picture's subject, as the app finds it.
    Subject,
    /// The sky, as the app finds it.
    Sky,
    /// Painted by hand.
    Brush {
        /// The dabs, in the order painted.
        dabs: Vec<BrushDab>,
    },
    /// Linear Gradient: all of the change at `start`, none from `end` on (fractions of the width and height).
    Linear {
        /// Where it is whole.
        start: [f32; 2],
        /// Where it has faded out.
        end: [f32; 2],
    },
    /// Radial Gradient: an ellipse, whole inside, fading out over its feathered edge.
    Radial {
        /// The centre, as fractions of the width and height.
        center: [f32; 2],
        /// The half axes, as fractions of the width and height.
        radius: [f32; 2],
        /// The turn of the ellipse, in degrees clockwise.
        angle: f32,
        /// The soft edge, 0 … 100 of the radius.
        feather: f32,
    },
    /// Luminance Range: the parts between `low` and `high` light (0 … 1), fading over `feather`.
    Luminance {
        /// The darkest selected.
        low: f32,
        /// The lightest selected.
        high: f32,
        /// How far past them it fades out, 0 … 1.
        feather: f32,
    },
    /// Color Range: the colours like those sampled.
    Color {
        /// The colours sampled (display RGB, 0 … 1).
        samples: Vec<[f32; 3]>,
        /// How unlike a sample a colour may be and still be selected, 0 … 100.
        range: f32,
    },
}

impl MaskShape {
    /// A shape's kind name, as the automation surface writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::Sky => "sky",
            Self::Brush { .. } => "brush",
            Self::Linear { .. } => "linear",
            Self::Radial { .. } => "radial",
            Self::Luminance { .. } => "luminance",
            Self::Color { .. } => "color",
        }
    }
}

/// What a mask changes where it selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct LocalAdjust {
    /// Temperature, −100 … 100.
    pub temperature: f32,
    /// Tint, −100 … 100.
    pub tint: f32,
    /// Exposure, −4 … 4.
    pub exposure: f32,
    /// Contrast, −100 … 100.
    pub contrast: f32,
    /// Highlights, −100 … 100.
    pub highlights: f32,
    /// Shadows, −100 … 100.
    pub shadows: f32,
    /// Whites, −100 … 100.
    pub whites: f32,
    /// Blacks, −100 … 100.
    pub blacks: f32,
    /// Texture, −100 … 100.
    pub texture: f32,
    /// Clarity, −100 … 100.
    pub clarity: f32,
    /// Dehaze, −100 … 100.
    pub dehaze: f32,
    /// Saturation, −100 … 100.
    pub saturation: f32,
    /// Sharpness, 0 … 100.
    pub sharpness: f32,
    /// Noise reduction, 0 … 100.
    pub noise: f32,
}

impl LocalAdjust {
    /// Whether it changes nothing.
    pub fn is_neutral(&self) -> bool {
        self == &Self::default()
    }
}

/// A mask: what it selects, and what it changes there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[non_exhaustive]
pub struct LocalMask {
    /// Its name in the Masks pane.
    pub name: String,
    /// What it selects.
    pub shape: MaskShape,
    /// It selects what the shape leaves out.
    pub invert: bool,
    /// Its eye: off leaves its change out of the picture.
    pub visible: bool,
    /// How much of its change applies, 0 … 100.
    pub amount: f32,
    /// The change.
    pub adjust: LocalAdjust,
}

impl Default for LocalMask {
    fn default() -> Self {
        Self { name: String::new(), shape: MaskShape::Subject, invert: false, visible: true, amount: 100.0, adjust: LocalAdjust::default() }
    }
}

impl LocalMask {
    /// A mask named `name` selecting `shape`, changing nothing yet.
    pub fn new(name: impl Into<String>, shape: MaskShape) -> Self {
        Self { name: name.into(), shape, ..Self::default() }
    }

    /// Whether it changes the picture.
    pub fn is_active(&self) -> bool {
        self.visible && self.amount > 0.0 && !self.adjust.is_neutral()
    }
}

/// The crop that keeps the whole frame.
pub const FULL_CROP: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
/// The most Straighten turns the picture either way, in degrees.
pub const MAX_STRAIGHTEN: f32 = 45.0;
/// The least a crop keeps of the frame's width or height.
pub const LEAST_CROP: f32 = 0.01;

/// A point `at` of the picture (pixels of a `size` frame) where it lies in the straightened frame: turned `straighten`
/// degrees clockwise about the frame's centre.
pub fn straightened(at: [f64; 2], straighten: f32, size: [f64; 2]) -> [f64; 2] {
    turn(at, f64::from(straighten), size)
}

/// A point of the straightened frame where it lies in the picture: [`straightened`] undone.
pub fn unstraightened(at: [f64; 2], straighten: f32, size: [f64; 2]) -> [f64; 2] {
    turn(at, -f64::from(straighten), size)
}

/// `at` turned `degrees` clockwise (y down) about the centre of a `size` frame.
fn turn(at: [f64; 2], degrees: f64, [w, h]: [f64; 2]) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (at[0] - w / 2.0, at[1] - h / 2.0);
    [w / 2.0 + dx * cos - dy * sin, h / 2.0 + dx * sin + dy * cos]
}

/// The corners of `crop` (top left, top right, bottom right, bottom left) in the picture's pixels, a `size` frame
/// straightened `straighten` degrees.
pub fn crop_corners(crop: [f32; 4], straighten: f32, size: [f64; 2]) -> [[f64; 2]; 4] {
    let [l, t, r, b] = crop.map(f64::from);
    let [w, h] = size;
    [[l * w, t * h], [r * w, t * h], [r * w, b * h], [l * w, b * h]].map(|c| unstraightened(c, straighten, size))
}

/// `crop` held to the frame and to the least size, then shrunk about its centre until every corner lies on the
/// picture once it is straightened `straighten` degrees: the crop never shows past the picture's edge.
pub fn crop_inside(crop: [f32; 4], straighten: f32, size: [f64; 2]) -> [f32; 4] {
    let [mut l, mut t, mut r, mut b] = crop.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
    if r - l < LEAST_CROP {
        (l, r) = (l.min(1.0 - LEAST_CROP), l.min(1.0 - LEAST_CROP) + LEAST_CROP);
    }
    if b - t < LEAST_CROP {
        (t, b) = (t.min(1.0 - LEAST_CROP), t.min(1.0 - LEAST_CROP) + LEAST_CROP);
    }
    let held = [l, t, r, b];
    let [w, h] = size;
    let inside = |c: [f32; 4]| {
        crop_corners(c, straighten, size).iter().all(|[x, y]| *x >= -1e-6 * w && *x <= w * (1.0 + 1e-6) && *y >= -1e-6 * h && *y <= h * (1.0 + 1e-6))
    };
    if straighten == 0.0 || !straighten.is_finite() || w <= 0.0 || h <= 0.0 || inside(held) {
        return held;
    }
    let (cx, cy, hw, hh) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0, (b - t) / 2.0);
    let scaled = |k: f32| [cx - hw * k, cy - hh * k, cx + hw * k, cy + hh * k];
    // The largest scale that fits, by halving the interval: a straightened frame always fits some small crop.
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if inside(scaled(mid)) { lo = mid } else { hi = mid }
    }
    scaled(lo)
}

impl Default for RawDevelopSettings {
    fn default() -> Self {
        RawDevelopSettings {
            temperature: 0.0,
            tint: 0.0,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            texture: 0.0,
            clarity: 0.0,
            dehaze: 0.0,
            vibrance: 0.0,
            saturation: 0.0,
            curve_highlights: 0.0,
            curve_lights: 0.0,
            curve_darks: 0.0,
            curve_shadows: 0.0,
            curve_splits: [25.0, 50.0, 75.0],
            point_curve: Vec::new(),
            point_curve_red: Vec::new(),
            point_curve_green: Vec::new(),
            point_curve_blue: Vec::new(),
            hsl_hue: [0.0; 8],
            hsl_sat: [0.0; 8],
            hsl_lum: [0.0; 8],
            grade_shadows: GradeWheel::default(),
            grade_midtones: GradeWheel::default(),
            grade_highlights: GradeWheel::default(),
            grade_global: GradeWheel::default(),
            grade_blending: 50.0,
            grade_balance: 0.0,
            sharpen_amount: 0.0,
            sharpen_radius: 1.0,
            sharpen_detail: 25.0,
            sharpen_masking: 0.0,
            noise_luminance: 0.0,
            noise_luminance_detail: 50.0,
            noise_color: 0.0,
            noise_color_detail: 50.0,
            noise_luminance_contrast: 0.0,
            noise_color_smoothness: 50.0,
            grain_amount: 0.0,
            grain_size: 25.0,
            grain_roughness: 50.0,
            vignette_amount: 0.0,
            vignette_midpoint: 50.0,
            vignette_roundness: 0.0,
            vignette_feather: 50.0,
            vignette_highlights: 0.0,
            vignette_style: VignetteStyle::HighlightPriority,
            shadow_tint: 0.0,
            calibration_hue: [0.0; 3],
            calibration_sat: [0.0; 3],
            convert_to_grayscale: false,
            gray_mix: [0.0; 8],
            point_colors: Vec::new(),
            crop: FULL_CROP,
            straighten: 0.0,
            quarter_turns: 0,
            lens: LensCorrection::default(),
            look: Look::default(),
            glow: Glow::default(),
            lens_blur: LensBlur::default(),
            masks: Vec::new(),
        }
    }
}

/// Checks a point curve from untrusted input: empty (linear) or 2..=16 finite points in 0..=255 with inputs
/// increasing by at least one level. Deserialization stays lenient: earlier editors saved curves this rejects, and the
/// develop sorts and de-duplicates them, so stored Smart Filters keep rendering.
pub fn validate_curve(points: &[[f32; 2]]) -> Result<(), String> {
    if points.len() == 1 {
        return Err("a nonempty curve needs at least two points".into());
    }
    if points.len() > MAX_CURVE_POINTS {
        return Err(format!("at most {MAX_CURVE_POINTS} curve points"));
    }
    if !points.iter().flatten().all(|v| v.is_finite() && (0.0..=255.0).contains(v)) {
        return Err("curve coordinates must be finite and in 0..=255".into());
    }
    if points.windows(2).any(|w| w[1][0] - w[0][0] < 1.0) {
        return Err("curve inputs must increase by at least one level".into());
    }
    Ok(())
}

impl GradeWheel {
    fn neutral(&self) -> bool {
        self.sat == 0.0 && self.lum == 0.0
    }
}

fn is_linear(curve: &[[f32; 2]]) -> bool {
    curve.len() < 2 || curve.iter().all(|p| (p[0] - p[1]).abs() < 1e-3)
}

impl RawDevelopSettings {
    /// Refuses malformed point curves, naming the first bad one.
    pub fn validate(&self) -> Result<(), String> {
        for (name, curve) in [
            ("pointCurve", &self.point_curve),
            ("pointCurveRed", &self.point_curve_red),
            ("pointCurveGreen", &self.point_curve_green),
            ("pointCurveBlue", &self.point_curve_blue),
        ] {
            validate_curve(curve).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(())
    }

    /// [`validate`](Self::validate) for an edit of `stored` settings: a curve left as stored is accepted, so editing
    /// another control of an older Smart Filter still works.
    pub fn validate_changes(&self, stored: &Self) -> Result<(), String> {
        for (name, curve, kept) in [
            ("pointCurve", &self.point_curve, &stored.point_curve),
            ("pointCurveRed", &self.point_curve_red, &stored.point_curve_red),
            ("pointCurveGreen", &self.point_curve_green, &stored.point_curve_green),
            ("pointCurveBlue", &self.point_curve_blue, &stored.point_curve_blue),
        ] {
            if curve != kept {
                validate_curve(curve).map_err(|e| format!("{name}: {e}"))?;
            }
        }
        if (self.crop, self.straighten, self.quarter_turns) != (stored.crop, stored.straighten, stored.quarter_turns) {
            let [l, t, r, b] = self.crop;
            if !self.crop.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)) || r - l < LEAST_CROP * 0.5 || b - t < LEAST_CROP * 0.5 {
                return Err("crop: left, top, right and bottom from 0 to 1, right of left and below top".to_owned());
            }
            if !self.straighten.is_finite() || self.straighten.abs() > MAX_STRAIGHTEN {
                return Err(format!("straighten: from -{MAX_STRAIGHTEN} to {MAX_STRAIGHTEN} degrees"));
            }
            if self.quarter_turns > 3 {
                return Err("quarterTurns: 0 to 3".to_owned());
            }
        }
        if self.masks != stored.masks {
            if self.masks.len() > MAX_MASKS {
                return Err(format!("masks: at most {MAX_MASKS}"));
            }
            for mask in &self.masks {
                match &mask.shape {
                    MaskShape::Brush { dabs } if dabs.len() > MAX_BRUSH_DABS => return Err(format!("masks: at most {MAX_BRUSH_DABS} brush dabs")),
                    MaskShape::Color { samples, .. } if samples.len() > MAX_RANGE_COLORS => {
                        return Err(format!("masks: at most {MAX_RANGE_COLORS} colours in a range"));
                    }
                    _ => {}
                }
            }
        }
        if self.point_colors != stored.point_colors {
            if self.point_colors.len() > MAX_POINT_COLORS {
                return Err(format!("pointColors: at most {MAX_POINT_COLORS} colours"));
            }
            let finite =
                |s: &PointColorSample| s.rgb.iter().chain(&[s.hue_shift, s.sat_shift, s.lum_shift, s.variance, s.range]).all(|v| v.is_finite());
            if !self.point_colors.iter().all(finite) {
                return Err("pointColors: every value must be a number".to_owned());
            }
        }
        Ok(())
    }

    fn wb_neutral(&self) -> bool {
        self.temperature == 0.0 && self.tint == 0.0 && self.exposure == 0.0
    }

    fn tone_neutral(&self) -> bool {
        [self.contrast, self.highlights, self.shadows, self.texture, self.clarity, self.whites, self.blacks].iter().all(|v| *v == 0.0)
    }

    fn hsl_neutral(&self) -> bool {
        self.hsl_hue.iter().chain(&self.hsl_sat).chain(&self.hsl_lum).all(|v| *v == 0.0)
    }

    fn grade_neutral(&self) -> bool {
        self.grade_shadows.neutral() && self.grade_midtones.neutral() && self.grade_highlights.neutral() && self.grade_global.neutral()
    }

    fn calibration_neutral(&self) -> bool {
        self.shadow_tint == 0.0 && self.calibration_hue.iter().chain(&self.calibration_sat).all(|v| *v == 0.0)
    }

    fn curves_neutral(&self) -> bool {
        [self.curve_highlights, self.curve_lights, self.curve_darks, self.curve_shadows].iter().all(|v| *v == 0.0)
            && [&self.point_curve, &self.point_curve_red, &self.point_curve_green, &self.point_curve_blue].iter().all(|c| is_linear(c))
    }

    /// Whether every control is neutral, so the settings leave the picture as it is.
    pub fn is_identity(&self) -> bool {
        self.wb_neutral()
            && self.calibration_neutral()
            && self.tone_neutral()
            && self.dehaze == 0.0
            && self.vibrance == 0.0
            && self.saturation == 0.0
            && self.curves_neutral()
            && self.hsl_neutral()
            && self.grade_neutral()
            && self.sharpen_amount == 0.0
            && self.noise_luminance == 0.0
            && self.noise_color == 0.0
            && self.grain_amount == 0.0
            && self.vignette_amount == 0.0
            && !self.convert_to_grayscale
            && self.point_colors.iter().all(PointColorSample::is_neutral)
            && self.geometry_neutral()
            && self.lens.is_neutral()
            && self.look.is_neutral()
            && self.glow.amount <= 0.0
            && self.lens_blur.amount <= 0.0
            && !self.masks.iter().any(LocalMask::is_active)
    }

    /// The crop, Straighten and the quarter turns leave the picture as it is.
    pub fn geometry_neutral(&self) -> bool {
        self.crop == FULL_CROP && self.straighten == 0.0 && self.quarter_turns.is_multiple_of(4)
    }
}

#[cfg(test)]
mod tests {
    use super::{FULL_CROP, crop_corners, crop_inside, straightened, unstraightened};

    /// A straightened crop shrinks about its centre until it shows no corner past the picture; a level one is only
    /// held to the frame; a point turned and turned back is where it was.
    #[test]
    fn a_straightened_crop_stays_on_the_picture() {
        let size = [600.0, 400.0];
        let level = crop_inside([-0.2, 0.1, 1.5, 0.9], 0.0, size);
        assert_eq!(level, [0.0, 0.1, 1.0, 0.9]);
        let turned = crop_inside(FULL_CROP, 10.0, size);
        assert!(turned[0] > 0.0 && turned[2] < 1.0 && turned[1] > 0.0 && turned[3] < 1.0, "shrunk: {turned:?}");
        assert!(((turned[0] + turned[2]) / 2.0 - 0.5).abs() < 1e-4, "about its centre: {turned:?}");
        for [x, y] in crop_corners(turned, 10.0, size) {
            assert!((-0.01..=600.01).contains(&x) && (-0.01..=400.01).contains(&y), "on the picture: {x} {y}");
        }
        let back = unstraightened(straightened([120.0, 80.0], 7.5, size), 7.5, size);
        assert!((back[0] - 120.0).abs() < 1e-9 && (back[1] - 80.0).abs() < 1e-9);
    }
}
