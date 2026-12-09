//! The control column: sections of sliders over the settings.

use std::ops::RangeInclusive;

use craft_behavior::{EditEvent, EditEvents, IconId, Mixed};
use craft_theme::{ControlSize, TypeRole};
use craft_ui::buttons::{Button, IconButton, ToggleButton};
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, EditResponse, Entry, NoValue, Outcome, Pattern, Props, SaveKey, Show as _, ShowContainer as _, clicked};
use craft_ui::display::Text;
use craft_ui::form::SliderField;
use craft_ui::layout_components::{Row, Stack};
use craft_ui::pickers::Select;
use craft_ui::runtime::env::{Env, Label};
use craft_ui::sections::Section;
use craft_ui::style::DataColor;
use craft_ui::value_drag::TrackFace;
use egui::{Color32, Response, Ui};

use super::Demosaic;
use super::masking::{self, BrushSettings, MaskPick};
use super::mixer;
use super::sections::DevelopSection;
use super::targeted::TargetMode;
use super::white_balance::{PRESETS, WhitePreset, kelvin_of, kelvin_shift};
use super::words::RawDevelopWords;
use crate::raw::{BlurFocus, LookProfile, MAX_POINT_COLORS, PointColorSample, RawDevelopSettings, VignetteStyle};
use crate::ui::curve::{Curve, CurveEditor, ToneRamp};

/// What the control column reports.
#[derive(Debug)]
#[non_exhaustive]
pub struct RawDevelopPanelOutput {
    /// The column's response.
    pub response: Response,
    /// The edit of the settings.
    pub edit: EditResponse<RawDevelopSettings>,
    /// The Auto button was pressed.
    pub auto: bool,
    /// The demosaic the user picked this pass, while a raw is being opened.
    pub demosaic: Option<Demosaic>,
    /// What the White Balance row asked for this pass.
    pub white: Option<WhiteBalancePick>,
    /// What the Point Color section asked for this pass.
    pub point: Option<PointPick>,
    /// Whites or Blacks was Shift+double-clicked: set it from the picture, as Auto would, leaving the rest.
    pub auto_point: Option<AutoPoint>,
    /// Black and white's Auto mix was pressed.
    pub auto_mix: bool,
    /// What the Crop section asked for this pass.
    pub geometry: Option<GeometryPick>,
    /// A Drag on the Picture button was pressed: the drag changes this.
    pub targeted: Option<TargetMode>,
    /// A section's eye was clicked: its effect shows again, or goes.
    pub toggled: Option<DevelopSection>,
    /// The Optics section's Download Lens Database was pressed.
    pub download_lenses: bool,
    /// Lens Blur's Pick Focus was pressed: a click on the picture sets the point in focus.
    pub focus_picker: bool,
    /// What the Masks pane asked for this pass.
    pub mask: Option<MaskPick>,
    /// The brush the Masks pane set this pass.
    pub brush: Option<BrushSettings>,
}

/// What the app knows of the photo's lens, for the Optics section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum LensStatus {
    /// Nothing said: the app looks lenses up in no database (a filter on a picture, say).
    #[default]
    Unknown,
    /// The photo names no lens.
    NoLensInfo,
    /// The lens database isn't on this computer yet; it can be downloaded.
    NoDatabase,
    /// The lens database is downloading: this much is done, 0 … 100.
    Downloading(u8),
    /// The lens database couldn't be downloaded, for this reason.
    Failed(String),
    /// The database has no profile for the lens named.
    NotFound(String),
    /// The database's profile for the lens named.
    Found(String),
}

/// What the Crop section asks of the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeometryPick {
    /// The Crop tool, to drag the crop on the picture.
    CropTool,
    /// A quarter turn counter-clockwise.
    TurnLeft,
    /// A quarter turn clockwise.
    TurnRight,
    /// The largest crop of this aspect (width, height; `None` the picture's own) in the crop there is.
    Aspect(Option<(u32, u32)>),
    /// No crop, no Straighten and no turns.
    Reset,
}

/// The aspects the Crop section offers: the picture's own, then common ones.
const ASPECTS: [Option<(u32, u32)>; 6] = [None, Some((1, 1)), Some((4, 5)), Some((2, 3)), Some((3, 4)), Some((16, 9))];

/// The slider a Shift+double-click sets from the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AutoPoint {
    /// Whites.
    Whites,
    /// Blacks.
    Blacks,
}

impl AutoPoint {
    /// The slider of the settings field `key`, for the two that have one.
    fn of(key: &str) -> Option<Self> {
        match key {
            "whites" => Some(Self::Whites),
            "blacks" => Some(Self::Blacks),
            _ => None,
        }
    }
}

/// One of a Point Color sample's sliders.
#[derive(Clone, Copy)]
enum PointField {
    Hue,
    Saturation,
    Luminance,
    Variance,
    Range,
}

impl PointField {
    /// This slider's value in `sample`.
    fn of(self, sample: &PointColorSample) -> f32 {
        match self {
            Self::Hue => sample.hue_shift,
            Self::Saturation => sample.sat_shift,
            Self::Luminance => sample.lum_shift,
            Self::Variance => sample.variance,
            Self::Range => sample.range,
        }
    }

    /// Sets this slider's value in `sample` to `v`.
    fn set(self, sample: &mut PointColorSample, v: f32) {
        match self {
            Self::Hue => sample.hue_shift = v,
            Self::Saturation => sample.sat_shift = v,
            Self::Luminance => sample.lum_shift = v,
            Self::Variance => sample.variance = v,
            Self::Range => sample.range = v,
        }
    }
}

/// What the Point Color section asks of the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PointPick {
    /// The Point Color picker, to click the colour to change.
    Picker,
    /// The sample at this index is the one the sliders change.
    Select(usize),
    /// The sample at this index is deleted.
    Delete(usize),
}

