//! Behaviour of the RAW Develop workspace: the filmstrip, the footer's buttons, the history, Before and the scope.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use craft_behavior::placement::Placement;
use craft_behavior::{Monitor, MonitorKey, PixelSize};
use craft_host::target::ShellInfo;
use craft_imaging::raw::{Demosaic, MAX_POINT_COLORS, RawDevelopSettings};
use craft_imaging::scopes::ClippingMask;
use craft_imaging::ui::raw_develop::{
    ColorLabel, DevelopSection, RawDevelopEvent, RawDevelopOpen, RawDevelopSource, RawDevelopWorkspace, RawFilmItem, RawFinish, RawPreset,
    RawPreviewRequest, RawStandIn, RawTarget,
};
use craft_imaging::ui::scopes::{ScopeFrame, ScopeReadout};
use craft_imaging::ui::wide_angle::PreviewDone;
use craft_imaging::ui::{ChannelColor, HistogramSet, ScopeChannel};
use craft_ui::InstallSpec;
use craft_ui::canvas::{PixelRect, RasterSource};
use craft_ui::dialog::{DialogHost, DialogResult, FullWindowWorkspace as _, HostedWorkspace, OWN_WINDOW_MIN_SIZE};
use craft_ui::primitives::Revision;
use craft_ui::runtime::access::Role;
use craft_ui::runtime::pending::Job;
use craft_ui::testing::windows::{FakeSystem, NoWindows};
use craft_ui::testing::{Fixture, Target, pointer, trial};
use craft_ui_test_kit::windows::Windows;
use craft_window::restore::Store;
use egui::{Color32, ColorImage, Event, Key, Modifiers, Rect, Vec2, ViewportId, ViewportInfo, pos2};

const IMAGE: [u32; 2] = [400, 200];

/// A flat picture that counts how often it is read.
struct Grey {
    level: u8,
    reads: AtomicUsize,
}

impl Grey {
    fn new(level: u8) -> Self {
        Grey { level, reads: AtomicUsize::new(0) }
    }
}

impl RasterSource for Grey {
    fn size(&self) -> PixelSize {
        PixelSize::new(IMAGE[0], IMAGE[1])
    }

    fn revision(&self) -> Revision {
        Revision::new(u64::from(self.level))
    }

    fn damage(&self, since: Revision) -> Option<PixelRect> {
        (since == self.revision()).then(PixelRect::default)
    }

    fn read(&self, _: PixelRect, _: u32, out: &mut ColorImage) {
        self.reads.fetch_add(1, Ordering::Relaxed);
        out.pixels.fill(Color32::from_gray(self.level));
    }
}

/// The app's side: two pictures, a count of the develops asked for, and whether the scope gets a histogram.
struct Source {
    after: Grey,
    before: Grey,
    develops: AtomicUsize,
    histogram: bool,
}

impl Source {
    /// A source whose scope shows no frame.
    fn new() -> Arc<Self> {
        Arc::new(Source { after: Grey::new(0x80), before: Grey::new(0x40), develops: AtomicUsize::new(0), histogram: false })
    }

    /// A source whose scope shows a flat histogram, so the plot and its tone zones show.
    fn with_histogram() -> Arc<Self> {
        Arc::new(Source { after: Grey::new(0x80), before: Grey::new(0x40), develops: AtomicUsize::new(0), histogram: true })
    }
}

impl RawDevelopSource for Source {
    fn after(&self) -> &dyn RasterSource {
        &self.after
    }

    fn before(&self) -> &dyn RasterSource {
        &self.before
    }

    fn develop(&self, _: &RawPreviewRequest) -> Job<PreviewDone, String> {
        self.develops.fetch_add(1, Ordering::Relaxed);
        Job::new(|_, _| Ok(PreviewDone::new(Duration::from_millis(5))))
    }

    fn auto(&self, settings: &RawDevelopSettings) -> RawDevelopSettings {
        let mut auto = settings.clone();
        (auto.exposure, auto.whites, auto.blacks) = (0.5, 30.0, -20.0);
        auto
    }

