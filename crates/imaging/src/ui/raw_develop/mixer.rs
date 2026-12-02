//! The Color Mixer and Color Grading sections of the control column.

use craft_ui::choice::Segmented;
use craft_ui::contract::{Bind, Entry, Props, Show as _, ShowContainer as _};
use craft_ui::pickers::Select;
use craft_ui::runtime::env::Label;
use craft_ui::sections::{HeaderStrength, Section};
use craft_ui::style::DataColor;
use egui::{Color32, Ui};

use super::controls::{GRADING_TAIL, Rows};
use super::words::RawDevelopWords;
use crate::raw::{GradeWheel, RawDevelopSettings};

/// Reads a band's value of a tab from the settings.
type BandGet = fn(&RawDevelopSettings, usize) -> f32;
/// Writes a band's value of a tab into the settings.
type BandSet = fn(&mut RawDevelopSettings, usize, f32);
/// A band's word.
type BandWord = fn(&RawDevelopWords) -> &Label;

/// The Color Mixer's tabs: the band property a row edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum MixerTab {
    Hue,
    Saturation,
    Luminance,
}

impl MixerTab {
    /// The tab's word.
    fn word(self, words: &RawDevelopWords) -> &Label {
        match self {
            MixerTab::Hue => &words.mixer_hue,
            MixerTab::Saturation => &words.mixer_saturation,
            MixerTab::Luminance => &words.mixer_luminance,
        }
    }

    /// What a drag on the picture changes while this tab is shown.
    fn target(self) -> super::targeted::TargetMode {
        match self {
            MixerTab::Hue => super::targeted::TargetMode::Hue,
            MixerTab::Saturation => super::targeted::TargetMode::Saturation,
            MixerTab::Luminance => super::targeted::TargetMode::Luminance,
        }
    }

    /// Reads and writes the tab's value of band `k`.
    fn accessors(self) -> (BandGet, BandSet) {
        match self {
            MixerTab::Hue => (|s, k| s.hsl_hue[k], |s, k, v| s.hsl_hue[k] = v),
            MixerTab::Saturation => (|s, k| s.hsl_sat[k], |s, k, v| s.hsl_sat[k] = v),
            MixerTab::Luminance => (|s, k| s.hsl_lum[k], |s, k, v| s.hsl_lum[k] = v),
        }
    }
}

/// The eight bands: their word and the hue (degrees) their track is drawn around.
const BANDS: [(BandWord, f32); 8] = [
    (|w| &w.band_reds, 0.0),
    (|w| &w.band_oranges, 30.0),
    (|w| &w.band_yellows, 60.0),
    (|w| &w.band_greens, 120.0),
    (|w| &w.band_aquas, 180.0),
    (|w| &w.band_blues, 240.0),
    (|w| &w.band_purples, 270.0),
    (|w| &w.band_magentas, 300.0),
];

/// The track of a band's row on `tab`: the hue shifting around the band, the saturation rising, the luminance rising.
fn band_stops(tab: MixerTab, hue: f32) -> Vec<DataColor> {
    let color = |h: f32, s: f32, v: f32| {
        let unit = (h / 360.0).rem_euclid(1.0);
        DataColor::new(Color32::from(egui::ecolor::Hsva::new(unit, s, v, 1.0)))
    };
    match tab {
        MixerTab::Hue => vec![color(hue - 30.0, 0.9, 1.0), color(hue, 0.9, 1.0), color(hue + 30.0, 0.9, 1.0)],
        MixerTab::Saturation => vec![color(hue, 0.15, 0.9), color(hue, 1.0, 1.0)],
        MixerTab::Luminance => vec![color(hue, 0.9, 0.25), color(hue, 0.9, 0.7), color(hue, 0.3, 1.0)],
    }
}

/// One grading wheel: its word and its settings field.
#[derive(Clone, Copy)]
struct Wheel {
    word: fn(&RawDevelopWords) -> &Label,
    get: fn(&RawDevelopSettings) -> &GradeWheel,
    get_mut: fn(&mut RawDevelopSettings) -> &mut GradeWheel,
}

const WHEELS: [Wheel; 4] = [
    Wheel { word: |w| &w.wheel_shadows, get: |s| &s.grade_shadows, get_mut: |s| &mut s.grade_shadows },
    Wheel { word: |w| &w.wheel_midtones, get: |s| &s.grade_midtones, get_mut: |s| &mut s.grade_midtones },
    Wheel { word: |w| &w.wheel_highlights, get: |s| &s.grade_highlights, get_mut: |s| &mut s.grade_highlights },
    Wheel { word: |w| &w.wheel_global, get: |s| &s.grade_global, get_mut: |s| &mut s.grade_global },
];

/// What the Color Mixer shows: the eight bands' rows of one property, or of all three; one band's three rows, picked
/// by its colour; or the colours picked on the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum MixerMode {
    Bands,
    Color,
    Point,
}

/// The Color Mixer's body: an Adjust select (the bands, one colour, or Point Color), then its rows. In black and white
/// the mix of the bands shows instead, with Auto Mix.
pub(super) fn color_mixer(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords, point_selected: Option<usize>) {
    if rows.base.convert_to_grayscale {
        rows.gray_mix(ui, words);
        return;
    }
    let modes = [
        Entry::new(MixerMode::Bands, words.mixer_mode_bands.clone()),
        Entry::new(MixerMode::Color, words.mixer_mode_color.clone()),
        Entry::new(MixerMode::Point, words.section_point_color.clone()),
    ];
    let picked = Select::new(words.mixer_adjust.clone(), Bind::kept().reset(MixerMode::Bands), &modes).id_salt("mixer-mode").show(ui);
    let kept = picked.shown.as_ref().and_then(|held| held.same()).map(|mode| **mode);
    match picked.value().copied().or(kept).unwrap_or(MixerMode::Bands) {
        MixerMode::Bands => bands(ui, rows, words),
        MixerMode::Color => one_color(ui, rows, words),
        MixerMode::Point => rows.point_color(ui, words, point_selected),
    }
}

