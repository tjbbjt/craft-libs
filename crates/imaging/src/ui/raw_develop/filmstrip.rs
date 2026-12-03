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
    /// The raw's rating: 1 to 5 stars, 0 unrated, −1 rejected.
    pub rating: i8,
    /// The raw's colour label, if it has one.
    pub color_label: Option<ColorLabel>,
}

/// A colour label: a mark the user gives raws to sort them by, beside their rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorLabel {
    /// Red.
    Red,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
}

impl ColorLabel {
    /// Every label, in the order the keys 6 to 9 and the automation list them.
    pub const ALL: [Self; 5] = [Self::Red, Self::Yellow, Self::Green, Self::Blue, Self::Purple];

    /// The label's name, as the automation surface and a sidecar's `xmp:Label` write it: "Red" … "Purple".
    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
        }
    }

    /// The label named `name` ([`Self::name`], ignoring case).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|label| label.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The colour the tile's mark is painted in.
    fn color(self) -> egui::Color32 {
        match self {
            Self::Red => egui::Color32::from_rgb(0xe0, 0x40, 0x40),
            Self::Yellow => egui::Color32::from_rgb(0xf0, 0xc8, 0x30),
            Self::Green => egui::Color32::from_rgb(0x40, 0xb0, 0x50),
            Self::Blue => egui::Color32::from_rgb(0x40, 0x80, 0xe8),
            Self::Purple => egui::Color32::from_rgb(0xa0, 0x58, 0xd8),
        }
    }

    /// The label's word, after a tile's name.
    fn word(self, words: &RawDevelopWords) -> &craft_ui::runtime::env::Label {
        match self {
            Self::Red => &words.label_red,
            Self::Yellow => &words.label_yellow,
            Self::Green => &words.label_green,
            Self::Blue => &words.label_blue,
            Self::Purple => &words.label_purple,
        }
    }
}

impl RawFilmItem {
    /// A tile for the raw `name`, unedited, unrated and without a picture yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), edited: false, picture: None, rating: 0, color_label: None }
    }

    /// The tile with the raw's colour `label`.
    pub fn color_label(mut self, label: Option<ColorLabel>) -> Self {
        self.color_label = label;
        self
    }

    /// The tile with the raw's `rating` (1 to 5 stars, 0 unrated, −1 rejected; others are clamped).
    pub fn rating(mut self, rating: i8) -> Self {
        self.rating = rating.clamp(-1, 5);
        self
    }
}

/// Which raws the filmstrip row shows, by rating. The raw shown is always in the row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RatingFilter {
    /// Every raw.
    #[default]
    All,
    /// Raws rated this many stars or more.
    AtLeast(u8),
    /// Raws without a rating.
    Unrated,
    /// Raws marked rejected.
    Rejected,
}

impl RatingFilter {
    /// Whether a raw rated `rating` is shown.
    pub fn keeps(self, rating: i8) -> bool {
        match self {
            Self::All => true,
            Self::AtLeast(n) => rating >= 1 && rating >= i8::try_from(n).unwrap_or(i8::MAX),
            Self::Unrated => rating == 0,
            Self::Rejected => rating < 0,
        }
    }

    /// The automation's name of the filter: "all", "1" … "5" (that many stars or more), "unrated", "rejected".
    pub fn key(self) -> String {
        match self {
            Self::All => "all".to_owned(),
            Self::AtLeast(n) => n.to_string(),
            Self::Unrated => "unrated".to_owned(),
            Self::Rejected => "rejected".to_owned(),
        }
    }

    /// The filter named `key` ([`Self::key`]).
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "all" => Some(Self::All),
            "unrated" => Some(Self::Unrated),
            "rejected" => Some(Self::Rejected),
            n => n.parse::<u8>().ok().filter(|n| (1..=5).contains(n)).map(Self::AtLeast),
        }
    }
}

/// The raws picked to open together, by tile index: never empty, and always holding the raw shown. A plain click
/// picks one tile, a ⌘ or Ctrl click adds a tile or takes it out, a Shift click picks the run from the anchor (the
/// last tile clicked without Shift) to the tile, and ⌘ or Ctrl with Shift adds that run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilmPicks {
    chosen: Vec<usize>,
    anchor: usize,
}

impl Default for FilmPicks {
    fn default() -> Self {
        Self::one(0)
    }
}

impl FilmPicks {
    /// Tile `at` alone.
    pub fn one(at: usize) -> Self {
        Self { chosen: vec![at], anchor: at }
    }