    fn scope(&self, _: bool, _: bool, _: Option<[f64; 2]>, show: &mut dyn FnMut(Option<ScopeFrame<'_>>)) {
        if !self.histogram {
            return show(None);
        }
        let bins = [10_u32; 256];
        let channels = [ScopeChannel::new("rgb", "RGB", ChannelColor::Neutral, &bins, false)];
        show(Some(ScopeFrame::histogram(HistogramSet::new(&channels))));
    }

    fn clipping(&self) -> Option<(Arc<ClippingMask>, Revision)> {
        None
    }

    fn sample(&self, _: [f64; 2], before: bool, _: bool) -> Option<ScopeReadout> {
        let level = f32::from(if before { self.before.level } else { self.after.level }) / 255.0;
        Some(ScopeReadout::Rgb([level; 3]))
    }

    fn has_selection(&self) -> bool {
        false
    }
}

type Hosted = HostedWorkspace<RawDevelopWorkspace>;

fn open(target: RawTarget) -> RawDevelopOpen {
    let items = ["IMG_0001.CR3", "IMG_0002.CR3"].into_iter().map(RawFilmItem::new).collect();
    RawDevelopOpen::new("IMG_0001.CR3", PixelSize::new(IMAGE[0], IMAGE[1]), target, RawDevelopSettings::default())
        .demosaic(Demosaic::Ahd)
        .filmstrip(items, 0)
}

/// A host the fixture runs every pass; `rerun` asks the next pass to run twice inside its frame.
fn fixture(host: &Rc<RefCell<DialogHost>>, rerun: &Rc<Cell<bool>>) -> Fixture {
    let (host, rerun) = (Rc::clone(host), Rc::clone(rerun));
    let mut fixture = Fixture::new(move |ui| {
        if rerun.replace(false) {
            ui.ctx().request_discard("a second pass inside the frame");
        }
        host.borrow_mut().run(ui);
    });
    fixture.room(Vec2::new(1400.0, 1000.0));
    fixture
}

fn finish(host: &Rc<RefCell<DialogHost>>) -> Option<RawFinish> {
    host.borrow_mut().take::<Hosted>().and_then(DialogResult::ok).map(|result| result.finish)
}

fn exposure(host: &Rc<RefCell<DialogHost>>) -> f32 {
    host.borrow_mut().get_mut::<Hosted>().map_or(f32::NAN, |hosted| hosted.workspace().session().exposure)
}

fn contrast(host: &Rc<RefCell<DialogHost>>) -> f32 {
    host.borrow_mut().get_mut::<Hosted>().map_or(f32::NAN, |hosted| hosted.workspace().session().contrast)
}

/// The first slider named `name`. A slider field's number field carries the same name and comes first, so the
/// lookup is by role. The scope's tone zones come before the panel's rows.
fn slider(fixture: &Fixture, name: &str) -> Target {
    let tree = fixture.tree();
    let found = fixture.by_role(Role::SLIDER).into_iter().find(|target| tree.name_of(target.node) == Some(name));
    found.unwrap_or_else(|| panic!("no {name} slider"))
}

/// A click to the right of the named slider's middle: it sets a positive value.
fn nudge(fixture: &mut Fixture, name: &str) {
    let slider = slider(fixture, name);
    fixture.click_at(slider.center() + Vec2::new(40.0, 0.0)).idle(4);
}

/// A click on the canvas, which takes the focus: the workspace's keys reach it only with the focus inside.
fn focus_canvas(fixture: &mut Fixture) -> Target {
    let canvas = fixture.by_role(Role::CANVAS).into_iter().next().expect("the workspace shows a canvas");
    fixture.click(&canvas).idle(2);
    canvas
}

#[trial]
fn raw_develop_remembers_its_native_window_between_open_and_filter() {
    let store = Arc::new(Mutex::new(Store::in_memory()));
    let context = || Windows::with(InstallSpec::new(ShellInfo::default(), Arc::new(NoWindows)).placement(store.clone()));
    let first = context();
    let mut host = DialogHost::new();
    host.open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));

    let inner_size = Vec2::new(1040.0, 760.0);
    let outer_pos = pos2(118.0, 60.0);
    first.child_info(ViewportInfo {
        inner_rect: Some(Rect::from_min_size(pos2(120.0, 90.0), inner_size)),
        outer_rect: Some(Rect::from_min_size(outer_pos, inner_size + Vec2::new(4.0, 32.0))),
        native_pixels_per_point: Some(2.0),
        ..ViewportInfo::default()
    });
    for _ in 0..3 {
        first.frame(vec![], vec![], |ui| {
            host.run(ui);
        });
    }
    let saved = store.lock().unwrap().get("craft_imaging.raw_develop.window").expect("the Raw Develop window's placement was saved");
    assert_eq!(saved.normal.size, <[f32; 2]>::from(inner_size));
    assert_eq!(saved.position_px, Some([236, 120]));

    // Windows can report a parked rectangle just before the minimized window stops painting.
    let parked = Rect::from_min_size(pos2(-32000.0, -32000.0), Vec2::new(160.0, 40.0));
    first.child_info(ViewportInfo {
        inner_rect: Some(parked),
        outer_rect: Some(parked),
        native_pixels_per_point: Some(2.0),
        minimized: Some(true),
        ..ViewportInfo::default()
    });
    first.frame(vec![], vec![], |ui| {
        host.run(ui);
    });
    assert_eq!(store.lock().unwrap().get("craft_imaging.raw_develop.window"), Some(saved), "minimizing keeps the normal placement");

    let second = context();
    let mut host = DialogHost::new();
    host.open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), Source::new()));
    let output = second.frame(vec![], vec![], |ui| {
        host.run(ui);
    });
    let (_, builder) = output.builders.iter().find(|(id, _)| *id != ViewportId::ROOT).expect("Raw Develop Filter opens a child window");
    assert_eq!(builder.inner_size, Some(inner_size));
    assert_eq!(builder.position, Some(outer_pos));
}

#[trial]
fn raw_develop_window_keeps_its_size_when_the_saved_screen_is_gone() {
    let store = Arc::new(Mutex::new(Store::in_memory()));
    let mut saved = Placement::new([1040.0, 760.0], 2.0);
    saved.position_px = Some([-4400, 120]);
    saved.monitor = Some(MonitorKey::new("Disconnected", [3840, 2160]));
    store.lock().unwrap().set("craft_imaging.raw_develop.window", &saved);

    let screen = Monitor::new(MonitorKey::new("Attached", [3840, 2160]), [0, 0], [3840, 2160], 2.0);
    let system = Arc::new(FakeSystem::new());
    system.set_monitors(vec![screen]);
    let windows = Windows::with(InstallSpec::new(ShellInfo::default(), system).placement(store));
    let mut host = DialogHost::new();
    host.open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    let output = windows.frame(vec![], vec![], |ui| {
        host.run(ui);
    });
    let (_, builder) = output.builders.iter().find(|(id, _)| *id != ViewportId::ROOT).expect("Raw Develop opens a child window");
    assert_eq!(builder.inner_size, Some(Vec2::new(1040.0, 760.0)));
    let pos = builder.position.expect("the recovered position is on the attached screen");
    assert!((0.0..=880.0).contains(&pos.x) && (0.0..=320.0).contains(&pos.y), "restored position is in reach: {pos:?}");
}

/// photocraft#16595: while the window shrank each frame, the placement store saved its size, 1 pt wide at 100 %
/// scaling. Restored, the window opens no smaller than a full-window dialog's own window may be, and the OS keeps it
/// there.
#[trial]
fn raw_develop_window_saved_while_shrinking_opens_at_its_minimum() {
    let store = Arc::new(Mutex::new(Store::in_memory()));
    store.lock().unwrap().set("craft_imaging.raw_develop.window", &Placement::new([1.0, 500.0], 1.0));
    let system = Arc::new(FakeSystem::new());
    system.set_monitors(vec![Monitor::new(MonitorKey::new("Attached", [1920, 1080]), [0, 0], [1920, 1080], 1.0)]);
    let windows = Windows::with(InstallSpec::new(ShellInfo::default(), system).placement(store));
    let mut host = DialogHost::new();
    host.open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    let output = windows.frame(vec![], vec![], |ui| {
        host.run(ui);
    });
    let (_, builder) = output.builders.iter().find(|(id, _)| *id != ViewportId::ROOT).expect("Raw Develop opens a child window");
    assert_eq!(builder.inner_size, Some(Vec2::new(OWN_WINDOW_MIN_SIZE.x, 500.0)), "the saved width is raised to the minimum");
    assert_eq!(builder.min_inner_size, Some(OWN_WINDOW_MIN_SIZE), "the OS keeps the window at least that big");
}

#[trial]
fn raw_develop_switches_raws_and_finishes_with_each_footer_button() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let rerun = Rc::new(Cell::new(false));
    let mut fixture = fixture(&host, &rerun);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);

    let second = fixture.by_label("IMG_0002.CR3").expect("the filmstrip's second tile");
    fixture.click(&second).idle(4);
    let events = host.borrow_mut().get_mut::<Hosted>().map(Hosted::take_events).unwrap_or_default();
    assert!(events.contains(&RawDevelopEvent::Show(1)), "a filmstrip pick reports Show(1): {events:?}");

    let next = RawDevelopSettings { exposure: 0.5, ..Default::default() };
    host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().show_item(1, next.clone(), next, Some(Demosaic::Bilinear));
    fixture.idle(4);
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(exposure(&host), 0.5, "show_item starts the history over: there is nothing to undo");

    nudge(&mut fixture, "Contrast");
    nudge(&mut fixture, "Exposure");
    let (settled_exposure, settled_contrast) = (exposure(&host), contrast(&host));
    assert!(settled_contrast > 0.0 && settled_exposure != 0.5, "the clicks edit the settings");
    rerun.set(true);
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(exposure(&host), 0.5, "undo steps the newest edit back, once even when the frame ran its pass twice");
    assert_eq!(contrast(&host), settled_contrast, "the edit before it stays");

    let open_button = fixture.by_label("Open").expect("Open");
    fixture.click(&open_button).idle(4);
    assert_eq!(finish(&host), Some(RawFinish::Open));

    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let done = fixture.by_label("Done").expect("Done");
    fixture.click(&done).idle(4);
    assert_eq!(finish(&host), Some(RawFinish::Done));

    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), Source::new()));
    fixture.idle(10);
    assert!(fixture.by_label("Done").is_none(), "a filter has no Done");
    let ok = fixture.by_label("OK").expect("OK");
    fixture.click(&ok).idle(4);
    assert_eq!(finish(&host), Some(RawFinish::Ok));
}

