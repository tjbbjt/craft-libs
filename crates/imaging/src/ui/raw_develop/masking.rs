//! The Masks pane and its tools: masks are parts of the picture with their own change. The pane makes a mask of the
//! subject, the sky, a brush, a linear or radial gradient, a luminance or colour range; lists them, with the one
//! shown picked; and shows the picked one's selection settings and its change. The tools draw on the picture: a drag
//! lays a gradient, the brush paints dabs (Alt or Erase takes away), and the colour picker adds a colour to a range.
//!
//! The workspace turns what the pane and the tools ask into settings ([`MaskPick`], [`MaskDrag`]), each a history
//! step; a brush stroke is one step when it ends.

use craft_behavior::kurbo::Point;
use craft_behavior::{CancelReason, Cursor, CursorIcon};
use craft_theme::TypeRole;
use craft_ui::buttons::Button;
use craft_ui::canvas::{CanvasTool, ToolAction, ToolContext, ToolPath, ToolPointer};
use craft_ui::contract::{Bind, Entry, Props, Show as _, ShowContainer as _, clicked};
use craft_ui::display::Text;
use craft_ui::form::SliderField;
use craft_ui::layout_components::Row;
use craft_ui::pickers::Select;
use craft_ui::runtime::env::Label;
use egui::{Pos2, Ui};

use super::controls::Rows;
use super::words::RawDevelopWords;
use crate::raw::{BrushDab, LocalAdjust, LocalMask, MAX_BRUSH_DABS, MAX_MASKS, MaskShape, RawDevelopSettings};

/// A new mask's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NewMask {
    /// The subject, as the app finds it.
    Subject,
    /// The sky, as the app finds it.
    Sky,
    /// Painted by hand.
    Brush,
    /// A linear gradient.
    Linear,
    /// A radial gradient.
    Radial,
    /// A luminance range.
    Luminance,
    /// A colour range.
    Color,
}

impl NewMask {
    /// Every kind, in the pane's order.
    pub const ALL: [Self; 7] = [Self::Subject, Self::Sky, Self::Brush, Self::Linear, Self::Radial, Self::Luminance, Self::Color];

    /// The shape a new mask of this kind starts with.
    pub fn shape(self) -> MaskShape {
        match self {
            Self::Subject => MaskShape::Subject,
            Self::Sky => MaskShape::Sky,
            Self::Brush => MaskShape::Brush { dabs: Vec::new() },
            Self::Linear => MaskShape::Linear { start: [0.5, 0.25], end: [0.5, 0.6] },
            Self::Radial => MaskShape::Radial { center: [0.5, 0.5], radius: [0.25, 0.25], angle: 0.0, feather: 50.0 },
            Self::Luminance => MaskShape::Luminance { low: 0.6, high: 1.0, feather: 0.15 },
            Self::Color => MaskShape::Color { samples: Vec::new(), range: 30.0 },
        }
    }

    /// The kind's name, as the automation surface writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::Sky => "sky",
            Self::Brush => "brush",
            Self::Linear => "linear",
            Self::Radial => "radial",
            Self::Luminance => "luminance",
            Self::Color => "color",
        }
    }

    /// The kind named `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// What the Masks pane asks of the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MaskPick {
    /// A new mask of this kind, shown and picked.
    New(NewMask),
    /// The mask at this index is the one shown.
    Select(usize),
    /// The mask at this index is deleted.
    Delete(usize),
    /// The tool that draws the picked mask on the picture (its gradient, its brush or its colours).
    Draw,
    /// The overlay of the picked mask shows, or goes.
    Overlay(bool),
}

/// The brush the Masks pane paints with: its size (radius, a share of the picture's long edge in hundredths), its
/// soft edge and its flow (0 … 100), and whether it takes away.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BrushSettings {
    /// The radius, 1 … 100 hundredths of the long edge.
    pub size: f32,
    /// The soft edge, 0 … 100.
    pub feather: f32,
    /// How much a dab adds, 1 … 100.
    pub flow: f32,
    /// The brush takes away.
    pub erase: bool,
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self { size: 5.0, feather: 50.0, flow: 50.0, erase: false }
    }
}

/// A mask kind's word.
fn kind_word(words: &RawDevelopWords, kind: NewMask) -> &Label {
    match kind {
        NewMask::Subject => &words.mask_subject,
        NewMask::Sky => &words.mask_sky,
        NewMask::Brush => &words.mask_brush,
        NewMask::Linear => &words.mask_linear,
        NewMask::Radial => &words.mask_radial,
        NewMask::Luminance => &words.mask_luminance,
        NewMask::Color => &words.mask_color,
    }
}

