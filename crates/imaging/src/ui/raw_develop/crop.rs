//! The Crop tool of RAW Develop: a drag on the picture draws a new crop, a drag of an edge or a corner moves it, and a
//! drag inside the crop moves the whole crop. The crop is in the straightened frame, so the outline it shows over the
//! picture is turned by Straighten; a crop is always held to the picture ([`crop_inside`]). The workspace paints the
//! outline ([`paint`]) and applies the crop the release leaves as one step.

use craft_behavior::kurbo::Point;
use craft_behavior::{CancelReason, Cursor, CursorIcon};
use craft_ui::canvas::{CanvasTool, ToolAction, ToolContext, ToolPath, ToolPointer};
use egui::{Pos2, Ui};

use crate::raw::{FULL_CROP, LEAST_CROP, crop_corners, crop_inside, straightened};

/// What a drag of the crop moves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// Draws a new crop from the press.
    New,
    /// Moves the whole crop.
    Move,
    /// Moves these edges: left, top, right, bottom.
    Edges([bool; 4]),
}

/// The drag the Crop tool runs, between passes.
#[derive(Clone, Debug, Default)]
pub(super) struct CropDrag {
    /// The grip, the press in the straightened frame (fractions) and the crop at the press.
    held: Option<(Grip, [f64; 2], [f32; 4])>,
    /// The crop as the drag leaves it, shown while the drag runs.
    live: Option<[f32; 4]>,
    /// The crop a release left, for the workspace to apply.
    done: Option<[f32; 4]>,
}

impl CropDrag {
    /// The crop to show: the drag's while one runs.
    pub(super) fn live(&self) -> Option<[f32; 4]> {
        self.live
    }

    /// The crop the last release left, once.
    pub(super) fn take_done(&mut self) -> Option<[f32; 4]> {
        self.done.take()
    }

    /// This pass's tool over the settings' `crop`, straightened `straighten` degrees, on a `size` picture.
    pub(super) fn pass(&mut self, crop: [f32; 4], straighten: f32, size: [u32; 2]) -> CropPass<'_> {
        CropPass { drag: self, crop, straighten, size: [f64::from(size[0].max(1)), f64::from(size[1].max(1))] }
    }
}

/// The Crop tool for one pass.
pub(super) struct CropPass<'a> {
    drag: &'a mut CropDrag,
    crop: [f32; 4],
    straighten: f32,
    size: [f64; 2],
}

impl CropPass<'_> {
    /// Where the screen point `pos` lies in the straightened frame, as fractions of its width and height.
    fn frame_at(&self, cx: &ToolContext<'_>, pos: Pos2) -> Option<[f64; 2]> {
        let Point { x, y } = cx.space()?.view.to_doc(pos);
        let [sx, sy] = straightened([x, y], self.straighten, self.size);
        Some([sx / self.size[0], sy / self.size[1]])
    }

    /// The grip a press at `at` (straightened fractions) takes: an edge or corner within the pointer's reach, else
    /// the inside, else a new crop.
    fn grip(&self, cx: &ToolContext<'_>, at: [f64; 2]) -> Grip {
        let reach = cx.space().map_or(8.0, |space| space.view.doc_len(cx.reach()));
        let [l, t, r, b] = self.crop.map(f64::from);
        let (rx, ry) = (reach / self.size[0], reach / self.size[1]);
        let within_y = at[1] >= t - ry && at[1] <= b + ry;
        let within_x = at[0] >= l - rx && at[0] <= r + rx;
        let edges = [
            within_y && (at[0] - l).abs() <= rx,
            within_x && (at[1] - t).abs() <= ry,
            within_y && (at[0] - r).abs() <= rx,
            within_x && (at[1] - b).abs() <= ry,
        ];
        if edges.iter().any(|e| *e) {
            Grip::Edges(edges)
        } else if at[0] > l && at[0] < r && at[1] > t && at[1] < b && self.crop != FULL_CROP {
            Grip::Move
        } else {
            Grip::New
        }
    }

    /// The crop a drag from `from` to `to` (straightened fractions) with `grip` makes of `start`.
    fn dragged(&self, grip: Grip, from: [f64; 2], to: [f64; 2], start: [f32; 4]) -> [f32; 4] {
        let to = to.map(|v| v.clamp(0.0, 1.0) as f32);
        let crop = match grip {
            Grip::New => {
                let from = from.map(|v| v.clamp(0.0, 1.0) as f32);
                [from[0].min(to[0]), from[1].min(to[1]), from[0].max(to[0]), from[1].max(to[1])]
            }
            Grip::Move => {
                let [l, t, r, b] = start;
                let (dx, dy) = ((to[0] - from[0] as f32).clamp(-l, 1.0 - r), (to[1] - from[1] as f32).clamp(-t, 1.0 - b));
                [l + dx, t + dy, r + dx, b + dy]
            }
            Grip::Edges([left, top, right, bottom]) => {
                let [mut l, mut t, mut r, mut b] = start;
                if left {
                    l = to[0].min(r - LEAST_CROP);
                }
                if right {
                    r = to[0].max(l + LEAST_CROP);
                }
                if top {
                    t = to[1].min(b - LEAST_CROP);
                }
                if bottom {
                    b = to[1].max(t + LEAST_CROP);
                }
                [l, t, r, b]
            }
        };
        crop_inside(crop, self.straighten, self.size)
    }
}

