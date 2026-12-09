//! The RAW Develop workspace: a full-window editor of the Camera Raw settings over the app's develop.
//!
//! [`RawDevelopWorkspace`] is a [`FullWindowWorkspace`] the app opens as a `HostedWorkspace`. The window has a title
//! bar naming the raw shown (Preferences and Full Window at its end); the filmstrip down the left while several raws
//! are being opened (or along the bottom of the picture); the preview canvas with the bar under it (Fit, the zoom
//! menu, the filmstrip's button and Filter, the stars and Reject, Before and After); at the end edge the scope
//! ([`RawScopeStrip`], or [`RawFloatingScope`] while it floats) over the [`RawDevelopPanel`], and the rail of panes
//! and tools; and a footer across the window with the output line and the buttons. The app's [`RawDevelopSource`]
//! develops the preview; the workspace keeps the settings, their history, the scope's state and the color samplers.
//!
//! Files: `mod.rs` the workspace, `source.rs` the app's side, `filmstrip.rs` the raw tiles, `commands.rs` the keys,
//! `words.rs` the words of the workspace and of the components below, `controls.rs` the panel, `mixer.rs` the Color
//! Mixer, `scopes.rs` the scope strips, `preview.rs` the samplers' readouts and the clipping overlay.
//!
//! [`FullWindowWorkspace`]: craft_ui::dialog::FullWindowWorkspace

mod commands;
pub(crate) mod controls;
mod crop;
pub(crate) mod filmstrip;
pub(crate) mod gray_mix;
mod masking;
mod mixer;
mod presets;
mod preview;
pub(crate) mod scopes;
pub(crate) mod sections;
mod source;
#[cfg(feature = "suite")]
pub(crate) mod stories;
pub(crate) mod targeted;
pub(crate) mod white_balance;
mod words;

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use craft_behavior::edit_history::Step;
use craft_behavior::kurbo::Rect as DocRect;
use craft_behavior::{CancelReason, EditEvent, EditHistory, IconId, Mixed, PixelSize};
use craft_color_ui::ui::{ColorSamplerMarks, ColorSamplerTool, ColorSamplers, SamplerCache, SamplerEvent};
use craft_theme::TypeRole;
use craft_ui::buttons::{Button, IconButton, Link};
use craft_ui::canvas::{NavigationOptions, PixelRect, RasterSource, ToolHost, ViewCommands, WheelScheme, ZoomTool};
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Entry, Pattern, Props as _, Remember as _, RowAlign, Show as _, ShowContainer as _, Trigger, clicked};
use craft_ui::dialog::{
    DialogResult, DialogWords, FieldRefusal, FullWindowCanvas, FullWindowDialog, FullWindowSide, FullWindowStatus, FullWindowTitle, FullWindowView,
    FullWindowWorkspace, SideFooter, WorkspaceCx, WorkspacePass, serde_fields, set_serde_field,
};
use craft_ui::display::{Divider, Elide, Picture, Progress, Shade, Text};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::list::ThumbAspect;
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::pickers::Select;
use craft_ui::popover::Popover;
use craft_ui::primitives::{Checker, IconSpec};
use craft_ui::runtime::commands::{CommandSet as _, CommandState, Commands as _, FirePhase};
use craft_ui::runtime::env::{Env, Label, in_room};
use craft_ui::runtime::memory::{SaveKey, saved_value, set_saved_value};
use craft_ui::runtime::pending::Pending;
use craft_ui::runtime::words::CommonWords;
use craft_ui::sections::{DialogRole, FooterButton, HeaderCommand};
use egui::{Context, Id, Ui};

pub use commands::RawDevelopCommands;
pub use controls::{AutoPoint, GeometryPick, LensStatus, PointPick, RawDevelopPanel, RawDevelopPanelOutput, RawPane, WhiteBalancePick};
pub use filmstrip::{ColorLabel, FilmPicks, RatingFilter, RawFilmItem, RawFilmstrip};
pub use masking::{BrushSettings, MaskPick, NewMask};
pub use presets::RawPreset;
pub use scopes::{RawFloatingScope, RawScopeStrip, RawScopeStripOutput};
pub use sections::{DevelopSection, without_hidden};
pub use source::{RawDevelopSource, RawPreviewRequest, RawView};
pub use targeted::TargetMode;
pub use words::RawDevelopWords;

pub use crate::raw::Demosaic;
use crate::raw::{MAX_POINT_COLORS, PointColorSample, RawDevelopSettings};
use crate::ui::live_preview::settings_hash;
use crate::ui::scopes::{COLORS_CHANNEL, ClippingDiagnostic, ClippingMode, ScopeCommand, ScopePanel, ScopePanelState, ScopeReadout, ScopeSettings};

/// The saved slot of the scope's settings, shared by every open of the workspace.
const SCOPE_KEY: SaveKey = SaveKey::new("craft_imaging.raw_develop.scope");
/// Where the filmstrip runs: along the bottom (true) or down the left, as the workspace opens by default.
const STRIP_BOTTOM_KEY: SaveKey = SaveKey::new("craft_imaging.raw_develop.strip_bottom");

/// The filmstrip's column down the left of the picture: a tile 200 points wide and its scroll bar.
const STRIP_COLUMN: f32 = 214.0;

/// The filmstrip's row along the bottom of the picture: a tile 150 points tall and its scroll bar.
const STRIP_ROW: f32 = 166.0;

/// Where the workspace's result goes: the footer's buttons follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RawTarget {
    /// A filter on a layer: OK and Cancel.
    Filter,
    /// A smart filter: OK and Cancel.
    SmartFilter,
    /// Raws being opened: Open, Cancel and Done.
    OpenRaw,
}

impl RawTarget {
    /// The button that is the default outcome.
    fn accept(self) -> RawFinish {
        match self {
            RawTarget::OpenRaw => RawFinish::Open,
            RawTarget::Filter | RawTarget::SmartFilter => RawFinish::Ok,
        }
    }
}

/// What opens the workspace.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RawDevelopOpen {
    /// The raw's or the layer's name: the title's subject.
    pub subject: String,
    /// The picture's size in document pixels.
    pub size: PixelSize,
    /// Where the result goes.
    pub target: RawTarget,
    /// The settings to start from.
    pub settings: RawDevelopSettings,
    /// The settings Reset restores.
    pub original: RawDevelopSettings,
    /// The demosaic, while raws are being opened.
    pub demosaic: Option<Demosaic>,
    /// The filmstrip tiles, one per raw.
    pub filmstrip: Vec<RawFilmItem>,
    /// The raw shown.
    pub current: usize,
    /// The user's navigation options.
    pub navigation: NavigationOptions,
    /// The user's transparency grid.
    pub checkerboard: Option<Checker>,
}

impl RawDevelopOpen {
    /// Opens on `subject` of `size` with `settings`, for `target`. Reset restores `settings` until
    /// [`original`](Self::original) says otherwise.
    pub fn new(subject: impl Into<String>, size: PixelSize, target: RawTarget, settings: RawDevelopSettings) -> Self {
        Self {
            subject: subject.into(),
            size,
            target,
            original: settings.clone(),
            settings,
            demosaic: None,
            filmstrip: Vec::new(),
            current: 0,
            navigation: NavigationOptions::default(),
            checkerboard: None,
        }
    }

    /// Sets the settings Reset restores.
    #[must_use]
    pub fn original(mut self, original: RawDevelopSettings) -> Self {
        self.original = original;
        self
    }

    /// Sets the demosaic the raw is opened with.
    #[must_use]
    pub fn demosaic(mut self, demosaic: Demosaic) -> Self {
        self.demosaic = Some(demosaic);
        self
    }

    /// Sets the filmstrip's tiles and the raw shown.
    #[must_use]
    pub fn filmstrip(mut self, items: Vec<RawFilmItem>, current: usize) -> Self {
        self.filmstrip = items;
        self.current = current;
        self
    }

    /// Sets the user's navigation options.
    #[must_use]
    pub fn navigation(mut self, navigation: NavigationOptions) -> Self {
        self.navigation = navigation;
        self
    }

    /// Sets the user's transparency grid.
    #[must_use]
    pub fn checkerboard(mut self, checker: Checker) -> Self {
        self.checkerboard = Some(checker);
        self
    }
}

/// What the workspace reports.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum RawDevelopEvent {
    /// The settings changed.
    Settings(Box<EditEvent<RawDevelopSettings>>),
    /// A filmstrip pick: the app keeps the current raw's settings and calls `show_item`.
    Show(usize),
    /// Load Settings asks the app for a file.
    LoadSettings,
    /// Save Settings asks the app for a file.
    SaveSettings,
    /// Raws `to` (filmstrip tiles) were rated `rating` (−1 rejected, 0 unrated, 1 … 5 stars): the app keeps it.
    Rate {
        /// The filmstrip tiles rated.
        to: Vec<usize>,
        /// Their rating.
        rating: i8,
    },
    /// The snapshots of raw `at` (a filmstrip tile) changed: one was made, replaced or deleted. The app keeps them.
    Snapshots {
        /// The filmstrip tile.
        at: usize,
        /// Its snapshots now.
        snapshots: Vec<RawPreset>,
    },
    /// Raws `to` (filmstrip tiles) were given the colour `label`, or none: the app keeps it.
    Label {
        /// The filmstrip tiles labelled.
        to: Vec<usize>,
        /// Their label.
        label: Option<ColorLabel>,
    },
    /// Sync or Paste Settings: the app gives raws `to` (filmstrip tiles, the shown one not among them) `settings`, as
    /// if each had been shown and set so.
    Sync {
        /// The filmstrip tiles to set.
        to: Vec<usize>,
        /// Their settings from now on.
        settings: Box<RawDevelopSettings>,
    },
    /// The settings column's Raw Preferences button, or a click on the output line: the app opens its preferences of
    /// raws (how they open, what they open as).
    Preferences,
    /// Paste Settings after Copy Some Settings: the app gives raws `to` (filmstrip tiles, the shown one not among them)
    /// the fields of `sections` from `settings`, each keeping its own other settings ([`paste_sections`]).
    PasteSome {
        /// The filmstrip tiles to set.
        to: Vec<usize>,
        /// The settings copied.
        settings: Box<RawDevelopSettings>,
        /// The sections whose fields are pasted.
        sections: Vec<DevelopSection>,
    },
    /// Save Preset: the app keeps `settings` as the preset `name`, in place of one of that name.
    SavePreset {
        /// The preset's name.
        name: String,
        /// Its settings.
        settings: Box<RawDevelopSettings>,
    },
    /// A preset's Delete: the app forgets the preset `name`.
    DeletePreset {
        /// The preset's name.
        name: String,
    },
    /// The Optics section's Download Lens Database: the app fetches the lens database and says how it goes
    /// ([`RawDevelopWorkspace::set_lens_status`]).
    DownloadLensDatabase,
    /// Merge to HDR or to Panorama of raws `from` (filmstrip tiles, two or more): the app merges them into a new
    /// picture.
    Merge {
        /// HDR or panorama.
        kind: MergeKind,
        /// The filmstrip tiles merged, in order.
        from: Vec<usize>,
    },
}

/// What a merge of several raws makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MergeKind {
    /// One picture of a wider range of light from exposures of the same scene.
    Hdr,
    /// One wider picture from overlapping shots.
    Panorama,
}

/// How the workspace finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RawFinish {
    /// OK of a filter or a smart filter.
    Ok,
    /// Open of raws being opened.
    Open,
    /// Done of raws being opened.
    Done,
}

/// What OK answers.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RawDevelopResult {
    /// The button that finished it.
    pub finish: RawFinish,
    /// The settings at the end.
    pub settings: RawDevelopSettings,
    /// The demosaic, while raws are being opened.
    pub demosaic: Option<Demosaic>,
    /// The filmstrip tiles picked to open, in order, the one shown among them: Open opens each.
    pub picked: Vec<usize>,
}

/// A picture shown in place of a raw that is still on its way, such as the camera's own preview
/// inside the raw file: the canvas shows it fitted, named by its label, and the settings wait
/// until the app shows the raw itself ([`RawDevelopWorkspace::show_item`] puts it away).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RawStandIn {
    /// The picture, as a texture the app keeps alive while it is shown.
    pub picture: egui::load::SizedTexture,
    /// What it is, for the zoom bar's note and a screen reader: "Camera preview of IMG_0004.CR3".
    pub label: Label,
}

impl RawStandIn {
    /// `picture`, named `label`.
    pub fn new(picture: egui::load::SizedTexture, label: impl Into<Label>) -> Self {
        Self { picture, label: label.into() }
    }
}

/// The tool the canvas runs; the Hand tool is the canvas's own navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum RawTool {
    #[default]
    Hand,
    Zoom,
    Sampler,
    /// The White Balance tool: a click makes the pixel there grey.
    WhiteBalance,
    /// The Point Color picker: a click picks the colour there for Point Color to change.
    PointColor,
    /// The Crop tool: a drag draws, sizes or moves the crop a raw opens with.
    Crop,
    /// Drag on Picture: a drag up or down changes the bands of the colour pressed.
    Targeted(TargetMode),
    /// The picked mask's tool: a drag lays its gradient or paints its brush, a click adds a colour to its range.
    Mask,
    /// Lens Blur's Pick Focus: a click sets the point in focus.
    Focus,
}

/// What a footer button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Footer {
    Finish(RawFinish),
    Save,
    Load,
    Copy,
    Paste,
    Sync,
    SelectAll,
    Cancel,
}

/// A change the passes ask of the workspace, applied after the dialog has been shown.
enum Action {
    /// An edit of the settings from the panel or the scope's tone zones.
    Edit(Box<EditEvent<RawDevelopSettings>>),
    /// The Auto button.
    Auto,
    /// Whites or Blacks set from the picture (a Shift+double-click on its slider).
    AutoPoint(AutoPoint),
    /// Black and white's Auto mix.
    AutoMix,
    /// The White Balance row.
    White(WhiteBalancePick),
    /// A click of the White Balance tool, at a document point.
    WhiteAt([f64; 2]),
    /// The Point Color section's picker, select or delete.
    Point(PointPick),
    /// A click of the Point Color picker, at a document point.
    PointAt([f64; 2]),
    /// The Crop section's tool, turns, aspect or reset.
    Geometry(GeometryPick),
    /// The crop a drag of the Crop tool left.
    Crop([f32; 4]),
    /// A Drag on Picture button.
    Targeted(TargetMode),
    /// A section's eye.
    Toggle(DevelopSection),
    /// A pane picked on the rail.
    Pane(RawPane),
    /// A filmstrip pick.
    Show(usize),
    /// Copy, Paste or Sync Settings, or Select All, by its key.
    Settings(Footer),
    /// A preset applied, saved or deleted.
    Preset(presets::PresetPick),
    /// A snapshot gone back to, made or deleted.
    Snapshot(presets::PresetPick),
    /// The before and after layout changed, or swapped sides.
    Compare((RawCompare, bool)),
    /// The picked raws rated (−1 rejected, 0 none, 1 … 5 stars), or rejected or not ([`REJECT_TOGGLE`]).
    Rate(i8),
    /// The filmstrip's filter by rating changed.
    Filter(RatingFilter),
    /// The picked raws labelled, or the label taken off when they all have it.
    Label(ColorLabel),
    /// An undo or redo.
    Step(Step),
    /// Download Lens Database.
    DownloadLenses,
    /// Lens Blur's Pick Focus.
    FocusPicker,
    /// A click of Pick Focus, at a document point.
    FocusAt([f64; 2]),
    /// What the Masks pane asked.
    Mask(MaskPick),
    /// The brush the Masks pane set.
    Brush(BrushSettings),
    /// The grid view shows, or goes.
    Grid(bool),
    /// The grid over the picture shows, or goes.
    GridOverlay(bool),
    /// Merge the picked raws.
    Merge(MergeKind),
    /// Save Settings or Load Settings, from the Presets pane's buttons.
    File(Footer),
    /// The filmstrip moves down the left of the picture (true) or along its bottom.
    StripLeft(bool),
    /// The filmstrip's button hides the filmstrip (true) or shows it again.
    StripHidden(bool),
    /// A tool of the rail: Zoom, Hand or Color Sampler.
    Tool(RawTool),
    /// The app's preferences of raws open.
    Preferences,
    /// Copy Some Settings' popover opens, every section checked.
    CopySome,
    /// Copy Some Settings copies the sections checked; none checked copies nothing.
    CopySections(Vec<DevelopSection>),
}

/// The largest crop of `aspect` (width over height, in pixels; `None` the picture's own) centred in `crop`, held to the
/// picture straightened `straighten` degrees, on a `size` picture.
fn aspect_crop(crop: [f32; 4], straighten: f32, aspect: Option<(u32, u32)>, size: [f64; 2]) -> [f32; 4] {
    let [l, t, r, b] = crop.map(f64::from);
    let (w, h) = ((r - l) * size[0], (b - t) * size[1]);
    let want = aspect.map_or(size[0] / size[1], |(aw, ah)| f64::from(aw.max(1)) / f64::from(ah.max(1)));
    let (nw, nh) = if w / h > want { (h * want, h) } else { (w, w / want) };
    let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
    let (hw, hh) = (nw / size[0] / 2.0, nh / size[1] / 2.0);
    let shaped = [cx - hw, cy - hh, cx + hw, cy + hh].map(|v| v as f32);
    crate::raw::crop_inside(shaped, straighten, size)
}

