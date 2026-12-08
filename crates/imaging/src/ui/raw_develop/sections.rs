//! The develop sections of the Edit pane, as the settings see them: which fields each one holds, so its header can
//! put them back to their defaults (Reset) or leave them out of the picture for a look without them (the eye: the
//! settings keep them, only the preview and Open go without).

use crate::raw::RawDevelopSettings;

/// A section of the Edit pane, in the order the pane shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum DevelopSection {
    /// Exposure, Contrast, Highlights, Shadows, Whites and Blacks.
    Light,
    /// White balance, Vibrance and Saturation, and the profile the picture starts from.
    Color,
    /// Texture, Clarity and Dehaze, the vignette, grain and Glow.
    Effects,
    /// The tone curves.
    Curve,
    /// The colour bands, Point Color, and the black and white mix.
    ColorMixer,
    /// The grading wheels.
    ColorGrading,
    /// Sharpening and noise reduction.
    Detail,
    /// The lens's corrections.
    Optics,
    /// The lens blur and its focus.
    LensBlur,
    /// The camera calibration.
    Calibration,
}

impl DevelopSection {
    /// Every section, in the pane's order.
    pub const ALL: [Self; 10] = [
        Self::Light,
        Self::Color,
        Self::Effects,
        Self::Curve,
        Self::ColorMixer,
        Self::ColorGrading,
        Self::Detail,
        Self::Optics,
        Self::LensBlur,
        Self::Calibration,
    ];

    /// The section's name, as the automation surface writes it and its open state is remembered under.
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Color => "color",
            Self::Effects => "effects",
            Self::Curve => "curve",
            Self::ColorMixer => "colorMixer",
            Self::ColorGrading => "colorGrading",
            Self::Detail => "detail",
            Self::Optics => "optics",
            Self::LensBlur => "lensBlur",
            Self::Calibration => "calibration",
        }
    }

    /// The section named `name` ([`Self::name`]).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Puts the section's fields of `s` back to those of `d`, leaving every other.
    pub fn reset(self, s: &mut RawDevelopSettings, d: &RawDevelopSettings) {
        match self {
            Self::Light => {
                (s.exposure, s.contrast, s.highlights, s.shadows, s.whites, s.blacks) =
                    (d.exposure, d.contrast, d.highlights, d.shadows, d.whites, d.blacks);
            }
            Self::Color => {
                (s.temperature, s.tint, s.vibrance, s.saturation) = (d.temperature, d.tint, d.vibrance, d.saturation);
                s.look = d.look;
            }
            Self::Effects => {
                (s.texture, s.clarity, s.dehaze) = (d.texture, d.clarity, d.dehaze);
                (s.vignette_amount, s.vignette_midpoint, s.vignette_roundness) = (d.vignette_amount, d.vignette_midpoint, d.vignette_roundness);
                (s.vignette_feather, s.vignette_highlights, s.vignette_style) = (d.vignette_feather, d.vignette_highlights, d.vignette_style);
                (s.grain_amount, s.grain_size, s.grain_roughness) = (d.grain_amount, d.grain_size, d.grain_roughness);
                s.glow = d.glow;
            }
            Self::Curve => {
                (s.curve_highlights, s.curve_lights, s.curve_darks, s.curve_shadows) =
                    (d.curve_highlights, d.curve_lights, d.curve_darks, d.curve_shadows);
                s.curve_splits = d.curve_splits;
                s.point_curve.clone_from(&d.point_curve);
                s.point_curve_red.clone_from(&d.point_curve_red);
                s.point_curve_green.clone_from(&d.point_curve_green);
                s.point_curve_blue.clone_from(&d.point_curve_blue);
            }
            Self::ColorMixer => {
                (s.hsl_hue, s.hsl_sat, s.hsl_lum, s.gray_mix) = (d.hsl_hue, d.hsl_sat, d.hsl_lum, d.gray_mix);
                s.point_colors.clone_from(&d.point_colors);
            }
            Self::ColorGrading => {
                (s.grade_shadows, s.grade_midtones, s.grade_highlights, s.grade_global) =
                    (d.grade_shadows, d.grade_midtones, d.grade_highlights, d.grade_global);
                (s.grade_blending, s.grade_balance) = (d.grade_blending, d.grade_balance);
            }
            Self::Detail => {
                (s.sharpen_amount, s.sharpen_radius, s.sharpen_detail, s.sharpen_masking) =
                    (d.sharpen_amount, d.sharpen_radius, d.sharpen_detail, d.sharpen_masking);
                (s.noise_luminance, s.noise_luminance_detail, s.noise_luminance_contrast) =
                    (d.noise_luminance, d.noise_luminance_detail, d.noise_luminance_contrast);
                (s.noise_color, s.noise_color_detail, s.noise_color_smoothness) = (d.noise_color, d.noise_color_detail, d.noise_color_smoothness);
            }
            Self::Optics => s.lens.clone_from(&d.lens),
            Self::LensBlur => s.lens_blur = d.lens_blur,
            Self::Calibration => {
                (s.shadow_tint, s.calibration_hue, s.calibration_sat) = (d.shadow_tint, d.calibration_hue, d.calibration_sat);
            }
        }
    }

    /// Whether the section's fields of `s` are those of `d`.
    pub fn at_rest(self, s: &RawDevelopSettings, d: &RawDevelopSettings) -> bool {
        let mut rested = s.clone();
        self.reset(&mut rested, d);
        &rested == s
    }
}

/// `s` with the sections of `hidden` at their defaults: what the preview and Open develop while their eyes are off.
pub fn without_hidden(s: &RawDevelopSettings, hidden: &[DevelopSection]) -> RawDevelopSettings {
    let defaults = RawDevelopSettings::default();
    let mut shown = s.clone();
    for section in hidden {
        section.reset(&mut shown, &defaults);
    }
    shown
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use craft_ui::testing::trial;

    /// Each section's reset touches its own fields only, and a hidden section leaves the settings themselves as they
    /// are.
    #[trial]
    fn a_section_resets_its_own_fields_only() {
        let mut s = RawDevelopSettings::default();
        (s.exposure, s.sharpen_amount, s.hsl_sat[2], s.grain_amount) = (1.0, 80.0, 30.0, 20.0);
        let defaults = RawDevelopSettings::default();
        let mut reset = s.clone();
        DevelopSection::Light.reset(&mut reset, &defaults);
        assert_eq!((reset.exposure, reset.sharpen_amount, reset.hsl_sat[2], reset.grain_amount), (0.0, 80.0, 30.0, 20.0));
        assert!(!DevelopSection::Detail.at_rest(&s, &defaults) && DevelopSection::Calibration.at_rest(&s, &defaults));
        let shown = without_hidden(&s, &[DevelopSection::ColorMixer, DevelopSection::Effects]);
        assert_eq!((shown.hsl_sat[2], shown.grain_amount, shown.exposure), (0.0, 0.0, 1.0));
        assert_eq!(s.hsl_sat[2], 30.0, "the settings keep a hidden section's values");
        for section in DevelopSection::ALL {
            assert_eq!(DevelopSection::from_name(section.name()), Some(section));
        }
    }
}
