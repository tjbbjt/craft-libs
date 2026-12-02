//! Drag on the picture: a press picks the colour under the pointer, and dragging up or down changes the Color Mixer's
//! hue, saturation or luminance of the bands that colour belongs to (or, in black and white, their mix), as much as it
//! belongs to each. Up raises, down lowers; half a step per point of drag. The workspace turns the drag's events into
//! settings: shown live while the drag runs, one history step when it ends.

use craft_behavior::kurbo::Point;
use craft_behavior::{CancelReason, Cursor, CursorIcon};
use craft_ui::canvas::{CanvasTool, ToolAction, ToolContext, ToolPath, ToolPointer};

use crate::raw::RawDevelopSettings;

/// What a drag on the picture changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TargetMode {
    /// The bands' hue.
    Hue,
    /// The bands' saturation.
    Saturation,
    /// The bands' luminance.
    Luminance,
    /// The bands' black and white mix.
    Gray,
}

/// The middle hue of each Color Mixer band, in degrees: red, orange, yellow, green, aqua, blue, purple, magenta.
pub(super) const BAND_HUES: [f32; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0];

/// Values per point of drag.
const PER_POINT: f32 = 0.5;

/// What the drag reported this pass, for the workspace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TargetEvent {
    /// A press at this document point: the colour there picks the bands.
    Press([f64; 2]),
    /// The drag now stands this far from the press: positive up, in values.
    Moved(f32),
    /// The drag ended: the change is kept.
    Release,
    /// The drag was cancelled: the change is dropped.
    Cancel,
}

/// The drag between passes.
#[derive(Clone, Debug, Default)]
pub(super) struct TargetDrag {
    /// The press on screen, while the drag runs.
    pressed: Option<egui::Pos2>,
    events: Vec<TargetEvent>,
}

impl TargetDrag {
    /// This pass's tool.
    pub(super) fn pass(&mut self) -> TargetPass<'_> {
        TargetPass { drag: self }
    }

    /// The events since the last take.
    pub(super) fn take_events(&mut self) -> Vec<TargetEvent> {
        std::mem::take(&mut self.events)
    }
}

/// The tool for one pass.
pub(super) struct TargetPass<'a> {
    drag: &'a mut TargetDrag,
}

impl CanvasTool for TargetPass<'_> {
    fn press(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) -> ToolAction {
        let Some(space) = cx.space() else { return ToolAction::Ignored };
        let Point { x, y } = space.view.to_doc(pointer.pos);
        self.drag.pressed = Some(pointer.pos);
        self.drag.events.push(TargetEvent::Press([x, y]));
        ToolAction::Claimed
    }

    fn drag(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) {
        let Some(from) = self.drag.pressed else { return };
        self.drag.events.push(TargetEvent::Moved((from.y - pointer.pos.y) * PER_POINT));
        cx.request_repaint();
    }

    fn release(&mut self, _: &ToolPointer, _: &mut ToolContext<'_>) {
        if self.drag.pressed.take().is_some() {
            self.drag.events.push(TargetEvent::Release);
        }
    }

    fn cancel(&mut self, _: CancelReason, _: &mut ToolContext<'_>) {
        if self.drag.pressed.take().is_some() {
            self.drag.events.push(TargetEvent::Cancel);
        }
    }

    fn paint(&self, _: &craft_ui::primitives::Draw<'_>, _: &ToolContext<'_>) {}

    fn cursor(&self, _: &ToolContext<'_>) -> Cursor {
        Cursor::System(if self.drag.pressed.is_some() { CursorIcon::ResizeVertical } else { CursorIcon::Crosshair })
    }

    fn autoscrolls(&self) -> bool {
        false
    }

    fn command_form(&self) -> ToolPath {
        ToolPath::Command("the Color Mixer's and black and white's band sliders")
    }
}

/// How much a display colour `rgb` belongs to each band: none for a grey, else shared between the two bands whose
/// middles its hue lies between (the nearer taking more), as much as it is saturated.
pub(super) fn band_shares(rgb: [f32; 3]) -> [f32; 8] {
    let [r, g, b] = rgb.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let mut out = [0.0f32; 8];
    if max <= 0.0 || d / max < 0.05 {
        return out;
    }
    let saturation = d / max;
    let h = if max == r {
        60.0 * ((g - b) / d)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    }
    .rem_euclid(360.0);
    for (k, &from) in BAND_HUES.iter().enumerate() {
        let to = BAND_HUES.get(k + 1).copied().unwrap_or(360.0);
        if h >= from && h < to {
            let t = (h - from) / (to - from);
            out[k] = (1.0 - t) * saturation.sqrt();
            out[(k + 1) % BAND_HUES.len()] = t * saturation.sqrt();
            break;
        }
    }
    out
}

/// `start` with the bands of `shares` moved `by` (values) on `mode`'s property, each held to −100 … 100.
pub(super) fn moved(start: &RawDevelopSettings, mode: TargetMode, shares: &[f32; 8], by: f32) -> RawDevelopSettings {
    let mut next = start.clone();
    let bands: &mut [f32; 8] = match mode {
        TargetMode::Hue => &mut next.hsl_hue,
        TargetMode::Saturation => &mut next.hsl_sat,
        TargetMode::Luminance => &mut next.hsl_lum,
        TargetMode::Gray => &mut next.gray_mix,
    };
    for (band, share) in bands.iter_mut().zip(shares) {
        *band = (*band + share * by).clamp(-100.0, 100.0).round();
    }
    next
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use craft_ui::testing::trial;

    /// An orange-red pulls the red and orange bands, the redder more; a grey pulls none; a drag up raises them.
    #[trial]
    fn a_colour_moves_the_bands_it_belongs_to() {
        let shares = band_shares([0.9, 0.25, 0.1]);
        assert!(shares[0] > shares[1] && shares[1] > 0.0 && shares[3] == 0.0, "{shares:?}");
        assert_eq!(band_shares([0.5, 0.5, 0.5]), [0.0; 8]);
        let next = moved(&RawDevelopSettings::default(), TargetMode::Saturation, &shares, 40.0);
        assert!(next.hsl_sat[0] > next.hsl_sat[1] && next.hsl_sat[1] > 0.0 && next.hsl_sat[3] == 0.0, "{:?}", next.hsl_sat);
    }
}