/// The change's rows: a word, the field, its range.
type AdjustRow = (fn(&RawDevelopWords) -> &Label, fn(&mut LocalAdjust) -> &mut f32, f32, f32);

/// What a mask can change, in the pane's order.
const ADJUST: [AdjustRow; 14] = [
    (|w| &w.temperature, |a| &mut a.temperature, -100.0, 100.0),
    (|w| &w.tint, |a| &mut a.tint, -100.0, 100.0),
    (|w| &w.exposure, |a| &mut a.exposure, -4.0, 4.0),
    (|w| &w.contrast, |a| &mut a.contrast, -100.0, 100.0),
    (|w| &w.highlights, |a| &mut a.highlights, -100.0, 100.0),
    (|w| &w.shadows, |a| &mut a.shadows, -100.0, 100.0),
    (|w| &w.whites, |a| &mut a.whites, -100.0, 100.0),
    (|w| &w.blacks, |a| &mut a.blacks, -100.0, 100.0),
    (|w| &w.texture, |a| &mut a.texture, -100.0, 100.0),
    (|w| &w.clarity, |a| &mut a.clarity, -100.0, 100.0),
    (|w| &w.dehaze, |a| &mut a.dehaze, -100.0, 100.0),
    (|w| &w.saturation, |a| &mut a.saturation, -100.0, 100.0),
    (|w| &w.mask_sharpness, |a| &mut a.sharpness, 0.0, 100.0),
    (|w| &w.mask_noise, |a| &mut a.noise, 0.0, 100.0),
];

/// The Masks pane.
pub(super) fn pane(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords, selected: Option<usize>, brush: BrushSettings) {
    Text::new(words.pane_masks.clone()).role(TypeRole::Heading).show(ui);
    let count = rows.base.masks.len();
    // New masks, one button a kind.
    Text::new(words.mask_new.clone()).role(TypeRole::Label).show(ui);
    for pair in NewMask::ALL.chunks(2) {
        Row::new().show(ui, |ui, _| {
            for kind in pair {
                let button = Button::new(kind_word(words, *kind).clone()).id_salt(("new-mask", kind.name())).enabled(count < MAX_MASKS).show(ui);
                if clicked(&button) {
                    rows.ask_mask(MaskPick::New(*kind));
                }
            }
        });
    }
    if count == 0 {
        Text::new(words.mask_none.clone()).role(TypeRole::Caption).show(ui);
        return;
    }
    let at = selected.filter(|at| *at < count).unwrap_or(0);
    let entries: Vec<Entry<usize>> = rows.base.masks.iter().enumerate().map(|(k, m)| Entry::new(k, mask_label(words, m, k))).collect();
    let events = Select::new(words.masks_list.clone(), Bind::given(at), &entries).id_salt("masks-list").show(ui).events;
    if let Some(&picked) = events.value() {
        rows.ask_mask(MaskPick::Select(picked));
    }
    Row::new().show(ui, |ui, _| {
        if clicked(&Button::new(words.mask_delete.clone()).id_salt("mask-delete").show(ui)) {
            rows.ask_mask(MaskPick::Delete(at));
        }
    });
    let Some(mask) = rows.base.masks.get(at).cloned() else { return };
    let visible = mask.visible;
    rows.check(ui, &words.mask_visible, visible, true, move |s, on| {
        if let Some(m) = s.masks.get_mut(at) {
            m.visible = on;
        }
    });
    rows.check(ui, &words.mask_invert, mask.invert, true, move |s, on| {
        if let Some(m) = s.masks.get_mut(at) {
            m.invert = on;
        }
    });
    rows.slider(ui, &words.mask_amount, mask.amount, 100.0, 0.0..=100.0, 1.0, None, move |s, v| {
        if let Some(m) = s.masks.get_mut(at) {
            m.amount = v;
        }
    });
    shape_rows(ui, rows, words, &mask, at, brush);
    Text::new(words.mask_change.clone()).role(TypeRole::Label).show(ui);
    for (word, field, lo, hi) in ADJUST {
        let mut adjust = mask.adjust;
        let value = *field(&mut adjust);
        rows.slider(ui, word(words), value, 0.0, f64::from(lo)..=f64::from(hi), if hi <= 4.0 { 0.05 } else { 1.0 }, None, move |s, v| {
            if let Some(m) = s.masks.get_mut(at) {
                *field(&mut m.adjust) = v;
            }
        });
    }
}