impl CanvasTool for CropPass<'_> {
    fn press(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) -> ToolAction {
        let Some(at) = self.frame_at(cx, pointer.pos) else { return ToolAction::Ignored };
        let grip = self.grip(cx, at);
        self.drag.held = Some((grip, at, self.crop));
        self.drag.live = None;
        ToolAction::Claimed
    }

    fn drag(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) {
        let Some((grip, from, start)) = self.drag.held else { return };
        if let Some(to) = self.frame_at(cx, pointer.pos) {
            // A new crop starts only once the drag is wider than the pointer's reach.
            let reach = cx.space().map_or(0.0, |space| space.view.doc_len(cx.slop.max(1.0)));
            let far = (to[0] - from[0]).abs() * self.size[0] > reach || (to[1] - from[1]).abs() * self.size[1] > reach;
            if grip != Grip::New || far {
                self.drag.live = Some(self.dragged(grip, from, to, start));
                cx.request_repaint();
            }
        }
    }

    fn release(&mut self, _: &ToolPointer, _: &mut ToolContext<'_>) {
        self.drag.held = None;
        if let Some(live) = self.drag.live.take()
            && live != self.crop
        {
            self.drag.done = Some(live);
        }
    }

    fn cancel(&mut self, _: CancelReason, _: &mut ToolContext<'_>) {
        self.drag.held = None;
        self.drag.live = None;
    }

    fn paint(&self, _: &craft_ui::primitives::Draw<'_>, _: &ToolContext<'_>) {}

    fn cursor(&self, cx: &ToolContext<'_>) -> Cursor {
        let grip = cx.pointer.as_ref().and_then(|pointer| self.frame_at(cx, pointer.pos)).map(|at| self.grip(cx, at));
        let held = self.drag.held.map(|(grip, ..)| grip);
        Cursor::System(match held.or(grip) {
            Some(Grip::Move) => CursorIcon::Move,
            Some(Grip::Edges([l, t, r, b])) if (l || r) && (t || b) => {
                if (l && t) || (r && b) {
                    CursorIcon::ResizeNwSe
                } else {
                    CursorIcon::ResizeNeSw
                }
            }
            Some(Grip::Edges([l, _, r, _])) if l || r => CursorIcon::ResizeHorizontal,
            Some(Grip::Edges(_)) => CursorIcon::ResizeVertical,
            _ => CursorIcon::Crosshair,
        })
    }

    fn autoscrolls(&self) -> bool {
        false
    }

    fn command_form(&self) -> ToolPath {
        ToolPath::Command("the Crop section's fields (the crop, Straighten and the turns)")
    }
}

/// Paints the outline of `crop` (straightened `straighten` degrees, on a `size` picture) over the picture on screen,
/// through `to_screen`: a dark line under a light one so it reads on any picture, and, while `guides`, the thirds.
pub(super) fn paint(ui: &Ui, crop: [f32; 4], straighten: f32, size: [u32; 2], guides: bool, to_screen: impl Fn([f64; 2]) -> Pos2) {
    let size = [f64::from(size[0].max(1)), f64::from(size[1].max(1))];
    let corners = crop_corners(crop, straighten, size).map(&to_screen);
    let painter = ui.painter();
    let (dark, light) = (ui.visuals().extreme_bg_color, ui.visuals().strong_text_color());
    let mut lines: Vec<[Pos2; 2]> = (0..4).map(|k| [corners[k], corners[(k + 1) % 4]]).collect();
    if guides {
        let [l, t, r, b] = crop.map(f64::from);
        for k in 1..3 {
            let f = f64::from(k) / 3.0;
            let (x, y) = (l + (r - l) * f, t + (b - t) * f);
            let ends = [[x, t, x, b], [l, y, r, y]];
            for [x0, y0, x1, y1] in ends {
                let at = |x: f64, y: f64| to_screen(crate::raw::unstraightened([x * size[0], y * size[1]], straighten, size));
                lines.push([at(x0, y0), at(x1, y1)]);
            }
        }
    }
    for (width, color) in [(3.0, dark), (1.0, light)] {
        for line in &lines {
            painter.line_segment(*line, egui::Stroke::new(width, color));
        }
    }
}