/// The bands' rows of the tab shown: Hue, Saturation, Luminance, or All three in turn. Drag on Picture changes the
/// tab's property (Saturation for All).
fn bands(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords) {
    let tabs = [
        Entry::new(Some(MixerTab::Hue), words.mixer_hue.clone()),
        Entry::new(Some(MixerTab::Saturation), words.mixer_saturation.clone()),
        Entry::new(Some(MixerTab::Luminance), words.mixer_luminance.clone()),
        Entry::new(None, words.mixer_all.clone()),
    ];
    let shown = Segmented::new(words.section_color_mixer.clone(), Bind::kept().reset(Some(MixerTab::Hue)), &tabs).show(ui);
    let kept = shown.shown.as_ref().and_then(|held| held.same()).map(|tab| **tab);
    let tab = shown.value().copied().or(kept).unwrap_or(Some(MixerTab::Hue));
    rows.drag_on_picture(ui, words, tab.unwrap_or(MixerTab::Saturation).target());
    let shown_tabs: Vec<MixerTab> = tab.map_or_else(|| vec![MixerTab::Hue, MixerTab::Saturation, MixerTab::Luminance], |t| vec![t]);
    let all = shown_tabs.len() > 1;
    let (base, defaults) = (rows.base, rows.defaults);
    for tab in shown_tabs {
        let (get, set) = tab.accessors();
        if all {
            Section::fixed(tab.word(words).clone()).strength(HeaderStrength::Caption).show(ui, |ui, _| {
                for (k, (word, hue)) in BANDS.iter().enumerate() {
                    let stops = Some(band_stops(tab, *hue));
                    rows.slider(ui, word(words), get(base, k), get(defaults, k), -100.0..=100.0, 1.0, stops, move |settings, v| set(settings, k, v));
                }
            });
        } else {
            for (k, (word, hue)) in BANDS.iter().enumerate() {
                let stops = Some(band_stops(tab, *hue));
                rows.slider(ui, word(words), get(base, k), get(defaults, k), -100.0..=100.0, 1.0, stops, move |settings, v| set(settings, k, v));
            }
        }
    }
}

/// One band at a time: a swatch per band (its colour, and its name for a screen reader and as a tooltip), then the
/// picked band's Hue, Saturation and Luminance.
fn one_color(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords) {
    let id = ui.make_persistent_id("raw-develop-mixer-band");
    let mut band: usize = ui.data(|d| d.get_temp(id)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (k, (word, hue)) in BANDS.iter().enumerate() {
            let side = ui.spacing().interact_size.y;
            let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
            let name = word(words).as_str().to_owned();
            let selected = band == k;
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &name));
            let response = response.on_hover_text(&name);
            let color = Color32::from(egui::ecolor::Hsva::new((hue / 360.0).rem_euclid(1.0), 0.85, 0.95, 1.0));
            let radius = rect.height() * 0.32;
            let painter = ui.painter();
            painter.circle_stroke(rect.center(), radius, egui::Stroke::new(2.0, color));
            if selected {
                painter.circle_filled(rect.center(), radius * 0.55, color);
                painter.circle_stroke(rect.center(), radius + 3.0, egui::Stroke::new(1.0, ui.visuals().strong_text_color()));
            }
            if response.has_focus() {
                painter.circle_stroke(rect.center(), radius + 4.0, ui.visuals().selection.stroke);
            }
            if response.clicked() {
                band = k;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, band));
    let Some(&(_, hue)) = BANDS.get(band) else { return };
    let (base, defaults) = (rows.base, rows.defaults);
    for tab in [MixerTab::Hue, MixerTab::Saturation, MixerTab::Luminance] {
        let (get, set) = tab.accessors();
        let stops = Some(band_stops(tab, hue));
        rows.slider(ui, tab.word(words), get(base, band), get(defaults, band), -100.0..=100.0, 1.0, stops, move |settings, v| set(settings, band, v));
    }
}

/// The Color Grading section's body: Hue, Saturation and Luminance rows for each wheel, then Blending and Balance.
pub(super) fn color_grading(ui: &mut Ui, rows: &mut Rows<'_>, words: &RawDevelopWords) {
    {
        for wheel in WHEELS {
            Section::fixed((wheel.word)(words).clone()).strength(HeaderStrength::Caption).show(ui, |ui, _| {
                let (now, was) = ((wheel.get)(rows.base), (wheel.get)(rows.defaults));
                let (now, was) = (*now, *was);
                rows.slider(ui, &words.mixer_hue, now.hue, was.hue, 0.0..=360.0, 1.0, None, move |s, v| (wheel.get_mut)(s).hue = v);
                rows.slider(ui, &words.mixer_saturation, now.sat, was.sat, 0.0..=100.0, 1.0, None, move |s, v| (wheel.get_mut)(s).sat = v);
                rows.slider(ui, &words.mixer_luminance, now.lum, was.lum, -100.0..=100.0, 1.0, None, move |s, v| (wheel.get_mut)(s).lum = v);
            });
        }
        rows.table(ui, words, GRADING_TAIL);
    }
}
