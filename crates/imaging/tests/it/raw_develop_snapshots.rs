//! RAW Develop's snapshots: the Create Snapshot window, the Snapshots panel, the settings menu's Apply Snapshot and the
//! same through the automation fields.

use craft_behavior::PixelSize;
use craft_imaging::raw::{RawDevelopSettings, RawSnapshot};
use craft_imaging::ui::raw_develop::{RawDevelopOpen, RawFilmItem, RawTarget};
use craft_ui::dialog::FullWindowWorkspace as _;
use craft_ui::runtime::access::Role;
use craft_ui::testing::trial;
use egui::{Key, Modifiers};
use serde_json::{Value, json};

use super::raw_develop_sync::{Harness, NAMES, NOW, open_with, settings};

const CREATE: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };

/// Four raws; the second opens with a snapshot of its own.
fn open() -> RawDevelopOpen {
    let kept = vec![RawSnapshot::new("From before", settings(-2.0, 0.0))];
    open_with(
        settings(0.5, 0.0),
        [
            RawFilmItem::new(NAMES[0]).settings(settings(0.5, 0.0)),
            RawFilmItem::new(NAMES[1]).settings(settings(0.0, 0.0)).snapshots(kept),
            RawFilmItem::new(NAMES[2]),
            RawFilmItem::new(NAMES[3]),
        ],
    )
}

fn shown(harness: &Harness) -> RawDevelopSettings {
    harness.with(|hosted| hosted.workspace().session().clone())
}

/// The names of the snapshots of filmstrip raw `index`.
fn names(harness: &Harness, index: usize) -> Vec<String> {
    harness.with(|hosted| hosted.workspace().items()[index].snapshots.iter().map(|snapshot| snapshot.name.clone()).collect())
}

/// Whether a field of the accessibility tree has `text` as its value.
fn field_with(harness: &Harness, text: &str) -> bool {
    let tree = harness.fixture.tree();
    tree.keys().into_iter().any(|key| tree.value_of(key).is_some_and(|value| value == text))
}

#[trial]
fn create_snapshot_offers_the_time_and_ok_keeps_every_setting_under_the_name() {
    let mut harness = Harness::new(open());
    harness.set("contrast", json!(40.0)).expect("an edit");
    harness.key(Key::S, CREATE);
    assert!(harness.shows("Create Snapshot"), "the shortcut opens the window");
    assert!(field_with(&harness, NOW), "the name is the date and time");
    harness.click(Role::BUTTON, "OK");
    assert!(!harness.shows("Create Snapshot"));
    assert_eq!(names(&harness, 0), [NOW]);
    let kept = harness.with(|hosted| hosted.workspace().snapshots()[0].settings.clone());
    assert_eq!((kept.contrast, kept.exposure), (40.0, 0.5), "every setting, not the edited one alone");
    assert_eq!(names(&harness, 1), ["From before"], "another photo's snapshots stay its own");
}

#[trial]
fn typing_replaces_the_offered_name_and_enter_accepts() {
    let mut harness = Harness::new(open());
    harness.key(Key::S, CREATE);
    harness.fixture.type_text("Warm").idle(2);
    harness.fixture.key(Key::Enter, Modifiers::NONE).idle(4);
    assert_eq!(names(&harness, 0), ["Warm"], "the offered name was selected as the window opened");
}

#[trial]
fn cancel_keeps_nothing() {
    let mut harness = Harness::new(open());
    harness.key(Key::S, CREATE);
    harness.click(Role::BUTTON, "Cancel");
    assert!(names(&harness, 0).is_empty());
    assert!(harness.shows("Exposure"), "and the workspace stays open");
}

#[trial]
fn the_panel_takes_the_controls_place_and_a_click_applies_a_snapshot_in_one_step() {
    let mut harness = Harness::new(open());
    assert!(harness.shows("Exposure"));
    harness.key(Key::S, Modifiers::SHIFT);
    assert!(!harness.shows("Exposure"), "the panel is in the controls' place");
    assert!(harness.shows("No snapshots of this photo"));

    harness.click(Role::BUTTON, "Create Snapshot");
    harness.click(Role::BUTTON, "OK");
    assert_eq!(harness.fields()["snapshot"], 0, "the new snapshot is marked");
    harness.set("exposure", json!(2.0)).expect("an edit");
    harness.set("contrast", json!(30.0)).expect("another");
    assert_eq!(harness.fields()["snapshot"], Value::Null, "an edit takes the settings away from it");

    harness.click(Role::LIST_ITEM, NOW);
    assert_eq!((shown(&harness).exposure, shown(&harness).contrast), (0.5, 0.0));
    assert_eq!(harness.fields()["snapshot"], 0);
    harness.key(Key::Z, Modifiers::COMMAND);
    assert_eq!((shown(&harness).exposure, shown(&harness).contrast), (2.0, 30.0), "one undo takes all of it back");
    assert_eq!(names(&harness, 0), [NOW], "the undo leaves the snapshot");

    harness.key(Key::S, Modifiers::SHIFT);
    assert!(harness.shows("Exposure"), "the shortcut closes the panel again");
}