    /// The picked tiles, in filmstrip order.
    pub fn chosen(&self) -> &[usize] {
        &self.chosen
    }

    /// Whether tile `at` is picked.
    pub fn contains(&self, at: usize) -> bool {
        self.chosen.binary_search(&at).is_ok()
    }

    /// Picks `tiles` (those under `len`), with `current` among them; the anchor goes to `current`.
    pub fn set(&mut self, tiles: impl IntoIterator<Item = usize>, current: usize, len: usize) {
        self.chosen = tiles.into_iter().filter(|at| *at < len).collect();
        self.anchor = current;
        self.keep(current);
    }

    /// Every one of `len` tiles, `current` staying the one shown.
    pub fn all(&mut self, current: usize, len: usize) {
        self.set(0..len, current, len);
    }

    /// Puts `current` among the picks: a raw the app showed on its own is picked alone, as a plain click picks it.
    pub fn keep(&mut self, current: usize) {
        self.chosen.sort_unstable();
        self.chosen.dedup();
        if !self.contains(current) {
            *self = Self::one(current);
        }
    }

    /// A click on tile `at` with `modifiers` while `current` is shown, of `len` tiles: the tile to show next.
    pub fn click(&mut self, at: usize, modifiers: egui::Modifiers, current: usize, len: usize) -> usize {
        if at >= len {
            return current;
        }
        let add = modifiers.command || modifiers.ctrl;
        if modifiers.shift {
            let anchor = self.anchor.min(len - 1);
            let run = anchor.min(at)..=anchor.max(at);
            if add {
                self.chosen.extend(run);
                self.chosen.sort_unstable();
                self.chosen.dedup();
            } else {
                self.chosen = run.collect();
            }
            return at;
        }
        self.anchor = at;
        if !add {
            self.chosen = vec![at];
            return at;
        }
        match self.chosen.binary_search(&at) {
            // The last picked tile stays: there is always one raw to show.
            Ok(_) if self.chosen.len() == 1 => at,
            Ok(found) => {
                self.chosen.remove(found);
                if at != current {
                    return current;
                }
                // The raw shown was taken out: the nearest pick after it shows, else the one before.
                self.chosen.get(found).or_else(|| self.chosen.get(found.wrapping_sub(1))).copied().unwrap_or(current)
            }
            Err(slot) => {
                self.chosen.insert(slot, at);
                at
            }
        }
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
/// sideways. A click on a tile writes its index to `current`; in the row, with [`Self::picks`], ⌘ or Ctrl and Shift
/// clicks pick several raws ([`FilmPicks`]).
#[must_use = "show the filmstrip with `show`"]
#[derive(Pattern)]
pub struct RawFilmstrip<'a> {
    items: &'a [RawFilmItem],
    current: Bind<'a, usize>,
    horizontal: bool,
    grid: bool,
    picks: Option<&'a mut FilmPicks>,
    filter: RatingFilter,
}

impl<'a> RawFilmstrip<'a> {
    /// The filmstrip over `items` with `current` picked.
    pub fn new(items: &'a [RawFilmItem], current: Bind<'a, usize>) -> Self {
        Self { items, current, horizontal: false, grid: false, picks: None, filter: RatingFilter::All }
    }

    /// One row of tiles, as tall as the space given, instead of a column.
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    /// The tiles wrapped in rows down the space given, larger, scrolling up and down: the grid view. The picks and the
    /// filter work as in the row.
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self.horizontal |= grid;
        self
    }

    /// The raws picked to open together, which the row's ⌘, Ctrl and Shift clicks change. Without it a click picks
    /// one raw.
    pub fn picks(mut self, picks: &'a mut FilmPicks) -> Self {
        self.picks = Some(picks);
        self
    }