/// Runs the filmstrip menu's item `item`, opened by a right click on the tile `tile`.
fn strip_menu(fixture: &mut Fixture, tile: &str, item: &str) {
    let at = fixture.by_label(tile).unwrap_or_else(|| panic!("the tile {tile}")).center();
    fixture.frame(vec![pointer::moved(at)]);
    fixture.frame(vec![pointer::secondary(at, true)]);
    fixture.frame(vec![pointer::secondary(at, false)]).idle(4);
    let row = fixture.by_label(item).unwrap_or_else(|| panic!("the menu offers {item}"));
    fixture.click(&row).idle(4);
}

fn events(host: &Rc<RefCell<DialogHost>>) -> Vec<RawDevelopEvent> {
    host.borrow_mut().get_mut::<Hosted>().map(Hosted::take_events).unwrap_or_default()
}

fn picked(host: &Rc<RefCell<DialogHost>>) -> Vec<usize> {
    host.borrow_mut().get_mut::<Hosted>().map(|hosted| hosted.workspace().picked().to_vec()).unwrap_or_default()
}

/// The app answers a pick as the dialog asks: it shows the raw picked. The events so far are spent.
fn show(host: &Rc<RefCell<DialogHost>>, fixture: &mut Fixture, at: usize) {
    let _ = events(host);
    let settings = RawDevelopSettings::default();
    host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().show_item(at, settings.clone(), settings, Some(Demosaic::Ahd));
    fixture.idle(4);
}

/// ⌘/Ctrl and Shift clicks in the filmstrip pick several raws, and Open reports them all.
#[trial]
fn the_filmstrip_picks_several_raws_and_open_reports_each() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let names = ["IMG_0001.CR3", "IMG_0002.CR3", "IMG_0003.CR3", "IMG_0004.CR3", "IMG_0005.CR3"];
    let open = RawDevelopOpen::new(names[0], PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, RawDevelopSettings::default())
        .demosaic(Demosaic::Ahd)
        .filmstrip(names.into_iter().map(RawFilmItem::new).collect(), 0);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    fixture.idle(10);
    let tile = |fixture: &Fixture, at: usize| fixture.by_label(names[at]).unwrap_or_else(|| panic!("tile {at}"));

    let second = tile(&fixture, 1);
    fixture.click(&second).idle(4);
    assert!(events(&host).contains(&RawDevelopEvent::Show(1)), "a plain click shows the raw");
    show(&host, &mut fixture, 1);
    assert_eq!(picked(&host), vec![1], "a plain click picks one raw");

    let fourth = tile(&fixture, 3);
    fixture.hold(Modifiers::COMMAND).click(&fourth).hold(Modifiers::NONE).idle(4);
    assert!(events(&host).contains(&RawDevelopEvent::Show(3)), "a ⌘ click shows the raw it adds");
    show(&host, &mut fixture, 3);
    assert_eq!(picked(&host), vec![1, 3], "a ⌘ click adds a raw to the picks");

    let fifth = tile(&fixture, 4);
    fixture.hold(Modifiers::SHIFT).click(&fifth).hold(Modifiers::NONE).idle(4);
    show(&host, &mut fixture, 4);
    assert_eq!(picked(&host), vec![3, 4], "a Shift click picks the run from the last raw clicked");

    let second = tile(&fixture, 1);
    fixture.hold(Modifiers::COMMAND | Modifiers::SHIFT).click(&second).hold(Modifiers::NONE).idle(4);
    show(&host, &mut fixture, 1);
    assert_eq!(picked(&host), vec![1, 2, 3, 4], "⌘ with Shift adds the run");

    let third = tile(&fixture, 2);
    fixture.hold(Modifiers::COMMAND).click(&third).hold(Modifiers::NONE).idle(4);
    assert!(!events(&host).iter().any(|event| matches!(event, RawDevelopEvent::Show(_))), "taking out a raw not shown keeps the one shown");
    assert_eq!(picked(&host), vec![1, 3, 4], "a ⌘ click on a picked raw takes it out");

    let tree = fixture.tree();
    let selected = |at: usize| tree.selected_of(tile(&fixture, at).node);
    assert_eq!(selected(3), Some(true), "a picked tile reads as selected");
    assert_eq!(selected(2), Some(false), "a tile taken out does not");

    let open_button = fixture.by_label("Open").expect("Open");
    fixture.click(&open_button).idle(4);
    let result = host.borrow_mut().take::<Hosted>().and_then(DialogResult::ok).expect("Open finishes");
    assert_eq!(result.picked, vec![1, 3, 4], "Open reports every picked raw");
}

/// A long filmstrip keeps the raw shown in view, and the mouse wheel scrolls the row sideways.
#[trial]
fn a_long_filmstrip_follows_the_raw_shown_and_scrolls_with_the_wheel() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let names: Vec<String> = (1..=40).map(|n| format!("IMG_{n:04}.CR3")).collect();
    let open = RawDevelopOpen::new(names[0].clone(), PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, RawDevelopSettings::default())
        .demosaic(Demosaic::Ahd)
        .filmstrip(names.iter().map(RawFilmItem::new).collect(), 0);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    fixture.idle(10);
    // Along the bottom of the picture, as a row.
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "stripLeft", serde_json::json!(false))
        .expect("stripLeft");
    fixture.idle(10);
    // The row's room: the filmstrip's own area, named for assistive technology.
    let room = fixture.by_label("Raw files").expect("the filmstrip").rect;
    let tile = |fixture: &Fixture, at: usize| fixture.by_label(&names[at]).unwrap_or_else(|| panic!("tile {at}"));
    assert!(tile(&fixture, 39).rect.left() > room.right(), "the last tile starts off the row's end");

    let first = tile(&fixture, 0).rect;
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    };
    fixture.frame(vec![Event::PointerMoved(first.center()), wheel]).idle(6);
    assert!(tile(&fixture, 0).rect.left() < first.left(), "the wheel, without Shift, scrolls the row sideways");

    show(&host, &mut fixture, 39);
    fixture.idle(6);
    let last = tile(&fixture, 39).rect;
    // Within a point: the last tile, held at the row's end, lies flush with it give or take rounding.
    assert!(last.left() >= room.left() - 1.0 && last.right() <= room.right() + 1.0, "the raw shown is scrolled into view: {last:?} in {room:?}");
}