/// What the White Balance row asks of the workspace: the camera's balance, one read off the picture, or the White
/// Balance tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WhiteBalancePick {
    /// As Shot: Temperature and Tint back to zero.
    AsShot,
    /// Auto: the picture's average made grey.
    Auto,
    /// The White Balance tool, to click something that should be grey.
    Picker,
    /// A preset: the balance for light of this colour temperature, in kelvin.
    Kelvin(u32),
}

/// The White Balance select's entries; Custom is shown, never picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum WhiteShown {
    AsShot,
    Auto,
    Preset(WhitePreset),
    Custom,
}

impl Outcome for RawDevelopPanelOutput {
    type Value = NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

/// One plain slider row: its label word, the settings field it edits, its range, step and optional track colours.
/// One table of these drives every plain row of the column, and the scope's tone zones find their field here by key.
#[derive(Clone, Copy)]
pub(super) struct Slider {
    /// The settings field's name, the key of a tone zone.
    pub(super) key: &'static str,
    word: fn(&RawDevelopWords) -> &Label,
    pub(super) get: fn(&RawDevelopSettings) -> f32,
    pub(super) set: fn(&mut RawDevelopSettings, f32),
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) step: f64,
    stops: Option<fn() -> Vec<DataColor>>,
}

/// A slider row over the settings field `$field`; its label is the word of the same name, or `$word` when given
/// (`field: word`).
macro_rules! slider {
    ($field:ident, $min:expr, $max:expr) => {
        slider!($field, $min, $max, 1.0, None)
    };
    ($field:ident, $min:expr, $max:expr, $step:expr) => {
        slider!($field, $min, $max, $step, None)
    };
    ($field:ident, $min:expr, $max:expr, $step:expr, $stops:expr) => {
        slider!($field: $field, $min, $max, $step, $stops)
    };
    ($field:ident: $word:ident, $min:expr, $max:expr) => {
        slider!($field: $word, $min, $max, 1.0, None)
    };
    ($field:ident: $word:ident, $min:expr, $max:expr, $step:expr, $stops:expr) => {
        Slider {
            key: stringify!($field),
            word: |w| &w.$word,
            get: |s| s.$field,
            set: |s, v| s.$field = v,
            min: $min,
            max: $max,
            step: $step,
            stops: $stops,
        }
    };
}

/// A slider row over the settings field `$group.$field`, labelled by the word `$word`.
macro_rules! nested {
    ($group:ident . $field:ident : $word:ident, $min:expr, $max:expr) => {
        Slider {
            key: concat!(stringify!($group), "_", stringify!($field)),
            word: |w| &w.$word,
            get: |s| s.$group.$field,
            set: |s, v| s.$group.$field = v,
            min: $min,
            max: $max,
            step: 1.0,
            stops: None,
        }
    };
}

/// The profile's Amount, under its select.
const LOOK: &[Slider] = &[nested!(look.amount: look_amount, 0.0, 200.0)];

/// The profile corrections' amounts.
const OPTICS_PROFILE: &[Slider] =
    &[nested!(lens.profile_distortion: lens_profile_distortion, 0.0, 200.0), nested!(lens.profile_vignetting: lens_profile_vignetting, 0.0, 200.0)];

/// The hand-set corrections.
const OPTICS_HAND: &[Slider] = &[
    nested!(lens.distortion: lens_distortion, -100.0, 100.0),
    nested!(lens.vignetting: lens_vignetting, -100.0, 100.0),
    nested!(lens.vignette_midpoint: lens_vignette_midpoint, 0.0, 100.0),
];

/// Glow's rows.
const GLOW: &[Slider] =
    &[nested!(glow.amount: glow_amount, 0.0, 100.0), nested!(glow.size: glow_size, 0.0, 100.0), nested!(glow.threshold: glow_threshold, 0.0, 100.0)];

/// Lens Blur's rows.
const LENS_BLUR: &[Slider] = &[
    nested!(lens_blur.amount: lens_blur_amount, 0.0, 100.0),
    nested!(lens_blur.transition: lens_blur_transition, 0.0, 100.0),
    nested!(lens_blur.boost: lens_blur_boost, 0.0, 100.0),
];

/// The Light section's rows below Auto.
pub(super) const LIGHT: &[Slider] = &[
    slider!(exposure, -5.0, 5.0, 0.05),
    slider!(contrast, -100.0, 100.0),
    slider!(highlights, -100.0, 100.0),
    slider!(shadows, -100.0, 100.0),
    slider!(whites, -100.0, 100.0),
    slider!(blacks, -100.0, 100.0),
];

/// White balance's two sliders.
const COLOR_TEMPERATURE: &[Slider] =
    &[slider!(temperature, -100.0, 100.0, 1.0, Some(temperature_stops)), slider!(tint, -100.0, 100.0, 1.0, Some(tint_stops))];

/// Vibrance and Saturation, last in Color.
const PRESENCE: &[Slider] = &[slider!(vibrance, -100.0, 100.0), slider!(saturation, -100.0, 100.0)];

/// Texture, Clarity and Dehaze, first in Effects.
const EFFECTS: &[Slider] = &[slider!(texture, -100.0, 100.0), slider!(clarity, -100.0, 100.0), slider!(dehaze, -100.0, 100.0)];

const VIGNETTE: &[Slider] = &[
    slider!(vignette_amount, -100.0, 100.0),
    slider!(vignette_midpoint, 0.0, 100.0),
    slider!(vignette_roundness, -100.0, 100.0),
    slider!(vignette_feather, 0.0, 100.0),
    slider!(vignette_highlights, 0.0, 100.0),
];

const GRAIN: &[Slider] = &[slider!(grain_amount, 0.0, 100.0), slider!(grain_size, 0.0, 100.0), slider!(grain_roughness, 0.0, 100.0)];

const CURVE_REGIONS: &[Slider] = &[
    slider!(curve_highlights, -100.0, 100.0),
    slider!(curve_lights, -100.0, 100.0),
    slider!(curve_darks, -100.0, 100.0),
    slider!(curve_shadows, -100.0, 100.0),
];