    /// Only the raws whose rating `filter` keeps, in the row (the raw shown stays).
    pub fn filter(mut self, filter: RatingFilter) -> Self {
        self.filter = filter;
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
    /// dot on it, the picked ones filled and the current one framed. Each tile is a selectable control named by its
    /// raw, selected while picked.
    fn show_row(self, ui: &mut Ui) -> Response {
        let Self { items, mut current, picks, filter, grid, .. } = self;
        let mut own = FilmPicks::default();
        let picks = picks.unwrap_or(&mut own);
        let words = Env::of(ui).words::<RawDevelopWords>();
        let shown = Stack::new().label(words.filmstrip.clone()).show(ui, |ui, cx| {
            let mut bind = current.reborrow();
            let at = bind.read(cx).and_then(|held| held.same().copied()).unwrap_or(0);
            picks.keep(at);
            let mut picked = None;
            let pad = ui.spacing().item_spacing.x;
            let name_height = ui.text_style_height(&egui::TextStyle::Small);
            // The row's scroll bar gets its own room under the tiles (the theme's bars float over what they scroll,
            // and here they hid the names).
            let scroll = &ui.spacing().scroll;
            let bar = scroll.bar_inner_margin + scroll.bar_width + scroll.bar_outer_margin;
            // In the grid every tile is as tall as eleven lines of names; in the row, as tall as the row.
            let height = if grid { name_height * 11.0 } else { (ui.available_height() - bar).max(name_height * 4.0) };
            let thumb_height = (height - name_height - 3.0 * pad).max(name_height);
            // The raw shown is scrolled into view when it changes (a pick, the app showing another, or
            // the first pass), so a long set's shown tile is never left off the row's end.
            // The follow stays pending until a real run sees the tile whole in the row: a pass that is measured, or
            // thrown away and run again, can't spend it. Once the tile was seen, the wheel scrolls freely.
            let seen = ui.scope_id().with("raw-filmstrip-shown");
            let measuring = ui.is_sizing_pass() || craft_ui::runtime::measure::active(ui.ctx());
            let follow = ui.data_mut(|d| {
                let (last, pending) = d.get_temp::<(usize, bool)>(seen).unwrap_or((usize::MAX, true));
                let follow = pending || last != at;
                d.insert_temp(seen, (at, follow));
                follow
            });
            let mut seen_whole = false;
            let keeps = |index: usize, item: &RawFilmItem| filter.keeps(item.rating) || index == at;
            let tile_size = |item: &RawFilmItem| {
                let aspect = item.picture.map_or(1.5, |p| p.size.x / p.size.y.max(1.0)).clamp(0.5, 3.0);
                egui::vec2(thumb_height * aspect + 2.0 * pad, height - pad)
            };
            // The row sets its own offset to follow: the tiles' widths are known before they are laid out, and a scroll
            // request made from inside the row never landed (the per-pass log showed it asked every pass, unmoved).
            let row_offset = (follow && !grid).then(|| {
                let mut x = 0.0;
                for (index, item) in items.iter().enumerate().filter(|(index, item)| keeps(*index, item)) {
                    let width = tile_size(item).x;
                    if index == at {
                        return (x + width / 2.0 - ui.available_width() / 2.0).max(0.0);
                    }
                    x += width + pad;
                }
                0.0
            });
            // The mouse wheel scrolls the row sideways, without Shift: it scrolls no other way.
            ui.style_mut().always_scroll_the_only_direction = true;
            let area = if grid {
                egui::ScrollArea::vertical().id_salt("raw-filmstrip-grid").vertical_scroll_bar_label(words.filmstrip_scroll.as_str())
            } else {
                let row = egui::ScrollArea::horizontal().id_salt("raw-filmstrip-row").horizontal_scroll_bar_label(words.filmstrip_scroll.as_str());
                match row_offset {
                    Some(offset) => row.horizontal_scroll_offset(offset),
                    None => row,
                }
            };
            area.auto_shrink([false, false]).show(ui, |ui| {
                let lay = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
                    if grid {
                        ui.horizontal_wrapped(add);
                    } else {
                        ui.horizontal(add);
                    }
                };
                lay(ui, &mut |ui: &mut Ui| {
                    for (index, item) in items.iter().enumerate().filter(|(index, item)| keeps(*index, item)) {
                        let (rect, response) = ui.allocate_exact_size(tile_size(item), egui::Sense::click());
                        let is_shown = index == at;
                        #[cfg(test)]
                        if is_shown {
                            follow_log::note(ui, format!("at {at} measuring {measuring} follow {follow} tile {rect:?} clip {:?}", ui.clip_rect()));
                        }
                        if is_shown && follow {
                            if ui.clip_rect().contains_rect(rect) {
                                seen_whole = true;
                            } else if grid {
                                // At once: asked again each pass until the tile is seen, an animated scroll would start
                                // over every pass and never arrive.
                                ui.scroll_to_rect_animation(rect, Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                            }
                        }
                        let selected = picks.contains(index);
                        let name = tile_name(item, &words);
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &name));
                        // A pick is a selection, not a toggle: assistive technology reads it as selected.
                        ui.ctx().accesskit_node_builder(response.id, |node| node.set_selected(selected));
                        if ui.is_rect_visible(rect) {
                            let visuals = ui.style().interact_selectable(&response, selected);
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
                            if is_shown || response.has_focus() {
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
                            paint_rating(&painter, thumb, item.rating, name_height, (visuals.text_color(), ui.visuals().extreme_bg_color));
                            if let Some(label) = item.color_label {
                                paint_label(&painter, thumb, label, name_height, ui.visuals().extreme_bg_color);
                            }
                        }
                        if response.clicked() {
                            let modifiers = ui.input(|input| input.modifiers);
                            picked = Some(picks.click(index, modifiers, at, items.len()));
                        }
                    }
                });
            });
            if seen_whole && !measuring {
                ui.data_mut(|d| d.insert_temp(seen, (at, false)));
            }
            if let Some(index) = picked.filter(|index| *index != at && *index < items.len()) {
                let name: Arc<str> = Arc::from(words.filmstrip.as_str());
                let _ = bind.write(cx, &EditEvent::set(Mixed::Same(at), index, name, None));
            }
        });
        shown.output
    }
}

