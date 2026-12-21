//! The changes of scene of the demo keep drawing while the destination is read, and the
//! loading view, Quit, a failure and Retry around them (REQ-DEMO-005, criteria 1 to 3).
//!
//! The reads of scene files go through a gate, an `AssetReader` that holds the read of the
//! destination until the test releases it, or fails it. The runs do not wait for a change in
//! each frame (`Run::loads` is off): the test steps frame after frame through the load.

mod common;

use std::time::{Duration, Instant};

use common::gate::*;
use common::menu::*;
use common::Run;
use vibe_demo::menus::{MAIN_MENU, QUIT, RESTART, RETRY, START};
use vibe_demo::{Destination, Mode, SceneChanges};
use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;
use vibe_engine::ui::MenuItem;

/// Criteria 1 to 3 for Start: the read is on a thread of its own, the title keeps drawing
/// with the loading view for frames that answer input, the commands of criterion 3 are
/// ignored, and the Courtyard is played after one handover.
#[test]
fn req_demo_005_routes_start_keeps_the_title_until_the_courtyard_is_ready() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    while_held(&mut run, "title", 3);
    // Ignored while the change is pending: pause, Escape, a middle press.
    key(&mut run, KeyCode::Escape);
    run.frame(&[button(MouseButton::Middle, true)]);
    run.frame(&[button(MouseButton::Middle, false)]);
    while_held(&mut run, "title", 3);
    // The press of Quit dragged off it is no press.
    let on_quit = over(&mut run, Mode::Loading, QUIT);
    run.frame(&[on_quit]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[WindowReport::PointerMoved { x: 2.0, y: 2.0 }]);
    run.frame(&[button(MouseButton::Left, false)]);
    assert!(!ended(&run));
    while_held(&mut run, "title", 3);
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Courtyard".into())
    );
    assert_eq!(heard(&run).1, [START], "one press, no Quit");
    assert_eq!(playing(&mut run, "Player"), 1);
    let threads = gate.reads_of(COURTYARD);
    assert_eq!(threads, ["vibe-worlds"], "one read, off the frame thread");
    let fresh = Run::start().position("Player");
    assert!(
        near(run.position("Player"), fresh),
        "the start of the level"
    );
}

/// Criterion 3: Quit by keyboard ends a stalled change without waiting for its read, and a
/// late result changes nothing.
#[test]
fn req_demo_005_quit_by_keyboard_ends_a_stalled_change() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    while_held(&mut run, "title", 3);
    key(&mut run, KeyCode::Enter);
    assert!(ended(&run));
    assert!(run
        .app
        .world()
        .resource::<SceneChanges>()
        .pending()
        .is_none());
    gate.set(|gate| gate.held = None);
    after_release(&mut run);
}

/// Criterion 3: Quit by mouse ends a stalled change in the same way.
#[test]
fn req_demo_005_quit_by_mouse_ends_a_stalled_change() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    click(&mut run, Mode::Title, START);
    while_held(&mut run, "title", 3);
    click(&mut run, Mode::Loading, QUIT);
    assert!(ended(&run));
    gate.set(|gate| gate.held = None);
    after_release(&mut run);
}

/// After the read of a dropped change returns: nothing of the Courtyard appears.
fn after_release(run: &mut Run) {
    for _ in 0..30 {
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(playing(run, "Player"), 0);
        assert_eq!(shows(run), "title");
    }
    let world = run.app.world_mut();
    assert_eq!(world.query::<&Staged>().iter(world).count(), 0);
}

/// Criterion 3: a change that fails names the destination and the reason, and offers Retry,
/// Main menu and Quit. Retry, after the file is back, asks for the same destination.
#[test]
fn req_demo_005_a_failed_change_offers_retry() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.failing = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Failed);
    let (_, menu, _) = menu_of(&mut run, Mode::Failed);
    let Some(MenuItem::Label { text }) = menu.items.first() else {
        panic!("the failure has a message");
    };
    assert!(text.contains("Courtyard"), "{text}");
    assert!(text.contains("taken away by the test"), "{text}");
    let buttons: Vec<&str> = menu
        .buttons()
        .filter_map(|item| menu.items[item].button_name())
        .collect();
    assert_eq!(buttons, [RETRY, MAIN_MENU, QUIT]);
    assert_eq!(shows(&mut run), "title", "the title is still there");
    gate.set(|gate| gate.failing = None);
    click(&mut run, Mode::Failed, RETRY);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Courtyard".into())
    );
}

/// Criterion 3: from a failure, Main menu goes back to the title.
#[test]
fn req_demo_005_a_failed_change_goes_back_to_the_title() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.failing = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    settle_alone(&mut run);
    // The title is made of the Courtyard too: its file reads again.
    gate.set(|gate| gate.failing = None);
    click(&mut run, Mode::Failed, MAIN_MENU);
    settle_alone(&mut run);
    assert_eq!((mode(&run), shows(&mut run)), (Mode::Title, "title".into()));
}

/// Criterion 1: Restart level, after a direct start, gives the level as it began with the
/// same ids, and the old level plays alone until the handover; Main menu then goes back to
/// the title.
#[test]
fn req_demo_005_restart_and_main_menu_from_the_courtyard() {
    let (mut run, gate) = gated(Run::start());
    let (start_ids, start_at) = (ids(&run), run.position("Player"));
    run.play(&[common::Act::Hold(KeyCode::W, 40)]);
    assert_ne!(run.position("Player"), start_at);
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, RESTART);
    while_held(&mut run, "Courtyard", 3);
    assert_eq!(playing(&mut run, "Player"), 1);
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Playing);
    assert_eq!(ids(&run), start_ids, "the same ids");
    assert!(
        near(run.position("Player"), start_at),
        "the level as it began"
    );
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, MAIN_MENU);
    settle_alone(&mut run);
    assert_eq!((mode(&run), shows(&mut run)), (Mode::Title, "title".into()));
    assert_eq!(playing(&mut run, "Player"), 0);
}

/// A level of one cube whose picture only the gate has.
fn level_with_held_picture() -> Destination {
    let text = format!(
        r#"{{"format_version": 3, "id": "00000000-0000-0000-0000-00000000e1d0", "name": "Held",
        "entities": [{{"id": "00000000-0000-0000-0000-00000000e1d1", "name": "Cube",
        "components": {{"Mesh": {{"source": {{"Primitive": "Cube"}}}},
        "Material": {{"base_color_texture": "{HELD_PICTURE}"}}}}}}]}}"#
    );
    let scene = SceneDocument::from_json(&text).expect("the scene of the test");
    Destination {
        name: "Held".to_owned(),
        source: SceneSource::Document(scene),
        title: false,
    }
}

/// Criteria 1 and 2 with an asset of the destination that is late (ADR-0166, decisions 4
/// and 6): while the read of one picture is held by its path, the change stays loading and
/// the title keeps drawing; the change is handed over once the picture is in.
#[test]
fn req_demo_005_a_late_asset_holds_the_change() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(HELD_PICTURE));
    change_to(&mut run, level_with_held_picture());
    run.frame(&[]);
    let start = Instant::now();
    while gate.reads_of(HELD_PICTURE).is_empty() {
        assert!(start.elapsed().as_secs() < 10, "the picture is never read");
        while_held(&mut run, "title", 1);
    }
    while_held(&mut run, "title", 20);
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Held".into())
    );
    assert_eq!(playing(&mut run, "Cube"), 1);
}