/// What the panel asked for this pass, as the workspace's actions: its edits, then each button's request. Returns
/// the demosaic picked, which isn't an action.
fn panel_actions(out: RawDevelopPanelOutput, queued: &mut Vec<Action>) -> Option<Demosaic> {
    queued.extend(out.edit.events.into_iter().map(|event| Action::Edit(Box::new(event))));
    let asks = [
        out.auto.then_some(Action::Auto),
        out.white.map(Action::White),
        out.point.map(Action::Point),
        out.auto_point.map(Action::AutoPoint),
        out.auto_mix.then_some(Action::AutoMix),
        out.geometry.map(Action::Geometry),
        out.targeted.map(Action::Targeted),
        out.toggled.map(Action::Toggle),
        out.download_lenses.then_some(Action::DownloadLenses),
        out.focus_picker.then_some(Action::FocusPicker),
        out.mask.map(Action::Mask),
        out.brush.map(Action::Brush),
    ];
    queued.extend(asks.into_iter().flatten());
    out.demosaic
}

/// The RAW Develop workspace, titled "RAW Develop (name)" or "RAW Develop Filter (layer)".
///
/// Keys: Y shows the picture before the settings while held; S, H and Z pick the Color Sampler, Hand and Zoom tools; U
/// and O toggle the clipping warnings ([`ScopeCommand`]); ⌘Z and ⇧⌘Z step the history; Enter OK; Esc Cancel.
///
/// A pass applies only its own input: the edits, steps and picks it reports come from that pass's events, and what the
/// automation surface queued (`set_json_field`) is reported once, by the first pass that runs after it.
#[derive(Pattern)]
pub struct RawDevelopWorkspace {
    subject: String,
    size: PixelSize,
    target: RawTarget,
    settings: RawDevelopSettings,
    /// The settings the workspace, or the raw now shown, started from: a curve left as stored passes OK, so an older
    /// Smart Filter stays editable.
    stored: RawDevelopSettings,
    original: RawDevelopSettings,
    demosaic: Option<Demosaic>,
    history: EditHistory<RawDevelopSettings>,
    filmstrip: Vec<RawFilmItem>,
    current: usize,
    picks: FilmPicks,
    stand_in: Option<RawStandIn>,
    navigation: NavigationOptions,
    checkerboard: Option<Checker>,
    view: FullWindowView,
    before: bool,
    tool: RawTool,
    zoom_tool: Option<ZoomTool>,
    canvas: Option<Id>,
    hover: Option<[f64; 2]>,
    /// The scope's state: `None` until the first pass fills it from the saved slot.
    scope: Option<ScopePanelState>,
    /// The scope settings as last written to the saved slot.
    scope_written: Option<ScopeSettings>,
    floating: bool,
    samplers: ColorSamplers,
    sampler_tool: ColorSamplerTool,
    sampler_cache: SamplerCache,
    /// The Crop tool's drag.
    crop_drag: crop::CropDrag,
    /// The pane the settings column shows.
    pane: RawPane,
    /// The sections whose eye is off: the picture and Open go without them; the settings keep them.
    hidden: Vec<DevelopSection>,
    /// Drag on Picture's drag, and while one runs the settings at its press and the bands of the colour pressed.
    target_drag: targeted::TargetDrag,
    target_held: Option<(RawDevelopSettings, [f32; 8])>,
    /// The Alt-drag of Exposure, Whites or Blacks that shows the clipping overlay while it lasts.
    diagnostic: Option<ClippingDiagnostic>,
    status: Option<Label>,
    /// The last White Balance click or Auto found nothing to read: the status line says so until the next one.
    white_unread: bool,
    /// The last Auto Mix found no colour in the picture: the status line says so until the next one.
    mix_unread: bool,
    /// The Point Color sample the sliders change.
    point_selected: Option<usize>,
    /// The settings Copy Settings kept, for Paste Settings.
    copied: Option<RawDevelopSettings>,
    /// The sections Copy Some Settings copied; none after Copy Settings, which copies everything.
    copied_sections: Option<Vec<DevelopSection>>,
    /// Copy Some Settings' popover is open, with the sections checked in it, in the pane's order.
    copy_some: Option<[bool; DevelopSection::ALL.len()]>,
    /// The presets the app keeps, and the name being typed for a new one.
    presets: Vec<RawPreset>,
    preset_draft: String,
    /// The before and after layout, and whether the before picture is on the right (the bottom half of a split).
    compare: RawCompare,
    compare_swapped: bool,
    /// Which raws the filmstrip shows, by rating.
    rating_filter: RatingFilter,
    /// The shot's settings (ISO, focal length, aperture, shutter speed, lens), under the histogram.
    shot_info: Option<Label>,
    /// What the raws open as, over the footer's buttons.
    output_line: Option<Label>,
    /// Snapshots: named settings of each filmstrip raw to go back to, as the app gives and keeps them, and the name
    /// being typed for a new one.
    snapshots: std::collections::HashMap<usize, Vec<RawPreset>>,
    snapshot_draft: String,
    /// The colour temperature the shown raw was shot at, in kelvin, when the app knows it.
    as_shot_kelvin: Option<f32>,
    /// What the app knows of the shown raw's lens.
    lens_status: LensStatus,
    /// The denoise model the app runs for Denoise ([`RawDevelopWorkspace::set_denoiser`]).
    denoiser: Option<String>,
    /// The profile the app found for the shown raw's lens, and the red and blue scales it measured on the picture:
    /// what Use Profile Corrections and Remove Chromatic Aberration apply. The settings people keep don't carry them;
    /// the develop and Open get them.
    lens_profile: Option<crate::raw::LensProfile>,
    lens_ca: Option<[f32; 2]>,
    /// What an Alt-drag of a Detail slider shows in place of the picture while it lasts.
    detail_view: Option<RawView>,
    /// The mask the Masks pane shows, whether its overlay shows, the brush, and the mask tool's drag.
    mask_selected: Option<usize>,
    mask_overlay: bool,
    brush: BrushSettings,
    mask_drag: masking::MaskDrag,
    /// The settings at the start of a mask tool's drag, while it runs.
    mask_held: Option<RawDevelopSettings>,
    /// The grid view in place of the picture.
    grid: bool,
    /// Grid lines over the picture (the rail's Grid Overlay), to line things up by.
    grid_overlay: bool,
    /// The filmstrip runs down the left of the picture instead of along its bottom; read from the saved slot on the
    /// first pass.
    strip_left: Option<bool>,
    /// The filmstrip's button hid the filmstrip.
    strip_hidden: bool,
    /// Passes left in which the panel's edits are dropped after another raw was shown: an edit the last raw's controls
    /// were still finishing (a typed value committed as the focus left it) belongs to that raw, not to this one.
    fresh: u8,
    last_done: Option<(Duration, Option<Label>)>,
    /// The develop a slider drag's newer settings wait behind.
    coalesce: preview::Coalesce,
    queued: Vec<RawDevelopEvent>,
    /// A finish the automation surface asked for; the next pass reports it.
    requested: Option<RawFinish>,
}

impl RawDevelopWorkspace {
    /// A workspace over `open`.
    pub fn new(open: RawDevelopOpen) -> Self {
        Self {
            subject: open.subject,
            size: open.size,
            target: open.target,
            history: EditHistory::new(&open.settings),
            stored: open.settings.clone(),
            settings: open.settings,
            original: open.original,
            demosaic: open.demosaic,
            filmstrip: open.filmstrip,
            picks: FilmPicks::one(open.current),
            stand_in: None,
            current: open.current,
            navigation: open.navigation,
            checkerboard: open.checkerboard,
            view: FullWindowView::new(),
            before: false,
            tool: RawTool::default(),
            zoom_tool: None,
            canvas: None,
            hover: None,
            scope: None,
            scope_written: None,
            floating: false,
            samplers: ColorSamplers::new(),
            sampler_tool: ColorSamplerTool::new(),
            sampler_cache: SamplerCache::default(),
            crop_drag: crop::CropDrag::default(),
            pane: RawPane::Edit,
            hidden: Vec::new(),
            target_drag: targeted::TargetDrag::default(),
            target_held: None,
            diagnostic: None,
            status: None,
            white_unread: false,
            mix_unread: false,
            point_selected: None,
            copied: None,
            copied_sections: None,
            copy_some: None,
            presets: Vec::new(),
            preset_draft: String::new(),
            compare: RawCompare::Off,
            compare_swapped: false,
            rating_filter: RatingFilter::All,
            shot_info: None,
            output_line: None,
            snapshots: std::collections::HashMap::new(),
            snapshot_draft: String::new(),
            as_shot_kelvin: None,
            lens_status: LensStatus::Unknown,
            denoiser: None,
            lens_profile: None,
            lens_ca: None,
            detail_view: None,
            mask_selected: None,
            mask_overlay: true,
            brush: BrushSettings::default(),
            mask_drag: masking::MaskDrag::default(),
            mask_held: None,
            grid: false,
            grid_overlay: false,
            strip_left: None,
            strip_hidden: false,
            fresh: 0,
            last_done: None,
            coalesce: preview::Coalesce::default(),
            queued: Vec::new(),
            requested: None,
        }
    }

    /// Tells the workspace the colour temperature the shown raw was shot at (kelvin), when the app knows it: the
    /// White Balance presets show.
    pub fn set_as_shot_kelvin(&mut self, kelvin: Option<f32>) {
        self.as_shot_kelvin = kelvin.filter(|k| k.is_finite() && (1500.0..=25_000.0).contains(k));
    }

    /// Tells the workspace what the app knows of the shown raw's lens, for the Optics section.
    pub fn set_lens_status(&mut self, status: LensStatus) {
        self.lens_status = status;
    }

    /// Tells the workspace the denoise model the app runs for Denoise, by name; `None` for the built-in denoiser.
    pub fn set_denoiser(&mut self, model: Option<String>) {
        self.denoiser = model;
    }

    /// Gives the workspace the profile the app found for the shown raw's lens and the red and blue scales it
    /// measured on the picture; the develop and Open use them while Use Profile Corrections and Remove Chromatic
    /// Aberration are on.
    pub fn set_lens(&mut self, profile: Option<crate::raw::LensProfile>, ca_scale: Option<[f32; 2]>) {
        self.lens_profile = profile;
        self.lens_ca = ca_scale;
    }

    /// `settings` with the sections whose eye is off left out and the lens the app found put in: what the picture and
    /// Open develop.
    fn developed(&self, settings: &RawDevelopSettings) -> RawDevelopSettings {
        let mut shown = without_hidden(settings, &self.hidden);
        shown.lens.profile = self.lens_profile.clone().filter(|_| shown.lens.profile_on);
        if shown.lens.remove_ca && shown.lens.ca_scale.is_none() {
            shown.lens.ca_scale = self.lens_ca;
        }
        shown
    }

    /// The settings as they are now.
    pub fn session(&self) -> &RawDevelopSettings {
        &self.settings
    }

    /// Loads `settings` as one history step, named by the words of the app's root.
    pub fn load(&mut self, ctx: &Context, settings: RawDevelopSettings) {
        let name = Arc::from(Env::of_root(ctx).words::<RawDevelopWords>().load_step.as_str());
        self.apply(settings, name);
    }

    /// Shows raw `current` with its `settings`, the `original` Reset restores and its `demosaic`. The history starts
    /// over.
    pub fn show_item(&mut self, current: usize, settings: RawDevelopSettings, original: RawDevelopSettings, demosaic: Option<Demosaic>) {
        self.history = EditHistory::new(&settings);
        self.stored = settings.clone();
        self.settings = settings;
        self.original = original;
        self.demosaic = demosaic;
        self.current = current;
        self.picks.keep(current);
        self.fresh = 2;
        self.stand_in = None;
        self.diagnostic = None;
        self.point_selected = None;
        // Nothing of the raw being left goes on to this one: a drag under way, a note about it.
        self.crop_drag = crop::CropDrag::default();
        self.target_drag = targeted::TargetDrag::default();
        self.target_held = None;
        self.mask_drag = masking::MaskDrag::default();
        self.mask_held = None;
        self.mask_selected = (!self.settings.masks.is_empty()).then_some(0);
        self.detail_view = None;
        // The app tells the new raw's own: the last raw's kelvin and lens say nothing of this one.
        self.as_shot_kelvin = None;
        self.lens_status = LensStatus::Unknown;
        (self.lens_profile, self.lens_ca) = (None, None);
        if matches!(self.tool, RawTool::Mask | RawTool::Focus) {
            self.tool = RawTool::Hand;
        }
        (self.white_unread, self.mix_unread) = (false, false);
    }

    /// The presets listed in the Presets section, from the app. Saving or deleting one changes the list at once and
    /// reports [`RawDevelopEvent::SavePreset`] or [`RawDevelopEvent::DeletePreset`] for the app to keep.
    pub fn set_presets(&mut self, presets: Vec<RawPreset>) {
        self.presets = presets;
    }

    /// The presets listed.
    pub fn presets(&self) -> &[RawPreset] {
        &self.presets
    }

    /// Shows `stand_in` in place of the preview, or the preview again with `None`. While a stand-in
    /// shows, the settings can't be changed: they would be the raw's still shown.
    pub fn set_stand_in(&mut self, stand_in: Option<RawStandIn>) {
        self.stand_in = stand_in;
    }

    /// The picture shown in place of the preview, if any.
    pub fn stand_in(&self) -> Option<&RawStandIn> {
        self.stand_in.as_ref()
    }

    /// [`show_item`](Self::show_item) of a raw of `size` pixels. A raw of another size than the one
    /// shown starts fitted in the view: the view of the one before lay off the new picture (a
    /// panorama's view at 100% over a smaller raw), and the develop was asked for a sliver of it.
    pub fn show_item_of(
        &mut self,
        current: usize,
        size: PixelSize,
        settings: RawDevelopSettings,
        original: RawDevelopSettings,
        demosaic: Option<Demosaic>,
    ) {
        if size != self.size {
            self.size = size;
            self.view = FullWindowView::new();
        }
        self.show_item(current, settings, original, demosaic);
    }

    /// Whether the picture shows something other than the develop itself: what an Alt-dragged slider acts on, or a
    /// mask's overlay. A thumbnail taken from the develop then would show that instead of the raw.
    pub fn shows_a_view(&self) -> bool {
        self.detail_view.is_some() || (self.pane == RawPane::Masks && self.mask_overlay && self.mask_selected.is_some())
    }

    /// How many tiles the filmstrip has.
    pub fn item_count(&self) -> usize {
        self.filmstrip.len()
    }

    /// The filmstrip tiles picked to open, in order, the one shown among them.
    pub fn picked(&self) -> &[usize] {
        self.picks.chosen()
    }

    /// Picks the tiles `tiles` to open, the one shown staying among them.
    pub fn pick(&mut self, tiles: impl IntoIterator<Item = usize>) {
        self.picks.set(tiles, self.current, self.filmstrip.len());
    }

    /// Adds a tile at the end of the filmstrip: a raw that joined after the workspace opened.
    pub fn push_item(&mut self, item: RawFilmItem) {
        self.filmstrip.push(item);
    }

    /// The shot's settings shown under the histogram (the app reads them from the raw), or none.
    pub fn set_shot_info(&mut self, info: Option<Label>) {
        self.shot_info = info;
    }

    /// Sets the line over the footer's buttons that says what the raws open as (colour space, depth, size), given by
    /// the app; `None` shows none.
    pub fn set_output_line(&mut self, line: Option<Label>) {
        self.output_line = line;
    }

    /// Sets the rating of filmstrip tile `index` (1 … 5 stars, 0 unrated, −1 rejected), as the app keeps it.
    pub fn set_item_rating(&mut self, index: usize, rating: i8) {
        if let Some(item) = self.filmstrip.get_mut(index) {
            item.rating = rating.clamp(-1, 5);
        }
    }

    /// Sets the picture of filmstrip tile `index` and whether the raw is edited.
    pub fn set_item_picture(&mut self, index: usize, picture: egui::load::SizedTexture, edited: bool) {
        if let Some(item) = self.filmstrip.get_mut(index) {
            item.picture = Some(picture);
            item.edited = edited;
        }
    }

    /// Shows `message` in the status line.
    pub fn status(&mut self, message: Option<Label>) {
        self.status = message;
    }

    /// Replaces the settings by `next` as one history step named `name`, and reports it. Nothing changes when `next`
    /// is the settings already.
    fn apply(&mut self, next: RawDevelopSettings, name: Arc<str>) -> bool {
        if next == self.settings {
            return false;
        }
        let event = EditEvent::set(Mixed::Same(self.settings.clone()), next.clone(), name, None);
        self.history.record(&event);
        self.settings = next;
        self.queued.push(RawDevelopEvent::Settings(Box::new(event)));
        true
    }

