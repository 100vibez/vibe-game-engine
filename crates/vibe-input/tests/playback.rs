//! A recording of input that plays in an app without a window (REQ-INPUT-015, REQ-INPUT-016).

use std::time::Duration;

use vibe_core::ecs::{Res, ResMut, SystemOrder};
use vibe_core::{resource, App, Clock, FixedTime, InputSource, Phase, StartOfFrame, Time};
use vibe_input::{
    InputPlayer, InputPlugin, InputRecording, KeyCode, Keyboard, Mouse, MouseButton, Touches,
};

/// What the systems saw in each frame.
#[derive(Default)]
struct Seen {
    frames: Vec<Frame>,
}
resource!(Seen);

#[derive(Debug, Default, Clone, PartialEq)]
struct Frame {
    length: Duration,
    steps: u32,
    w_down: bool,
    w_just_pressed: bool,
    space_just_pressed: bool,
    ended: bool,
    played: u64,
    playing: bool,
}

fn note_length(time: Res<Time>, mut seen: ResMut<Seen>) {
    seen.frames.push(Frame {
        length: time.delta(),
        ..Frame::default()
    });
}

fn count_step(mut seen: ResMut<Seen>) {
    if let Some(frame) = seen.frames.last_mut() {
        frame.steps += 1;
    }
}

fn note_input(keyboard: Res<Keyboard>, player: Res<InputPlayer>, mut seen: ResMut<Seen>) {
    let frame = seen.frames.last_mut().expect("noted in the phase Input");
    frame.w_down = keyboard.pressed(KeyCode::W);
    frame.w_just_pressed = keyboard.just_pressed(KeyCode::W);
    frame.space_just_pressed = keyboard.just_pressed(KeyCode::Space);
    frame.ended = player.has_ended();
    frame.played = player.frames_played();
    frame.playing = player.is_playing();
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Input, note_length.after(StartOfFrame));
    app.add_system_in(Phase::FixedStep, count_step);
    app.add_system(note_input);
    app
}

/// Three frames of 10 ms: W goes down in the first, Space in the third.
fn recording() -> InputRecording {
    InputRecording::from_json(
        r#"{"step_nanos": 10000000, "frame_count": 3, "frames": [
            {"frame":0,"input":[{"key":{"key":"W","pressed":true}}]},
            {"frame":2,"input":[{"key":{"key":"Space","pressed":true}}]}
        ]}"#,
    )
    .expect("a recording")
}

fn play(app: &mut App, recording: InputRecording) {
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
}

fn frames(app: &mut App, count: usize) -> Vec<Frame> {
    for _ in 0..count {
        app.update();
    }
    let seen = &app.world().resource::<Seen>().frames;
    seen[seen.len() - count..].to_vec()
}

#[test]
fn req_input_015_the_reports_of_a_frame_reach_the_systems_of_that_frame() {
    let mut app = app();
    frames(&mut app, 2);
    play(&mut app, recording());
    let seen = frames(&mut app, 3);

    let pressed: Vec<_> = seen
        .iter()
        .map(|frame| (frame.w_just_pressed, frame.w_down, frame.space_just_pressed))
        .collect();
    assert_eq!(
        pressed,
        [
            (true, true, false),
            (false, true, false),
            (false, true, true)
        ]
    );
}

#[test]
fn req_input_015_a_frame_that_plays_is_one_step_of_the_recording() {
    // A clock that a test set, and the clock of the machine.
    for clock in [Some(Duration::from_millis(5)), None] {
        let mut app = app();
        if let Some(length) = clock {
            app.insert_resource(Clock::with_frames_of(length));
        }
        frames(&mut app, 1);
        play(&mut app, recording());
        let seen = frames(&mut app, 3);

        for frame in &seen {
            assert_eq!(frame.length, Duration::from_millis(10), "{clock:?}");
            assert_eq!(frame.steps, 1, "{clock:?}");
        }
        assert_eq!(
            app.world().resource::<FixedTime>().step(),
            Duration::from_millis(10)
        );
    }
}

#[test]
fn req_input_015_the_input_comes_from_the_recording_while_it_plays() {
    let mut app = app();
    let source = |app: &App| *app.world().resource::<InputSource>();
    assert_eq!(source(&app), InputSource::Window);

    play(&mut app, recording());
    for _ in 0..3 {
        app.update();
        assert_eq!(source(&app), InputSource::Recording);
    }
    app.update();
    assert_eq!(source(&app), InputSource::Window);
}