/// A mask's name in the list: its own, else its kind and number.
fn mask_label(words: &RawDevelopWords, mask: &LocalMask, k: usize) -> Label {
    if !mask.name.trim().is_empty() {
        return Label::from(mask.name.clone());
    }
    let kind = NewMask::from_name(mask.shape.kind()).map_or_else(|| words.mask_brush.clone(), |kind| kind_word(words, kind).clone());
    Label::from(words.mask_numbered.fill(&[("kind", kind.as_str()), ("n", (k + 1).to_string().as_str())]))
}

/// The rows of the picked mask's selection: the tool that draws it, the brush, the ranges.
fn shape_rows(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords, mask: &LocalMask, at: usize, brush: BrushSettings) {
    match &mask.shape {
        MaskShape::Subject | MaskShape::Sky => {
            Text::new(words.mask_found_by_app.clone()).role(TypeRole::Caption).show(ui);
        }
        MaskShape::Linear { .. } | MaskShape::Radial { .. } => {
            if clicked(&Button::new(words.mask_draw.clone()).id_salt("mask-draw").show(ui)) {
                rows.ask_mask(MaskPick::Draw);
            }
            if let MaskShape::Radial { feather, .. } = mask.shape {
                rows.slider(ui, &words.mask_feather, feather, 50.0, 0.0..=100.0, 1.0, None, move |s, v| {
                    if let Some(LocalMask { shape: MaskShape::Radial { feather, .. }, .. }) = s.masks.get_mut(at) {
                        *feather = v;
                    }
                });
            }
        }
        MaskShape::Brush { dabs } => {
            if clicked(&Button::new(words.mask_paint.clone()).id_salt("mask-paint").show(ui)) {
                rows.ask_mask(MaskPick::Draw);
            }
            brush_rows(ui, rows, words, brush);
            if dabs.len() >= MAX_BRUSH_DABS {
                Text::new(words.mask_brush_full.clone()).role(TypeRole::Caption).show(ui);
            }
        }
        MaskShape::Luminance { low, high, feather } => {
            let fields: [(&Label, f32, f32, u8); 3] =
                [(&words.mask_low, *low, 0.6, 0), (&words.mask_high, *high, 1.0, 1), (&words.mask_range_feather, *feather, 0.15, 2)];
            for (label, value, default, which) in fields {
                rows.slider(ui, label, value * 100.0, default * 100.0, 0.0..=100.0, 1.0, None, move |s, v| {
                    if let Some(LocalMask { shape: MaskShape::Luminance { low, high, feather }, .. }) = s.masks.get_mut(at) {
                        let target = match which {
                            0 => low,
                            1 => high,
                            _ => feather,
                        };
                        *target = v / 100.0;
                    }
                });
            }
        }
        MaskShape::Color { samples, range } => {
            if clicked(&Button::new(words.mask_pick_color.clone()).id_salt("mask-pick-color").show(ui)) {
                rows.ask_mask(MaskPick::Draw);
            }
            let n = samples.len().to_string();
            Text::new(Label::from(words.mask_colors.fill(&[("n", n.as_str())]))).role(TypeRole::Caption).show(ui);
            rows.slider(ui, &words.mask_color_range, *range, 30.0, 0.0..=100.0, 1.0, None, move |s, v| {
                if let Some(LocalMask { shape: MaskShape::Color { range, .. }, .. }) = s.masks.get_mut(at) {
                    *range = v;
                }
            });
        }
    }
}

/// The brush's size, soft edge, flow and Erase.
fn brush_rows(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords, brush: BrushSettings) {
    let mut next = brush;
    let fields: [(&Label, f32, f32, f32, u8); 3] = [
        (&words.brush_size, brush.size, 1.0, 100.0, 0),
        (&words.brush_feather, brush.feather, 0.0, 100.0, 1),
        (&words.brush_flow, brush.flow, 1.0, 100.0, 2),
    ];
    for (label, value, lo, hi, which) in fields {
        let shown = SliderField::new(label.clone(), Bind::given(f64::from(value)), f64::from(lo)..=f64::from(hi)).show(ui).edit;
        if let Some(&v) = shown.events.value() {
            match which {
                0 => next.size = v as f32,
                1 => next.feather = v as f32,
                _ => next.flow = v as f32,
            }
        }
    }
    let erase = craft_ui::choice::Checkbox::new(Bind::given(brush.erase)).label(words.brush_erase.clone()).show(ui).events;
    if let Some(&on) = erase.value() {
        next.erase = on;
    }
    if next != brush {
        rows.set_brush(next);
    }
}