    /// Takes in one edit event of the panel or the scope strip: records it and moves the settings to what it says.
    fn take_edit(&mut self, event: EditEvent<RawDevelopSettings>, alt: bool) -> RawDevelopEvent {
        self.history.record(&event);
        match &event {
            EditEvent::Update { value, .. } => {
                self.diagnostic = alt.then(|| diagnostic_of(&self.settings, value)).flatten().or(self.diagnostic);
                self.detail_view = alt.then(|| view_of(&self.settings, value)).flatten().or(self.detail_view);
                self.settings = value.clone();
            }
            EditEvent::Set { after, .. } | EditEvent::Commit { after, .. } => {
                self.settings = after.clone();
                self.diagnostic = None;
                self.detail_view = None;
            }
            EditEvent::Cancel { before, .. } => {
                if let Some(Mixed::Same(before)) = before {
                    self.settings = before.clone();
                }
                self.diagnostic = None;
                self.detail_view = None;
            }
            _ => {}
        }
        RawDevelopEvent::Settings(Box::new(event))
    }

    /// Steps the history and reports the step as a change of the settings named `name`.
    fn step(&mut self, step: Step, name: Arc<str>) -> Option<RawDevelopEvent> {
        let before = self.settings.clone();
        if !self.history.step(&mut self.settings, step) {
            return None;
        }
        self.diagnostic = None;
        let event = EditEvent::set(Mixed::Same(before), self.settings.clone(), name, None);
        Some(RawDevelopEvent::Settings(Box::new(event)))
    }

    /// The result the button `finish` answers.
    fn result(&self, finish: RawFinish) -> RawDevelopResult {
        // What the picture showed: the sections whose eye is off are left out.
        RawDevelopResult { finish, settings: self.developed(&self.settings), demosaic: self.demosaic, picked: self.picks.chosen().to_vec() }
    }

    /// The part of the picture the preview shows, in document pixels, and the zoom (screen pixels per document
    /// pixel): what the develop renders. The whole picture until the first pass has settled the view.
    fn visible(&self) -> (PixelRect, f64) {
        let image = DocRect::new(0.0, 0.0, f64::from(self.size.width), f64::from(self.size.height));
        let part = if self.view.size().width > 0.0 { self.view.view().visible().intersect(image) } else { image };
        let rect = PixelRect::new(part.x0.floor() as i32, part.y0.floor() as i32, part.x1.ceil() as i32, part.y1.ceil() as i32);
        (rect, self.view.device_zoom())
    }

    /// Ends the gesture the active tool holds on the canvas, through the host that runs it.
    fn end_gesture(&mut self, ctx: &Context, reason: CancelReason) {
        let Some(canvas) = self.canvas else { return };
        let size = [self.size.width, self.size.height];
        // These tools request no URLs, so the cancel response has nothing to open.
        match self.tool {
            RawTool::Hand | RawTool::WhiteBalance | RawTool::PointColor | RawTool::Focus => {}
            RawTool::Mask => {
                let mut pass = self.mask_drag.pass(None, size, self.brush);
                let _ = ToolHost::new().cancel(ctx, canvas, &mut pass, reason);
                if let Some(start) = self.mask_held.take() {
                    self.settings = start;
                }
                self.mask_drag.take_events();
            }
            RawTool::Crop => {
                let mut pass = self.crop_drag.pass(self.settings.crop, self.settings.straighten, size);
                let _ = ToolHost::new().cancel(ctx, canvas, &mut pass, reason);
            }
            RawTool::Targeted(_) => {
                let mut pass = self.target_drag.pass();
                let _ = ToolHost::new().cancel(ctx, canvas, &mut pass, reason);
                // A drag cut off drops its change.
                if let Some((start, _)) = self.target_held.take() {
                    self.settings = start;
                }
                self.target_drag.take_events();
            }
            RawTool::Zoom => {
                if let Some(zoom) = self.zoom_tool.as_mut() {
                    let _ = ToolHost::new().cancel(ctx, canvas, zoom, reason);
                }
            }
            RawTool::Sampler => {
                let mut pass = self.sampler_tool.pass(&self.samplers, size);
                let _ = ToolHost::new().cancel(ctx, canvas, &mut pass, reason);
            }
        }
    }

    /// Applies what the Color Sampler tool asked for to the points.
    fn take_sampler_events(&mut self) {
        let size = [self.size.width, self.size.height];
        for event in self.sampler_tool.take_events() {
            // A refused point (the eleventh, one off the picture) is the tool's toast, not a state change.
            let _ = match event {
                SamplerEvent::Add { at, .. } => self.samplers.add(at, size).map(|_| ()),
                SamplerEvent::Move { index, to, .. } => self.samplers.move_point(index, to, size),
                SamplerEvent::Remove { index, .. } => self.samplers.remove(index),
                _ => Ok(()),
            };
        }
    }

    /// Fills the scope's state from the saved slot on the first pass, with today's rules: samplers are never
    /// restored, the vectorscope starts off and the selected-region option is off without a selection.
    fn open_scope(&mut self, ctx: &Context, source: &dyn RawDevelopSource) {
        if self.scope.is_some() {
            return;
        }
        let saved: ScopeSettings = saved_value(ctx, &SCOPE_KEY);
        let mut settings = saved.clone();
        // The histogram in colour until a channel is picked: the colour channels overlaid, the composite if the source
        // offers no Colors entry.
        if settings.channel.is_empty() {
            settings.channel = COLORS_CHANNEL.to_owned();
        }
        settings.vectorscope = false;
        settings.selected_region = settings.selected_region && source.has_selection();
        self.scope = Some(ScopePanelState { settings, range: None });
        self.scope_written = Some(saved);
    }

    /// Writes the scope's settings to the saved slot when they changed.
    fn save_scope(&mut self, ctx: &Context) {
        let Some(state) = &self.scope else { return };
        if self.scope_written.as_ref() != Some(&state.settings) {
            set_saved_value(ctx, &SCOPE_KEY, state.settings.clone());
            self.scope_written = Some(state.settings.clone());
        }
    }

    /// The Sync event that gives the other picked raws `settings`; none with one raw picked.
    fn sync_event(&self, settings: &RawDevelopSettings) -> Option<RawDevelopEvent> {
        let to: Vec<usize> = self.picks.chosen().iter().copied().filter(|at| *at != self.current).collect();
        (!to.is_empty()).then(|| RawDevelopEvent::Sync { to, settings: Box::new(settings.clone()) })
    }

    /// A preset applied (as a step named `name`), saved under its name in place of one of that name (names match
    /// ignoring case, as the app's preset files do), or deleted;
    /// saving and deleting are queued for the app to keep. False for a preset that isn't listed.
    fn preset_action(&mut self, pick: presets::PresetPick, name: Arc<str>) -> bool {
        match pick {
            presets::PresetPick::Apply(index) => {
                let Some(preset) = self.presets.get(index).cloned() else { return false };
                self.apply(preset.settings, name);
            }
            presets::PresetPick::Save(named) => {
                let preset = RawPreset::new(named.clone(), self.settings.clone());
                match self.presets.iter_mut().find(|p| p.name.to_lowercase() == named.to_lowercase()) {
                    Some(kept) => *kept = preset,
                    None => self.presets.push(preset),
                }
                self.preset_draft.clear();
                self.queued.push(RawDevelopEvent::SavePreset { name: named, settings: Box::new(self.settings.clone()) });
            }
            presets::PresetPick::Delete(index) => {
                if index >= self.presets.len() {
                    return false;
                }
                let gone = self.presets.remove(index);
                self.queued.push(RawDevelopEvent::DeletePreset { name: gone.name });
            }
        }
        true
    }

    /// Rates the picked raws `rating` (1 … 5 stars, 0 none, −1 rejected); [`REJECT_TOGGLE`] rejects them, or takes
    /// the rejection off when every one is rejected. Reported for the app to keep. One raw alone is the one shown.
    fn rate(&mut self, rating: i8) {
        let to: Vec<usize> = if self.filmstrip.len() > 1 { self.picks.chosen().to_vec() } else { vec![self.current] };
        let rating = if rating == REJECT_TOGGLE {
            if to.iter().all(|at| self.filmstrip.get(*at).is_some_and(|item| item.rating < 0)) { 0 } else { -1 }
        } else {
            rating.clamp(-1, 5)
        };
        for at in &to {
            if let Some(item) = self.filmstrip.get_mut(*at) {
                item.rating = rating;
            }
        }
        self.queued.push(RawDevelopEvent::Rate { to, rating });
    }

    /// Gives the picked raws the colour `label` (none takes it off); with `toggle`, a label every picked raw already
    /// has is taken off instead, as its key does. Reported for the app to keep. One raw alone is the one shown.
    fn label(&mut self, label: Option<ColorLabel>, toggle: bool) {
        let to: Vec<usize> = if self.filmstrip.len() > 1 { self.picks.chosen().to_vec() } else { vec![self.current] };
        let all_have = to.iter().all(|at| self.filmstrip.get(*at).is_some_and(|item| item.color_label == label));
        let label = if toggle && all_have { None } else { label };
        for at in &to {
            if let Some(item) = self.filmstrip.get_mut(*at) {
                item.color_label = label;
            }
        }
        self.queued.push(RawDevelopEvent::Label { to, label });
    }

    /// Sets the colour label of filmstrip tile `index`, as the app keeps it.
    pub fn set_item_color_label(&mut self, index: usize, label: Option<ColorLabel>) {
        if let Some(item) = self.filmstrip.get_mut(index) {
            item.color_label = label;
        }
    }

    /// A snapshot of the raw shown gone back to (as a step named `name`), made of the settings shown under its name in
    /// place of one of that name, or deleted; a change of the list is reported for the app to keep with the raw. False
    /// for one that isn't.
    fn snapshot_action(&mut self, pick: presets::PresetPick, name: Arc<str>) -> bool {
        let list = self.snapshots.entry(self.current).or_default();
        match pick {
            presets::PresetPick::Apply(index) => {
                let Some(snapshot) = list.get(index).cloned() else { return false };
                self.apply(snapshot.settings, name);
                return true;
            }
            presets::PresetPick::Save(named) => {
                let snapshot = RawPreset::new(named.clone(), self.settings.clone());
                match list.iter_mut().find(|s| s.name.to_lowercase() == named.to_lowercase()) {
                    Some(kept) => *kept = snapshot,
                    None => list.push(snapshot),
                }
                self.snapshot_draft.clear();
            }
            presets::PresetPick::Delete(index) => {
                if index >= list.len() {
                    return false;
                }
                list.remove(index);
            }
        }
        self.queued.push(RawDevelopEvent::Snapshots { at: self.current, snapshots: list.clone() });
        true
    }

    /// Sets the snapshots of filmstrip tile `index`, as the app keeps them (with the raw's settings).
    pub fn set_item_snapshots(&mut self, index: usize, snapshots: Vec<RawPreset>) {
        if snapshots.is_empty() {
            self.snapshots.remove(&index);
        } else {
            self.snapshots.insert(index, snapshots);
        }
    }

    /// Copy, Paste or Sync Settings, or Select All (`which`; other buttons do nothing here). Paste is one step on the
    /// shown raw named `paste`, and goes to the other picked raws too. False when there was nothing to do: no
    /// settings copied to paste, or no other raw picked to sync.
    fn settings_action(&mut self, which: Footer, paste: Arc<str>) -> bool {
        // One raw: nothing to pick, paste across or sync.
        if self.filmstrip.len() < 2 {
            return false;
        }
        match which {
            Footer::Copy => (self.copied, self.copied_sections) = (Some(self.settings.clone()), None),
            Footer::Paste => {
                let Some(copied) = self.copied.clone() else { return false };
                match self.copied_sections.clone() {
                    None => {
                        self.apply(copied.clone(), paste);
                        if let Some(event) = self.sync_event(&copied) {
                            self.queued.push(event);
                        }
                    }
                    Some(sections) => {
                        self.apply(paste_sections(&self.settings, &copied, &sections), paste);
                        let to: Vec<usize> = self.picks.chosen().iter().copied().filter(|at| *at != self.current).collect();
                        if !to.is_empty() {
                            self.queued.push(RawDevelopEvent::PasteSome { to, settings: Box::new(copied), sections });
                        }
                    }
                }
            }
            Footer::Sync => match self.sync_event(&self.settings) {
                Some(event) => self.queued.push(event),
                None => return false,
            },
            Footer::SelectAll => self.picks.all(self.current, self.filmstrip.len()),
            _ => {}
        }
        true
    }

    /// The automation's `whiteBalance`: `"asShot"`, `"auto"`, or a document point `[x, y]` to make grey, as a step
    /// named `name`; refused, with `unreadable`, where there is nothing to read.
    fn white_field(
        &mut self,
        source: &dyn RawDevelopSource,
        field: &str,
        value: &serde_json::Value,
        name: Arc<str>,
        unreadable: &str,
    ) -> Result<(), String> {
        let point = value.as_array().and_then(|point| match point.as_slice() {
            [x, y] => Some([x.as_f64()?, y.as_f64()?]),
            _ => None,
        });
        let read = match (value.as_str(), point) {
            (Some("asShot"), _) => self.white(source, WhiteBalancePick::AsShot, name),
            (Some("auto"), _) => self.white(source, WhiteBalancePick::Auto, name),
            (None, None) if value.is_u64() => {
                let kelvin = value.as_u64().and_then(|k| u32::try_from(k).ok()).filter(|k| (2000..=12_000).contains(k));
                let kelvin = kelvin.ok_or_else(|| FieldRefusal::Rejects(value).message(field))?;
                self.white(source, WhiteBalancePick::Kelvin(kelvin), name)
            }
            (_, Some(at)) => self.white_at(source, at, name),
            _ => return Err(FieldRefusal::Rejects(value).message(field)),
        };
        if read { Ok(()) } else { Err(format!("{field}: {unreadable}")) }
    }

    /// The automation's `applyPreset`, `savePreset` and `deletePreset`, each with a preset's name, as the Presets
    /// section's buttons (applying a step named `name`): refused for a name that isn't listed, or an empty one to save.
    fn preset_field(&mut self, field: &str, value: &serde_json::Value, name: Arc<str>) -> Result<(), String> {
        let Some(named) = value.as_str().map(str::trim).filter(|n| !n.is_empty()) else {
            return Err(FieldRefusal::Rejects(value).message(field));
        };
        let index = self.presets.iter().position(|p| p.name.to_lowercase() == named.to_lowercase());
        let pick = match (field, index) {
            ("savePreset", _) => presets::PresetPick::Save(named.to_owned()),
            ("applyPreset", Some(index)) => presets::PresetPick::Apply(index),
            ("deletePreset", Some(index)) => presets::PresetPick::Delete(index),
            _ => return Err(FieldRefusal::Rejects(value).message(field)),
        };
        self.preset_action(pick, name);
        Ok(())
    }

    /// The automation's `applySnapshot`, `newSnapshot` and `deleteSnapshot`, each with a snapshot's name of the raw
    /// shown, as the Snapshots section's buttons: refused for a name that isn't there, or an empty one to make.
    fn snapshot_field(&mut self, field: &str, value: &serde_json::Value, name: Arc<str>) -> Result<(), String> {
        let Some(named) = value.as_str().map(str::trim).filter(|n| !n.is_empty()) else {
            return Err(FieldRefusal::Rejects(value).message(field));
        };
        let index = self.snapshots.get(&self.current).and_then(|list| list.iter().position(|s| s.name.to_lowercase() == named.to_lowercase()));
        let pick = match (field, index) {
            ("newSnapshot", _) => presets::PresetPick::Save(named.to_owned()),
            ("applySnapshot", Some(index)) => presets::PresetPick::Apply(index),
            ("deleteSnapshot", Some(index)) => presets::PresetPick::Delete(index),
            _ => return Err(FieldRefusal::Rejects(value).message(field)),
        };
        self.snapshot_action(pick, name);
        Ok(())
    }

    /// The automation's `copySettings`, `pasteSettings` and `syncSettings` (`true`), as their buttons, Paste a step
    /// named `paste`: refused with one raw, or with nothing to paste or no other raw picked to sync.
    fn settings_field(&mut self, field: &str, value: &serde_json::Value, paste: Arc<str>) -> Result<(), String> {
        if !flag(field, value)? {
            return Ok(());
        }
        let which = match field {
            "copySettings" => Footer::Copy,
            "pasteSettings" => Footer::Paste,
            _ => Footer::Sync,
        };
        if self.settings_action(which, paste) { Ok(()) } else { Err(FieldRefusal::Inactive.message(field)) }
    }

    /// Temperature and Tint set to `white`, as one step named `name`.
    fn set_white(&mut self, (temperature, tint): (f32, f32), name: Arc<str>) {
        let mut next = self.settings.clone();
        next.temperature = temperature;
        next.tint = tint;
        self.apply(next, name);
    }

    /// Does what the White Balance row asked: As Shot, Auto (a step named `name`) or the White Balance tool. False when
    /// Auto found nothing to read.
    fn white(&mut self, source: &dyn RawDevelopSource, pick: WhiteBalancePick, name: Arc<str>) -> bool {
        match pick {
            WhiteBalancePick::AsShot => self.set_white((0.0, 0.0), name),
            WhiteBalancePick::Auto => match white_balance::auto(source, [self.size.width, self.size.height]) {
                Some(white) => self.set_white(white, name),
                None => return false,
            },
            WhiteBalancePick::Picker => self.tool = RawTool::WhiteBalance,
            WhiteBalancePick::Kelvin(kelvin) => match self.as_shot_kelvin {
                Some(as_shot) => self.set_white(white_balance::kelvin_shift(as_shot, kelvin as f32), name),
                None => return false,
            },
        }
        true
    }