#[trial]
fn the_menus_apply_snapshot_lists_the_photos_snapshots() {
    let mut harness = Harness::new(open());
    harness.click(Role::BUTTON, "More image settings");
    let row = harness.named(Role::MENU_ITEM, "Apply Snapshot").expect("the row");
    assert!(harness.fixture.tree().is_disabled_key(row.node), "greyed while there are none");
    harness.fixture.key(Key::Escape, Modifiers::NONE).idle(4);

    harness.set("createSnapshot", json!("First")).expect("a snapshot");
    harness.set("exposure", json!(3.0)).expect("an edit");
    harness.click(Role::BUTTON, "More image settings");
    harness.click(Role::MENU_ITEM, "Apply Snapshot");
    harness.click(Role::MENU_ITEM, "First");
    assert_eq!(shown(&harness).exposure, 0.5);
}

#[trial]
fn applying_changes_the_shown_photo_alone() {
    let mut harness = Harness::new(open());
    harness.set("createSnapshot", json!("First")).expect("a snapshot");
    harness.select(&[1, 2]);
    harness.set("exposure", json!(3.0)).expect("an edit of the three selected raws");
    harness.set("applySnapshot", json!(0)).expect("apply");
    assert_eq!(shown(&harness).exposure, 0.5);
    assert_eq!((harness.item(1).exposure, harness.item(2).exposure), (3.0, 3.0), "a snapshot is one photo's");
}

#[trial]
fn each_photo_shows_the_snapshots_it_opened_with() {
    let mut harness = Harness::new(open());
    harness.set("createSnapshot", json!("Mine")).expect("a snapshot");
    harness.with(|hosted| hosted.workspace_mut().show_item(1, settings(0.0, 0.0), settings(0.0, 0.0), None));
    harness.fixture.idle(4);
    assert_eq!(harness.fields()["snapshots"], json!(["From before"]));
    assert_eq!(harness.fields()["snapshot"], Value::Null, "none of its own is marked yet");
    harness.set("applySnapshot", json!(0)).expect("apply");
    assert_eq!(shown(&harness).exposure, -2.0);
    assert_eq!(names(&harness, 0), ["Mine"], "the first photo keeps its own");
}

#[trial]
fn the_automation_fields_create_and_apply_and_refuse_what_they_cannot_do() {
    let mut harness = Harness::new(open());
    harness.set("createSnapshot", json!(true)).expect("the offered name");
    harness.set("createSnapshot", json!("  Named  ")).expect("a name");
    assert_eq!(harness.fields()["snapshots"], json!([NOW, "Named"]));
    for bad in [json!(""), json!("   "), json!(3)] {
        assert!(harness.set("createSnapshot", bad.clone()).is_err(), "{bad} is no name");
    }
    for bad in [json!(2), json!(-1), json!(0.5), json!("Named")] {
        assert!(harness.set("applySnapshot", bad.clone()).is_err(), "{bad} is no place of a snapshot");
    }
    assert_eq!(names(&harness, 0).len(), 2);
    harness.set("snapshotsPanel", json!(true)).expect("the panel");
    assert!(harness.shows("Snapshots"));

    let ctx = harness.fixture.ctx().clone();
    let batch = [("createSnapshot".to_owned(), json!("Lost")), ("applySnapshot".to_owned(), json!(9))];
    let refused = harness.with(|hosted| {
        let source = hosted.source().clone();
        hosted.workspace_mut().set_json_fields(&ctx, &*source, &batch)
    });
    assert!(refused.is_err());
    assert_eq!(names(&harness, 0).len(), 2, "a refused batch keeps no snapshot");
}

#[trial]
fn a_filter_has_no_photo_to_keep_snapshots_with() {
    let open = RawDevelopOpen::new("Layer 1", PixelSize::new(400, 200), RawTarget::Filter, settings(0.8, 0.0));
    let mut harness = Harness::new(open);
    harness.key(Key::S, CREATE);
    assert!(!harness.shows("Create Snapshot"));
    harness.key(Key::S, Modifiers::SHIFT);
    assert!(harness.shows("Exposure"), "the controls stay");
    assert!(harness.set("createSnapshot", json!("Name")).is_err());
    assert!(harness.fields().get("snapshots").is_none());
}