/// A raw still on its way stands in with a picture of it: the canvas shows the picture, named by its label, the
/// settings can't change meanwhile, and showing the raw itself puts the picture away.
#[trial]
fn a_stand_in_shows_in_place_of_the_preview_until_the_raw_itself_does() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let texture = fixture.ctx().load_texture("stand-in", egui::ColorImage::from_rgba_unmultiplied([30, 20], &[128; 30 * 20 * 4]), Default::default());
    let label = "Camera preview of IMG_0002.CR3";
    let stand_in = RawStandIn::new(egui::load::SizedTexture::from_handle(&texture), label);
    host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_stand_in(Some(stand_in));
    fixture.idle(4);
    assert!(fixture.by_label(label).is_some(), "the stand-in is an image named by its label");
    let before = exposure(&host);
    nudge(&mut fixture, "Exposure");
    assert_eq!(exposure(&host), before, "the settings wait for the raw itself");

    show(&host, &mut fixture, 1);
    assert!(fixture.by_label(label).is_none(), "showing the raw puts the stand-in away");
    let at = slider(&fixture, "Exposure").rect;
    // Past the double-click time: a second click where the first one was would reset Exposure, not set it.
    fixture.advance(1.0).idle(2);
    nudge(&mut fixture, "Exposure");
    let after = exposure(&host);
    assert!(after != before, "and the settings can change again: Exposure {after} after a click on {at:?} in {:?}", fixture.ctx().content_rect());
}

#[trial]
fn a_held_ok_files_its_answer_and_keeps_the_workspace_open_until_the_app_answers() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()).held_ok());
    fixture.idle(10);
    let done = fixture.by_label("Done").expect("Done");
    fixture.click(&done).idle(4);
    let held = host.borrow_mut().get_mut::<Hosted>().expect("Done keeps the workspace open").take_ok();
    assert_eq!(held.map(|result| result.finish), Some(RawFinish::Done), "Done files its answer for the app");

    host.borrow_mut().get_mut::<Hosted>().expect("open").answer_ok(Ok(()));
    fixture.idle(4);
    assert_eq!(finish(&host), Some(RawFinish::Done), "the app's answer closes the workspace with the filed result");
}

/// The key `key` going down or up, as a keyboard reports it.
fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE }
}

#[trial]
fn ok_accepts_a_curve_left_as_stored() {
    let stacked = vec![[0.0, 0.0], [60.0, 40.0], [60.0, 200.0], [255.0, 255.0]];
    let stored = RawDevelopSettings { point_curve: stacked.clone(), ..RawDevelopSettings::default() };
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let open = RawDevelopOpen::new("IMG_0001.CR3", PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::SmartFilter, stored);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    assert!(host.borrow_mut().confirm::<Hosted>(fixture.ctx()), "an older Smart Filter's curve left as stored passes OK");
    assert!(finish(&host).is_some());
}

#[trial]
fn before_shows_the_before_picture_and_edits_nothing() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let source = Source::new();
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), source.clone()));
    fixture.idle(10);
    focus_canvas(&mut fixture);
    let (develops, before_reads) = (source.develops.load(Ordering::Relaxed), source.before.reads.load(Ordering::Relaxed));
    assert_eq!(before_reads, 0, "the before picture is not read while the settings show");

    fixture.frame(vec![key_event(Key::Y, true)]).idle(6);
    assert!(source.before.reads.load(Ordering::Relaxed) > before_reads, "Y held shows the before picture");
    let after_reads = source.after.reads.load(Ordering::Relaxed);
    fixture.frame(vec![key_event(Key::Y, false)]).idle(4);
    assert!(source.after.reads.load(Ordering::Relaxed) > after_reads, "releasing Y shows the developed picture again");

    assert_eq!(source.develops.load(Ordering::Relaxed), develops, "Before starts no develop");
    let events = host.borrow_mut().get_mut::<Hosted>().map(Hosted::take_events).unwrap_or_default();
    assert!(events.iter().all(|event| !matches!(event, RawDevelopEvent::Settings(_))), "Before edits nothing: {events:?}");
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(exposure(&host), 0.0, "Before records no history step");
}

#[trial]
fn a_sampler_reads_the_picture_on_show() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), Source::new()));
    fixture.idle(10);
    let canvas = focus_canvas(&mut fixture);
    fixture.key(Key::S, Modifiers::NONE).idle(2);
    fixture.click(&canvas).idle(4);
    let reading = |fixture: &Fixture| fixture.texts().iter().find(|run| run.text.starts_with("#1 ")).map(|run| run.text.to_string());
    let developed = reading(&fixture).expect("a click of the Color Sampler tool adds a sampler");

    fixture.frame(vec![key_event(Key::Y, true)]).idle(6);
    let before = reading(&fixture).expect("the sampler keeps reading while Before shows");
    assert_ne!(before, developed, "Before reads the undeveloped pixel");
    fixture.frame(vec![key_event(Key::Y, false)]).idle(4);
    assert_eq!(reading(&fixture), Some(developed), "releasing Y reads the developed pixel again");
}

/// A color sampler's readout shows under the zoom bar.
fn readout_shown(fixture: &Fixture) -> bool {
    fixture.texts().iter().any(|run| run.text.starts_with("#1 "))
}

fn scope_json(host: &Rc<RefCell<DialogHost>>) -> serde_json::Value {
    let fields = host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source()));
    fields.and_then(|fields| fields.get("scope").cloned()).unwrap_or_default()
}

#[trial]
fn the_scope_floats_and_docks_back_with_its_settings() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let source = Source::new();
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), source.clone()));
    fixture.idle(10);
    let canvas = focus_canvas(&mut fixture);
    fixture.key(Key::S, Modifiers::NONE).idle(2);
    fixture.click(&canvas).idle(4);
    assert!(readout_shown(&fixture), "a click of the Color Sampler tool adds a sampler");

    let float = fixture.by_label("Float").expect("the docked scope offers Float");
    fixture.click(&float).idle(6);
    assert!(fixture.by_label("Float").is_none() && fixture.by_label("Dock").is_some(), "the floating scope offers Dock instead");
    let dock = fixture.by_label("Dock").expect("Dock");
    fixture.click(&dock).idle(6);
    assert!(fixture.by_label("Float").is_some(), "Dock puts the scope back in the column");

    fixture.key(Key::U, Modifiers::NONE).idle(4);
    assert_eq!(scope_json(&host)["shadowWarning"], true, "U toggles the shadow warning of the scope's settings");

    let probe: &dyn RawDevelopSource = &*source;
    let settings = serde_json::json!({ "shadowWarning": true, "vectorscope": true, "selectedRegion": true, "view": "expanded" });
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "scope", settings)
        .expect("scope field");
    fixture.idle(4);
    fixture.key(Key::Escape, Modifiers::NONE).idle(4);
    assert_eq!(host.borrow_mut().take::<Hosted>(), Some(DialogResult::Cancel));

    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), source));
    fixture.idle(10);
    assert!(!readout_shown(&fixture), "samplers are never restored");
    let restored = scope_json(&host);
    assert_eq!(restored["shadowWarning"], true, "a second open restores the settings");
    assert_eq!(restored["view"], "expanded");
    assert_eq!(restored["vectorscope"], false, "the vectorscope starts off");
    assert_eq!(restored["selectedRegion"], false, "the selected region is off without a selection");
}