    /// The White Balance tool's click at `at`: the pixel there made grey, as a step named `name`. False when the
    /// picture there is clipped or too dark to read.
    fn white_at(&mut self, source: &dyn RawDevelopSource, at: [f64; 2], name: Arc<str>) -> bool {
        let Some(white) = white_balance::picked(source, at) else { return false };
        self.set_white(white, name);
        true
    }

    /// Does what the Point Color section asked: the picker, a sample selected, or one deleted (a step named `name`).
    fn point(&mut self, pick: PointPick, name: Arc<str>) {
        match pick {
            PointPick::Picker => self.tool = RawTool::PointColor,
            PointPick::Select(at) => self.point_selected = (at < self.settings.point_colors.len()).then_some(at),
            PointPick::Delete(at) => {
                if at < self.settings.point_colors.len() {
                    let mut next = self.settings.clone();
                    next.point_colors.remove(at);
                    self.point_selected = at.checked_sub(1).or((!next.point_colors.is_empty()).then_some(0));
                    self.apply(next, name);
                }
            }
        }
    }

    /// The Point Color picker's click at `at`: the colour there, as the picture shows it, kept as a new sample and
    /// selected, as a step named `name`; the Hand tool comes back. False when there is nothing to read there or no room
    /// for another sample.
    fn point_at(&mut self, source: &dyn RawDevelopSource, at: [f64; 2], name: Arc<str>) -> bool {
        self.tool = RawTool::Hand;
        let Some(ScopeReadout::Rgb(rgb)) = source.sample(at, false, false) else { return false };
        if self.settings.point_colors.len() >= MAX_POINT_COLORS || !rgb.iter().all(|v| v.is_finite()) {
            return false;
        }
        let mut next = self.settings.clone();
        next.point_colors.push(PointColorSample::new(rgb.map(|v| v.clamp(0.0, 1.0))));
        self.point_selected = Some(next.point_colors.len() - 1);
        self.apply(next, name);
        true
    }

    /// Sets Whites or Blacks as Auto would set it for the picture, leaving every other setting: one step named after
    /// the slider.
    fn auto_point(&mut self, source: &dyn RawDevelopSource, point: AutoPoint, words: &RawDevelopWords) {
        let auto = source.auto(&self.settings);
        let mut next = self.settings.clone();
        let name = match point {
            AutoPoint::Whites => {
                next.whites = auto.whites;
                &words.whites
            }
            AutoPoint::Blacks => {
                next.blacks = auto.blacks;
                &words.blacks
            }
        };
        self.apply(next, Arc::from(name.as_str()));
    }

    /// Runs Drag on Picture's `events`: a press reads the colour there from the picture before the settings and
    /// keeps the settings it starts from; each move shows the bands moved, without a step; a release keeps the change
    /// as one step named `name`, a cancel drops it.
    fn drag_on_picture(&mut self, source: &dyn RawDevelopSource, mode: TargetMode, events: Vec<targeted::TargetEvent>, name: Arc<str>) {
        for event in events {
            match event {
                targeted::TargetEvent::Press(at) => {
                    let shares = match source.sample(at, true, false) {
                        Some(ScopeReadout::Rgb(rgb)) => targeted::band_shares(rgb),
                        _ => [0.0; 8],
                    };
                    self.target_held = Some((self.settings.clone(), shares));
                }
                targeted::TargetEvent::Moved(by) => {
                    if let Some((start, shares)) = &self.target_held {
                        self.settings = targeted::moved(start, mode, shares, by);
                    }
                }
                targeted::TargetEvent::Release => {
                    if let Some((start, _)) = self.target_held.take() {
                        let end = std::mem::replace(&mut self.settings, start);
                        if end != self.settings {
                            self.apply(end, Arc::clone(&name));
                        }
                    }
                }
                targeted::TargetEvent::Cancel => {
                    if let Some((start, _)) = self.target_held.take() {
                        self.settings = start;
                    }
                }
            }
        }
    }

    /// Does what the Crop section asked: the Crop tool, a quarter turn, a crop of an aspect, or no crop (a step named
    /// `name`). Only a raw being opened has a crop.
    fn geometry(&mut self, pick: GeometryPick, name: Arc<str>) {
        if self.target != RawTarget::OpenRaw {
            return;
        }
        let size = [f64::from(self.size.width.max(1)), f64::from(self.size.height.max(1))];
        let mut next = self.settings.clone();
        match pick {
            GeometryPick::CropTool => {
                self.tool = RawTool::Crop;
                return;
            }
            GeometryPick::TurnLeft => next.quarter_turns = (next.quarter_turns + 3) % 4,
            GeometryPick::TurnRight => next.quarter_turns = (next.quarter_turns + 1) % 4,
            GeometryPick::Aspect(aspect) => next.crop = aspect_crop(next.crop, next.straighten, aspect, size),
            GeometryPick::Reset => (next.crop, next.straighten, next.quarter_turns) = (crate::raw::FULL_CROP, 0.0, 0),
        }
        self.apply(next, name);
    }

    /// Black and white's Auto mix: the mix chosen from the picture, as a step named `name`. False when the picture
    /// has no colour to choose it from.
    fn auto_mix(&mut self, source: &dyn RawDevelopSource, name: Arc<str>) -> bool {
        let Some(mix) = gray_mix::auto(source, [self.size.width, self.size.height]) else { return false };
        let mut next = self.settings.clone();
        next.gray_mix = mix;
        self.apply(next, name);
        true
    }

    /// Runs Auto: the settings the source picks, as one step named `name`.
    fn run_auto(&mut self, source: &dyn RawDevelopSource, name: Arc<str>) {
        let next = source.auto(&self.settings);
        self.apply(next, name);
    }

    /// Sets the zoom the `view` field names: `"fit"` or a percent.
    fn set_view(&mut self, value: &serde_json::Value) -> Result<(), String> {
        match value {
            serde_json::Value::String(text) if text == "fit" => {
                self.view.apply(ViewCommands::FitOnScreen);
                Ok(())
            }
            serde_json::Value::Number(percent) => match percent.as_f64().filter(|p| p.is_finite() && *p > 0.0) {
                Some(percent) => {
                    self.view.set_device_zoom(percent / 100.0);
                    Ok(())
                }
                None => Err(FieldRefusal::Rejects(value).message("view")),
            },
            _ => Err(FieldRefusal::Rejects(value).message("view")),
        }
    }
}

/// What an Alt-drag of a Detail slider shows in place of the picture: the slider that moved.
fn view_of(before: &RawDevelopSettings, after: &RawDevelopSettings) -> Option<RawView> {
    if after.sharpen_amount != before.sharpen_amount {
        Some(RawView::SharpenAmount)
    } else if after.sharpen_radius != before.sharpen_radius {
        Some(RawView::SharpenRadius)
    } else if after.sharpen_detail != before.sharpen_detail {
        Some(RawView::SharpenDetail)
    } else if after.sharpen_masking != before.sharpen_masking {
        Some(RawView::SharpenMasking)
    } else if after.noise_luminance != before.noise_luminance || after.noise_luminance_detail != before.noise_luminance_detail {
        Some(RawView::NoiseLuminance)
    } else {
        None
    }
}

/// The clipping overlay an Alt-drag of a tone control shows: Exposure and Whites the highlights, Blacks the shadows.
fn diagnostic_of(before: &RawDevelopSettings, after: &RawDevelopSettings) -> Option<ClippingDiagnostic> {
    if after.blacks != before.blacks {
        Some(ClippingDiagnostic::Shadows)
    } else if after.whites != before.whites || after.exposure != before.exposure {
        Some(ClippingDiagnostic::Highlights)
    } else {
        None
    }
}

/// The boolean an action field asks for.
fn flag(field: &str, value: &serde_json::Value) -> Result<bool, String> {
    value.as_bool().ok_or_else(|| FieldRefusal::Rejects(value).message(field))
}

impl FullWindowWorkspace for RawDevelopWorkspace {
    type Source = dyn RawDevelopSource;
    type Event = RawDevelopEvent;
    type Result = RawDevelopResult;

    const KEY: &'static str = "filter.cameraRaw";

