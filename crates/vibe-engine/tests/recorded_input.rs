//! The same recording of input gives the same run (REQ-INPUT-017).
//!
//! A small game, put together with `Game::into_app` and run without a window: a walker that
//! moves with W, A, S and D and turns with the mouse in the phase `Update`, and a box of
//! physics that Space pushes in the phase `FixedStep`, on a floor. One app records a run with
//! the clock of the machine; other apps play the recording, and their states are compared
//! to the bit.

use std::time::Duration;

use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::ecs::{Query, Res, SystemOrder, With};
use vibe_engine::input::{ActionBindings, InputPlayer, InputRecorder, InputRecording};
use vibe_engine::physics::prelude::apply_forces;
use vibe_engine::prelude::*;

/// The thing that the actions move.
struct Walker;
vibe_engine::component!(Walker);

/// The body that Space pushes.
struct Pushed;
vibe_engine::component!(Pushed);

const FRAMES: u64 = 300;

fn actions() -> InputActions {
    let mut actions = InputActions::new();
    actions.add_action(
        "Move",
        ActionBindings::new().with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D),
    );
    actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.01));
    actions.add_action("Push", ActionBindings::new().with_key(KeyCode::Space));
    actions
}

fn walk(
    actions: Res<InputActions>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    touches: Res<Touches>,
    time: Res<Time>,
    mut walkers: Query<&mut Transform, With<Walker>>,
) {
    let (x, y) = actions.vector("Move", &keyboard, &mouse, &touches);
    let (turn, tilt) = actions.vector("Look", &keyboard, &mouse, &touches);
    for mut transform in walkers.iter_mut() {
        let forward = transform.forward();
        let right = transform.right();
        transform.position += (forward * y + right * x) * 3.0 * time.delta_secs();
        transform.rotation = Quat::from_rotation_y(-turn) * transform.rotation;
        transform.rotation *= Quat::from_rotation_x(tilt);
    }
}

fn push(
    actions: Res<InputActions>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    touches: Res<Touches>,
    mut bodies: Query<&mut ExternalForce, With<Pushed>>,
) {
    let pushed = actions.pressed("Push", &keyboard, &mouse, &touches);
    for mut force in bodies.iter_mut() {
        force.force = if pushed {
            Vec3::new(40.0, 0.0, 15.0)
        } else {
            Vec3::ZERO
        };
    }
}

/// The game without a window, with its walker, its box and a floor.
fn game() -> App {
    let mut app = Game::new().resource(actions()).into_app();
    app.add_system(walk);
    app.add_system_in(Phase::FixedStep, push.before(apply_forces));
    let world = app.world_mut();
    world.spawn((Transform::default(), Walker));
    world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
        Velocity::default(),
        ExternalForce::default(),
        Pushed,
    ));
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ));
    app
}

/// The input of frame `n` of the recorded run: keys that go down and up, and the mouse.
fn input_of(n: u64) -> Vec<WindowReport> {
    let key = |key, pressed| WindowReport::Key { key, pressed };
    let mut reports = Vec::new();
    match n {
        0 => reports.push(key(KeyCode::W, true)),
        60 => reports.push(key(KeyCode::D, true)),
        100 => reports.push(key(KeyCode::Space, true)),
        120 => reports.push(key(KeyCode::W, false)),
        160 => reports.push(key(KeyCode::Space, false)),
        180 => reports.push(key(KeyCode::D, false)),
        _ => {}
    }
    if !n.is_multiple_of(3) {
        let x = (n % 7) as f32 * 0.37 - 1.1;
        let y = (n % 5) as f32 * -0.13 + 0.2;
        reports.push(WindowReport::RawMotion { x, y });
    }
    reports
}

/// The state at the end of a run, as bits: the walker's place and turn, and the box's place,
/// turn and speed.
fn state(app: &mut App) -> Vec<u32> {
    let mut bits = Vec::new();
    let mut walkers = app.world_mut().query_filtered::<&Transform, With<Walker>>();
    for transform in walkers.iter(app.world()) {
        bits.extend(transform.position.to_array().map(f32::to_bits));
        bits.extend(transform.rotation.to_array().map(f32::to_bits));
    }
    let mut boxes = app
        .world_mut()
        .query_filtered::<(&Transform, &Velocity), With<Pushed>>();
    for (transform, velocity) in boxes.iter(app.world()) {
        bits.extend(transform.position.to_array().map(f32::to_bits));
        bits.extend(transform.rotation.to_array().map(f32::to_bits));
        bits.extend(velocity.linear.to_array().map(f32::to_bits));
        bits.extend(velocity.angular.to_array().map(f32::to_bits));
    }
    bits
}

/// Records a run of the game from its start, with the clock of the machine. Gives the
/// recording and the state at its end.
fn record() -> (InputRecording, Vec<u32>) {
    let mut app = game();
    app.world_mut().resource_mut::<InputRecorder>().start();
    for n in 0..FRAMES {
        for report in input_of(n) {
            app.world_mut().send_event(report);
        }
        app.update();
    }
    let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
    (recording, state(&mut app))
}

/// Plays a recording in a new app of the game from its start, until it has ended.
fn play(recording: InputRecording, clock: Option<Duration>) -> Vec<u32> {
    let mut app = game();
    if let Some(length) = clock {
        app.insert_resource(Clock::with_frames_of(length));
    }
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
    let mut frames = 0;
    while !app.world().resource::<InputPlayer>().has_ended() {
        app.update();
        frames += 1;
    }
    assert_eq!(frames, FRAMES);
    state(&mut app)
}

#[test]
fn req_input_017_a_played_run_ends_as_the_recorded_run() {
    let (recording, recorded) = record();
    assert_eq!(recording.frame_count(), FRAMES);

    // The run did something: the walker walked and turned, and the box was pushed.
    let start = {
        let mut app = game();
        state(&mut app)
    };
    assert_eq!(recorded.len(), 20, "one walker and one box");
    let walker = 0..7;
    assert_ne!(recorded[walker.clone()], start[walker]);
    let box_x = f32::from_bits(recorded[7]);
    assert!(box_x > 1.0, "the box was pushed along x, to {box_x}");

    assert_eq!(play(recording, None), recorded);
}

#[test]
fn req_input_017_two_plays_of_one_recording_end_the_same() {
    let (recording, recorded) = record();

    let first = play(recording.clone(), Some(Duration::from_millis(33)));
    let second = play(recording, None);

    assert_eq!(first, second);
    assert_eq!(first, recorded);
}

#[test]
fn req_input_017_a_recording_from_a_file_gives_the_same_run() {
    let (recording, recorded) = record();
    let folder = std::env::temp_dir().join(format!("vibe-recorded-input-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    let path = folder.join("run.json");
    recording.write_file(&path).expect("the file is written");

    let mut app = game();
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play_file(&path)
        .expect("the file is read");
    while !app.world().resource::<InputPlayer>().has_ended() {
        app.update();
    }

    assert_eq!(state(&mut app), recorded);
}

#[path = "recorded_input/arrival.rs"]
mod arrival;
mod town_pack;
