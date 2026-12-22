//! Tests of the wait for the first picture of a change (REQ-SCENE-045, criterion 4). The
//! tests say what a renderer would say, so they need no GPU.

use vibe_core::ecs::{ResMut, With};
use vibe_core::{App, Clock, Name, Phase, Time};

use super::*;
use crate::frame_trace::FrameTrace;
use crate::game::SceneSource;
use crate::scene::{SceneBuilderExt, SceneDocument};
use crate::scenes::SceneState;
use crate::Game;

const FRAME: Duration = Duration::from_millis(20);

/// The fixed steps that ran.
#[derive(Default)]
struct Steps(u32);
vibe_core::resource!(Steps);

/// A game with a renderer that keeps pictures, on the level "One".
fn game() -> App {
    let mut app = Game::new().into_app();
    app.insert_resource(Clock::with_frames_of(FRAME));
    app.insert_resource(Steps::default());
    app.insert_resource(FrameTrace::default());
    app.add_system_in(Phase::FixedStep, |mut steps: ResMut<Steps>| steps.0 += 1);
    app.world_mut().resource_mut::<Scenes>().load(level("One"));
    app.update();
    app.insert_resource(KeepsPictures);
    app
}

/// A scene with one entity of its name.
fn level(name: &str) -> SceneSource {
    let mut scene = SceneDocument::new(name);
    scene.spawn(name).build();
    SceneSource::Document(scene)
}

fn change(app: &mut App, name: &str) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.change_to_in_background(level(name))
}

/// Updates until `request` was handed over, and is held.
fn until_held(app: &mut App, request: SceneRequest) {
    for _ in 0..1000 {
        app.update();
        let held = app.world().get_resource::<HeldScene>();
        if held.is_some_and(|held| held.request == request) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the change is handed over");
}

fn state(app: &App, request: SceneRequest) -> SceneState {
    app.world().resource::<Scenes>().state(request)
}

fn say(app: &mut App, copies: &[&str], rounds: Option<u32>) {
    let copies = copies.iter().map(|name| (*name).to_owned()).collect();
    let mut held = app.world_mut().resource_mut::<HeldScene>();
    held.note(Missing { copies, rounds });
}

fn names(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Name>();
    let mut names: Vec<String> = query.iter(world).map(|name| name.0.clone()).collect();
    names.sort();
    names
}

fn staged(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Name, With<Staged>>();
    query.iter(world).count()
}

fn shown(app: &App, request: SceneRequest) -> bool {
    let trace = app.world().resource::<FrameTrace>();
    let mut events = trace.records().iter().flat_map(|record| &record.events);
    events.any(|event| *event == TraceEvent::Shown(request))
}

#[test]
fn req_scene_045_a_change_is_loading_and_no_time_passes_until_its_picture_is_ready() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    let (steps, elapsed) = {
        let world = app.world();
        (
            world.resource::<Steps>().0,
            world.resource::<Time>().elapsed(),
        )
    };
    for copies in [vec!["crate.glb"], vec![]] {
        say(&mut app, &copies, Some(ROUNDS - 1));
        app.update();
        assert!(matches!(state(&app, two), SceneState::Loading));
        assert_eq!(names(&mut app), ["Two"]);
        assert_eq!(staged(&mut app), 1);
        assert_eq!(app.world().resource::<Time>().delta(), Duration::ZERO);
    }
    assert!(!shown(&app, two));

    say(&mut app, &[], Some(ROUNDS));
    app.update();
    assert!(state(&app, two).is_loaded());
    assert!(shown(&app, two));
    assert_eq!(staged(&mut app), 0);
    assert_eq!(
        app.world().resource::<Steps>().0,
        steps,
        "none in its first picture"
    );
    assert_eq!(app.world().resource::<Time>().elapsed(), elapsed);
    app.update();
    assert_eq!(app.world().resource::<Time>().delta(), FRAME);
    assert!(app.world().resource::<Steps>().0 > steps);
}

#[test]
fn req_scene_045_no_step_runs_in_the_frame_of_the_handover() {
    let mut app = game();
    let two = change(&mut app, "Two");
    let mut before = app.world().resource::<Steps>().0;
    for _ in 0..1000 {
        app.update();
        let steps = app.world().resource::<Steps>().0;
        if app.world().contains_resource::<HeldScene>() {
            assert_eq!(steps, before);
            assert!(matches!(state(&app, two), SceneState::Loading));
            return;
        }
        before = steps;
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the change is handed over");
}

#[test]
fn req_scene_045_without_a_renderer_a_change_is_shown_at_its_handover() {
    let mut app = game();
    app.world_mut().remove_resource::<KeepsPictures>();
    let two = change(&mut app, "Two");
    while !state(&app, two).is_loaded() {
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(shown(&app, two));
    assert_eq!(staged(&mut app), 0);
    assert!(!app.world().resource::<Clock>().is_held());
}

#[test]
fn req_scene_045_the_wait_for_copies_and_for_light_ends() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    let since = app.world().resource::<HeldScene>().since;
    say(&mut app, &["crate.glb"], Some(ROUNDS));
    go_on_at(app.world_mut(), since + COPIES_WITHIN - FRAME);
    assert!(!state(&app, two).is_loaded(), "a copy is missing");
    say(&mut app, &[], Some(0));
    let copied = since + COPIES_WITHIN - FRAME;
    go_on_at(app.world_mut(), copied);
    go_on_at(app.world_mut(), copied + LIGHT_WITHIN - FRAME);
    assert!(
        !state(&app, two).is_loaded(),
        "the light has a limit of its own"
    );
    go_on_at(app.world_mut(), copied + LIGHT_WITHIN);
    assert!(state(&app, two).is_loaded());

    let three = change(&mut app, "Three");
    until_held(&mut app, three);
    // A window that cannot draw says nothing.
    let since = app.world().resource::<HeldScene>().since;
    go_on_at(app.world_mut(), since + COPIES_WITHIN);
    assert!(state(&app, three).is_loaded());
}

#[test]
fn req_scene_045_a_scene_without_probes_waits_for_its_copies_only() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    say(&mut app, &[], None);
    app.update();
    assert!(state(&app, two).is_loaded());
}

#[test]
fn req_scene_045_a_second_change_takes_the_place_of_a_held_one() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    let three = change(&mut app, "Three");
    until_held(&mut app, three);
    assert_eq!(names(&mut app), ["Three"]);
    assert!(matches!(state(&app, two), SceneState::Removed));
    assert!(matches!(state(&app, three), SceneState::Loading));
    say(&mut app, &[], None);
    app.update();
    assert!(state(&app, three).is_loaded());
    assert!(!shown(&app, two));
}

#[test]
fn req_scene_045_a_held_change_can_be_removed_or_replaced_in_one_frame() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    app.world_mut().resource_mut::<Scenes>().remove(two);
    app.update();
    assert!(names(&mut app).is_empty());
    assert!(matches!(state(&app, two), SceneState::Removed));
    assert!(!app.world().resource::<Clock>().is_held());

    let three = change(&mut app, "Three");
    until_held(&mut app, three);
    let four = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to(level("Four"));
    app.update();
    assert_eq!(names(&mut app), ["Four"]);
    assert!(state(&app, four).is_loaded());
    assert!(!app.world().contains_resource::<HeldScene>());
    assert!(!app.world().resource::<Clock>().is_held());
}