    fn show(&mut self, ui: &mut Ui, cx: WorkspaceCx<'_, Self::Source>) -> WorkspacePass<Self::Event, Self::Result> {
        let WorkspaceCx { source, revision, open, hold_ok, ok_waits, .. } = cx;
        let env = Env::of(ui);
        let words = env.words::<RawDevelopWords>();
        let common = env.words::<CommonWords>();
        let ctx = ui.ctx().clone();
        let alt = craft_ui::runtime::pointer::mods(&ctx).alt;
        self.open_scope(&ctx, source);
        if self.strip_left.is_none() {
            self.strip_left = Some(!saved_value::<bool>(&ctx, &STRIP_BOTTOM_KEY));
        }

        // The title bar names the raw shown, and its place among several; a filter's names the filter and its layer.
        let shown_name = self.filmstrip.get(self.current).map_or(self.subject.as_str(), |item| item.name.as_str());
        let title: Label = match self.target {
            RawTarget::OpenRaw if self.filmstrip.len() > 1 => Label::from(words.title_position.fill(&[
                ("name", shown_name),
                ("n", (self.current + 1).to_string().as_str()),
                ("count", self.filmstrip.len().to_string().as_str()),
            ])),
            RawTarget::OpenRaw => Label::from(self.subject.clone()),
            RawTarget::Filter | RawTarget::SmartFilter => FullWindowTitle::new(words.name_filter.clone()).subject(self.subject.clone()).label(&env),
        };
        // A held OK files its answer for the app and keeps the workspace open until the app answers; the buttons that finish wait meanwhile.
        let finishing = |button: FooterButton| button.stays_open(hold_ok).enabled(!ok_waits);
        let mut plan =
            vec![(Footer::Finish(self.target.accept()), finishing(FooterButton::new(self.target_label(&words, &common), DialogRole::Accept)))];
        if self.target == RawTarget::OpenRaw {
            plan.push((Footer::Finish(RawFinish::Done), finishing(FooterButton::new(words.done.clone(), DialogRole::Other))));
        }
        // Save and Load Settings are icon buttons at the top of the settings column: in the footer they made the
        // column as wide as five buttons.
        plan.push((Footer::Cancel, FooterButton::new(common.cancel.clone(), DialogRole::Cancel)));
        let (kinds, buttons): (Vec<Footer>, Vec<FooterButton>) = plan.into_iter().unzip();

        let settings_hash_key =
            settings_hash(&[format!("{:?}", (&self.settings, self.demosaic, &self.hidden, &self.lens_profile, self.lens_ca)).as_bytes()]);
        let can_step = (self.history.can_undo(), self.history.can_redo());
        let actions = RefCell::new(Vec::<Action>::new());
        let output_line = self.output_line.clone();
        let ws = RefCell::new(&mut *self);

        // Over the app's own window, not in one of its own: a window of its own was drawn inside the app's every pass, so
        // each of its frames ran the app's whole interface too, and minimizing the app left it behind.
        let dialog = FullWindowDialog::new(title)
            .remember(SaveKey::new("craft_imaging.raw_develop.window"))
            .opened(open)
            .command_scope(RawDevelopCommands::SCOPE)
            // The title bar as the mock-up draws it: the raw's name in the middle, Preferences and Full Window at its
            // end.
            .centered_title(true)
            .title_commands([
                HeaderCommand::new(IconId::new("settings"), RawDevelopCommands::Preferences),
                HeaderCommand::new(IconId::new("maximize_2"), RawDevelopCommands::FullWindow),
            ])
            // The footer across the whole window, under the picture and the settings column alike.
            .side_footer(SideFooter::across())
            .buttons(buttons);
        // What the raws open as, in the middle of the footer before its buttons, when the app says: a link to the
        // preferences that set it.
        let asks = &actions;
        let dialog = match output_line {
            Some(line) => dialog.footer(move |ui, _| {
                let _ = Row::new().fill_width().align(RowAlign::Center).show(ui, |ui, _| {
                    if clicked(&Link::new(line.clone()).role(TypeRole::Caption).show(ui)) {
                        asks.borrow_mut().push(Action::Preferences);
                    }
                });
            }),
            None => dialog,
        };
        let shown = dialog
            .sides(|ui, _| {
                let mut guard = ws.borrow_mut();
                let w = &mut **guard;
                let settings = w.settings.clone();
                let demosaic = w.demosaic;
                let original = w.original.clone();
                let (before, floating_now) = (w.before, w.floating);
                let (at, has_selection) = (w.hover, source.has_selection());
                let standing_in = w.stand_in.is_some();
                // The settings column is a dock column wide, in a room of its own: its rows take that width (a slider
                // runs across it) and a curve or the Color Mixer stays inside it, instead of taking the room the dialog
                // offers its sides (the window). In the flow, so the side region measures it as it shows it.
                let column = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(Env::of(ui).tokens.size.dock.column, ui.available_height()));
                in_room(ui, column, |ui| {
                    // The histogram at the column's top, as the mock-up has it: the column's name is for assistive
                    // technology only, and Preferences is the title bar's gear.
                    FullWindowSide::new(words.settings.clone()).headerless().show(ui, |ui, _| {
                        if standing_in {
                            ui.disable();
                        }
                        let mut floating = floating_now;
                        if let Some(state) = w.scope.as_mut()
                            && !floating_now
                        {
                            let region = state.settings.selected_region;
                            let mut out = None;
                            source.scope(before, region, at, &mut |frame| {
                                let strip = RawScopeStrip::new(&mut *state, frame.as_ref(), Bind::given(settings.clone()))
                                    .floating(Bind::bound(&mut floating))
                                    .has_selection(has_selection)
                                    .show(ui);
                                out = Some(strip);
                            });
                            // A source that shows no frame still gets its strip.
                            let strip = out.unwrap_or_else(|| {
                                RawScopeStrip::new(&mut *state, None, Bind::given(settings.clone()))
                                    .floating(Bind::bound(&mut floating))
                                    .has_selection(has_selection)
                                    .show(ui)
                            });
                            actions.borrow_mut().extend(strip.edit.events.into_iter().map(|event| Action::Edit(Box::new(event))));
                        }
                        // The shot's ISO, focal length, aperture and shutter speed spread under the histogram, as one line
                        // that reads as the app wrote it.
                        if let Some(info) = &w.shot_info {
                            let _ = Row::new().fill_width().align(RowAlign::SpaceBetween).label(info.clone()).show(ui, |ui, _| {
                                for part in info.as_str().split(", ").take(4) {
                                    Text::new(Label::from(part.to_owned())).role(TypeRole::Caption).show(ui);
                                }
                            });
                        }
                        match w.pane {
                            RawPane::Presets => {
                                if let Some(pick) = presets::presets(ui, &words, &w.presets, &mut w.preset_draft) {
                                    actions.borrow_mut().push(Action::Preset(pick));
                                }
                                // Save and Load Settings, with the presets they keep and bring back.
                                let _ = Row::new().show(ui, |ui, _| {
                                    for (which, word, salt) in [
                                        (Footer::Save, &words.save_settings, "raw-save-settings"),
                                        (Footer::Load, &words.load_settings, "raw-load-settings"),
                                    ] {
                                        if clicked(&Button::new(word.clone()).id_salt(salt).show(ui)) {
                                            actions.borrow_mut().push(Action::File(which));
                                        }
                                    }
                                });
                            }
                            RawPane::Snapshots => {
                                let snapshots = w.snapshots.get(&w.current).map_or(&[][..], Vec::as_slice);
                                if let Some(pick) =
                                    presets::named_list(ui, &words, &presets::NamedList::snapshots(&words), snapshots, &mut w.snapshot_draft)
                                {
                                    actions.borrow_mut().push(Action::Snapshot(pick));
                                }
                            }
                            RawPane::Edit | RawPane::Crop | RawPane::Masks => {}
                        }
                        let mut panel = RawDevelopPanel::new(Bind::given(settings.clone()).reset(original.clone()))
                            .pane(w.pane)
                            .hidden(w.hidden.clone())
                            .lens_status(w.lens_status.clone())
                            .brush(w.brush);
                        if let Some(kelvin) = w.as_shot_kelvin {
                            panel = panel.as_shot_kelvin(kelvin);
                        }
                        if let Some(at) = w.mask_selected {
                            panel = panel.mask_selected(at);
                        }
                        if let Some(model) = &w.denoiser {
                            panel = panel.denoiser(model.clone());
                        }
                        if let Some(at) = w.point_selected {
                            panel = panel.point_selected(at);
                        }
                        if w.target == RawTarget::OpenRaw {
                            panel = panel.geometry([w.size.width, w.size.height]);
                        }
                        if let Some(demosaic) = demosaic {
                            panel = panel.demosaic(demosaic);
                        }
                        if let Some(next) = panel_actions(panel.show(ui), &mut actions.borrow_mut()) {
                            w.demosaic = Some(next);
                        }
                        w.floating = floating;
                    })
                });
                // The rail at the column's outer edge, an icon each, in the mock-up's order: the panes (Edit, Crop,
                // Masks, Presets, Snapshots), the picture's tools (Zoom, Hand, Color Sampler) and the grid of raws.
                let opening = w.target == RawTarget::OpenRaw;
                // The rail sits at the region's lower end, under the settings column's reach, not beside its middle: in
                // a column as high as the region, laid out from the bottom. A measuring pass with no height bound shows
                // it in the flow.
                let room = ui.available_size();
                let rail_layout = if room.y.is_finite() { egui::Layout::bottom_up(egui::Align::Min) } else { *ui.layout() };
                ui.allocate_ui_with_layout(room, rail_layout, |ui| {
                    FullWindowSide::new(words.rail.clone()).headerless().unscrolled().show(ui, |ui, _| {
                        let panes = [
                            (RawPane::Edit, "adjustments", &words.pane_edit, true),
                            (RawPane::Crop, "crop", &words.section_crop, opening),
                            (RawPane::Masks, "target", &words.pane_masks, true),
                            (RawPane::Presets, "bookmark", &words.section_presets, true),
                            (RawPane::Snapshots, "clock", &words.section_snapshots, true),
                        ];
                        for (pane, icon, word, shown) in panes {
                            if !shown {
                                continue;
                            }
                            let button =
                                IconButton::new(IconId::new(icon)).label(word.clone()).id_salt(("raw-pane", icon)).selected(w.pane == pane).show(ui);
                            if clicked(&button) {
                                actions.borrow_mut().push(Action::Pane(pane));
                            }
                        }
                        let tools = [
                            (RawTool::Zoom, "zoom_in", &words.tool_zoom),
                            (RawTool::Hand, "hand", &words.tool_hand),
                            (RawTool::Sampler, "sampler", &words.tool_sampler),
                        ];
                        for (tool, icon, word) in tools {
                            let button =
                                IconButton::new(IconId::new(icon)).label(word.clone()).id_salt(("raw-tool", icon)).selected(w.tool == tool).show(ui);
                            if clicked(&button) {
                                actions.borrow_mut().push(Action::Tool(tool));
                            }
                        }
                        // Grid lines over the picture; the grid of raws is the filmstrip menu's Grid View.
                        let grid = IconButton::new(IconId::new("grid"))
                            .label(words.grid_overlay.clone())
                            .id_salt("raw-grid")
                            .selected(w.grid_overlay)
                            .show(ui);
                        if clicked(&grid) {
                            actions.borrow_mut().push(Action::GridOverlay(!w.grid_overlay));
                        }
                    });
                });
            })
            .show(ui, |ui, cx| {
                let mut guard = ws.borrow_mut();
                let w = &mut **guard;
                while let Some(step) = cx.take_step(can_step.0, can_step.1) {
                    w.end_gesture(&ctx, CancelReason::UndoDuringGesture);
                    actions.borrow_mut().push(Action::Step(step));
                }
                let mut view = w.view;
                while let Some((command, _)) = cx.take_command::<ViewCommands>() {
                    view.apply(command);
                }
                w.view = view;
                while let Some((command, fired)) = cx.take_command::<RawDevelopCommands>() {
                    match (command, fired.phase) {
                        (RawDevelopCommands::Before, FirePhase::Press) => w.before = true,
                        (RawDevelopCommands::Before, FirePhase::Release) => w.before = false,
                        (RawDevelopCommands::SamplerTool, FirePhase::Press) => {
                            w.end_gesture(&ctx, CancelReason::Removed);
                            w.tool = RawTool::Sampler;
                        }
                        (RawDevelopCommands::WhiteBalanceTool, FirePhase::Press) => {
                            w.end_gesture(&ctx, CancelReason::Removed);
                            w.tool = RawTool::WhiteBalance;
                        }
                        (RawDevelopCommands::CropTool, FirePhase::Press) if w.target == RawTarget::OpenRaw => {
                            w.end_gesture(&ctx, CancelReason::Removed);
                            w.tool = RawTool::Crop;
                        }
                        (RawDevelopCommands::SelectAll, FirePhase::Press) => actions.borrow_mut().push(Action::Settings(Footer::SelectAll)),
                        (RawDevelopCommands::Rate1, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(1)),
                        (RawDevelopCommands::Rate2, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(2)),
                        (RawDevelopCommands::Rate3, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(3)),
                        (RawDevelopCommands::Rate4, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(4)),
                        (RawDevelopCommands::Rate5, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(5)),
                        (RawDevelopCommands::Unrate, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(0)),
                        (RawDevelopCommands::Reject, FirePhase::Press) => actions.borrow_mut().push(Action::Rate(REJECT_TOGGLE)),
                        (RawDevelopCommands::LabelRed, FirePhase::Press) => actions.borrow_mut().push(Action::Label(ColorLabel::Red)),
                        (RawDevelopCommands::LabelYellow, FirePhase::Press) => actions.borrow_mut().push(Action::Label(ColorLabel::Yellow)),
                        (RawDevelopCommands::LabelGreen, FirePhase::Press) => actions.borrow_mut().push(Action::Label(ColorLabel::Green)),
                        (RawDevelopCommands::LabelBlue, FirePhase::Press) => actions.borrow_mut().push(Action::Label(ColorLabel::Blue)),
                        (RawDevelopCommands::Compare, FirePhase::Press) => {
                            actions.borrow_mut().push(Action::Compare((w.compare.next(), w.compare_swapped)));
                        }
                        (RawDevelopCommands::SwapCompare, FirePhase::Press) => {
                            actions.borrow_mut().push(Action::Compare((w.compare, !w.compare_swapped)));
                        }
                        (RawDevelopCommands::CopySettings, FirePhase::Press) => actions.borrow_mut().push(Action::Settings(Footer::Copy)),
                        (RawDevelopCommands::PasteSettings, FirePhase::Press) => actions.borrow_mut().push(Action::Settings(Footer::Paste)),
                        (RawDevelopCommands::SyncSettings, FirePhase::Press) => actions.borrow_mut().push(Action::Settings(Footer::Sync)),
                        (RawDevelopCommands::Hand, FirePhase::Press) => {
                            w.end_gesture(&ctx, CancelReason::Removed);
                            w.tool = RawTool::Hand;
                        }
                        (RawDevelopCommands::Zoom, FirePhase::Press) => {
                            w.end_gesture(&ctx, CancelReason::Removed);
                            w.tool = RawTool::Zoom;
                        }
                        (RawDevelopCommands::Preferences, FirePhase::Press) => actions.borrow_mut().push(Action::Preferences),
                        // The app's window, which the workspace fills, takes the whole screen, or goes back.
                        (RawDevelopCommands::FullWindow, FirePhase::Press) => {
                            let full = ui.ctx().input(|input| input.viewport().fullscreen.unwrap_or(false));
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                        }
                        _ => {}
                    }
                }

                // One develop for each settings, demosaic, visible part and zoom: Before and a samplers change start none.
                // A develop still running for older settings runs on and shows; the newest settings' job is submitted
                // beside it, and the source decides whether it waits (`Coalesce`).
                let (visible, zoom) = w.visible();
                // While the Masks pane shows a picked mask with its overlay on, the overlay shows; an Alt-drag of a Detail
                // slider shows what it acts on.
                let overlay =
                    (w.pane == RawPane::Masks && w.mask_overlay).then_some(w.mask_selected).flatten().filter(|at| *at < w.settings.masks.len());
                let preview_view = w.detail_view.or(overlay.map(RawView::Mask));
                let key: preview::PreviewKey = (revision, settings_hash_key, format!("{visible:?}{preview_view:?}"), zoom.to_bits());
                let request = RawPreviewRequest::new(revision, w.developed(&w.settings), w.demosaic, visible, zoom).view(preview_view);
                let status = cx.pending(key.clone(), || source.develop(&request)).clone();
                let kept_loading = match w.coalesce.kept(&key) {
                    Some((kept, kept_request)) => {
                        let kept_status = cx.pending(kept, || source.develop(&kept_request)).clone();
                        if let Pending::Ready(done) = &kept_status {
                            w.last_done = Some((done.timing, done.backend.clone()));
                        }
                        matches!(kept_status, Pending::Loading { .. })
                    }
                    None => false,
                };
                w.coalesce.settle(&key, &request, matches!(status, Pending::Loading { .. }), kept_loading);
                if let Pending::Ready(done) = &status {
                    w.last_done = Some((done.timing, done.backend.clone()));
                }
                let progress = FullWindowStatus::of(&status).progress();
                let stand_in = w.stand_in.clone();
                let note: Option<Label> = stand_in
                    .as_ref()
                    .map(|s| s.label.clone())
                    .or_else(|| w.status.clone())
                    .or_else(|| w.white_unread.then(|| words.white_unreadable.clone()))
                    .or_else(|| w.mix_unread.then(|| words.auto_mix_unreadable.clone()))
                    .or_else(|| {
                        w.last_done.as_ref().map(|(timing, backend)| {
                            let milliseconds = timing.as_millis().to_string();
                            match backend {
                                Some(backend) => {
                                    Label::from(words.preview_ms_backend.fill(&[("n", milliseconds.as_str()), ("backend", backend.as_str())]))
                                }
                                None => Label::from(words.preview_ms.fill(&[("n", milliseconds.as_str())])),
                            }
                        })
                    });

                let raster: &dyn RasterSource = if w.before { source.before() } else { source.after() };
                let state_settings = w.scope.as_ref().map(|state| state.settings.clone()).unwrap_or_default();
                let mode = state_settings.clipping_mode(w.diagnostic);
                let mode = (mode != ClippingMode::None).then_some(mode);
                let readouts = if w.samplers.points().is_empty() {
                    None
                } else {
                    let rev = settings_hash(&[&revision.to_le_bytes(), &settings_hash_key.to_le_bytes()]);
                    Some(preview::sampler_readouts(&w.samplers, source, w.before, rev, state_settings.lab_readouts, &mut w.sampler_cache))
                };
                let carried = w.sampler_tool.carried();
                let size = [w.size.width, w.size.height];
                // The wheel over the picture scrolls it up and down, with Ctrl (or ⌘) sideways, and with Alt zooms,
                // whatever the app's own wheel does over a document.
                let mut navigation = w.navigation;
                navigation.wheel = WheelScheme::Scroll;
                let checkerboard = w.checkerboard;
                let tool = w.tool;
                let compare = (w.compare, w.compare_swapped);
                let show_strip = w.filmstrip.len() > 1;
                let mut current = w.current;
                let mut picks = w.picks.clone();
                let mut picked = None;
                let mut hover = None;
                let mut canvas_id = None;
                let (mut white_at, mut point_at, mut focus_at) = (None, None, None);

                Stack::new().fill().command_scope(ScopeCommand::SCOPE).show(ui, |ui, scope_cx| {
                    while let Some((command, _)) = scope_cx.take_command::<ScopeCommand>() {
                        if let Some(state) = w.scope.as_mut() {
                            ScopePanel::run_command(state, command);
                        }
                    }
                    // The workspace as the mock-up lays it out: the filmstrip down the left in a column (or along the
                    // bottom of the picture in a row), the picture, and under it the bar of zoom, filmstrip, rating and
                    // before and after controls. The filmstrip's button hides the filmstrip; its menu moves it.
                    let whole = ui.available_rect_before_wrap();
                    let line = ui.spacing().interact_size.y;
                    let strip_left = w.strip_left.unwrap_or(true);
                    let strip_on = show_strip && !w.strip_hidden;
                    let bar_height = line + 2.0 * ui.spacing().item_spacing.y;
                    let (strip_rect, rest) = if strip_on && strip_left {
                        whole.split_left_right_at_x(whole.left() + STRIP_COLUMN.min(whole.width() / 3.0))
                    } else {
                        (egui::Rect::NOTHING, whole)
                    };
                    let (upper, bar_rect) = rest.split_top_bottom_at_y(rest.bottom() - bar_height.min(rest.height() / 4.0));
                    let (above, strip_rect) = if strip_on && !strip_left {
                        upper.split_top_bottom_at_y(upper.bottom() - STRIP_ROW.min(upper.height() / 3.0))
                    } else {
                        (upper, strip_rect)
                    };
                    let filter = w.rating_filter;
                    let mut tiles = None;
                    if strip_on {
                        tiles = ui
                            .scope_builder(egui::UiBuilder::new().max_rect(strip_rect), |ui| {
                                let film = RawFilmstrip::new(&w.filmstrip, Bind::bound(&mut current)).filter(filter);
                                if strip_left {
                                    film.column(true).picks(&mut picks).show_with_opener(ui).1
                                } else {
                                    film.horizontal(true).picks(&mut picks).show_with_opener(ui).1
                                }
                            })
                            .inner;
                        if current != w.current {
                            picked = Some(current);
                        }
                    }
                    ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
                        Stack::new().fill().show(ui, |ui, _| {
                            if let Some(stand_in) = &stand_in {
                                show_stand_in(ui, stand_in);
                                return;
                            }
                            // The grid view: every raw, larger, in place of the picture; a pick shows that raw.
                            if w.grid && show_strip {
                                let mut grid_current = current;
                                let _ = RawFilmstrip::new(&w.filmstrip, Bind::bound(&mut grid_current))
                                    .grid(true)
                                    .picks(&mut picks)
                                    .filter(w.rating_filter)
                                    .show(ui);
                                if grid_current != current {
                                    current = grid_current;
                                    picked = Some(grid_current);
                                }
                                return;
                            }
                            if let Some(readouts) = &readouts {
                                Row::new().show(ui, |ui, _| {
                                    for readout in readouts.iter() {
                                        let text = match readout.lab {
                                            Some([l, a, b]) => Label::from(words.sampler_readout_lab.fill(&[
                                                ("n", readout.number.to_string().as_str()),
                                                ("l", l.to_string().as_str()),
                                                ("a", a.to_string().as_str()),
                                                ("b", b.to_string().as_str()),
                                            ])),
                                            None => Label::from(words.sampler_readout.fill(&[
                                                ("n", readout.number.to_string().as_str()),
                                                ("r", readout.rgb[0].to_string().as_str()),
                                                ("g", readout.rgb[1].to_string().as_str()),
                                                ("b", readout.rgb[2].to_string().as_str()),
                                            ])),
                                        };
                                        Text::new(text).role(TypeRole::Caption).show(ui);
                                    }
                                });
                            }
                            let samplers = &w.samplers;
                            let clipping_label = words.clipping.clone();
                            let samplers_label = words.samplers.clone();
                            // The mask the source hands out is held for the pass; the overlay borrows it.
                            let clipping = mode.and_then(|mode| preview::clipping_state(source, mode).map(|held| (held, mode)));
                            let controls = move |ui: &mut Ui, rect: egui::Rect| {
                                if let Some((held, mode)) = &clipping {
                                    preview::clipping_overlay(clipping_label.clone(), held, *mode).show_at(ui, rect);
                                }
                                let marks = ColorSamplerMarks::new(samplers_label.clone(), samplers);
                                let marks = match carried {
                                    Some(carried) => marks.carried(carried),
                                    None => marks,
                                };
                                marks.show_at(ui, rect);
                            };
                            // Before and after: the picture before the settings beside the edited one, or under it with the
                            // edited one shown on one side of a split; both through the same view.
                            let (before_rect, picture_rect, picture_clip) = compare_rects(compare, ui.available_rect_before_wrap());
                            if let Some(rect) = before_rect {
                                show_before(ui, rect, &mut view, source.before(), (navigation, checkerboard));
                            }
                            let canvas = FullWindowCanvas::new(Bind::bound(&mut view), raster).navigation(navigation).controls(controls);
                            let canvas = match checkerboard {
                                Some(checker) => canvas.checkerboard(checker),
                                None => canvas,
                            };
                            let mut picture = ui.new_child(egui::UiBuilder::new().max_rect(picture_rect).id_salt("raw-develop-picture"));
                            if let Some(clip) = picture_clip {
                                picture.set_clip_rect(clip.intersect(picture.clip_rect()));
                            }
                            let out = match tool {
                                RawTool::Hand | RawTool::WhiteBalance | RawTool::PointColor | RawTool::Focus => canvas.show(&mut picture),
                                RawTool::Mask => {
                                    let shape = w.mask_selected.and_then(|at| w.settings.masks.get(at)).map(|m| m.shape.clone());
                                    let mut pass = w.mask_drag.pass(shape, size, w.brush);
                                    canvas.tool(&mut pass).show(&mut picture)
                                }
                                RawTool::Zoom => {
                                    let zoom = w.zoom_tool.get_or_insert_with(|| ZoomTool::new(navigation));
                                    zoom.options = navigation;
                                    canvas.tool(zoom).show(&mut picture)
                                }
                                RawTool::Sampler => {
                                    let mut pass = w.sampler_tool.pass(&w.samplers, size);
                                    canvas.tool(&mut pass).show(&mut picture)
                                }
                                RawTool::Crop => {
                                    let mut pass = w.crop_drag.pass(w.settings.crop, w.settings.straighten, size);
                                    canvas.tool(&mut pass).show(&mut picture)
                                }
                                RawTool::Targeted(_) => {
                                    let mut pass = w.target_drag.pass();
                                    canvas.tool(&mut pass).show(&mut picture)
                                }
                            };
                            // The crop a raw opens with, over the picture: always while the Crop tool is on, else when
                            // there is one.
                            let shown_crop = w.crop_drag.live().unwrap_or(w.settings.crop);
                            let crop_tool = tool == RawTool::Crop;
                            if w.target == RawTarget::OpenRaw && (crop_tool || shown_crop != crate::raw::FULL_CROP || w.settings.straighten != 0.0) {
                                let on_screen = view.view();
                                crop::paint(&picture, shown_crop, w.settings.straighten, size, crop_tool, |[x, y]| {
                                    on_screen.to_screen(craft_behavior::kurbo::Point::new(x, y))
                                });
                            }
                            // The rail's grid over the picture, under the crop and mask marks' handles.
                            if w.grid_overlay {
                                let on_screen = view.view();
                                paint_grid(&picture, size, |[x, y]| on_screen.to_screen(craft_behavior::kurbo::Point::new(x, y)));
                            }
                            // The picked mask's gradient over the picture, while the Masks pane shows.
                            if w.pane == RawPane::Masks
                                && let Some(shape) = w
                                    .mask_drag
                                    .live()
                                    .cloned()
                                    .or_else(|| w.mask_selected.and_then(|at| w.settings.masks.get(at)).map(|m| m.shape.clone()))
                            {
                                let on_screen = view.view();
                                let (fw, fh) = (f64::from(size[0]), f64::from(size[1]));
                                masking::paint(&picture, &shape, |[x, y]| on_screen.to_screen(craft_behavior::kurbo::Point::new(x * fw, y * fh)));
                            }
                            ui.advance_cursor_after_rect(picture_rect);
                            if let Some(clip) = picture_clip {
                                split_line(ui, picture_rect, clip);
                            }
                            canvas_id = Some(out.response.id);
                            if tool == RawTool::WhiteBalance && out.response.clicked() {
                                white_at = out.hover.map(|point| [point.x, point.y]);
                            }
                            if tool == RawTool::PointColor && out.response.clicked() {
                                point_at = out.hover.map(|point| [point.x, point.y]);
                            }
                            if tool == RawTool::Focus && out.response.clicked() {
                                focus_at = out.hover.map(|point| [point.x, point.y]);
                            }
                            hover = out.hover.map(|point| [point.x, point.y]);
                        });
                    });
                    // The bar under the picture, then the menus that hang from it and from the tiles.
                    let rating = (w.target == RawTarget::OpenRaw).then(|| w.filmstrip.get(w.current).map(|item| item.rating)).flatten();
                    let bar = BarState { strip: show_strip, strip_on, rating, filter, compare, progress, note: note.clone() };
                    let shown_bar = ui.scope_builder(egui::UiBuilder::new().max_rect(bar_rect), |ui| picture_bar(ui, &words, &mut view, &bar)).inner;
                    actions.borrow_mut().extend(shown_bar.asked);
                    if show_strip {
                        let strip = StripState {
                            picked: picks.chosen().len(),
                            count: w.filmstrip.len(),
                            copied: w.copied.is_some(),
                            filter,
                            grid: w.grid,
                            left: strip_left,
                        };
                        actions.borrow_mut().extend(filmstrip_menu(ui, &words, (tiles.as_ref(), shown_bar.strip_button.as_ref()), &strip));
                        // Copy Some Settings' popover hangs from the filmstrip's button, else from the tiles.
                        let hang = shown_bar.strip_button.as_ref().or(tiles.as_ref());
                        if let (Some(checks), Some(opener)) = (w.copy_some.as_mut(), hang)
                            && let Some(asked) = copy_some_popover(ui, &words, opener, checks)
                        {
                            actions.borrow_mut().push(asked);
                        }
                    }
                    ui.advance_cursor_after_rect(whole);
                });
                w.picks = picks;
                w.view = view;
                w.canvas = canvas_id;
                w.hover = hover;
                w.take_sampler_events();
                if let Some(crop) = w.crop_drag.take_done() {
                    actions.borrow_mut().push(Action::Crop(crop));
                }
                if let RawTool::Targeted(mode) = w.tool {
                    let events = w.target_drag.take_events();
                    w.drag_on_picture(source, mode, events, Arc::from(words.targeted_step.as_str()));
                }
                if w.tool == RawTool::Mask {
                    let events = w.mask_drag.take_events();
                    w.mask_events(source, events, Arc::from(words.mask_step.as_str()));
                }
                if let Some(at) = focus_at {
                    actions.borrow_mut().push(Action::FocusAt(at));
                }
                if let Some(index) = picked {
                    actions.borrow_mut().push(Action::Show(index));
                }
                if let Some(at) = white_at {
                    actions.borrow_mut().push(Action::WhiteAt(at));
                }
                if let Some(at) = point_at {
                    actions.borrow_mut().push(Action::PointAt(at));
                }