/// What a drag of a mask tool reported, for the workspace.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum MaskEvent {
    /// The mask's shape as the drag leaves it, shown while the drag runs.
    Live(MaskShape),
    /// The drag ended: the shape is kept, as one step.
    Done(MaskShape),
    /// A click picked the colour at this document point, for a colour range.
    Sample([f64; 2]),
    /// The drag was cancelled.
    Cancel,
}

/// A mask tool's drag between passes.
#[derive(Clone, Debug, Default)]
pub(super) struct MaskDrag {
    /// The press, in fractions of the picture, and the shape at the press.
    held: Option<([f64; 2], MaskShape)>,
    /// The shape the drag has made so far.
    live: Option<MaskShape>,
    events: Vec<MaskEvent>,
}

impl MaskDrag {
    /// This pass's tool over `shape` (the picked mask's), on a `size` picture, painting with `brush` (`alt` erases).
    pub(super) fn pass(&mut self, shape: Option<MaskShape>, size: [u32; 2], brush: BrushSettings) -> MaskPass<'_> {
        MaskPass { drag: self, shape, size: [f64::from(size[0].max(1)), f64::from(size[1].max(1))], brush }
    }

    /// The shape to show: the drag's while one runs.
    pub(super) fn live(&self) -> Option<&MaskShape> {
        self.live.as_ref()
    }

    /// The events since the last take.
    pub(super) fn take_events(&mut self) -> Vec<MaskEvent> {
        std::mem::take(&mut self.events)
    }
}

/// A mask tool for one pass.
pub(super) struct MaskPass<'a> {
    drag: &'a mut MaskDrag,
    shape: Option<MaskShape>,
    size: [f64; 2],
    brush: BrushSettings,
}

impl MaskPass<'_> {
    /// Where the screen point `pos` lies, as fractions of the picture.
    fn at(&self, cx: &ToolContext<'_>, pos: Pos2) -> Option<[f64; 2]> {
        let Point { x, y } = cx.space()?.view.to_doc(pos);
        Some([x / self.size[0], y / self.size[1]])
    }

    /// A dab of the brush at `at` (fractions); `erase` from Alt or the brush's own Erase.
    fn dab(&self, at: [f64; 2], erase: bool) -> BrushDab {
        let b = self.brush;
        BrushDab::new([at[0] as f32, at[1] as f32], b.size.clamp(1.0, 100.0) / 100.0 * 0.25, b.feather, b.flow, erase || b.erase)
    }

    /// The shape a drag from `from` to `to` (fractions) makes of `start`.
    fn dragged(&self, start: &MaskShape, from: [f64; 2], to: [f64; 2], erase: bool) -> MaskShape {
        let f = |p: [f64; 2]| [p[0] as f32, p[1] as f32];
        match start {
            MaskShape::Linear { .. } => MaskShape::Linear { start: f(from), end: f(to) },
            MaskShape::Radial { angle, feather, .. } => {
                let radius = [((to[0] - from[0]).abs() as f32).max(0.005), ((to[1] - from[1]).abs() as f32).max(0.005)];
                MaskShape::Radial { center: f(from), radius, angle: *angle, feather: *feather }
            }
            MaskShape::Brush { dabs } => {
                let mut dabs = dabs.clone();
                // Dabs along the way from the last one, a third of the radius apart.
                let last = dabs.last().map_or(from, |d| [f64::from(d.at[0]), f64::from(d.at[1])]);
                let dab = self.dab(to, erase);
                let spacing = f64::from(dab.radius) / 3.0 * self.size[0].max(self.size[1]);
                let gap = ((to[0] - last[0]) * self.size[0]).hypot((to[1] - last[1]) * self.size[1]);
                let steps = ((gap / spacing.max(0.5)).ceil() as usize).clamp(1, 64);
                for k in 1..=steps {
                    if dabs.len() >= MAX_BRUSH_DABS {
                        break;
                    }
                    let t = k as f64 / steps as f64;
                    dabs.push(self.dab([last[0] + (to[0] - last[0]) * t, last[1] + (to[1] - last[1]) * t], erase));
                }
                MaskShape::Brush { dabs }
            }
            other => other.clone(),
        }
    }
}

