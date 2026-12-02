//! Presets: named settings the user keeps and applies to the raw shown with one click. The workspace shows the list
//! the app gives it ([`super::RawDevelopWorkspace::set_presets`]); applying one is an edit like any other (one
//! history step), and saving or deleting one is reported to the app, which keeps the list.

use craft_theme::ControlSize;
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, clicked};
use craft_ui::form::Field;
use craft_ui::layout_components::Row;
use craft_ui::text::TextField;
use egui::Ui;

use super::controls::section;
use super::words::RawDevelopWords;
use crate::raw::RawDevelopSettings;

/// A named set of settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RawPreset {
    /// The name it is listed by.
    pub name: String,
    /// The settings it applies.
    pub settings: RawDevelopSettings,
}

impl RawPreset {
    /// The preset `name` applying `settings`.
    pub fn new(name: impl Into<String>, settings: RawDevelopSettings) -> Self {
        Self { name: name.into(), settings }
    }
}

/// What the Presets section asked for this pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PresetPick {
    /// Apply the preset at this index.
    Apply(usize),
    /// Keep the settings shown as a preset of this name.
    Save(String),
    /// Delete the preset at this index.
    Delete(usize),
}

/// The Presets section: a button per preset that applies it with a small one that deletes it, then a name field and
/// Save Preset, which keeps the settings shown under that name (Enter in the field does too).
pub(super) fn presets(ui: &mut Ui, words: &RawDevelopWords, list: &[RawPreset], draft: &mut String) -> Option<PresetPick> {
    let mut pick = None;
    section(&words.section_presets, "presets", false).show(ui, |ui, _| {
        for (index, preset) in list.iter().enumerate() {
            Row::new().show(ui, |ui, _| {
                if clicked(&Button::new(preset.name.clone()).id_salt(("preset", index)).show(ui)) {
                    pick = Some(PresetPick::Apply(index));
                }
                let delete = Button::new(words.delete_preset.clone())
                    .size(ControlSize::Sm)
                    .description(words.delete_preset_of.fill(&[("name", preset.name.as_str())]))
                    .id_salt(("preset-delete", index))
                    .show(ui);
                if clicked(&delete) {
                    pick = Some(PresetPick::Delete(index));
                }
            });
        }
        Row::new().show(ui, |ui, _| {
            let mut submitted = false;
            Field::new(words.preset_name.clone()).show(ui, |ui, _| {
                submitted = TextField::new(words.preset_name.clone(), Bind::bound(&mut *draft)).id_salt("preset-name").show(ui).submitted;
            });
            let name = draft.trim().to_string();
            let save = Button::new(words.save_preset.clone()).id_salt("save-preset").enabled(!name.is_empty()).show(ui);
            if (clicked(&save) || submitted) && !name.is_empty() {
                pick = Some(PresetPick::Save(name));
            }
        });
    });
    pick
}