const DETAIL: &[Slider] = &[
    slider!(sharpen_amount, 0.0, 150.0),
    slider!(sharpen_radius, 0.5, 3.0, 0.1),
    slider!(sharpen_detail, 0.0, 100.0),
    slider!(sharpen_masking, 0.0, 100.0),
    slider!(noise_luminance, 0.0, 100.0),
    slider!(noise_luminance_detail, 0.0, 100.0),
    slider!(noise_luminance_contrast, 0.0, 100.0),
    slider!(noise_color, 0.0, 100.0),
    slider!(noise_color_detail, 0.0, 100.0),
    slider!(noise_color_smoothness, 0.0, 100.0),
];

/// The Color Grading section's rows below the four wheels.
pub(super) const GRADING_TAIL: &[Slider] = &[slider!(grade_blending: blending, 0.0, 100.0), slider!(grade_balance: balance, -100.0, 100.0)];

/// The Calibration section's first row.
const CALIBRATION: &[Slider] = &[slider!(shadow_tint, -100.0, 100.0)];

/// Every table of plain rows.
const TABLES: [&[Slider]; 15] = [
    LIGHT,
    COLOR_TEMPERATURE,
    PRESENCE,
    EFFECTS,
    VIGNETTE,
    GRAIN,
    CURVE_REGIONS,
    DETAIL,
    GRADING_TAIL,
    CALIBRATION,
    LOOK,
    OPTICS_PROFILE,
    OPTICS_HAND,
    GLOW,
    LENS_BLUR,
];

/// The label word of the one row that edits the settings field `field` (its serde name, as the automation surface
/// writes it); `None` for a field no one row edits.
pub(super) fn field_word<'w>(words: &'w RawDevelopWords, field: &str) -> Option<&'w Label> {
    let row = TABLES.iter().flat_map(|table| table.iter()).find(|row| row.key.replace('_', "").eq_ignore_ascii_case(field))?;
    Some((row.word)(words))
}

/// The track of Temperature: cool to warm.
fn temperature_stops() -> Vec<DataColor> {
    vec![
        DataColor::new(Color32::from_rgb(0x46, 0x82, 0xff)),
        DataColor::new(Color32::from_rgb(0xe8, 0xe8, 0xe8)),
        DataColor::new(Color32::from_rgb(0xf5, 0xc2, 0x30)),
    ]
}

/// The track of Tint: green to magenta.
fn tint_stops() -> Vec<DataColor> {
    vec![
        DataColor::new(Color32::from_rgb(0x4c, 0xaf, 0x50)),
        DataColor::new(Color32::from_rgb(0xe8, 0xe8, 0xe8)),
        DataColor::new(Color32::from_rgb(0xd0, 0x40, 0xb0)),
    ]
}

/// The curve's levels: the settings hold point curves in 0..=255.
const LEVELS: f32 = 255.0;

/// The curve editor's value for the settings' points; an empty list is the linear curve.
fn curve_of(points: &[[f32; 2]]) -> Curve {
    if points.is_empty() { Curve::identity(LEVELS) } else { Curve::smooth(points.to_vec()) }
}

/// The settings' points for the editor's curve: the unchanged curve is the empty list. A drawn curve has no points and
/// reads as linear; the column offers no pencil.
fn points_of(curve: &Curve) -> Vec<[f32; 2]> {
    const IDENTITY: [[f32; 2]; 2] = [[0.0, 0.0], [LEVELS, LEVELS]];
    match curve.points() {
        Some(points) if points != &IDENTITY[..] => points.to_vec(),
        _ => Vec::new(),
    }
}

/// A control's edit of one field as an edit of the settings: the settings at the start of the pass with that field
/// replaced.
pub(super) fn lift<T>(events: EditEvents<T>, base: &RawDevelopSettings, set: &impl Fn(&mut RawDevelopSettings, T)) -> EditEvents<RawDevelopSettings> {
    events.map(|value| {
        let mut settings = base.clone();
        set(&mut settings, value);
        settings
    })
}

/// What the rows of one pass add up to.
#[derive(Default)]
struct Pass {
    edit: EditEvents<RawDevelopSettings>,
    auto: bool,
    demosaic: Option<Demosaic>,
    white: Option<WhiteBalancePick>,
    point: Option<PointPick>,
    auto_point: Option<AutoPoint>,
    auto_mix: bool,
    geometry: Option<GeometryPick>,
    targeted: Option<TargetMode>,
    toggled: Option<DevelopSection>,
    download_lenses: bool,
    focus_picker: bool,
    mask: Option<MaskPick>,
    brush: Option<BrushSettings>,
}

/// The rows of one pass: the settings they started from, those Reset restores, and what they add up to.
pub(super) struct Rows<'p> {
    pub(super) base: &'p RawDevelopSettings,
    pub(super) defaults: &'p RawDevelopSettings,
    pass: Pass,
    /// The row being drawn sets itself from the picture on a Shift+double-click.
    auto_row: bool,
}

impl<'p> Rows<'p> {
    fn new(base: &'p RawDevelopSettings, defaults: &'p RawDevelopSettings) -> Self {
        Rows { base, defaults, pass: Pass::default(), auto_row: false }
    }