#[trial]
fn a_tone_zone_drag_moves_exposure_from_where_it_started() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let rerun = Rc::new(Cell::new(false));
    let mut fixture = fixture(&host, &rerun);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::Filter)), Source::with_histogram()));
    fixture.idle(10);
    let start = RawDevelopSettings { exposure: -2.0, ..Default::default() };
    host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().show_item(0, start.clone(), start, None);
    fixture.idle(4);

    // The Exposure zone spans the middle half of the plot: a drag of its width is half the plot's, 5 stops.
    let zone = slider(&fixture, "Exposure");
    let from = pos2(zone.rect.left() + 2.0, zone.center().y);
    let by = Vec2::new(zone.rect.width(), 0.0);
    fixture.frame(vec![pointer::moved(from)]);
    fixture.frame(vec![pointer::press(from)]);
    fixture.frame(vec![pointer::moved(from + by * 0.25)]);
    rerun.set(true);
    fixture.frame(vec![pointer::moved(from + by * 0.5)]);
    fixture.frame(vec![pointer::moved(from + by)]);
    fixture.frame(vec![pointer::release(from + by)]);
    fixture.idle(4);
    let moved = exposure(&host);
    assert!((moved - 3.0).abs() < 0.01, "the drag counts from the press, a rerun pass inside a frame included: {moved}");
}

/// A snapshot keeps the settings shown under a name; going back to it is one step, and it belongs to its raw.
#[trial]
fn snapshots_go_back_to_their_settings() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, field: &str, value: serde_json::Value| {
        host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value).expect(field);
        fixture.idle(4);
    };
    set(&mut fixture, "newSnapshot", serde_json::json!("Start"));
    set(&mut fixture, "exposure", serde_json::json!(1.0));
    assert_eq!(exposure(&host), 1.0);
    let section = fixture.by_label("Snapshots").expect("the Snapshots section");
    fixture.click(&section).idle(4);
    let back = fixture.by_label("Start").expect("the snapshot's button");
    fixture.click(&back).idle(4);
    assert_eq!(exposure(&host), 0.0, "back to the snapshot's settings");
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(exposure(&host), 1.0, "in one step");
    let fields = host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields");
    assert_eq!(fields["snapshots"], serde_json::json!(["Start"]));
}

/// The shot's settings the app gives show under the histogram.
#[trial]
fn the_shots_settings_show_under_the_histogram() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let mut workspace = RawDevelopWorkspace::new(open(RawTarget::OpenRaw));
    workspace.set_shot_info(Some("ISO 200, 24 mm, f/4, 1/250 s".into()));
    host.borrow_mut().open(HostedWorkspace::new(workspace, Source::new()));
    fixture.idle(10);
    for part in ["ISO 200", "24 mm", "f/4", "1/250 s"] {
        assert!(fixture.by_label(part).is_some(), "{part} shows");
    }
}

/// A number key rates the picked raws and X rejects them: the tile shows it and its name says it, and the app is told.
/// Show leaves out the raws its filter doesn't keep, never the raw shown.
#[trial]
fn ratings_mark_the_tiles_and_filter_the_filmstrip() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    focus_canvas(&mut fixture);
    let _ = events(&host);
    fixture.key(Key::Num3, Modifiers::NONE).idle(4);
    assert!(events(&host).contains(&RawDevelopEvent::Rate { to: vec![0], rating: 3 }), "the app is told");
    assert!(fixture.by_label("IMG_0001.CR3, Rated 3").is_some(), "the tile's name says it");
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "ratingFilter", serde_json::json!("4"))
        .expect("set");
    fixture.idle(4);
    assert!(fixture.by_label("IMG_0002.CR3").is_none(), "an unrated raw is left out of 4 and up");
    assert!(fixture.by_label("IMG_0001.CR3, Rated 3").is_some(), "the raw shown stays");
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "ratingFilter", serde_json::json!("unrated"))
        .expect("set");
    fixture.idle(4);
    assert!(fixture.by_label("IMG_0002.CR3").is_some(), "the unrated raw shows with Unrated");
    focus_canvas(&mut fixture);
    fixture.key(Key::X, Modifiers::NONE).idle(4);
    assert!(fixture.by_label("IMG_0001.CR3, Rejected").is_some(), "X rejects the picked raw");
    assert!(events(&host).contains(&RawDevelopEvent::Rate { to: vec![0], rating: -1 }));
}

/// Before and after side by side shows a second canvas, half as wide, beside the edited one; a split shows both over the
/// same area; Q steps through the layouts; Swap changes which side the before picture is on.
#[trial]
fn before_and_after_side_by_side_and_split() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    // The pictures: the canvases as tall as the picture's (the scope may draw small canvases of its own).
    let all = |fixture: &Fixture| fixture.by_role(Role::CANVAS).into_iter().map(|t| t.rect).collect::<Vec<Rect>>();
    let tall = all(&fixture).iter().map(Rect::height).fold(0.0, f32::max);
    let canvases = |fixture: &Fixture| {
        let mut rects: Vec<Rect> = all(fixture).into_iter().filter(|r| r.height() > tall * 0.8).collect();
        rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
        rects
    };
    let alone = canvases(&fixture);
    assert_eq!(alone.len(), 1, "one picture to begin with");
    focus_canvas(&mut fixture);
    fixture.key(Key::Q, Modifiers::NONE).idle(6);
    let side = canvases(&fixture);
    assert_eq!(side.len(), 2, "side by side: two pictures");
    assert!(side[0].right() <= side[1].left() + 1.0 && side[0].width() < alone[0].width() * 0.6, "each half as wide: {side:?}");
    let swap = fixture.by_label("Swap").expect("Swap");
    fixture.click(&swap).idle(6);
    let fields = host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields");
    assert_eq!((fields["compare"].clone(), fields["compareSwapped"].clone()), (serde_json::json!("sideBySide"), serde_json::json!(true)));
    focus_canvas(&mut fixture);
    fixture.key(Key::Q, Modifiers::NONE).idle(6);
    let split = canvases(&fixture);
    assert!(split.len() == 2 && (split[0].width() - split[1].width()).abs() < 1.0, "a split: both pictures over the same area: {split:?}");
    focus_canvas(&mut fixture);
    fixture.key(Key::Q, Modifiers::NONE).idle(6);
    assert_eq!(canvases(&fixture).len(), 1, "and back to one");
}