/// A tile's accessible name: the raw's name, then its rating or rejection and whether it is edited.
fn tile_name(item: &RawFilmItem, words: &RawDevelopWords) -> String {
    let mut name = item.name.clone();
    match item.rating {
        r if r < 0 => name = format!("{name}, {}", words.rejected.as_str()),
        r if r > 0 => name = format!("{name}, {}", words.rated.fill(&[("n", r.to_string().as_str())])),
        _ => {}
    }
    if let Some(label) = item.color_label {
        name = format!("{name}, {}", label.word(words).as_str());
    }
    if item.edited {
        name = format!("{name}, {}", words.edited.as_str());
    }
    name
}

/// A tile's colour label: a band across its picture's top edge in the label's colour, outlined so it reads on any
/// picture. The tile's name says the label too, so colour isn't the only signal.
fn paint_label(painter: &egui::Painter, thumb: Rect, label: ColorLabel, line: f32, outline: egui::Color32) {
    let band = Rect::from_min_size(thumb.min, egui::vec2(thumb.width(), (line / 3.0).max(3.0)));
    painter.rect(band, 0.0, label.color(), egui::Stroke::new(1.0, outline), egui::StrokeKind::Inside);
}

/// A tile's rating on its picture's bottom edge: a dot per star, or a cross over the corner of a rejected raw, in the
/// text colour outlined in the darkest background colour so it reads on any picture. Shape and count carry it, not
/// colour.
fn paint_rating(painter: &egui::Painter, thumb: Rect, rating: i8, line: f32, (color, outline): (egui::Color32, egui::Color32)) {
    let dot = line / 5.0;
    if rating < 0 {
        let size = line * 0.8;
        let corner = pos2(thumb.left() + dot * 2.0, thumb.bottom() - dot * 2.0 - size);
        for stroke in [egui::Stroke::new(dot.max(1.5) + 2.0, outline), egui::Stroke::new(dot.max(1.5), color)] {
            painter.line_segment([corner, corner + egui::vec2(size, size)], stroke);
            painter.line_segment([corner + egui::vec2(0.0, size), corner + egui::vec2(size, 0.0)], stroke);
        }
        return;
    }
    for k in 0..rating.max(0) {
        let x = thumb.left() + dot * (2.0 + 3.0 * f32::from(k));
        painter.circle(pos2(x, thumb.bottom() - dot * 2.0), dot, color, egui::Stroke::new(1.0, outline));
    }
}

/// What the filmstrip did about following the raw shown, pass by pass: for a test that finds it didn't follow.
#[cfg(test)]
pub(crate) mod follow_log {
    /// Where the lines are kept.
    fn id() -> egui::Id {
        egui::Id::unique("raw-filmstrip-follow-log")
    }

    /// Notes `line`, keeping the last twenty.
    pub(crate) fn note(ui: &egui::Ui, line: String) {
        ui.ctx().data_mut(|d| {
            let lines = d.get_temp_mut_or_default::<Vec<String>>(id());
            lines.push(line);
            let over = lines.len().saturating_sub(20);
            lines.drain(..over);
        });
    }

    /// The lines noted, oldest first.
    pub(crate) fn lines(ctx: &egui::Context) -> Vec<String> {
        ctx.data(|d| d.get_temp::<Vec<String>>(id())).unwrap_or_default()
    }
}