impl CanvasTool for MaskPass<'_> {
    fn press(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) -> ToolAction {
        let (Some(at), Some(shape)) = (self.at(cx, pointer.pos), self.shape.clone()) else { return ToolAction::Ignored };
        if let MaskShape::Color { .. } = shape {
            self.drag.events.push(MaskEvent::Sample([at[0] * self.size[0], at[1] * self.size[1]]));
            return ToolAction::Claimed;
        }
        let shape = if let MaskShape::Brush { mut dabs } = shape {
            if dabs.len() < MAX_BRUSH_DABS {
                dabs.push(self.dab(at, pointer.mods.alt));
            }
            MaskShape::Brush { dabs }
        } else {
            shape
        };
        self.drag.live = Some(shape.clone());
        self.drag.held = Some((at, shape));
        ToolAction::Claimed
    }

    fn drag(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) {
        let Some((from, start)) = self.drag.held.clone() else { return };
        let Some(to) = self.at(cx, pointer.pos) else { return };
        // A brush builds on what it has painted so far; a gradient is drawn anew from the press.
        let base = match (&start, &self.drag.live) {
            (MaskShape::Brush { .. }, Some(live)) => live.clone(),
            _ => start,
        };
        let next = self.dragged(&base, from, to, pointer.mods.alt);
        self.drag.events.push(MaskEvent::Live(next.clone()));
        self.drag.live = Some(next);
        cx.request_repaint();
    }

    fn release(&mut self, _: &ToolPointer, _: &mut ToolContext<'_>) {
        if self.drag.held.take().is_some()
            && let Some(shape) = self.drag.live.take()
        {
            self.drag.events.push(MaskEvent::Done(shape));
        }
    }

    fn cancel(&mut self, _: CancelReason, _: &mut ToolContext<'_>) {
        if self.drag.held.take().is_some() {
            self.drag.live = None;
            self.drag.events.push(MaskEvent::Cancel);
        }
    }

    fn paint(&self, _: &craft_ui::primitives::Draw<'_>, _: &ToolContext<'_>) {}

    fn cursor(&self, _: &ToolContext<'_>) -> Cursor {
        Cursor::System(CursorIcon::Crosshair)
    }

    fn autoscrolls(&self) -> bool {
        false
    }

    fn command_form(&self) -> ToolPath {
        ToolPath::Command("the masks' fields (each mask's shape)")
    }
}

/// Paints the picked mask's handles over the picture: a gradient's lines, a radial's ellipse, through `to_screen`
/// (fractions of the picture to screen points). A dark line under a light one, so they read on any picture.
pub(super) fn paint(ui: &Ui, shape: &MaskShape, to_screen: impl Fn([f64; 2]) -> Pos2) {
    let painter = ui.painter();
    let (dark, light) = (ui.visuals().extreme_bg_color, ui.visuals().strong_text_color());
    let f = |p: [f32; 2]| to_screen([f64::from(p[0]), f64::from(p[1])]);
    let mut lines: Vec<[Pos2; 2]> = Vec::new();
    match shape {
        MaskShape::Linear { start, end } => {
            // Lines across the picture at the start and the end, square to the gradient, and the gradient between.
            let (a, b) = (f(*start), f(*end));
            let along = b - a;
            let across = egui::vec2(-along.y, along.x).normalized() * 4000.0;
            lines.push([a - across, a + across]);
            lines.push([b - across, b + across]);
            lines.push([a, b]);
        }
        MaskShape::Radial { center, radius, angle, .. } => {
            let (sin, cos) = angle.to_radians().sin_cos();
            let point = |t: f32| {
                let (x, y) = (radius[0] * t.cos(), radius[1] * t.sin());
                [center[0] + x * cos - y * sin, center[1] + x * sin + y * cos]
            };
            let n = 64;
            for k in 0..n {
                let (t0, t1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
                lines.push([f(point(t0)), f(point(t1))]);
            }
        }
        _ => {}
    }
    for (width, color) in [(3.0, dark), (1.0, light)] {
        for line in &lines {
            painter.line_segment(*line, egui::Stroke::new(width, color));
        }
    }
}

/// The settings with the picked mask's shape replaced by `shape`.
pub(super) fn with_shape(settings: &RawDevelopSettings, at: usize, shape: MaskShape) -> RawDevelopSettings {
    let mut next = settings.clone();
    if let Some(mask) = next.masks.get_mut(at) {
        mask.shape = shape;
    }
    next
}