/// A preset's button applies its settings as one step; Save Preset keeps the settings shown under a name and reports
/// it for the app to keep; a preset's Delete forgets it and reports that too.
#[trial]
fn presets_apply_save_and_delete() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let open = RawDevelopOpen::new("IMG_0001.CR3", PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, RawDevelopSettings::default())
        .demosaic(Demosaic::Ahd);
    let bright: RawDevelopSettings = serde_json::from_value(serde_json::json!({ "exposure": 1.0 })).expect("settings");
    let mut workspace = RawDevelopWorkspace::new(open);
    workspace.set_presets(vec![RawPreset::new("Bright", bright.clone())]);
    host.borrow_mut().open(HostedWorkspace::new(workspace, Source::new()));
    fixture.idle(10);
    let section = fixture.by_label("Presets").expect("the Presets section");
    fixture.click(&section).idle(4);
    let apply = fixture.by_label("Bright").expect("the preset's button");
    fixture.click(&apply).idle(4);
    assert_eq!(exposure(&host), 1.0, "the preset's settings are applied");
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(exposure(&host), 0.0, "in one step");
    let _ = events(&host);

    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "savePreset", serde_json::json!("Plain"))
        .expect("savePreset");
    fixture.idle(4);
    let saved = events(&host).into_iter().find_map(|event| match event {
        RawDevelopEvent::SavePreset { name, settings } => Some((name, *settings)),
        _ => None,
    });
    assert_eq!(saved, Some(("Plain".to_owned(), RawDevelopSettings::default())), "Save Preset reports the settings shown");

    let delete = fixture.by_label("Delete").expect("the first preset's Delete");
    fixture.click(&delete).idle(4);
    let deleted = events(&host).into_iter().any(|event| event == RawDevelopEvent::DeletePreset { name: "Bright".to_owned() });
    assert!(deleted, "Delete reports the preset it forgot");
    let names: Vec<String> =
        host.borrow_mut().get_mut::<Hosted>().map(|hosted| hosted.workspace().presets().iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    assert_eq!(names, vec!["Plain".to_owned()], "the list keeps the saved preset and drops the deleted one");
}

/// The footer runs across the whole window under the picture and the settings column: a set of raws leaves it as it
/// is with one, and copying, pasting and syncing settings are the filmstrip menu's, not buttons of their own.
#[trial]
fn a_set_of_raws_leaves_the_footer_as_wide_as_one_raw() {
    let open_left = |names: &[&str]| {
        let host = Rc::new(RefCell::new(DialogHost::new()));
        let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
        let open = RawDevelopOpen::new(names[0], PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, RawDevelopSettings::default())
            .demosaic(Demosaic::Ahd)
            .filmstrip(names.iter().copied().map(RawFilmItem::new).collect(), 0);
        host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
        fixture.idle(10);
        let cancel = fixture.by_label("Cancel").expect("Cancel").rect.left();
        let sync = fixture.by_label("Sync Settings").map(|node| node.rect);
        (cancel, sync)
    };
    let (one, none) = open_left(&["IMG_0001.CR3"]);
    let (set, sync) = open_left(&["IMG_0001.CR3", "IMG_0002.CR3", "IMG_0003.CR3"]);
    assert!(none.is_none() && sync.is_none(), "Sync Settings is in the filmstrip's menu");
    assert!((one - set).abs() < 1.0, "the footer is as it is with one raw: {one} and {set}");
}

/// Select All picks every raw, and Sync Settings gives the other picked raws the shown raw's settings.
#[trial]
fn select_all_and_sync_give_the_other_raws_the_shown_ones_settings() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let names = ["IMG_0001.CR3", "IMG_0002.CR3", "IMG_0003.CR3"];
    let settings: RawDevelopSettings = serde_json::from_value(serde_json::json!({ "exposure": 0.5 })).expect("settings");
    let open = RawDevelopOpen::new(names[0], PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, settings.clone())
        .demosaic(Demosaic::Ahd)
        .filmstrip(names.into_iter().map(RawFilmItem::new).collect(), 0);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    fixture.idle(10);
    strip_menu(&mut fixture, "IMG_0001.CR3", "Select All");
    assert_eq!(picked(&host), vec![0, 1, 2], "Select All picks every raw");
    let _ = events(&host);
    strip_menu(&mut fixture, "IMG_0001.CR3", "Sync Settings");
    let synced = events(&host).into_iter().find_map(|event| match event {
        RawDevelopEvent::Sync { to, settings } => Some((to, *settings)),
        _ => None,
    });
    assert_eq!(synced, Some((vec![1, 2], settings)), "the other picked raws get the shown raw's settings");
}

/// The Point Color picker keeps the colour clicked as a new sample, selected for the sliders, in one step; no more
/// than the most samples are kept.
#[trial]
fn point_color_keeps_the_colour_picked() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let pick = |fixture: &mut Fixture| {
        let at = serde_json::json!([f64::from(IMAGE[0]) / 2.0, f64::from(IMAGE[1]) / 2.0]);
        let done = host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, "pointColorAt", at);
        fixture.idle(4);
        done
    };
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    pick(&mut fixture).expect("a colour is picked");
    let picked = fields(&host);
    assert_eq!(picked["pointColors"].as_array().map(Vec::len), Some(1), "one sample");
    assert_eq!(picked["pointSelected"], serde_json::json!(0), "the new sample is the one the sliders change");
    focus_canvas(&mut fixture);
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(fields(&host)["pointColors"].as_array().map(Vec::len), Some(0), "picking is one step");
    for _ in 0..MAX_POINT_COLORS {
        pick(&mut fixture).expect("room for another");
    }
    assert!(pick(&mut fixture).is_err(), "no more than the most samples");
    assert_eq!(fields(&host)["pointColors"].as_array().map(Vec::len), Some(MAX_POINT_COLORS));
}

/// A Shift+double-click on Whites sets Whites as Auto would and leaves the rest; a plain double click still resets it.
#[trial]
fn shift_double_click_sets_whites_from_the_picture() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    let whites = fixture.by_label("Whites").expect("the Whites row");
    let at = whites.rect.center();
    fixture.hold(Modifiers::SHIFT).click_at(at).click_at(at).hold(Modifiers::NONE).idle(4);
    let set = fields(&host);
    assert_eq!((set["whites"].as_f64(), set["exposure"].as_f64()), (Some(30.0), Some(0.0)), "Whites from the picture, the rest kept");
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    host.borrow_mut()
        .get_mut::<Hosted>()
        .expect("open")
        .workspace_mut()
        .set_json_field(fixture.ctx(), probe, "autoBlacks", serde_json::json!(true))
        .expect("autoBlacks");
    fixture.idle(4);
    assert_eq!(fields(&host)["blacks"].as_f64(), Some(-20.0), "Blacks too, from the automation surface");
}