    /// A slider with a number field over `value`; `set` writes an edit into the settings, and the edit is the pass's.
    /// True when the row takes a Shift+double-click (`auto_row`) and was Shift+double-clicked: then the double
    /// click's reset is not the pass's edit, and the caller decides what the gesture does.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn slider(
        &mut self,
        ui: &mut Ui,
        label: &Label,
        value: f32,
        default: f32,
        range: RangeInclusive<f64>,
        step: f64,
        stops: Option<Vec<DataColor>>,
        set: impl Fn(&mut RawDevelopSettings, f32),
    ) -> bool {
        let mut field = SliderField::new(label.clone(), Bind::given(f64::from(value)).reset(f64::from(default)), range).step(step);
        if let Some(stops) = &stops {
            field = field.track_face(TrackFace::new(ToneRamp::new(stops)));
        }
        let shown = field.show(ui).edit;
        let shift_double = self.auto_row
            && shown.response.contains_pointer()
            && ui.input(|input| input.modifiers.shift && input.pointer.button_double_clicked(egui::PointerButton::Primary));
        if !shift_double {
            self.pass.edit.extend(lift(shown.events, self.base, &|settings: &mut RawDevelopSettings, v: f64| set(settings, v as f32)));
        }
        shift_double
    }

    /// A check box over a flag of the settings; `set` writes an edit into the settings, and the edit is the pass's.
    pub(super) fn check(&mut self, ui: &mut Ui, label: &Label, value: bool, enabled: bool, set: impl Fn(&mut RawDevelopSettings, bool)) {
        let events = Checkbox::new(Bind::given(value)).label(label.clone()).enabled(enabled).show(ui).events;
        self.pass.edit.extend(lift(events, self.base, &|settings: &mut RawDevelopSettings, on: bool| set(settings, on)));
    }

    /// Asks the workspace for a change of the masks.
    pub(super) fn ask_mask(&mut self, pick: MaskPick) {
        self.pass.mask = Some(pick);
    }

    /// Sets the brush the Masks pane paints with.
    pub(super) fn set_brush(&mut self, brush: BrushSettings) {
        self.pass.brush = Some(brush);
    }

    /// The Profile under the pane's header: the look the picture starts from, and its Amount.
    fn look(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        let entries: Vec<Entry<LookProfile>> = LookProfile::ALL.into_iter().map(|p| Entry::new(p, look_word(words, p).clone())).collect();
        let events = Select::new(words.profile.clone(), Bind::given(self.base.look.profile), &entries).id_salt("look-profile").show(ui).events;
        self.pass.edit.extend(lift(events, self.base, &|settings: &mut RawDevelopSettings, profile: LookProfile| settings.look.profile = profile));
        if self.base.look.profile != LookProfile::Camera {
            self.table(ui, words, LOOK);
        }
    }

    /// The Optics section: Use Profile Corrections with what the app found for the lens, the profile's amounts, Remove
    /// Chromatic Aberration, then the hand-set distortion and vignetting.
    fn optics(&mut self, ui: &mut Ui, words: &RawDevelopWords, status: &LensStatus) {
        let found = matches!(status, LensStatus::Found(_));
        let on = self.base.lens.profile_on;
        self.check(ui, &words.lens_profile_on, on, found || on, |settings, on| settings.lens.profile_on = on);
        let line: Label = match status {
            LensStatus::Unknown => words.lens_unknown.clone(),
            LensStatus::NoLensInfo => words.lens_no_info.clone(),
            LensStatus::NoDatabase => words.lens_no_database.clone(),
            LensStatus::Downloading(done) => Label::from(words.lens_downloading.fill(&[("n", done.to_string().as_str())])),
            LensStatus::Failed(why) => Label::from(words.lens_failed.fill(&[("why", why.as_str())])),
            LensStatus::NotFound(lens) => Label::from(words.lens_not_found.fill(&[("lens", lens.as_str())])),
            LensStatus::Found(lens) => Label::from(words.lens_found.fill(&[("lens", lens.as_str())])),
        };
        Text::new(line).role(TypeRole::Caption).show(ui);
        if matches!(status, LensStatus::NoDatabase | LensStatus::Failed(_))
            && clicked(&Button::new(words.lens_download.clone()).id_salt("lens-download").show(ui))
        {
            self.pass.download_lenses = true;
        }
        if on && found {
            self.table(ui, words, OPTICS_PROFILE);
        }
        self.check(ui, &words.lens_remove_ca, self.base.lens.remove_ca, true, |settings, on| {
            settings.lens.remove_ca = on;
            settings.lens.ca_scale = None;
        });
        Text::new(words.lens_manual.clone()).role(TypeRole::Label).show(ui);
        self.table(ui, words, OPTICS_HAND);
    }

    /// Glow, last in Effects.
    fn glow(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        Text::new(words.glow.clone()).role(TypeRole::Label).show(ui);
        self.table(ui, words, GLOW);
    }

    /// The Lens Blur section: the blur's amounts, then where the focus is, and Pick Focus for a point.
    fn lens_blur(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        self.table(ui, words, LENS_BLUR);
        let entries = [Entry::new(BlurFocus::Subject, words.focus_subject.clone()), Entry::new(BlurFocus::Point, words.focus_point.clone())];
        let events = Select::new(words.focus.clone(), Bind::given(self.base.lens_blur.focus), &entries).id_salt("blur-focus").show(ui).events;
        self.pass.edit.extend(lift(events, self.base, &|settings: &mut RawDevelopSettings, focus: BlurFocus| settings.lens_blur.focus = focus));
        if self.base.lens_blur.focus == BlurFocus::Point && clicked(&Button::new(words.pick_focus.clone()).id_salt("pick-focus").show(ui)) {
            self.pass.focus_picker = true;
        }
    }

    /// The Edit pane's header: its title, Auto (the tone from the picture) and the black and white toggle.
    fn edit_header(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        Row::new().show(ui, |ui, _| {
            Text::new(words.pane_edit.clone()).role(TypeRole::Heading).show(ui);
            if clicked(&Button::new(words.auto.clone()).id_salt("auto").size(ControlSize::Sm).show(ui)) {
                self.pass.auto = true;
            }
            let gray = ToggleButton::new(words.black_and_white_short.clone(), Bind::given(self.base.convert_to_grayscale))
                .description(words.convert_to_grayscale.as_str())
                .id_salt("black-and-white")
                .show(ui);
            self.pass
                .edit
                .extend(lift(gray.edit.events, self.base, &|settings: &mut RawDevelopSettings, on: bool| settings.convert_to_grayscale = on));
        });
    }

    /// A Drag on the Picture button: pressed, a drag on the picture changes `mode`'s band values.
    pub(super) fn drag_on_picture(&mut self, ui: &mut Ui, words: &RawDevelopWords, mode: TargetMode) {
        if clicked(&Button::new(words.drag_on_picture.clone()).id_salt(("drag-on-picture", format!("{mode:?}"))).show(ui)) {
            self.pass.targeted = Some(mode);
        }
    }

    /// One slider row for each entry of `table`.
    pub(super) fn table(&mut self, ui: &mut Ui, words: &RawDevelopWords, table: &[Slider]) {
        for row in table {
            let stops = row.stops.map(|stops| stops());
            let auto = AutoPoint::of(row.key);
            self.auto_row = auto.is_some();
            let shift_double =
                self.slider(ui, (row.word)(words), (row.get)(self.base), (row.get)(self.defaults), row.min..=row.max, row.step, stops, row.set);
            self.auto_row = false;
            if shift_double {
                self.pass.auto_point = auto;
            }
        }
    }

    /// The Curve section's editor over the point curve.
    fn curve(&mut self, ui: &mut Ui, label: &Label) {
        let curve = curve_of(&self.base.point_curve);
        let shown = CurveEditor::new(label.clone(), Bind::given(curve)).levels(LEVELS as u32).show(ui);
        self.pass.edit.extend(lift(shown.edit.events, self.base, &|settings: &mut RawDevelopSettings, curve: Curve| {
            settings.point_curve = points_of(&curve);
        }));
    }

    /// The three region splits under the editor: between shadows and darks, darks and lights, lights and highlights.
    fn splits(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        let labels = [&words.curve_shadow_split, &words.curve_midtone_split, &words.curve_highlight_split];
        for (i, label) in labels.into_iter().enumerate() {
            let (value, default) = (self.base.curve_splits[i], self.defaults.curve_splits[i]);
            self.slider(ui, label, value, default, 0.0..=100.0, 1.0, None, move |settings, v| settings.curve_splits[i] = v);
        }
    }

    /// The Calibration section's rows: Shadows Tint, then each primary's Hue and Saturation.
    fn calibration(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        self.table(ui, words, CALIBRATION);
        let primaries = [&words.primary_red, &words.primary_green, &words.primary_blue];
        for (i, primary) in primaries.into_iter().enumerate() {
            let fill = [("primary", primary.as_str())];
            let hue = Label::from(words.calibration_hue.fill(&fill));
            let (value, default) = (self.base.calibration_hue[i], self.defaults.calibration_hue[i]);
            self.slider(ui, &hue, value, default, -100.0..=100.0, 1.0, None, move |settings, v| settings.calibration_hue[i] = v);
            let sat = Label::from(words.calibration_sat.fill(&fill));
            let (value, default) = (self.base.calibration_sat[i], self.defaults.calibration_sat[i]);
            self.slider(ui, &sat, value, default, -100.0..=100.0, 1.0, None, move |settings, v| settings.calibration_sat[i] = v);
        }
    }

    /// The Black and White section: the switch, then the mix of the eight colours while it is on (how light each
    /// colour turns in grey).
    pub(super) fn gray_mix(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        if clicked(&Button::new(words.auto_mix.clone()).id_salt("auto-gray-mix").show(ui)) {
            self.pass.auto_mix = true;
        }
        self.drag_on_picture(ui, words, TargetMode::Gray);
        let bands = [
            &words.band_reds,
            &words.band_oranges,
            &words.band_yellows,
            &words.band_greens,
            &words.band_aquas,
            &words.band_blues,
            &words.band_purples,
            &words.band_magentas,
        ];
        for (k, band) in bands.into_iter().enumerate() {
            let (value, default) = (self.base.gray_mix[k], self.defaults.gray_mix[k]);
            self.slider(ui, band, value, default, -100.0..=100.0, 1.0, None, move |settings, v| settings.gray_mix[k] = v);
        }
    }

    /// The Point Color section: the picker, a select of the samples picked, the selected one's Delete, then its Hue,
    /// Saturation and Luminance shifts, Variance and Range.
    pub(super) fn point_color(&mut self, ui: &mut Ui, words: &RawDevelopWords, selected: Option<usize>) {
        let count = self.base.point_colors.len();
        if count < MAX_POINT_COLORS && clicked(&Button::new(words.point_picker.clone()).id_salt("point-picker").show(ui)) {
            self.pass.point = Some(PointPick::Picker);
        }
        // The first sample stands for the selected one until one is picked (settings loaded with samples, say).
        let Some(at) = selected.filter(|at| *at < count).or((count > 0).then_some(0)) else { return };
        let entries: Vec<Entry<usize>> =
            (0..count).map(|k| Entry::new(k, Label::from(words.point_sample.fill(&[("n", (k + 1).to_string().as_str())])))).collect();
        let events = Select::new(words.point_samples.clone(), Bind::given(at), &entries).id_salt("point-samples").show(ui).events;
        if let Some(&picked) = events.value() {
            self.pass.point = Some(PointPick::Select(picked));
        }
        if clicked(&Button::new(words.point_delete.clone()).id_salt("point-delete").show(ui)) {
            self.pass.point = Some(PointPick::Delete(at));
        }
        let now = self.base.point_colors[at];
        let was = PointColorSample::new(now.rgb);
        let rows: [(&Label, PointField, RangeInclusive<f64>); 5] = [
            (&words.point_hue, PointField::Hue, -100.0..=100.0),
            (&words.point_saturation, PointField::Saturation, -100.0..=100.0),
            (&words.point_luminance, PointField::Luminance, -100.0..=100.0),
            (&words.point_variance, PointField::Variance, -100.0..=100.0),
            (&words.point_range, PointField::Range, 0.0..=100.0),
        ];
        for (label, field, range) in rows {
            let (value, default) = (field.of(&now), field.of(&was));
            self.slider(ui, label, value, default, range, 1.0, None, move |settings, v| {
                if let Some(sample) = settings.point_colors.get_mut(at) {
                    field.set(sample, v);
                }
            });
        }
    }

    /// The Crop section: the Crop tool, the aspect a crop takes, Straighten (which keeps the crop on the picture), the
    /// quarter turns and Reset, with a line saying how the raw opens turned.
    fn crop(&mut self, ui: &mut Ui, words: &RawDevelopWords, size: [u32; 2]) {
        if clicked(&Button::new(words.crop_tool.clone()).id_salt("crop-tool").show(ui)) {
            self.pass.geometry = Some(GeometryPick::CropTool);
        }
        // The select applies an aspect once: it shows its prompt, not a value, so the same aspect can be picked again.
        let entries: Vec<Entry<usize>> = ASPECTS
            .into_iter()
            .enumerate()
            .map(|(k, aspect)| match aspect {
                None => Entry::new(k + 1, words.aspect_as_shot.clone()),
                Some((w, h)) => {
                    Entry::new(k + 1, Label::from(words.aspect_ratio.fill(&[("w", w.to_string().as_str()), ("h", h.to_string().as_str())])))
                }
            })
            .collect();
        let events = Select::new(words.aspect.clone(), Bind::given(0usize), &entries)
            .placeholder(words.aspect_pick.clone())
            .id_salt("crop-aspect")
            .show(ui)
            .events;
        if let Some(&picked) = events.value()
            && let Some(&aspect) = picked.checked_sub(1).and_then(|k| ASPECTS.get(k))
        {
            self.pass.geometry = Some(GeometryPick::Aspect(aspect));
        }
        let frame = [f64::from(size[0].max(1)), f64::from(size[1].max(1))];
        self.slider(ui, &words.straighten, self.base.straighten, 0.0, -45.0..=45.0, 0.1, None, move |settings, v| {
            settings.straighten = v;
            settings.crop = crate::raw::crop_inside(settings.crop, v, frame);
        });
        Row::new().show(ui, |ui, _| {
            if clicked(&Button::new(words.turn_left.clone()).id_salt("turn-left").show(ui)) {
                self.pass.geometry = Some(GeometryPick::TurnLeft);
            }
            if clicked(&Button::new(words.turn_right.clone()).id_salt("turn-right").show(ui)) {
                self.pass.geometry = Some(GeometryPick::TurnRight);
            }
            let changed = !self.base.geometry_neutral();
            if clicked(&Button::new(words.reset_crop.clone()).id_salt("reset-crop").enabled(changed).show(ui)) {
                self.pass.geometry = Some(GeometryPick::Reset);
            }
        });
        if !self.base.quarter_turns.is_multiple_of(4) {
            let degrees = (u32::from(self.base.quarter_turns % 4) * 90).to_string();
            Text::new(Label::from(words.opens_turned.fill(&[("degrees", degrees.as_str())]))).role(TypeRole::Caption).show(ui);
        }
    }

    /// The Vignetting style select.
    fn vignette_style(&mut self, ui: &mut Ui, words: &RawDevelopWords) {
        let entries = [
            Entry::new(VignetteStyle::HighlightPriority, words.highlight_priority.clone()),
            Entry::new(VignetteStyle::ColorPriority, words.color_priority.clone()),
            Entry::new(VignetteStyle::PaintOverlay, words.paint_overlay.clone()),
        ];
        let events = Select::new(words.vignette_style.clone(), Bind::given(self.base.vignette_style), &entries).show(ui).events;
        self.pass.edit.extend(lift(events, self.base, &|settings: &mut RawDevelopSettings, style: VignetteStyle| settings.vignette_style = style));
    }

    /// The White Balance row: As Shot, Auto (read off the picture), the presets for kinds of light when the app knows
    /// the colour temperature the photo was shot at, or Custom; the White Balance tool; and the colour temperature the
    /// picture is balanced for, when known.
    fn white_balance(&mut self, ui: &mut Ui, words: &RawDevelopWords, as_shot: Option<f32>) {
        let (t, n) = (self.base.temperature, self.base.tint);
        let as_shot_now = t == 0.0 && n == 0.0;
        let mut entries = vec![Entry::new(WhiteShown::AsShot, words.white_as_shot.clone()), Entry::new(WhiteShown::Auto, words.white_auto.clone())];
        if as_shot.is_some() {
            entries.extend(PRESETS.iter().map(|(preset, _)| Entry::new(WhiteShown::Preset(*preset), preset_word(words, *preset).clone())));
        }
        entries.push(Entry::new(WhiteShown::Custom, words.white_custom.clone()));
        let preset_now = as_shot.and_then(|k| PRESETS.iter().find(|(_, kelvin)| kelvin_shift(k, *kelvin as f32) == (t, n)).map(|(p, _)| *p));
        let shown = match (as_shot_now, preset_now) {
            (true, _) => WhiteShown::AsShot,
            (false, Some(preset)) => WhiteShown::Preset(preset),
            (false, None) => WhiteShown::Custom,
        };
        let events = Select::new(words.white_balance.clone(), Bind::given(shown), &entries).show(ui).events;
        match events.value().copied() {
            Some(WhiteShown::AsShot) if !as_shot_now => self.pass.white = Some(WhiteBalancePick::AsShot),
            Some(WhiteShown::Auto) => self.pass.white = Some(WhiteBalancePick::Auto),
            Some(WhiteShown::Preset(preset)) => {
                if let Some((_, kelvin)) = PRESETS.iter().find(|(p, _)| *p == preset) {
                    self.pass.white = Some(WhiteBalancePick::Kelvin(*kelvin));
                }
            }
            _ => {}
        }
        if clicked(&Button::new(words.white_picker.clone()).id_salt("white-picker").show(ui)) {
            self.pass.white = Some(WhiteBalancePick::Picker);
        }
        if let Some(k) = as_shot {
            let now = kelvin_of(k, t).to_string();
            Text::new(Label::from(words.white_kelvin.fill(&[("k", now.as_str())]))).role(TypeRole::Caption).show(ui);
        }
    }

    /// The Demosaic select of the Detail section.
    fn demosaic(&mut self, ui: &mut Ui, words: &RawDevelopWords, current: Demosaic, denoiser: Option<&str>) {
        let entries = [
            Entry::new(Demosaic::Ahd, words.demosaic_ahd.clone()),
            Entry::new(Demosaic::Mhc, words.demosaic_mhc.clone()),
            Entry::new(Demosaic::Bilinear, words.demosaic_bilinear.clone()),
            Entry::new(Demosaic::Denoise, words.demosaic_denoise.clone()),
        ];
        let events = Select::new(words.demosaic.clone(), Bind::given(current), &entries).show(ui).events;
        if let Some(picked) = events.value().copied() {
            self.pass.demosaic = Some(picked);
        }
        // Denoise says what it runs: the app's model, or the built-in denoiser.
        if current == Demosaic::Denoise {
            let with = match denoiser {
                Some(model) => Label::from(words.denoise_with.fill(&[("model", model)])),
                None => words.denoise_builtin.clone(),
            };
            Text::new(with).role(TypeRole::Caption).show(ui);
        }
        // The preview shows the raw as it was first decoded: a new method applies when it opens.
        Text::new(words.demosaic_on_open.clone()).role(TypeRole::Caption).show(ui);
    }
}

