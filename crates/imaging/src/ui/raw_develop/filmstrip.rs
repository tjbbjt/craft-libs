//! The filmstrip of the raws being opened.

use std::borrow::Cow;
use std::sync::Arc;

use craft_behavior::{DisplayOrder, EditEvent, IconId, ItemSource, Mixed, Selection};
use craft_ui::contract::Pattern;
use craft_ui::contract::{ActivateOn, Bind, CollectionEvent, Props as _, SelectMode, ShowCollection as _, ShowContainer as _, Sizing};
use craft_ui::layout_components::Stack;
use craft_ui::list::{ThumbAspect, ThumbSize};
use craft_ui::runtime::env::Env;
use craft_ui::tile_grid::{Tile, TileGrid, TileMark};
use egui::{Rect, Response, Ui, load::SizedTexture, pos2};

use super::words::RawDevelopWords;

/// One filmstrip tile.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RawFilmItem {
    /// The raw's name.
    pub name: String,
    /// The raw has edits.
    pub edited: bool,
    /// The tile's picture.
    pub picture: Option<SizedTexture>,
}

impl RawFilmItem {
    /// A tile for the raw `name`, unedited and without a picture yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), edited: false, picture: None }
    }
}

/// The tiles in order, as the grid's item source: the key of a tile is its index.
struct Order<'a>(&'a [RawFilmItem]);

impl DisplayOrder<usize> for Order<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|item| Cow::Borrowed(item.name.as_str()))
    }
}

impl ItemSource<usize> for Order<'_> {}

/// The raws' tiles, shown for more than one raw: the edited dot and the current frame. A one-column grid at the start
/// edge, or with [`Self::horizontal`] one row of tiles across the space it is given (under the preview), scrolling
/// sideways. A click on a tile writes its index to `current`.
#[must_use = "show the filmstrip with `show`"]
#[derive(Pattern)]
pub struct RawFilmstrip<'a> {
    items: &'a [RawFilmItem],
    current: Bind<'a, usize>,
    horizontal: bool,
}

impl<'a> RawFilmstrip<'a> {
    /// The filmstrip over `items` with `current` picked.
    pub fn new(items: &'a [RawFilmItem], current: Bind<'a, usize>) -> Self {
        Self { items, current, horizontal: false }
    }

    /// One row of tiles, as tall as the space given, instead of a column.
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    /// Draws the tiles.
    pub fn show(self, ui: &mut Ui) -> Response {
        if self.horizontal {
            return self.show_row(ui);
        }
        let Self { items, mut current, .. } = self;
        let words = Env::of(ui).words::<RawDevelopWords>();
        let shown = Stack::new().label(words.filmstrip.clone()).show(ui, |ui, cx| {
            let mut bind = current.reborrow();
            let at = bind.read(cx).and_then(|held| held.same().copied()).unwrap_or(0);
            let mut selection = Selection::single(at);
            let mut picked = None;
            let grid = TileGrid::<usize>::new(words.filmstrip.clone())
                .thumb_size(ThumbSize::Large)
                .card_columns(1)
                .sizing(Sizing::Content)
                .select(SelectMode::Single)
                .activate(ActivateOn::Click)
                .natural_height(true)
                .selection(Bind::bound(&mut selection))
                .show_items(ui, &Order(items), &mut |key, _| {
                    let item = &items[*key];
                    let mut tile = Tile::new(item.name.clone());
                    if let Some(picture) = item.picture {
                        let wide = picture.size.x.round().clamp(1.0, f32::from(u16::MAX)) as u16;
                        let high = picture.size.y.round().clamp(1.0, f32::from(u16::MAX)) as u16;
                        tile = tile.thumb(ThumbAspect::new(wide, high), move |cx, rect| {
                            cx.picture(picture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), 0.0);
                        });
                    }
                    if item.edited {
                        tile = tile.mark(TileMark::new(IconId::new("circle_filled"), words.edited.clone()));
                    }
                    tile
                });
            for event in grid.response.events {
                if let CollectionEvent::Activate(key) = event {
                    picked = Some(key);
                }
            }
            if let Some(index) = picked.filter(|index| *index != at && *index < items.len()) {
                let name: Arc<str> = Arc::from(words.filmstrip.as_str());
                let _ = bind.write(cx, &EditEvent::set(Mixed::Same(at), index, name, None));
            }
        });
        shown.output
    }

    /// The tiles in one row, each as tall as the row: the picture at its own aspect, the name under it, the edited
    /// dot on it and the current one framed. Each tile is a selectable control named by its raw.
    fn show_row(self, ui: &mut Ui) -> Response {
        let Self { items, mut current, .. } = self;
        let words = Env::of(ui).words::<RawDevelopWords>();
        let shown = Stack::new().label(words.filmstrip.clone()).show(ui, |ui, cx| {
            let mut bind = current.reborrow();
            let at = bind.read(cx).and_then(|held| held.same().copied()).unwrap_or(0);
            let mut picked = None;
            let pad = ui.spacing().item_spacing.x;
            let name_height = ui.text_style_height(&egui::TextStyle::Small);
            let height = ui.available_height().max(name_height * 4.0);
            let thumb_height = (height - name_height - 3.0 * pad).max(name_height);
            egui::ScrollArea::horizontal().id_salt("raw-filmstrip-row").auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, item) in items.iter().enumerate() {
                        let aspect = item.picture.map_or(1.5, |p| p.size.x / p.size.y.max(1.0)).clamp(0.5, 3.0);
                        let size = egui::vec2(thumb_height * aspect + 2.0 * pad, height - pad);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        let selected = index == at;
                        let name = if item.edited { format!("{}, {}", item.name, words.edited.as_str()) } else { item.name.clone() };
                        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &name));
                        if ui.is_rect_visible(rect) {
                            let visuals = ui.style().interact_selectable(&response, selected);
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
                            if selected || response.has_focus() {
                                painter.rect_stroke(rect.shrink(1.0), visuals.corner_radius, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                            }
                            let thumb = Rect::from_min_size(rect.min + egui::vec2(pad, pad), egui::vec2(rect.width() - 2.0 * pad, thumb_height));
                            if let Some(picture) = item.picture {
                                painter.image(picture.id, thumb, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                            }
                            painter.text(
                                pos2(rect.left() + pad, thumb.bottom() + pad),
                                egui::Align2::LEFT_TOP,
                                &item.name,
                                egui::TextStyle::Small.resolve(ui.style()),
                                visuals.text_color(),
                            );
                            if item.edited {
                                let dot = name_height / 4.0;
                                painter.circle_filled(
                                    pos2(thumb.right() - 2.0 * dot, thumb.top() + 2.0 * dot),
                                    dot,
                                    ui.visuals().selection.stroke.color,
                                );
                            }
                        }
                        if response.clicked() {
                            picked = Some(index);
                        }
                    }
                });
            });
            if let Some(index) = picked.filter(|index| *index != at && *index < items.len()) {
                let name: Arc<str> = Arc::from(words.filmstrip.as_str());
                let _ = bind.write(cx, &EditEvent::set(Mixed::Same(at), index, name, None));
            }
        });
        shown.output
    }
}
