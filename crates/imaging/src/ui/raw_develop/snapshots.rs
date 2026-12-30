//! Snapshots of one photo's settings: the panel that takes the place of the settings controls, the Create Snapshot
//! window and the settings menu's rows.
//!
//! A tile carries its photo's snapshots ([`RawFilmItem::snapshots`](super::RawFilmItem::snapshots)), as it carries the
//! rating: the app fills them as the photo opens and keeps them with the photo's settings.

use std::borrow::Cow;

use craft_behavior::{DisplayOrder, IconId, ItemSource, Selection};
use craft_theme::TypeRole;
use craft_ui::buttons::IconButton;
use craft_ui::contract::{ActivateOn, Bind, CollectionEvent, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, clicked};
use craft_ui::dialog::Dialog;
use craft_ui::display::{Divider, Text};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::list::{List, ListRow};
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::runtime::env::Label;
use craft_ui::runtime::overlay::CloseReason;
use craft_ui::runtime::words::CommonWords;
use craft_ui::sections::{DialogRole, FooterButton};
use craft_ui::text::TextField;
use egui::Ui;

use super::commands::RawDevelopCommands;
use super::words::RawDevelopWords;
use crate::raw::RawSnapshot;

/// The name a typed `name` gives a snapshot; `None` when it is blank.
pub(super) fn given_name(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The photo's snapshots as the panel's rows, keyed by their place.
struct Rows<'a>(&'a [RawSnapshot]);

impl DisplayOrder<usize> for Rows<'_> {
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
        self.0.get(at).map(|snapshot| Cow::Borrowed(snapshot.name.as_str()))
    }
}

impl ItemSource<usize> for Rows<'_> {}

/// What the panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    /// The "new" button.
    Create,
    /// A snapshot, by its place.
    Apply(usize),
}

/// The Snapshots panel: the title with the "new" button, then a row for each snapshot, `selected` marked.
pub(super) fn panel(ui: &mut Ui, snapshots: &[RawSnapshot], selected: Option<usize>, words: &RawDevelopWords) -> Option<Pick> {
    let mut pick = None;
    Stack::new().fill().label(words.snapshots.clone()).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            Text::new(words.snapshots.clone()).role(TypeRole::Heading).show(ui);
            let new = IconButton::new(IconId::new("plus"))
                .label(words.create_snapshot.clone())
                .tooltip(words.create_snapshot.clone())
                .id_salt("new-snapshot")
                .show(ui);
            if clicked(&new) {
                pick = Some(Pick::Create);
            }
        });
        let out = List::<usize>::new(words.snapshots.clone())
            .select(SelectMode::Single)
            .activate(ActivateOn::Click)
            .allow_empty(false)
            .header(false)
            .empty(words.no_snapshots.clone())
            .selection(Bind::given(selected.map_or_else(Selection::default, Selection::single)))
            .show_items(ui, &Rows(snapshots), &mut |key, _| {
                ListRow::new(snapshots.get(*key).map_or(Label::Empty, |snapshot| Label::from(snapshot.name.clone())))
            });
        for event in &out.events {
            if let CollectionEvent::Activate(at) = event {
                pick = Some(Pick::Apply(*at));
            }
        }
    });
    pick
}

/// The settings menu's last rows: Create Snapshot, and Apply Snapshot with a row for each snapshot, disabled while
/// there are none. The place of the snapshot picked.
pub(super) fn menu_rows(ui: &mut Ui, snapshots: &[RawSnapshot], words: &RawDevelopWords) -> Option<usize> {
    let mut picked = None;
    Divider::horizontal().show(ui);
    MenuItem::command(RawDevelopCommands::CreateSnapshot).show(ui);
    Menu::submenu_row_enabled(ui, words.apply_snapshot.clone(), !snapshots.is_empty(), |ui, _| {
        for (at, snapshot) in snapshots.iter().enumerate() {
            if MenuItem::new(Label::from(snapshot.name.clone())).id_salt(("snapshot", at)).show(ui).ran {
                picked = Some(at);
            }
        }
    });
    picked
}

/// The open Create Snapshot window.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Naming {
    pub(super) name: String,
}

/// How the window ended in a pass.
pub(super) enum Named {
    /// OK, with the name.
    Accept(String),
    /// Cancel, Escape or the close action.
    Cancel,
}

/// Shows the Create Snapshot window over `naming`: the name, selected as the window opens so typing replaces it. OK
/// waits for a name. `None` while it stays open.
pub(super) fn show_window(ui: &mut Ui, naming: &mut Naming, words: &RawDevelopWords, common: &CommonWords) -> Option<Named> {
    let buttons = [
        FooterButton::new(common.ok.clone(), DialogRole::Accept).enabled(given_name(&naming.name).is_some()),
        FooterButton::new(common.cancel.clone(), DialogRole::Cancel),
    ];
    let mut open = true;
    let mut submitted = false;
    let shown = Dialog::new(words.create_snapshot.clone()).opened(Bind::bound(&mut open)).buttons(buttons.to_vec()).show(ui, |ui, _| {
        // The field takes Enter, so it is this window's OK and never RAW Develop's too.
        submitted = TextField::new(words.snapshot_name.clone(), Bind::bound(&mut naming.name)).id_salt("snapshot-name").submits().show(ui).submitted;
    });
    if submitted && let Some(name) = given_name(&naming.name) {
        return Some(Named::Accept(name));
    }
    match shown.output.closed {
        Some(CloseReason::Enter | CloseReason::Activated) if shown.output.picked.is_none_or(|at| at == 0) => {
            Some(given_name(&naming.name).map_or(Named::Cancel, Named::Accept))
        }
        Some(_) => Some(Named::Cancel),
        None if !open => Some(Named::Cancel),
        None => None,
    }
}