/// 6 labels the picked raws red: the tile's name says it and the app is told; 6 again takes it off.
#[trial]
fn a_colour_label_marks_the_tile_and_comes_off_again() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    focus_canvas(&mut fixture);
    let _ = events(&host);
    fixture.key(Key::Num6, Modifiers::NONE).idle(4);
    assert!(events(&host).contains(&RawDevelopEvent::Label { to: vec![0], label: Some(ColorLabel::Red) }), "the app is told");
    assert!(fixture.by_label("IMG_0001.CR3, Red Label").is_some(), "the tile's name says it");
    focus_canvas(&mut fixture);
    fixture.key(Key::Num6, Modifiers::NONE).idle(4);
    assert!(events(&host).contains(&RawDevelopEvent::Label { to: vec![0], label: None }), "6 again takes it off");
}

/// The line the app gives in the footer, saying what the raws open as, shows there.
#[trial]
fn the_output_line_shows_over_the_buttons() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let mut workspace = RawDevelopWorkspace::new(open(RawTarget::OpenRaw));
    workspace.set_output_line(Some("sRGB, 16 bits, 400 × 200".into()));
    host.borrow_mut().open(HostedWorkspace::new(workspace, Source::new()));
    fixture.idle(10);
    let line = fixture.by_label("sRGB, 16 bits, 400 × 200").expect("the output line shows");
    assert!(fixture.by_label("Cancel").is_some(), "beside the buttons");
    let _ = events(&host);
    fixture.click(&line).idle(4);
    assert!(events(&host).iter().any(|e| matches!(e, RawDevelopEvent::Preferences)), "a click on it opens the preferences that set it");
}

/// Copy Some Settings copies the sections left checked: Paste gives the shown raw those sections' fields and keeps its
/// others, and asks the app to do the same for the other picked raws.
#[trial]
fn copy_some_settings_pastes_the_sections_checked() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let names = ["IMG_0001.CR3", "IMG_0002.CR3", "IMG_0003.CR3"];
    let open = RawDevelopOpen::new(names[0], PixelSize::new(IMAGE[0], IMAGE[1]), RawTarget::OpenRaw, RawDevelopSettings::default())
        .demosaic(Demosaic::Ahd)
        .filmstrip(names.into_iter().map(RawFilmItem::new).collect(), 0);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, field: &str, value: serde_json::Value| {
        host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value).expect(field);
        fixture.idle(4);
    };
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    set(&mut fixture, "exposure", serde_json::json!(1.0));
    set(&mut fixture, "sharpenAmount", serde_json::json!(80.0));
    let tile = fixture.by_label("IMG_0001.CR3").expect("the first tile").center();
    fixture.frame(vec![pointer::moved(tile)]);
    fixture.frame(vec![pointer::secondary(tile, true)]);
    fixture.frame(vec![pointer::secondary(tile, false)]).idle(4);
    let some = fixture.by_label("Copy Some Settings…").expect("the menu offers Copy Some Settings");
    fixture.click(&some).idle(4);
    let tree = fixture.tree();
    let light = fixture.by_role(Role::CHECK_BOX).into_iter().find(|target| tree.name_of(target.node) == Some("Light")).expect("Light's box");
    fixture.click(&light).idle(2);
    let copy = fixture.by_label("Copy").expect("Copy");
    fixture.click(&copy).idle(4);
    set(&mut fixture, "exposure", serde_json::json!(0.0));
    set(&mut fixture, "sharpenAmount", serde_json::json!(0.0));
    strip_menu(&mut fixture, "IMG_0001.CR3", "Select All");
    let _ = events(&host);
    strip_menu(&mut fixture, "IMG_0001.CR3", "Paste Settings");
    let pasted = fields(&host);
    assert_eq!((pasted["exposure"].as_f64(), pasted["sharpenAmount"].as_f64()), (Some(0.0), Some(80.0)), "Detail pasted, Light kept");
    let asked = events(&host).into_iter().find_map(|event| match event {
        RawDevelopEvent::PasteSome { to, sections, .. } => Some((to, sections)),
        _ => None,
    });
    let (to, sections) = asked.expect("the other raws are asked for too");
    assert!(to == vec![1, 2] && !sections.contains(&DevelopSection::Light) && sections.contains(&DevelopSection::Detail), "{to:?} {sections:?}");
}

/// C picks the Crop tool: a drag on the picture draws a crop, one step; Rotate Right turns the raw a quarter, and
/// Reset Crop takes both off. Straighten from the automation surface keeps the crop on the picture.
#[trial]
fn the_crop_tool_draws_a_crop_and_the_section_turns_the_raw() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    let picture = fixture.by_role(Role::CANVAS).into_iter().max_by(|a, b| a.rect.height().total_cmp(&b.rect.height())).expect("the picture");
    focus_canvas(&mut fixture);
    fixture.key(Key::C, Modifiers::NONE).idle(2);
    fixture.drag_at(picture.rect.center() - Vec2::new(30.0, 20.0), Vec2::new(60.0, 40.0)).idle(4);
    let crop: Vec<f64> = fields(&host)["crop"].as_array().expect("crop").iter().filter_map(serde_json::Value::as_f64).collect();
    assert!(crop.len() == 4 && crop[0] > 0.0 && crop[2] < 1.0 && crop[1] > 0.0 && crop[3] < 1.0, "a crop inside the frame: {crop:?}");
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, field: &str, value: serde_json::Value| {
        host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value).expect(field);
        fixture.idle(4);
    };
    set(&mut fixture, "crop", serde_json::json!([0.0, 0.0, 1.0, 1.0]));
    set(&mut fixture, "straighten", serde_json::json!(10.0));
    let turned: Vec<f64> = fields(&host)["crop"].as_array().expect("crop").iter().filter_map(serde_json::Value::as_f64).collect();
    assert!(turned[0] > 0.0 && turned[2] < 1.0, "straightened, the crop shrinks onto the picture: {turned:?}");
    let section = fixture.by_label("Crop and Rotate").expect("the Crop section");
    fixture.click(&section).idle(4);
    let right = fixture.by_label("Rotate Right").expect("Rotate Right");
    fixture.click(&right).idle(4);
    assert_eq!(fields(&host)["quarterTurns"], serde_json::json!(1));
    let reset = fixture.by_label("Reset Crop").expect("Reset Crop");
    fixture.click(&reset).idle(4);
    let back = fields(&host);
    assert_eq!((back["quarterTurns"].clone(), back["straighten"].clone()), (serde_json::json!(0), serde_json::json!(0.0)));
}

/// A section's Reset puts its settings back in one step; its eye leaves them out of the picture and Open, which the
/// settings keep.
#[trial]
fn a_sections_reset_and_eye_act_on_its_settings_only() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, field: &str, value: serde_json::Value| {
        host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value).expect(field);
        fixture.idle(4);
    };
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    set(&mut fixture, "exposure", serde_json::json!(1.0));
    set(&mut fixture, "sharpenAmount", serde_json::json!(80.0));
    let eye = fixture.by_label("Hide Light in the Picture").expect("Light's eye");
    fixture.click(&eye).idle(4);
    let hidden = fields(&host);
    assert_eq!((hidden["hidden"].clone(), hidden["exposure"].as_f64()), (serde_json::json!(["light"]), Some(1.0)), "hidden, and kept");
    let reset = fixture.by_label("Reset Light").expect("Light's Reset");
    fixture.click(&reset).idle(4);
    let back = fields(&host);
    assert_eq!((back["exposure"].as_f64(), back["sharpenAmount"].as_f64()), (Some(0.0), Some(80.0)), "Light only");
    focus_canvas(&mut fixture);
    fixture.key(Key::Z, Modifiers::COMMAND).idle(4);
    assert_eq!(fields(&host)["exposure"].as_f64(), Some(1.0), "in one step");
}