                // The floating scope is a child dialog of the workspace; it shows the same state the strip does.
                if w.floating {
                    let settings = w.settings.clone();
                    let (before, at, has_selection) = (w.before, w.hover, source.has_selection());
                    let mut floating = w.floating;
                    if let Some(state) = w.scope.as_mut() {
                        let region = state.settings.selected_region;
                        let mut out = None;
                        source.scope(before, region, at, &mut |frame| {
                            out = Some(
                                RawFloatingScope::new(&mut *state, frame.as_ref(), Bind::bound(&mut floating), Bind::given(settings.clone()))
                                    .has_selection(has_selection)
                                    .show(ui),
                            );
                        });
                        if let Some(float) = out {
                            actions.borrow_mut().extend(float.edit.events.into_iter().map(|event| Action::Edit(Box::new(event))));
                        }
                    }
                    w.floating = floating;
                }
            });

        let output = shown.output;
        let mut events = std::mem::take(&mut self.queued);
        for step in actions.borrow().iter().filter_map(|action| if let Action::Step(step) = action { Some(*step) } else { None }) {
            events.extend(self.step(step, Arc::from(words.name.as_str())));
        }
        for action in actions.into_inner() {
            match action {
                // Just after another raw was shown, an edit is the last raw's controls finishing: it is dropped.
                Action::Edit(_) if self.fresh > 0 => {}
                Action::Edit(event) => events.push(self.take_edit(*event, alt)),
                Action::Auto => self.run_auto(source, Arc::from(words.auto.as_str())),
                Action::AutoPoint(point) => self.auto_point(source, point, &words),
                Action::AutoMix => {
                    self.mix_unread = !self.auto_mix(source, Arc::from(words.auto_mix.as_str()));
                }
                Action::White(pick) => {
                    if pick == WhiteBalancePick::Picker {
                        self.end_gesture(&ctx, CancelReason::Removed);
                    }
                    let read = self.white(source, pick, Arc::from(words.white_balance.as_str()));
                    self.white_unread = !read;
                }
                Action::WhiteAt(at) => {
                    let read = self.white_at(source, at, Arc::from(words.white_balance.as_str()));
                    self.white_unread = !read;
                }
                Action::Point(pick) => {
                    if pick == PointPick::Picker {
                        self.end_gesture(&ctx, CancelReason::Removed);
                    }
                    self.point(pick, Arc::from(words.point_step.as_str()));
                }
                Action::PointAt(at) => {
                    self.point_at(source, at, Arc::from(words.point_step.as_str()));
                }
                Action::Geometry(pick) => {
                    if pick == GeometryPick::CropTool {
                        self.end_gesture(&ctx, CancelReason::Removed);
                    }
                    self.geometry(pick, Arc::from(words.crop_step.as_str()));
                }
                Action::Toggle(section) => {
                    if let Some(at) = self.hidden.iter().position(|s| *s == section) {
                        self.hidden.remove(at);
                    } else {
                        self.hidden.push(section);
                    }
                }
                Action::Pane(pane) => {
                    if pane == RawPane::Crop && self.target == RawTarget::OpenRaw {
                        self.end_gesture(&ctx, CancelReason::Removed);
                        self.tool = RawTool::Crop;
                    } else if matches!(self.tool, RawTool::Crop | RawTool::Mask) {
                        self.end_gesture(&ctx, CancelReason::Removed);
                        self.tool = RawTool::Hand;
                    }
                    self.pane = pane;
                }
                Action::Targeted(mode) => {
                    self.end_gesture(&ctx, CancelReason::Removed);
                    self.tool = RawTool::Targeted(mode);
                }
                Action::Crop(crop) => {
                    let mut next = self.settings.clone();
                    next.crop = crop;
                    self.apply(next, Arc::from(words.crop_step.as_str()));
                }
                Action::Show(index) => events.push(RawDevelopEvent::Show(index)),
                Action::Settings(which) => {
                    self.settings_action(which, Arc::from(words.paste_settings.as_str()));
                }
                Action::Preset(pick) => {
                    self.preset_action(pick, Arc::from(words.apply_preset.as_str()));
                }
                Action::Snapshot(pick) => {
                    self.snapshot_action(pick, Arc::from(words.snapshot_step.as_str()));
                }
                Action::Compare((compare, swapped)) => {
                    self.compare = compare;
                    self.compare_swapped = swapped;
                }
                Action::Rate(rating) => {
                    self.rate(rating);
                }
                Action::Filter(filter) => self.rating_filter = filter,
                Action::Label(label) => self.label(Some(label), true),
                Action::Step(_) => {}
                Action::DownloadLenses => events.push(RawDevelopEvent::DownloadLensDatabase),
                Action::FocusPicker => {
                    self.end_gesture(&ctx, CancelReason::Removed);
                    self.tool = RawTool::Focus;
                }
                Action::FocusAt(at) => self.focus_at(at, Arc::from(words.lens_blur.as_str())),
                Action::Mask(pick) => {
                    self.end_gesture(&ctx, CancelReason::Removed);
                    self.mask_pick(pick, &words);
                }
                Action::Brush(brush) => self.brush = brush,
                Action::Grid(on) => self.grid = on,
                Action::GridOverlay(on) => self.grid_overlay = on,
                Action::File(Footer::Load) => events.push(RawDevelopEvent::LoadSettings),
                Action::File(_) => events.push(RawDevelopEvent::SaveSettings),
                Action::Preferences => events.push(RawDevelopEvent::Preferences),
                Action::CopySome => self.copy_some = Some([true; DevelopSection::ALL.len()]),
                Action::CopySections(sections) => {
                    self.copy_some = None;
                    if !sections.is_empty() {
                        (self.copied, self.copied_sections) = (Some(self.settings.clone()), Some(sections));
                    }
                }
                Action::StripLeft(left) => {
                    self.strip_left = Some(left);
                    self.strip_hidden = false;
                    set_saved_value(&ctx, &STRIP_BOTTOM_KEY, !left);
                }
                Action::StripHidden(hidden) => self.strip_hidden = hidden,
                Action::Tool(tool) => {
                    self.end_gesture(&ctx, CancelReason::Removed);
                    self.tool = tool;
                }
                Action::Merge(kind) => {
                    let from = self.picks.chosen().to_vec();
                    if from.len() > 1 {
                        events.push(RawDevelopEvent::Merge { kind, from });
                    }
                }
            }
        }
        events.append(&mut self.queued);
        self.save_scope(&ctx);
        self.fresh = self.fresh.saturating_sub(1);

        let footer = output.picked.and_then(|index| kinds.get(index)).copied();
        match footer {
            Some(Footer::Save) => events.push(RawDevelopEvent::SaveSettings),
            Some(Footer::Load) => events.push(RawDevelopEvent::LoadSettings),
            Some(which @ (Footer::Copy | Footer::Paste | Footer::Sync | Footer::SelectAll)) => {
                self.settings_action(which, Arc::from(words.paste_settings.as_str()));
                events.append(&mut self.queued);
            }
            _ => {}
        }
        let finish = match footer {
            Some(Footer::Finish(finish)) => finish,
            _ => self.target.accept(),
        };
        let (result, held) = match (self.requested.take(), hold_ok) {
            (Some(finish), true) => (None, Some(self.result(finish))),
            (Some(finish), false) => (Some(DialogResult::Ok(self.result(finish))), None),
            // Esc and Cancel close the workspace either way.
            (None, true) => (output.closed.map(|_| DialogResult::Cancel), matches!(footer, Some(Footer::Finish(_))).then(|| self.result(finish))),
            (None, false) => (output.result(|| self.result(finish)), None),
        };
        WorkspacePass::new(output.response, events).held(held).result(result).canvas(self.canvas)
    }

    fn json_fields(&self, source: &Self::Source) -> Option<serde_json::Value> {
        let mut fields = serde_fields(&self.settings)?;
        if let serde_json::Value::Object(map) = &mut fields {
            map.insert("before".to_owned(), serde_json::Value::Bool(self.before));
            map.insert("copied".to_owned(), serde_json::Value::Bool(self.copied.is_some()));
            map.insert("presets".to_owned(), self.presets.iter().map(|p| serde_json::Value::from(p.name.as_str())).collect());
            map.insert("compare".to_owned(), serde_json::Value::from(self.compare.key()));
            map.insert("compareSwapped".to_owned(), serde_json::Value::Bool(self.compare_swapped));
            map.insert("pointSelected".to_owned(), self.point_selected.map_or(serde_json::Value::Null, serde_json::Value::from));
            map.insert("ratings".to_owned(), self.filmstrip.iter().map(|item| serde_json::Value::from(item.rating)).collect());
            map.insert("ratingFilter".to_owned(), serde_json::Value::from(self.rating_filter.key()));
            let labels = self.filmstrip.iter().map(|item| item.color_label.map_or(serde_json::Value::Null, |l| serde_json::Value::from(l.name())));
            map.insert("colorLabels".to_owned(), labels.collect());
            let snapshots = self.snapshots.get(&self.current).map_or(&[][..], Vec::as_slice);
            map.insert("snapshots".to_owned(), snapshots.iter().map(|s| serde_json::Value::from(s.name.as_str())).collect());
            map.insert("shotInfo".to_owned(), self.shot_info.as_ref().map_or(serde_json::Value::Null, |i| serde_json::Value::from(i.as_str())));
            let pane = match self.pane {
                RawPane::Edit => "edit",
                RawPane::Crop => "crop",
                RawPane::Presets => "presets",
                RawPane::Snapshots => "snapshots",
                RawPane::Masks => "masks",
            };
            map.insert("pane".to_owned(), serde_json::Value::from(pane));
            map.insert("maskSelected".to_owned(), self.mask_selected.map_or(serde_json::Value::Null, serde_json::Value::from));
            map.insert("maskOverlay".to_owned(), serde_json::Value::Bool(self.mask_overlay));
            map.insert("grid".to_owned(), serde_json::Value::Bool(self.grid));
            map.insert("stripLeft".to_owned(), serde_json::Value::Bool(self.strip_left.unwrap_or(false)));
            map.insert("asShotKelvin".to_owned(), self.as_shot_kelvin.map_or(serde_json::Value::Null, serde_json::Value::from));
            map.insert("lensStatus".to_owned(), serde_json::Value::from(lens_status_json(&self.lens_status)));
            map.insert("denoiser".to_owned(), serde_json::Value::from(self.denoiser.clone()));
            map.insert("hidden".to_owned(), self.hidden.iter().map(|s| serde_json::Value::from(s.name())).collect());
            map.insert("outputLine".to_owned(), self.output_line.as_ref().map_or(serde_json::Value::Null, |l| serde_json::Value::from(l.as_str())));
            map.insert("demosaic".to_owned(), serde_json::to_value(self.demosaic).unwrap_or(serde_json::Value::Null));
            if self.filmstrip.len() > 1 {
                map.insert("picked".to_owned(), self.picks.chosen().iter().copied().collect());
            }
            let stand_in = self.stand_in.as_ref().map_or(serde_json::Value::Null, |s| serde_json::Value::from(s.label.as_str()));
            map.insert("standIn".to_owned(), stand_in);
            let view = if self.view.is_fit() { serde_json::Value::from("fit") } else { serde_json::Value::from(self.view.zoom_percent()) };
            map.insert("view".to_owned(), view);
            let scope = self.scope.as_ref().map(|state| state.settings.clone()).unwrap_or_default();
            let lab = scope.lab_readouts;
            map.insert("scope".to_owned(), serde_json::to_value(scope).unwrap_or(serde_json::Value::Null));
            let read = |at: [f64; 2]| preview::readout_json(source, at, self.before, lab);
            map.insert("pointerReadout".to_owned(), self.hover.map_or(serde_json::Value::Null, read));
            map.insert("samplerReadouts".to_owned(), self.samplers.points().iter().copied().map(read).collect());
        }
        Some(fields)
    }

    fn set_json_field(&mut self, ctx: &Context, source: &Self::Source, field: &str, value: serde_json::Value) -> Result<(), String> {
        let words = Env::of_root(ctx).words::<RawDevelopWords>();
        match field {
            "auto" => {
                if flag(field, &value)? {
                    self.run_auto(source, Arc::from(words.auto.as_str()));
                }
                Ok(())
            }
            "hidden" => {
                let names = value.as_array().ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                let hidden: Option<Vec<DevelopSection>> = names.iter().map(|n| n.as_str().and_then(DevelopSection::from_name)).collect();
                self.hidden = hidden.ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                Ok(())
            }
            "pane" => {
                let pane = match value.as_str() {
                    Some("edit") => RawPane::Edit,
                    Some("crop") if self.target == RawTarget::OpenRaw => RawPane::Crop,
                    Some("presets") => RawPane::Presets,
                    Some("snapshots") => RawPane::Snapshots,
                    Some("masks") => RawPane::Masks,
                    _ => return Err(FieldRefusal::Rejects(&value).message(field)),
                };
                self.pane = pane;
                Ok(())
            }
            "autoGrayMix" => {
                if flag(field, &value)? && !self.auto_mix(source, Arc::from(words.auto_mix.as_str())) {
                    return Err(format!("{field}: {}", words.auto_mix_unreadable.as_str()));
                }
                Ok(())
            }
            "autoWhites" | "autoBlacks" => {
                if flag(field, &value)? {
                    let point = if field == "autoWhites" { AutoPoint::Whites } else { AutoPoint::Blacks };
                    self.auto_point(source, point, &words);
                }
                Ok(())
            }
            "whiteBalance" => self.white_field(source, field, &value, Arc::from(words.white_balance.as_str()), words.white_unreadable.as_str()),
            "copySettings" | "pasteSettings" | "syncSettings" => self.settings_field(field, &value, Arc::from(words.paste_settings.as_str())),
            "applyPreset" | "savePreset" | "deletePreset" => self.preset_field(field, &value, Arc::from(words.apply_preset.as_str())),
            "applySnapshot" | "newSnapshot" | "deleteSnapshot" => self.snapshot_field(field, &value, Arc::from(words.snapshot_step.as_str())),
            "compare" => {
                self.compare = value.as_str().and_then(RawCompare::from_key).ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                Ok(())
            }
            "compareSwapped" => {
                self.compare_swapped = flag(field, &value)?;
                Ok(())
            }
            "pointColorAt" => {
                let at = value
                    .as_array()
                    .and_then(|point| match point.as_slice() {
                        [x, y] => Some([x.as_f64()?, y.as_f64()?]),
                        _ => None,
                    })
                    .ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                if self.point_at(source, at, Arc::from(words.point_step.as_str())) {
                    Ok(())
                } else {
                    Err(format!("{field}: {}", words.point_unreadable.as_str()))
                }
            }
            "pointSelected" => {
                let at = value
                    .as_u64()
                    .and_then(|at| usize::try_from(at).ok())
                    .filter(|at| *at < self.settings.point_colors.len())
                    .ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                self.point_selected = Some(at);
                Ok(())
            }
            "rating" => {
                let rating = value.as_i64().filter(|r| (-1..=5).contains(r)).ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                self.rate(i8::try_from(rating).unwrap_or(0));
                Ok(())
            }
            "colorLabel" => {
                let label = match value.as_str() {
                    Some(name) if name.eq_ignore_ascii_case("none") => None,
                    Some(name) => Some(ColorLabel::from_name(name).ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?),
                    None if value.is_null() => None,
                    None => return Err(FieldRefusal::Rejects(&value).message(field)),
                };
                self.label(label, false);
                Ok(())
            }
            "ratingFilter" => {
                self.rating_filter = value.as_str().and_then(RatingFilter::from_key).ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                Ok(())
            }
            "undo" | "redo" => {
                if flag(field, &value)? {
                    let step = if field == "undo" { Step::Undo } else { Step::Redo };
                    self.end_gesture(ctx, CancelReason::UndoDuringGesture);
                    let events = self.step(step, Arc::from(words.name.as_str()));
                    self.queued.extend(events);
                }
                Ok(())
            }
            "done" => {
                let on = flag(field, &value)?;
                if self.target != RawTarget::OpenRaw {
                    return Err(FieldRefusal::Inactive.message(field));
                }
                if on {
                    self.requested = Some(RawFinish::Done);
                }
                Ok(())
            }
            "saveSettings" | "loadSettings" => {
                if flag(field, &value)? {
                    self.queued.push(if field == "saveSettings" { RawDevelopEvent::SaveSettings } else { RawDevelopEvent::LoadSettings });
                }
                Ok(())
            }
            "picked" => self.set_picked(field, &value),
            "before" => {
                self.before = flag(field, &value)?;
                Ok(())
            }
            "demosaic" => {
                if self.demosaic.is_none() {
                    return Err(FieldRefusal::Inactive.message(field));
                }
                self.demosaic = Some(serde_json::from_value(value.clone()).map_err(|_| FieldRefusal::Rejects(&value).message(field))?);
                Ok(())
            }
            "view" => self.set_view(&value),
            "grid" => {
                self.grid = flag(field, &value)?;
                Ok(())
            }
            "stripLeft" => {
                let left = flag(field, &value)?;
                self.strip_left = Some(left);
                set_saved_value(ctx, &STRIP_BOTTOM_KEY, !left);
                Ok(())
            }
            "maskOverlay" => {
                self.mask_overlay = flag(field, &value)?;
                Ok(())
            }
            "newMask" => {
                let kind = value.as_str().and_then(NewMask::from_name).ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                if self.settings.masks.len() >= crate::raw::MAX_MASKS {
                    return Err(FieldRefusal::Rejects(&value).message(field));
                }
                self.mask_pick(MaskPick::New(kind), &words);
                Ok(())
            }
            "maskSelected" => {
                let at = value
                    .as_u64()
                    .and_then(|at| usize::try_from(at).ok())
                    .filter(|at| *at < self.settings.masks.len())
                    .ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                self.mask_selected = Some(at);
                Ok(())
            }
            "maskColorAt" => {
                let at = value
                    .as_array()
                    .and_then(|point| match point.as_slice() {
                        [x, y] => Some([x.as_f64()?, y.as_f64()?]),
                        _ => None,
                    })
                    .ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                if self.mask_sample(source, at, Arc::from(words.mask_step.as_str())) {
                    Ok(())
                } else {
                    Err(FieldRefusal::Rejects(&value).message(field))
                }
            }
            "focusAt" => {
                let at = value
                    .as_array()
                    .and_then(|point| match point.as_slice() {
                        [x, y] => Some([x.as_f64()?, y.as_f64()?]),
                        _ => None,
                    })
                    .ok_or_else(|| FieldRefusal::Rejects(&value).message(field))?;
                self.focus_at(at, Arc::from(words.lens_blur.as_str()));
                Ok(())
            }
            "downloadLensDatabase" => {
                if flag(field, &value)? {
                    self.queued.push(RawDevelopEvent::DownloadLensDatabase);
                }
                Ok(())
            }
            "merge" => {
                let kind = match value.as_str() {
                    Some("hdr") => MergeKind::Hdr,
                    Some("panorama") => MergeKind::Panorama,
                    _ => return Err(FieldRefusal::Rejects(&value).message(field)),
                };
                let from = self.picks.chosen().to_vec();
                if from.len() < 2 {
                    return Err(FieldRefusal::Inactive.message(field));
                }
                self.queued.push(RawDevelopEvent::Merge { kind, from });
                Ok(())
            }
            "scope" => {
                let settings: ScopeSettings = serde_json::from_value(value.clone()).map_err(|_| FieldRefusal::Rejects(&value).message(field))?;
                self.scope.get_or_insert_with(ScopePanelState::default).settings = settings;
                self.save_scope(ctx);
                Ok(())
            }
            _ => {
                let mut next = self.settings.clone();
                set_serde_field(&mut next, field, value)?;
                next.validate_changes(&self.settings)?;
                if field == "straighten" {
                    let size = [f64::from(self.size.width.max(1)), f64::from(self.size.height.max(1))];
                    next.crop = crate::raw::crop_inside(next.crop, next.straighten, size);
                }
                // The step is named as the panel names the row that edits the field; a field no one row edits takes
                // the workspace's name.
                let name: Arc<str> = Arc::from(controls::field_word(&words, field).unwrap_or(&words.name).as_str());
                self.apply(next, name);
                Ok(())
            }
        }
    }

    fn confirm(&mut self, ctx: &Context, source: &Self::Source) -> Option<Self::Result> {
        let _ = (ctx, source);
        self.settings.validate_changes(&self.stored).ok()?;
        Some(self.result(self.target.accept()))
    }
}