/// A develop section of the Edit pane: its title, and on its header the eye (off leaves the section's settings out of
/// the picture, which keeps them) and Reset (its settings back to their defaults, one history step; off while they
/// are). The body is `body`.
#[allow(clippy::too_many_arguments)]
fn develop_section(
    ui: &mut Ui,
    rows: &mut Rows<'_>,
    words: &RawDevelopWords,
    which: DevelopSection,
    hidden: bool,
    open: bool,
    body: impl FnOnce(&mut Ui, &mut Rows<'_>),
) {
    let title = section_title(words, which);
    let changed = !which.at_rest(rows.base, rows.defaults);
    let (mut reset, mut toggled) = (false, false);
    let mut body = Some(body);
    section(title, which.name(), open)
        .controls(|ui, _| {
            let (icon, word) = if hidden { ("eye_off", &words.show_section) } else { ("eye", &words.hide_section) };
            let name = word.fill(&[("section", title.as_str())]);
            if clicked(&IconButton::new(IconId::new(icon)).label(name).id_salt((which.name(), "eye")).selected(!hidden).show(ui)) {
                toggled = true;
            }
            let name = words.reset_section.fill(&[("section", title.as_str())]);
            if clicked(&IconButton::new(IconId::new("reset")).label(name).id_salt((which.name(), "reset")).enabled(changed).show(ui)) {
                reset = true;
            }
        })
        .show(ui, |ui, _| {
            if let Some(body) = body.take() {
                body(ui, rows);
            }
        });
    if reset {
        let mut next = rows.base.clone();
        which.reset(&mut next, rows.defaults);
        let name: std::sync::Arc<str> = std::sync::Arc::from(words.reset_section.fill(&[("section", title.as_str())]).as_str());
        rows.pass.edit.push(EditEvent::set(Mixed::Same(rows.base.clone()), next, name, None));
    }
    if toggled {
        rows.pass.toggled = Some(which);
    }
}

/// A develop section's title.
pub(super) fn section_title(words: &RawDevelopWords, which: DevelopSection) -> &Label {
    match which {
        DevelopSection::Light => &words.section_light,
        DevelopSection::Color => &words.section_color,
        DevelopSection::Effects => &words.section_effects,
        DevelopSection::Curve => &words.section_curve,
        DevelopSection::ColorMixer => &words.section_color_mixer,
        DevelopSection::ColorGrading => &words.section_color_grading,
        DevelopSection::Detail => &words.section_detail,
        DevelopSection::Optics => &words.section_optics,
        DevelopSection::LensBlur => &words.lens_blur,
        DevelopSection::Calibration => &words.section_calibration,
    }
}

/// A profile's name.
fn look_word(words: &RawDevelopWords, profile: LookProfile) -> &Label {
    match profile {
        LookProfile::Neutral => &words.look_neutral,
        LookProfile::Vivid => &words.look_vivid,
        LookProfile::Landscape => &words.look_landscape,
        LookProfile::Portrait => &words.look_portrait,
        LookProfile::Monochrome => &words.look_monochrome,
        _ => &words.look_camera,
    }
}

/// A white balance preset's name.
fn preset_word(words: &RawDevelopWords, preset: WhitePreset) -> &Label {
    match preset {
        WhitePreset::Daylight => &words.white_daylight,
        WhitePreset::Cloudy => &words.white_cloudy,
        WhitePreset::Shade => &words.white_shade,
        WhitePreset::Tungsten => &words.white_tungsten,
        WhitePreset::Fluorescent => &words.white_fluorescent,
        WhitePreset::Flash => &words.white_flash,
    }
}

/// A collapsible section whose open state is remembered under `craft_imaging.raw_develop.sections.<name>` (a key of its
/// own since every section opens at first: a state an earlier build saved closed is not read).
pub(super) fn section<'a>(label: &Label, name: &str, open: bool) -> Section<'a> {
    Section::new(label.clone()).remember(SaveKey::named(format!("craft_imaging.raw_develop.sections.{name}"))).initially_open(open)
}

/// The control column: Light, Color, Effects, Curve, Color Mixer, Color Grading, Detail and Calibration sections. Each
/// row shows `Bind::given(f64::from(value))` and writes its edit back as `f32`.
#[must_use = "show the panel with `show`"]
#[derive(Pattern, Props)]
pub struct RawDevelopPanel<'a> {
    settings: Bind<'a, RawDevelopSettings>,
    /// The demosaic select shows while a raw is being opened.
    #[prop]
    demosaic: Option<Demosaic>,
    /// The Point Color sample the sliders change.
    #[prop]
    point_selected: Option<usize>,
    /// The picture's size in pixels, for a raw being opened: the Crop pane can show.
    #[prop]
    geometry: Option<[u32; 2]>,
    /// The pane shown: the develop sections, or the crop.
    #[prop]
    pane: RawPane,
    /// The sections whose eye is off: the picture goes without them.
    #[prop]
    hidden: Vec<DevelopSection>,
    /// The colour temperature the photo was shot at, in kelvin, when the app knows it: the presets show.
    #[prop]
    as_shot_kelvin: Option<f32>,
    /// What the app knows of the photo's lens.
    #[prop]
    lens_status: LensStatus,
    /// The mask the Masks pane shows.
    #[prop]
    mask_selected: Option<usize>,
    /// The denoise model Denoise runs, as the app names it; `None` for the built-in denoiser.
    #[prop]
    denoiser: Option<String>,
    /// The brush the Masks pane paints with.
    #[prop]
    brush: BrushSettings,
}