#[test]
fn req_input_015_after_the_end_the_keys_are_released_and_the_clock_is_back() {
    let recording = InputRecording::from_json(
        r#"{"step_nanos": 10000000, "frame_count": 2, "frames": [
            {"frame":0,"input":[
                {"key":{"key":"W","pressed":true}},
                {"key":{"key":"A","pressed":true}},
                {"mouse_button":{"button":"Left","pressed":true}},
                {"touch":{"id":3,"x":1.0,"y":2.0,"phase":"Started"}},
                {"touch":{"id":4,"x":1.0,"y":2.0,"phase":"Started"}}
            ]},
            {"frame":1,"input":[
                {"key":{"key":"A","pressed":false}},
                {"touch":{"id":4,"x":1.0,"y":2.0,"phase":"Ended"}}
            ]}
        ]}"#,
    )
    .expect("a recording");
    let mut app = app();
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(5)));
    play(&mut app, recording);
    frames(&mut app, 2);
    let world = app.world();
    assert!(world.resource::<Keyboard>().pressed(KeyCode::W));
    assert!(world.resource::<Mouse>().pressed(MouseButton::Left));
    assert!(world.resource::<Touches>().get(3).is_some());

    let after = frames(&mut app, 1);

    let world = app.world();
    let keyboard = world.resource::<Keyboard>();
    assert!(!keyboard.pressed(KeyCode::W) && keyboard.just_released(KeyCode::W));
    assert!(
        !keyboard.just_released(KeyCode::A),
        "released in the recording"
    );
    let mouse = world.resource::<Mouse>();
    assert!(!mouse.pressed(MouseButton::Left) && mouse.just_released(MouseButton::Left));
    assert!(!world.resource::<Touches>().is_touching());
    assert_eq!(after[0].length, Duration::from_millis(5));
    assert_eq!(
        world.resource::<Clock>().frame(),
        Some(Duration::from_millis(5))
    );
    assert_eq!(
        world.resource::<FixedTime>().step(),
        FixedTime::default().step()
    );
}

#[test]
fn req_input_015_stop_ends_the_playing_in_the_next_frame() {
    let mut app = app();
    play(&mut app, recording());
    frames(&mut app, 1);
    app.world_mut().resource_mut::<InputPlayer>().stop();
    let player = app.world().resource::<InputPlayer>();
    assert!(!player.is_playing() && !player.has_ended());

    let seen = frames(&mut app, 2);

    assert!(seen.iter().all(|frame| !frame.space_just_pressed));
    assert!(!seen[0].w_down, "W is released in the frame after the stop");
    assert_ne!(seen[0].length, Duration::from_millis(10));
    assert_eq!(*app.world().resource::<InputSource>(), InputSource::Window);
    assert_eq!(app.world().resource::<Clock>().frame(), None);
}

#[test]
fn req_input_016_a_system_sees_that_the_recording_has_ended_in_its_last_frame() {
    let mut app = app();
    let player = app.world().resource::<InputPlayer>();
    assert!(!player.is_playing() && !player.has_ended());
    assert_eq!(player.frame_count(), 0);

    play(&mut app, recording());
    assert!(app.world().resource::<InputPlayer>().is_playing());
    assert_eq!(app.world().resource::<InputPlayer>().frame_count(), 3);
    let seen = frames(&mut app, 5);

    let ended: Vec<_> = seen
        .iter()
        .map(|frame| (frame.played, frame.ended, frame.playing))
        .collect();
    assert_eq!(
        ended,
        [
            (1, false, true),
            (2, false, true),
            (3, true, false),
            (3, true, false),
            (3, true, false)
        ]
    );

    // A new play starts again.
    play(&mut app, recording());
    assert!(!app.world().resource::<InputPlayer>().has_ended());
    assert_eq!(frames(&mut app, 1)[0].played, 1);
}

#[test]
fn req_input_016_a_recording_of_no_frames_ends_at_once() {
    let mut app = app();
    let empty =
        InputRecording::from_json(r#"{"step_nanos": 1000, "frame_count": 0, "frames": []}"#)
            .expect("a recording of no frames");
    play(&mut app, empty);
    let seen = frames(&mut app, 2);

    assert!(seen[0].ended && !seen[0].playing);
    assert_eq!(seen[0].played, 0);
    assert_eq!(*app.world().resource::<InputSource>(), InputSource::Window);
}