/// The automation's word for what the app knows of the lens.
fn lens_status_json(status: &LensStatus) -> String {
    match status {
        LensStatus::NoLensInfo => "noLensInfo".to_owned(),
        LensStatus::NoDatabase => "noDatabase".to_owned(),
        LensStatus::Downloading(done) => format!("downloading {done}%"),
        LensStatus::Failed(why) => format!("failed: {why}"),
        LensStatus::NotFound(lens) => format!("notFound: {lens}"),
        LensStatus::Found(lens) => format!("found: {lens}"),
        _ => "unknown".to_owned(),
    }
}

impl RawDevelopWorkspace {
    /// Does what the Masks pane asked: a new mask (named for its kind and number, picked, its tool on for the kinds
    /// drawn on the picture), a mask picked or deleted, the tool, or the overlay.
    fn mask_pick(&mut self, pick: MaskPick, words: &RawDevelopWords) {
        let name: Arc<str> = Arc::from(words.mask_step.as_str());
        match pick {
            MaskPick::New(kind) => {
                if self.settings.masks.len() >= crate::raw::MAX_MASKS {
                    return;
                }
                let mut next = self.settings.clone();
                next.masks.push(crate::raw::LocalMask::new(String::new(), kind.shape()));
                let at = next.masks.len() - 1;
                if self.apply(next, name) {
                    self.mask_selected = Some(at);
                    self.pane = RawPane::Masks;
                    if !matches!(kind, NewMask::Subject | NewMask::Sky | NewMask::Luminance) {
                        self.tool = RawTool::Mask;
                    }
                }
            }
            MaskPick::Select(at) if at < self.settings.masks.len() => self.mask_selected = Some(at),
            MaskPick::Delete(at) if at < self.settings.masks.len() => {
                let mut next = self.settings.clone();
                next.masks.remove(at);
                let left = next.masks.len();
                self.apply(next, name);
                self.mask_selected = (left > 0).then(|| at.min(left - 1));
                if self.tool == RawTool::Mask {
                    self.tool = RawTool::Hand;
                }
            }
            MaskPick::Draw if self.mask_selected.is_some_and(|at| at < self.settings.masks.len()) => self.tool = RawTool::Mask,
            MaskPick::Overlay(on) => self.mask_overlay = on,
            _ => {}
        }
    }

    /// Takes in what the mask tool did: the shape shown live while a drag runs, one step when it ends; a click on a
    /// colour range adds the colour there.
    fn mask_events(&mut self, source: &dyn RawDevelopSource, events: Vec<masking::MaskEvent>, name: Arc<str>) {
        let Some(at) = self.mask_selected.filter(|at| *at < self.settings.masks.len()) else { return };
        for event in events {
            match event {
                masking::MaskEvent::Live(shape) => {
                    let start = self.mask_held.get_or_insert_with(|| self.settings.clone()).clone();
                    self.settings = masking::with_shape(&start, at, shape);
                }
                masking::MaskEvent::Done(shape) => {
                    let start = self.mask_held.take().unwrap_or_else(|| self.settings.clone());
                    self.settings = start;
                    self.apply(masking::with_shape(&self.settings, at, shape), name.clone());
                }
                masking::MaskEvent::Sample(point) => {
                    self.mask_sample(source, point, name.clone());
                }
                masking::MaskEvent::Cancel => {
                    if let Some(start) = self.mask_held.take() {
                        self.settings = start;
                    }
                }
            }
        }
    }

    /// Adds the colour at document point `at` of the picture before the settings to the picked colour range, as a
    /// step named `name`. False when no colour range is picked, it holds all it can, or the point can't be read.
    fn mask_sample(&mut self, source: &dyn RawDevelopSource, at: [f64; 2], name: Arc<str>) -> bool {
        let Some(index) = self.mask_selected.filter(|i| *i < self.settings.masks.len()) else { return false };
        let Some(ScopeReadout::Rgb(rgb)) = source.sample(at, true, false) else { return false };
        let mut next = self.settings.clone();
        let Some(crate::raw::LocalMask { shape: crate::raw::MaskShape::Color { samples, .. }, .. }) = next.masks.get_mut(index) else { return false };
        if samples.len() >= crate::raw::MAX_RANGE_COLORS {
            return false;
        }
        samples.push(rgb);
        self.apply(next, name)
    }

    /// Lens Blur's point in focus set to document point `at`, as a step named `name`.
    fn focus_at(&mut self, at: [f64; 2], name: Arc<str>) {
        let (w, h) = (f64::from(self.size.width.max(1)), f64::from(self.size.height.max(1)));
        let mut next = self.settings.clone();
        next.lens_blur.focus = crate::raw::BlurFocus::Point;
        next.lens_blur.point = [(at[0] / w).clamp(0.0, 1.0) as f32, (at[1] / h).clamp(0.0, 1.0) as f32];
        self.apply(next, name);
        self.tool = RawTool::Hand;
    }
}

/// Draws `stand_in` fitted in the space left, centred, at its own aspect: an image named by its label.
fn show_stand_in(ui: &mut Ui, stand_in: &RawStandIn) {
    let room = ui.available_rect_before_wrap();
    let size = stand_in.picture.size;
    if size.x <= 0.0 || size.y <= 0.0 || room.width() <= 0.0 || room.height() <= 0.0 {
        return;
    }
    let scale = (room.width() / size.x).min(room.height() / size.y);
    let fitted = egui::Rect::from_center_size(room.center(), size * scale);
    let side = |v: f32| v.round().clamp(1.0, f32::from(u16::MAX)) as u16;
    let id = stand_in.picture.id;
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let _ = Picture::painter(stand_in.label.clone(), ThumbAspect::new(side(size.x), side(size.y)), move |cx, rect| cx.picture(id, rect, whole, 0.0))
        .show_at(ui, fitted);
}

impl RawDevelopWorkspace {
    /// The automation's `picked`: the tile indices to open, or `"all"`. Refused with one raw, or with a tile the
    /// filmstrip does not have.
    fn set_picked(&mut self, field: &str, value: &serde_json::Value) -> Result<(), String> {
        let len = self.filmstrip.len();
        if len < 2 {
            return Err(FieldRefusal::Inactive.message(field));
        }
        let tiles: Vec<usize> = if value.as_str() == Some("all") {
            (0..len).collect()
        } else {
            serde_json::from_value(value.clone()).map_err(|_| FieldRefusal::Rejects(value).message(field))?
        };
        if tiles.is_empty() || tiles.iter().any(|at| *at >= len) {
            return Err(FieldRefusal::Rejects(value).message(field));
        }
        self.pick(tiles);
        Ok(())
    }

    /// The label of the default footer button: OK for a filter, Open for raws being opened.
    fn target_label(&self, words: &RawDevelopWords, common: &CommonWords) -> Label {
        match self.target {
            RawTarget::OpenRaw => words.open.clone(),
            RawTarget::Filter | RawTarget::SmartFilter => common.ok.clone(),
        }
    }
}

/// The label, whether it can run, and the id salt of Select All, Copy, Paste or Sync Settings, with `picked` of `count`
/// raws picked and settings `copied` or not.
fn settings_entry(words: &RawDevelopWords, which: Footer, (picked, count, copied): (usize, usize, bool)) -> (Label, bool, &'static str) {
    match which {
        Footer::SelectAll => (words.select_all.clone(), picked < count, "select-all"),
        Footer::Copy => (words.copy_settings.clone(), true, "copy-settings"),
        Footer::Paste => (words.paste_settings.clone(), copied, "paste-settings"),
        _ => (words.sync_settings.clone(), picked > 1, "sync-settings"),
    }
}

/// `onto` with the fields of `sections` taken from `copied`, its other settings kept: Paste after Copy Some Settings.
pub fn paste_sections(onto: &RawDevelopSettings, copied: &RawDevelopSettings, sections: &[DevelopSection]) -> RawDevelopSettings {
    let mut pasted = onto.clone();
    for section in sections {
        // A section's reset puts its fields back to those of the settings it is given: here, the copied ones.
        section.reset(&mut pasted, copied);
    }
    pasted
}

/// Copy Some Settings' popover, hanging from the Copy Settings button `opener`: a box for each develop section,
/// Check All and Check None, Copy and Cancel. What was asked: the sections to copy, or none checked to copy nothing.
/// Closing it any other way (Escape, a press outside) copies nothing either.
fn copy_some_popover(
    ui: &mut Ui,
    words: &RawDevelopWords,
    opener: &egui::Response,
    checks: &mut [bool; DevelopSection::ALL.len()],
) -> Option<Action> {
    let mut open = true;
    let mut asked = None;
    let shown = Popover::new(words.copy_some_settings.clone(), Bind::bound(&mut open)).opened_by(opener).show(ui, |ui, _| {
        for (check, section) in checks.iter_mut().zip(DevelopSection::ALL) {
            let _ = Checkbox::new(Bind::bound(check)).label(controls::section_title(words, section).clone()).show(ui);
        }
        Row::new().show(ui, |ui, _| {
            for (all, word, salt) in [(true, &words.check_all, "copy-some-all"), (false, &words.check_none, "copy-some-none")] {
                if clicked(&Button::new(word.clone()).id_salt(salt).show(ui)) {
                    *checks = [all; DevelopSection::ALL.len()];
                }
            }
        });
        Row::new().show(ui, |ui, _| {
            if clicked(&Button::new(words.copy_some_copy.clone()).id_salt("copy-some-copy").show(ui)) {
                let chosen = checks.iter().zip(DevelopSection::ALL).filter(|(on, _)| **on).map(|(_, section)| section).collect();
                asked = Some(Action::CopySections(chosen));
            }
            if clicked(&Button::new(words.copy_some_cancel.clone()).id_salt("copy-some-cancel").show(ui)) {
                asked = Some(Action::CopySections(Vec::new()));
            }
        });
    });
    if asked.is_none() && (!open || shown.output.closed.is_some()) {
        asked = Some(Action::CopySections(Vec::new()));
    }
    asked
}