/// The panes of the settings column, picked on the rail beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RawPane {
    /// The develop sections.
    #[default]
    Edit,
    /// Crop and Rotate (a raw being opened).
    Crop,
    /// The presets.
    Presets,
    /// The snapshots.
    Snapshots,
    /// The masks.
    Masks,
}

impl<'a> RawDevelopPanel<'a> {
    /// The panel over `settings`.
    pub fn new(settings: Bind<'a, RawDevelopSettings>) -> Self {
        RawDevelopPanel {
            settings,
            demosaic: None,
            point_selected: None,
            geometry: None,
            pane: RawPane::Edit,
            hidden: Vec::new(),
            as_shot_kelvin: None,
            lens_status: LensStatus::Unknown,
            mask_selected: None,
            denoiser: None,
            brush: BrushSettings::default(),
        }
    }

    /// Draws the sections. A body that runs twice in one pass (the measuring run, then the real one) builds its rows
    /// afresh each run; only the real run sees input, so the edit is the real run's.
    pub fn show(self, ui: &mut Ui) -> RawDevelopPanelOutput {
        let Self { mut settings, demosaic, point_selected, geometry, pane, hidden, as_shot_kelvin, lens_status, mask_selected, denoiser, brush } =
            self;
        let words = Env::of(ui).words::<RawDevelopWords>();
        let defaults = RawDevelopSettings::default();
        // Across the Settings column, so the slider rows span it as the scope strip above them does.
        let shown = Stack::new().fill_width().show(ui, |ui, root| {
            let Some(base) = settings.reborrow().read(root).and_then(|held| held.same().cloned()) else { return Pass::default() };
            let mut rows = Rows::new(&base, &defaults);
            if let Some(size) = geometry.filter(|_| pane == RawPane::Crop) {
                rows.crop(ui, &words, size);
            }
            if pane == RawPane::Edit {
                // The pane's header, then the profile the picture starts from, then the sections in Camera Raw's
                // order, each with its eye and Reset: Light and Color open, the others closed until opened.
                rows.edit_header(ui, &words);
                rows.look(ui, &words);
                let eye = |section: DevelopSection| hidden.contains(&section);
                develop_section(ui, &mut rows, &words, DevelopSection::Light, eye(DevelopSection::Light), true, |ui, rows| {
                    rows.table(ui, &words, LIGHT);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Color, eye(DevelopSection::Color), true, |ui, rows| {
                    rows.white_balance(ui, &words, as_shot_kelvin);
                    rows.table(ui, &words, COLOR_TEMPERATURE);
                    rows.table(ui, &words, PRESENCE);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Effects, eye(DevelopSection::Effects), true, |ui, rows| {
                    rows.table(ui, &words, EFFECTS);
                    rows.vignette_style(ui, &words);
                    rows.table(ui, &words, VIGNETTE);
                    rows.table(ui, &words, GRAIN);
                    rows.glow(ui, &words);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Curve, eye(DevelopSection::Curve), true, |ui, rows| {
                    rows.curve(ui, &words.section_curve);
                    rows.table(ui, &words, CURVE_REGIONS);
                    rows.splits(ui, &words);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::ColorMixer, eye(DevelopSection::ColorMixer), true, |ui, rows| {
                    mixer::color_mixer(ui, rows, &words, point_selected);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::ColorGrading, eye(DevelopSection::ColorGrading), true, |ui, rows| {
                    mixer::color_grading(ui, rows, &words);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Detail, eye(DevelopSection::Detail), true, |ui, rows| {
                    if let Some(current) = demosaic {
                        rows.demosaic(ui, &words, current, denoiser.as_deref());
                    }
                    rows.table(ui, &words, DETAIL);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Optics, eye(DevelopSection::Optics), true, |ui, rows| {
                    rows.optics(ui, &words, &lens_status);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::LensBlur, eye(DevelopSection::LensBlur), true, |ui, rows| {
                    rows.lens_blur(ui, &words);
                });
                develop_section(ui, &mut rows, &words, DevelopSection::Calibration, eye(DevelopSection::Calibration), true, |ui, rows| {
                    rows.calibration(ui, &words);
                });
            }
            if pane == RawPane::Masks {
                masking::pane(ui, &mut rows, &words, mask_selected, brush);
            }
            for event in &rows.pass.edit {
                settings.reborrow().write(root, event);
            }
            rows.pass
        });
        let pass = shown.inner.unwrap_or_default();
        RawDevelopPanelOutput {
            edit: EditResponse::lifted(shown.output.clone(), pass.edit, None),
            response: shown.output,
            auto: pass.auto,
            demosaic: pass.demosaic,
            white: pass.white,
            point: pass.point,
            auto_point: pass.auto_point,
            auto_mix: pass.auto_mix,
            geometry: pass.geometry,
            targeted: pass.targeted,
            toggled: pass.toggled,
            download_lenses: pass.download_lenses,
            focus_picker: pass.focus_picker,
            mask: pass.mask,
            brush: pass.brush,
        }
    }
}