/// A new mask is picked and shown in the Masks pane; a colour picked on the picture joins a colour range; Delete takes
/// the mask away again, in one step each.
#[trial]
fn masks_are_made_picked_and_deleted() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, field: &str, value: serde_json::Value| {
        let out = host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value);
        fixture.idle(4);
        out
    };
    let fields = |host: &Rc<RefCell<DialogHost>>| {
        host.borrow_mut().get_mut::<Hosted>().and_then(|hosted| hosted.workspace().json_fields(&**hosted.source())).expect("fields")
    };
    set(&mut fixture, "newMask", serde_json::json!("radial")).expect("a radial mask");
    set(&mut fixture, "newMask", serde_json::json!("color")).expect("a colour range");
    let made = fields(&host);
    assert_eq!((made["masks"].as_array().map(Vec::len), made["maskSelected"].as_u64(), made["pane"].as_str()), (Some(2), Some(1), Some("masks")));
    set(&mut fixture, "maskColorAt", serde_json::json!([10.0, 10.0])).expect("a colour read");
    assert_eq!(fields(&host)["masks"][1]["shape"]["samples"].as_array().map(Vec::len), Some(1));
    assert!(set(&mut fixture, "newMask", serde_json::json!("sparkles")).is_err(), "an unknown kind is refused");
    assert!(fixture.by_label("Delete Mask").is_some(), "the pane shows the picked mask");
    let delete = fixture.by_label("Delete Mask").expect("Delete Mask");
    fixture.click(&delete).idle(4);
    assert_eq!(fields(&host)["masks"].as_array().map(Vec::len), Some(1));
}

/// With the shot's colour temperature known, a preset balances for its light (Tungsten cools a daylight shot) and the
/// row says what the picture is balanced for; without it a preset is refused.
#[trial]
fn a_white_balance_preset_balances_for_its_light() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |fixture: &mut Fixture, value: serde_json::Value| {
        let out = host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, "whiteBalance", value);
        fixture.idle(4);
        out
    };
    assert!(set(&mut fixture, serde_json::json!(2850)).is_err(), "no shot temperature, no preset");
    host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_as_shot_kelvin(Some(5500.0));
    fixture.idle(4);
    set(&mut fixture, serde_json::json!(2850)).expect("tungsten");
    let temperature = host.borrow_mut().get_mut::<Hosted>().expect("open").workspace().session().temperature;
    assert!(temperature < 0.0, "cooled: {temperature}");
    assert!(fixture.texts().iter().any(|run| run.text.starts_with("Balanced for about")), "the row says the light it balances for");
}

/// Merge to HDR asks the app for the picked raws, and waits for two of them.
#[trial]
fn merge_asks_for_the_picked_raws() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    let items = (0..3).map(|k| RawFilmItem::new(format!("IMG_{k}.CR2"))).collect();
    let open = open(RawTarget::OpenRaw).filmstrip(items, 0);
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open), Source::new()));
    fixture.idle(10);
    let probe = Source::new();
    let probe: &dyn RawDevelopSource = &*probe;
    let set = |field: &str, value: serde_json::Value| {
        host.borrow_mut().get_mut::<Hosted>().expect("open").workspace_mut().set_json_field(fixture.ctx(), probe, field, value)
    };
    assert!(set("merge", serde_json::json!("hdr")).is_err(), "one raw picked");
    set("picked", serde_json::json!([0, 2])).expect("two picked");
    set("merge", serde_json::json!("hdr")).expect("merged");
    fixture.idle(4);
    let merged = events(&host).into_iter().any(|e| matches!(e, RawDevelopEvent::Merge { from, .. } if from == vec![0, 2]));
    assert!(merged, "the app is asked to merge tiles 0 and 2");
}

/// The settings column leaves the picture most of the window, and a slider of the panel runs across it inside it:
/// the column neither grows to the window nor leaves its rows short. Every section's Reset lies inside it.
#[trial]
fn the_settings_columns_sliders_run_across_it() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let tree = fixture.tree();
    let column = fixture.by_role(Role::GROUP).into_iter().find(|target| tree.name_of(target.node) == Some("Settings"));
    let column = column.expect("the settings column").rect;
    // The panel's Exposure row comes after the scope's tone zone of the same name.
    let exposure = fixture.by_role(Role::SLIDER).into_iter().rev().find(|target| tree.name_of(target.node) == Some("Exposure"));
    let exposure = exposure.expect("the panel's Exposure slider").rect;
    assert!(column.width() < 1400.0 / 2.0, "the column leaves the picture most of the window: {column:?}");
    assert!(exposure.width() > column.width() * 0.6, "the slider runs across the column: {exposure:?} in {column:?}");
    assert!(exposure.right() <= column.right() + 1.0, "the slider ends inside the column: {exposure:?} in {column:?}");
    let reset = fixture.by_label("Reset Light").expect("Light's Reset").rect;
    assert!(reset.right() <= column.right() + 1.0, "a section's Reset is not cut off: {reset:?} in {column:?}");
}

/// The filmstrip runs down the left of the picture at first, as a column taller than it is wide; a right click on a
/// tile opens its menu, where Filmstrip Along the Bottom moves it under the picture, as a row.
#[trial]
fn the_filmstrip_menu_moves_the_filmstrip_to_the_bottom() {
    let host = Rc::new(RefCell::new(DialogHost::new()));
    let mut fixture = fixture(&host, &Rc::new(Cell::new(false)));
    host.borrow_mut().open(HostedWorkspace::new(RawDevelopWorkspace::new(open(RawTarget::OpenRaw)), Source::new()));
    fixture.idle(10);
    let canvas = |fixture: &Fixture| fixture.by_role(Role::CANVAS).into_iter().next().expect("the picture").rect;
    let left = fixture.by_label("Raw files").expect("the filmstrip").rect;
    assert!(left.height() > left.width() && left.right() <= canvas(&fixture).left() + 1.0, "the filmstrip starts down the left: {left:?}");
    strip_menu(&mut fixture, "IMG_0001.CR3", "Filmstrip Along the Bottom");
    fixture.idle(6);
    let strip = fixture.by_label("Raw files").expect("the filmstrip").rect;
    let picture = canvas(&fixture);
    assert!(strip.width() > strip.height() && strip.top() >= picture.bottom() - 1.0, "the filmstrip runs along the bottom: {strip:?}, {picture:?}");
}
