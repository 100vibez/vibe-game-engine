//! Tests of the wait for the first picture of a change (REQ-SCENE-045, criterion 4). The
//! tests say what a renderer would say, so they need no GPU.

use vibe_core::ecs::{EventReader, Res, With};
use vibe_core::{
    App, Clock, GamepadAxis, GamepadButton, GamepadChange, Name, Phase, Time, WindowReport,
};
use vibe_input::{Gamepad, Gamepads, KeyCode};

use super::*;
use crate::frame_trace::FrameTrace;
use crate::game::SceneSource;
use crate::scene::{SceneBuilderExt, SceneDocument};
use crate::scenes::SceneState;
use crate::ui::{Menu, MenuPressed};
use crate::Game;

const FRAME: Duration = Duration::from_millis(20);

/// The fixed steps that ran.
#[derive(Default)]
struct Steps(u32);
vibe_core::resource!(Steps);

/// A game with a renderer that keeps pictures, on the level "One".
pub(super) fn game() -> App {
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
        if held.is_some_and(|held| held.request == Some(request)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the change is handed over");
}

/// How often the light is measured before a scene is shown that does not say it.
const ROUNDS: u32 = 40;

fn state(app: &App, request: SceneRequest) -> SceneState {
    app.world().resource::<Scenes>().state(request)
}

pub(super) fn say(app: &mut App, copies: &[&str], rounds: Option<u32>) {
    let copies = copies.iter().map(|name| (*name).to_owned()).collect();
    let mut held = app.world_mut().resource_mut::<HeldScene>();
    let shaders = Vec::new();
    held.note(Missing {
        copies,
        shaders,
        rounds,
    });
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
    let time = app.world().resource::<Time>();
    assert_eq!(time.elapsed(), elapsed);
    let frames = u32::try_from(elapsed.as_nanos() / FRAME.as_nanos()).expect("few frames");
    assert_eq!(elapsed, FRAME * frames);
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
    go_on_at(app.world_mut(), since + COPIES_WITHIN.saturating_sub(FRAME));
    assert!(!state(&app, two).is_loaded(), "a copy is missing");
    say(&mut app, &[], Some(0));
    let copied = since + COPIES_WITHIN.saturating_sub(FRAME);
    go_on_at(app.world_mut(), copied);
    go_on_at(app.world_mut(), copied + LIGHT_WITHIN.saturating_sub(FRAME));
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
fn req_scene_045_the_light_is_measured_anew_once_the_last_copy_is_there() {
    let mut app = game();
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    let counted = SceneHandovers::of(app.world());
    say(&mut app, &["crate.glb"], Some(3));
    app.update();
    say(&mut app, &[], Some(ROUNDS));
    app.update();
    assert_eq!(SceneHandovers::of(app.world()), counted + 1);
    assert!(
        !state(&app, two).is_loaded(),
        "the rounds were of a part of the scene"
    );
    say(&mut app, &[], Some(ROUNDS - 1));
    app.update();
    assert!(!state(&app, two).is_loaded());
    say(&mut app, &[], Some(ROUNDS));
    app.update();
    assert!(state(&app, two).is_loaded());
    assert_eq!(SceneHandovers::of(app.world()), counted + 1);

    let three = change(&mut app, "Three");
    until_held(&mut app, three);
    say(&mut app, &[], Some(ROUNDS));
    app.update();
    assert!(state(&app, three).is_loaded(), "nothing was missing");
    assert_eq!(SceneHandovers::of(app.world()), counted + 2);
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

/// What a system of the game saw of the input in its last frame.
#[derive(Default)]
struct Seen {
    w: bool,
    w_new: bool,
    throttle: f32,
    pressed: Vec<String>,
}
vibe_core::resource!(Seen);

fn look(
    keys: Res<Keyboard>,
    pads: Res<Gamepads>,
    mut menus: EventReader<MenuPressed>,
    mut seen: ResMut<Seen>,
) {
    seen.throttle = pads.in_hand().map_or(0.0, Gamepad::right_trigger);
    seen.w = keys.pressed(KeyCode::W);
    seen.w_new = keys.just_pressed(KeyCode::W);
    let pressed = menus.read().map(|event| event.button.clone());
    seen.pressed.extend(pressed);
}

pub(super) const SOUTH: GamepadChange = GamepadChange::Button {
    button: GamepadButton::South,
    pressed: true,
};
const THROTTLE: GamepadChange = GamepadChange::Axis {
    axis: GamepadAxis::RightTrigger,
    value: 1.0,
};

pub(super) fn pad(app: &mut App, change: GamepadChange) {
    let report = WindowReport::Gamepad { pad: 0, change };
    app.world_mut().send_event(report);
}

fn key(app: &mut App, key: KeyCode, pressed: bool) {
    let report = WindowReport::Key { key, pressed };
    app.world_mut().send_event(report);
}

#[test]
fn req_scene_045_menus_answer_and_the_new_scene_gets_no_input() {
    let mut app = game();
    app.insert_resource(Seen::default());
    app.add_system(look);
    let quit = Menu::new().button("quit", "Quit");
    let quit = app.world_mut().spawn(quit);
    let two = change(&mut app, "Two");
    until_held(&mut app, two);
    let staged = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Staged>>();
        query.iter(world).next().expect("the entity of the scene")
    };
    let mut in_front = Menu::new().button("unseen", "Unseen");
    in_front.order = 10;
    app.world_mut().insert(staged, in_front);

    key(&mut app, KeyCode::W, true);
    pad(&mut app, THROTTLE);
    key(&mut app, KeyCode::Enter, true);
    app.update();
    key(&mut app, KeyCode::Enter, false);
    app.update();
    let seen = app.world().resource::<Seen>();
    assert!(!seen.w && !seen.w_new, "no key for the new scene");
    assert_eq!(seen.throttle, 0.0, "nor a gamepad");
    assert_eq!(seen.pressed, ["quit"], "the menu that is seen answers");

    // A modal menu keeps every key from the game.
    app.world_mut().despawn(quit);
    app.world_mut().remove::<Menu>(staged);
    app.update();
    assert!(!app.world().resource::<Seen>().w);
    say(&mut app, &[], None);
    app.update();
    let seen = app.world().resource::<Seen>();
    assert!(
        seen.w,
        "a key that is still held counts in the first picture"
    );
    assert!(!seen.w_new);
    assert_eq!(seen.throttle, 1.0);
}

#[test]
fn req_scene_045_the_sounds_of_the_new_scene_wait() {
    let mut app = game();
    let mut scene = SceneDocument::new("Two");
    let sound = serde_json::json!({ "sound": "wind.ogg" });
    let wind = scene.spawn("Wind").component("AudioSource", &sound);
    wind.build();
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let two = scenes.change_to_in_background(SceneSource::Document(scene));
    until_held(&mut app, two);
    assert_eq!(waiting(&mut app), 1);
    assert!(app.world().resource::<Scenes>().has_taken_over(two));

    // A system of the game sets the scene up, and marks what it makes for it.
    let bell = AudioSource::new("bell.ogg");
    let bell = app.world_mut().spawn((bell, Staged(two)));
    app.update();
    assert_eq!(waiting(&mut app), 2);
    say(&mut app, &[], None);
    app.update();
    assert_eq!(waiting(&mut app), 0);
    assert!(app.world().get::<Staged>(bell).is_none());
}

fn waiting(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&AudioSource, With<SoundWaits>>();
    query.iter(world).count()
}

#[test]
fn req_scene_045_the_first_picture_of_a_game_waits_too() {
    let mut app = game();
    pad(&mut app, SOUTH);
    app.update();
    let elapsed = app.world().resource::<Time>().elapsed();
    begin_first(app.world_mut());
    let time = app.world().resource::<Time>();
    assert_eq!(
        time.elapsed(),
        elapsed,
        "the frame of the start keeps its length"
    );
    let one = app.world().resource::<Scenes>().loaded();
    for _ in 0..2 {
        let missing = Missing {
            shaders: vec!["bloom".to_owned()],
            ..Default::default()
        };
        app.world_mut().resource_mut::<HeldScene>().note(missing);
        app.update();
        assert!(app.world().resource::<HeldScene>().is_first());
        assert_eq!(app.world().resource::<Time>().elapsed(), elapsed);
        assert_eq!(
            app.world().resource::<Scenes>().loaded(),
            one,
            "the scene of the start was loaded before its systems"
        );
    }
    let key = WindowReport::Key {
        key: KeyCode::W,
        pressed: true,
    };
    app.world_mut().send_event(key);
    app.update();
    assert!(app.world().contains_resource::<StepsWait>());
    say(&mut app, &[], None);
    app.update();
    assert!(!app.world().contains_resource::<StepsWait>());
    let keyboard = app.world().resource::<Keyboard>();
    assert!(!keyboard.pressed(KeyCode::W), "a new press is needed");
    let pad = app.world().resource::<Gamepads>().get(0);
    let south = pad.map(|pad| pad.pressed(GamepadButton::South));
    assert_eq!(south, Some(false), "also of a gamepad");
    assert!(!app.world().contains_resource::<HeldScene>());
    app.update();
    assert_eq!(app.world().resource::<Time>().elapsed(), elapsed + FRAME);
}

// REQ-RND-105, criterion 6
#[test]
fn req_rnd_105_a_scene_says_how_often_its_light_is_measured_before_it_is_shown() {
    for (rounds, seen) in [(15, 14), (0, 0)] {
        let mut app = game();
        app.world_mut().insert_resource(SceneBouncedLight {
            rounds_before_picture: rounds,
            ..Default::default()
        });
        let two = change(&mut app, "Two");
        until_held(&mut app, two);
        say(&mut app, &[], Some(seen));
        app.update();
        assert_eq!(shown(&app, two), rounds == 0);
        if rounds > 0 {
            say(&mut app, &[], Some(rounds));
            app.update();
            assert!(shown(&app, two));
        }
    }
}