/// What the filmstrip's menu reads: how many raws are picked of how many, whether settings were copied, the filter,
/// whether the grid shows and whether the filmstrip runs down the left.
struct StripState {
    picked: usize,
    count: usize,
    copied: bool,
    filter: RatingFilter,
    grid: bool,
    left: bool,
}

/// The filmstrip's menu, which a right click (or a long touch) on a tile opens, and a press held on the filmstrip's
/// button or a right click on it: Select All and the settings' Copy, Paste and Sync, the picked raws' rating, label
/// and rejection, the merges, the grid, where the filmstrip runs and which raws it shows. `openers` are the tiles'
/// responses as one and the filmstrip's button. What was asked.
fn filmstrip_menu(
    ui: &mut Ui,
    words: &RawDevelopWords,
    (tiles, button): (Option<&egui::Response>, Option<&egui::Response>),
    strip: &StripState,
) -> Vec<Action> {
    let mut asked = Vec::new();
    if tiles.is_none() && button.is_none() {
        return asked;
    }
    let flags = (strip.picked, strip.count, strip.copied);
    let mut menu = Menu::new(words.filmstrip_menu.clone());
    if let Some(tiles) = tiles {
        menu = menu.opened_by(tiles, Trigger::Context);
    }
    if let Some(button) = button {
        menu = menu.opened_by(button, Trigger::Hold).opened_by(button, Trigger::Context);
    }
    let _ = menu.show(ui, |ui, _| {
        for which in [Footer::SelectAll, Footer::Copy, Footer::Paste, Footer::Sync] {
            let (label, enabled, _) = settings_entry(words, which, flags);
            if MenuItem::new(label).enabled(enabled).show(ui).ran {
                asked.push(Action::Settings(which));
            }
            if which == Footer::Copy && MenuItem::new(words.copy_some_settings.clone()).show(ui).ran {
                asked.push(Action::CopySome);
            }
        }
        Divider::horizontal().show(ui);
        Menu::submenu_row(ui, words.rating_menu.clone(), |ui, _| {
            if MenuItem::new(words.no_rating.clone()).show(ui).ran {
                asked.push(Action::Rate(0));
            }
            for n in 1..=5i8 {
                if MenuItem::new(Label::from(words.stars.fill(&[("n", n.to_string().as_str())]))).show(ui).ran {
                    asked.push(Action::Rate(n));
                }
            }
        });
        Menu::submenu_row(ui, words.color_label_menu.clone(), |ui, _| {
            for label in ColorLabel::ALL {
                if MenuItem::new(label.word(words).clone()).show(ui).ran {
                    asked.push(Action::Label(label));
                }
            }
        });
        if MenuItem::new(words.reject.clone()).show(ui).ran {
            asked.push(Action::Rate(REJECT_TOGGLE));
        }
        Divider::horizontal().show(ui);
        for (kind, word) in [(MergeKind::Hdr, &words.merge_hdr), (MergeKind::Panorama, &words.merge_panorama)] {
            if MenuItem::new(word.clone()).enabled(strip.picked > 1).show(ui).ran {
                asked.push(Action::Merge(kind));
            }
        }
        Divider::horizontal().show(ui);
        if MenuItem::new(words.grid_view.clone()).check(strip.grid).show(ui).ran {
            asked.push(Action::Grid(!strip.grid));
        }
        for (left, word) in [(false, &words.strip_bottom), (true, &words.strip_left)] {
            if MenuItem::new(word.clone()).radio_mark(strip.left == left).show(ui).ran {
                asked.push(Action::StripLeft(left));
            }
        }
        Menu::submenu_row(ui, words.filter_menu.clone(), |ui, _| {
            for (filter, word) in filter_entries(words) {
                if MenuItem::new(word).radio_mark(strip.filter == filter).show(ui).ran {
                    asked.push(Action::Filter(filter));
                }
            }
        });
    });
    asked
}

/// Grid lines over a picture `size` pixels big, square cells an eighth of its longer side, through `to_screen` (picture
/// pixels to the screen): a hairline in the text colour over a dark one, so it reads on light and dark pictures alike.
fn paint_grid(ui: &Ui, size: [u32; 2], to_screen: impl Fn([f64; 2]) -> egui::Pos2) {
    let (w, h) = (f64::from(size[0].max(1)), f64::from(size[1].max(1)));
    let step = w.max(h) / 8.0;
    let mut lines = Vec::new();
    let mut x = step;
    while x < w {
        lines.push([[x, 0.0], [x, h]]);
        x += step;
    }
    let mut y = step;
    while y < h {
        lines.push([[0.0, y], [w, y]]);
        y += step;
    }
    let painter = ui.painter();
    let dark = ui.visuals().extreme_bg_color.gamma_multiply(0.5);
    let light = ui.visuals().strong_text_color().gamma_multiply(0.6);
    for [a, b] in lines {
        let ends = [to_screen(a), to_screen(b)];
        painter.line_segment(ends, egui::Stroke::new(2.0, dark));
        painter.line_segment(ends, egui::Stroke::new(1.0, light));
    }
}

/// How the picture before the settings is shown beside the edited one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RawCompare {
    /// The edited picture alone (Y still shows the before picture while held).
    #[default]
    Off,
    /// The two side by side, each the whole picture.
    SideBySide,
    /// One picture split down the middle: the before picture on one side, the edited one on the other.
    Split,
}

impl RawCompare {
    /// The layout Compare moves to from this one: Off, Side by Side, Split, then Off again.
    fn next(self) -> Self {
        match self {
            Self::Off => Self::SideBySide,
            Self::SideBySide => Self::Split,
            Self::Split => Self::Off,
        }
    }

    /// The automation's name of the layout.
    fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::SideBySide => "sideBySide",
            Self::Split => "split",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Off, Self::SideBySide, Self::Split].into_iter().find(|c| c.key() == key)
    }
}

/// Where the layout `compare` (and whether it is swapped) puts the pictures in `area`: the before picture's rect, the
/// edited picture's rect, and the part of that the edited picture shows in (one half of a split).
fn compare_rects((compare, swapped): (RawCompare, bool), area: egui::Rect) -> (Option<egui::Rect>, egui::Rect, Option<egui::Rect>) {
    let (left, right) = area.split_left_right_at_fraction(0.5);
    match compare {
        RawCompare::Off => (None, area, None),
        RawCompare::SideBySide if swapped => (Some(right), left, None),
        RawCompare::SideBySide => (Some(left), right, None),
        RawCompare::Split => (Some(area), area, Some(if swapped { left } else { right })),
    }
}

/// The picture before the settings in `rect`, through `view` (shared with the edited picture, so zoom and pan move
/// both): no tool and no overlays, only the view's own navigation.
fn show_before(
    ui: &mut Ui,
    rect: egui::Rect,
    view: &mut FullWindowView,
    raster: &dyn RasterSource,
    (navigation, checkerboard): (NavigationOptions, Option<Checker>),
) {
    let mut before = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt("raw-develop-before"));
    let canvas = FullWindowCanvas::new(Bind::bound(view), raster).navigation(navigation);
    let canvas = match checkerboard {
        Some(checker) => canvas.checkerboard(checker),
        None => canvas,
    };
    let _ = canvas.show(&mut before);
}

/// The line between the two halves of a split in `area`, at the edge of the edited picture's half `shown`.
fn split_line(ui: &Ui, area: egui::Rect, shown: egui::Rect) {
    let x = if (shown.left() - area.left()).abs() < 0.5 { shown.right() } else { shown.left() };
    ui.painter().vline(x, area.y_range(), ui.visuals().widgets.noninteractive.fg_stroke);
}

/// The Compare select under the zoom bar (Off, Side by Side, Split) and Swap: the layout asked for, if it changed.
fn compare_row(ui: &mut Ui, words: &RawDevelopWords, (compare, swapped): (RawCompare, bool)) -> Option<(RawCompare, bool)> {
    let entries = [
        Entry::new(RawCompare::Off, words.compare_off.clone()),
        Entry::new(RawCompare::SideBySide, words.compare_side_by_side.clone()),
        Entry::new(RawCompare::Split, words.compare_split.clone()),
    ];
    let mut next = None;
    Row::new().show(ui, |ui, _| {
        let events = Select::new(words.compare.clone(), Bind::given(compare), &entries).id_salt("compare").show(ui).events;
        if let Some(picked) = events.value().copied() {
            next = Some((picked, swapped));
        }
        let swap = Button::new(words.compare_swap.clone()).id_salt("compare-swap").enabled(compare != RawCompare::Off).show(ui);
        if clicked(&swap) {
            next = Some((compare, !swapped));
        }
    });
    next
}

/// The rating that rejects the picked raws, or takes the rejection off when they all are rejected.
const REJECT_TOGGLE: i8 = i8::MIN;

/// The filters of the filmstrip, with their words: every raw, those rated at least 1 … 5, the unrated or the rejected
/// ones.
fn filter_entries(words: &RawDevelopWords) -> Vec<(RatingFilter, Label)> {
    let mut entries = vec![(RatingFilter::All, words.filter_all.clone())];
    for n in 1..=5u8 {
        entries.push((RatingFilter::AtLeast(n), Label::from(words.filter_at_least.fill(&[("n", n.to_string().as_str())]))));
    }
    entries.push((RatingFilter::Unrated, words.filter_unrated.clone()));
    entries.push((RatingFilter::Rejected, words.rejected.clone()));
    entries
}

/// The zoom menu's zooms in hundredths of a percent, as the zoom bar of the other full-window workspaces lists them.
const ZOOMS: [i64; 12] = [625, 1250, 2500, 3333, 5000, 6667, 10000, 20000, 30000, 40000, 80000, 160000];

/// How long a press on the filmstrip's button is held for its menu: it then hides nothing on release.
const HOLD_SECONDS: f64 = 0.5;

/// What the bar under the picture reads: whether there are several raws and their filmstrip shows, the rating of the
/// raw shown (none for a filter), the filmstrip's filter, the before and after layout, and the preview's progress
/// or note.
struct BarState {
    strip: bool,
    strip_on: bool,
    rating: Option<i8>,
    filter: RatingFilter,
    compare: (RawCompare, bool),
    progress: Option<Option<f32>>,
    /// What the preview says while it develops nothing: a stand-in's name, why a pick read nothing, or how long the
    /// last develop took.
    note: Option<Label>,
}

/// What the bar asked, and the filmstrip's button for the filmstrip's menu and Copy Some Settings' popover to hang
/// from.
struct BarOutput {
    asked: Vec<Action>,
    strip_button: Option<egui::Response>,
}

/// The bar under the picture, as the mock-up draws it. At its start Fit (with the zoom it shows at) and the zoom
/// button with its menu; then, for several raws, the filmstrip's button (a click shows or hides the filmstrip, a hold
/// or a right click opens its menu) and the Filter menu. In its middle the stars and Reject of the raws picked. At its
/// end the preview's progress while it develops (its note otherwise), the before and after layout and Swap while one
/// shows, and the Before and After button. Zoom changes go to `view`; the rest is asked.
fn picture_bar(ui: &mut Ui, words: &RawDevelopWords, view: &mut FullWindowView, bar: &BarState) -> BarOutput {
    let env = Env::of(ui);
    let (units, dialog_words) = (env.units(), env.words::<DialogWords>());
    let mut asked = Vec::new();
    let mut strip_button = None;
    let press_id = ui.scope_id().with("raw-strip-button-press");
    let _ = Row::new().fill_width().align(RowAlign::SpaceBetween).show(ui, |ui, cx| {
        for (command, dir) in [(ViewCommands::ZoomOut, -1), (ViewCommands::ZoomIn, 1)] {
            cx.publish(command, CommandState::new().enabled(view.can_step(dir)));
        }
        let _ = Row::new().show(ui, |ui, _| {
            let fit = view.is_fit();
            let percent = view.zoom_percent();
            let fit_label = if fit { Label::from(words.fit_zoom.fill(&[("zoom", units.zoom_percent(percent).as_str())])) } else { words.fit.clone() };
            if clicked(&Button::new(fit_label).id_salt("raw-fit").selected(fit).show(ui)) {
                view.apply(ViewCommands::FitOnScreen);
            }
            let shown = if fit { 100.0 } else { percent };
            let zoom = Button::new(Label::from(units.zoom_percent(shown)))
                .trailing_icon(IconSpec::svg(IconId::new("chevron_down")))
                .id_salt("raw-zoom")
                .show(ui);
            let current = (!fit).then(|| (percent * 100.0).round() as i64);
            let _ = Menu::new(words.zoom_menu.clone()).opened_by(&zoom.response, Trigger::Click).show(ui, |ui, _| {
                for hundredths in ZOOMS {
                    let at = hundredths as f64 / 100.0;
                    if MenuItem::new(Label::from(units.zoom_percent(at))).radio_mark(current == Some(hundredths)).show(ui).ran {
                        view.set_device_zoom(at / 100.0);
                    }
                }
                Divider::horizontal().show(ui);
                if MenuItem::new(dialog_words.full_window_fit_in_view.clone()).radio_mark(fit).show(ui).ran {
                    view.apply(ViewCommands::FitOnScreen);
                }
            });
            if !bar.strip {
                return;
            }
            Divider::vertical().show(ui);
            let button = IconButton::new(IconId::new("panel_left"))
                .label(words.filmstrip_button.clone())
                .id_salt("raw-strip-button")
                .selected(bar.strip_on)
                .show(ui);
            // A press held long enough to open the menu hides nothing when it is let go.
            let now = ui.input(|input| input.time);
            let pressed_at = ui.data(|data| data.get_temp::<f64>(press_id));
            if button.held && pressed_at.is_none() {
                ui.data_mut(|data| data.insert_temp(press_id, now));
            }
            if clicked(&button) && pressed_at.is_none_or(|at| now - at < HOLD_SECONDS) {
                asked.push(Action::StripHidden(bar.strip_on));
            }
            if !button.held {
                ui.data_mut(|data| data.remove::<f64>(press_id));
            }
            strip_button = Some(button.response.clone());
            let filter = IconButton::new(IconId::new("funnel"))
                .label(words.filter_menu.clone())
                .id_salt("raw-filter")
                .selected(bar.filter != RatingFilter::All)
                .show(ui);
            let _ = Menu::new(words.filter_menu.clone()).opened_by(&filter.response, Trigger::Click).show(ui, |ui, _| {
                for (entry, word) in filter_entries(words) {
                    if MenuItem::new(word).radio_mark(bar.filter == entry).show(ui).ran {
                        asked.push(Action::Filter(entry));
                    }
                }
            });
        });
        if let Some(rating) = bar.rating {
            let _ = Row::new().show(ui, |ui, _| {
                for n in 1..=5i8 {
                    let icon = if rating >= n { "star_filled" } else { "star" };
                    let name = Label::from(words.stars.fill(&[("n", n.to_string().as_str())]));
                    if clicked(&IconButton::new(IconId::new(icon)).label(name).id_salt(("raw-star", n)).show(ui)) {
                        // The stars it has already take the rating off, as a second press of a rating key does not.
                        asked.push(Action::Rate(if rating == n { 0 } else { n }));
                    }
                }
                Divider::vertical().show(ui);
                let reject = IconButton::new(IconId::new("close")).label(words.reject.clone()).id_salt("raw-reject").selected(rating < 0).show(ui);
                if clicked(&reject) {
                    asked.push(Action::Rate(REJECT_TOGGLE));
                }
            });
        }
        let _ = Row::new().show(ui, |ui, _| {
            match bar.progress {
                Some(Some(fraction)) => {
                    Progress::new(fraction).label(dialog_words.full_window_updating.clone()).show(ui);
                }
                Some(None) => {
                    Progress::indeterminate().label(dialog_words.full_window_updating.clone()).show(ui);
                }
                None => {
                    if let Some(note) = bar.note.as_ref().filter(|note| !note.as_str().is_empty()) {
                        Text::new(note.clone()).role(TypeRole::Caption).shade(Shade::Faint).elide(Elide::End).show(ui);
                    }
                }
            }
            let (compare, swapped) = bar.compare;
            if compare != RawCompare::Off
                && let Some(next) = compare_row(ui, words, bar.compare)
            {
                asked.push(Action::Compare(next));
            }
            let button = IconButton::new(IconId::new("split_vertical"))
                .label(words.compare.clone())
                .id_salt("raw-compare")
                .selected(compare != RawCompare::Off)
                .show(ui);
            if clicked(&button) {
                asked.push(Action::Compare((compare.next(), swapped)));
            }
        });
    });
    BarOutput { asked, strip_button }
}
