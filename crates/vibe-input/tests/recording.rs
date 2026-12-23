//! The recorder of input in an app without a window (REQ-INPUT-013).

use std::time::{Duration, Instant};

use vibe_core::ecs::{Res, ResMut, SystemOrder};
use vibe_core::{
    resource, App, Clock, FixedTime, Phase, StartOfFrame, Time, TouchPhase, WindowReport,
};
use vibe_input::{InputPlayer, InputPlugin, InputRecorder, KeyCode, MouseButton, StepsWait};

/// For each frame: the length of the frame, and how often the fixed step ran in it.
#[derive(Default)]
struct Frames {
    lengths: Vec<Duration>,
    steps: Vec<u32>,
}
resource!(Frames);

fn count_step(mut frames: ResMut<Frames>) {
    if let Some(steps) = frames.steps.last_mut() {
        *steps += 1;
    }
}

fn note_frame(time: Res<Time>, mut frames: ResMut<Frames>) {
    frames.lengths.push(time.delta());
    frames.steps.push(0);
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Frames::default());
    app.add_system_in(Phase::Input, note_frame.after(StartOfFrame));
    app.add_system_in(Phase::FixedStep, count_step);
    app
}

fn recorder(app: &mut App) -> vibe_core::ecs::Mut<'_, InputRecorder> {
    app.world_mut().resource_mut::<InputRecorder>()
}

fn frame(app: &mut App, reports: &[WindowReport]) {
    for &report in reports {
        app.world_mut().send_event(report);
    }
    app.update();
}

fn key(key: KeyCode, pressed: bool) -> WindowReport {
    WindowReport::Key { key, pressed }
}

#[test]
fn req_input_013_each_report_of_input_is_kept_with_its_frame() {
    let mut app = app();
    // Before the start: not recorded.
    frame(&mut app, &[key(KeyCode::Q, true)]);

    recorder(&mut app).start();
    assert!(recorder(&mut app).is_recording());
    let size = WindowReport::Resized {
        width: 800,
        height: 600,
    };
    let first = [
        key(KeyCode::W, true),
        size,
        WindowReport::RawMotion { x: 1.5, y: -2.25 },
    ];
    let third = [
        WindowReport::PointerEntered,
        WindowReport::PointerMoved { x: 10.0, y: 20.0 },
        WindowReport::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        },
        WindowReport::Scrolled {
            x: 0.0,
            y: -1.0,
            unit: vibe_core::ScrollUnit::Lines,
            phase: vibe_core::TouchPhase::Moved,
        },
        WindowReport::Touch {
            id: 7,
            x: 3.0,
            y: 4.0,
            phase: TouchPhase::Started,
        },
        WindowReport::Focused(false),
        WindowReport::PointerLeft,
        key(KeyCode::W, false),
    ];
    frame(&mut app, &first);
    frame(&mut app, &[]);
    frame(&mut app, &third);
    frame(&mut app, &[]);
    let recording = recorder(&mut app).stop();

    assert!(!recorder(&mut app).is_recording());
    assert_eq!(recording.frame_count(), 4);
    assert_eq!(recording.step(), FixedTime::default().step());
    assert_eq!(recording.reports(0), &[first[0], first[2]], "not the size");
    assert!(recording.reports(1).is_empty());
    assert_eq!(recording.reports(2), &third);
    assert!(recording.reports(3).is_empty());
}

#[test]
fn req_input_013_a_recorded_frame_is_one_step_and_the_clock_comes_back() {
    let step = FixedTime::default().step();
    let set = Duration::from_millis(5);

    // A clock that a test set, and the clock of the machine.
    for before in [Some(set), None] {
        let mut app = app();
        if let Some(length) = before {
            app.insert_resource(Clock::with_frames_of(length));
        }
        frame(&mut app, &[]);
        recorder(&mut app).start();
        for _ in 0..5 {
            frame(&mut app, &[]);
        }
        recorder(&mut app).stop();
        frame(&mut app, &[]);

        let frames = app.world().resource::<Frames>();
        assert_eq!(&frames.lengths[1..6], &[step; 5], "{before:?}");
        assert_eq!(&frames.steps[1..6], &[1; 5], "{before:?}");
        // After the stop, the lengths of before: those of the test, or of the machine from
        // a frame of no length.
        assert_eq!(frames.lengths[6], before.unwrap_or(Duration::ZERO));
        assert_eq!(app.world().resource::<Clock>().frame(), before);
    }
}

#[test]
fn req_input_013_start_again_starts_anew_and_stop_alone_gives_no_frames() {
    let mut app = app();
    assert_eq!(recorder(&mut app).stop().frame_count(), 0);

    recorder(&mut app).start();
    frame(&mut app, &[key(KeyCode::A, true)]);
    frame(&mut app, &[]);
    recorder(&mut app).start();
    frame(&mut app, &[key(KeyCode::B, true)]);
    let recording = recorder(&mut app).stop();

    assert_eq!(recording.frame_count(), 1);
    assert_eq!(recording.reports(0), &[key(KeyCode::B, true)]);
    // The clock of the machine comes back, though the second start saw a set clock.
    frame(&mut app, &[]);
    assert_eq!(app.world().resource::<Clock>().frame(), None);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "measures the time of 600 frames, which Miri runs far slower"
)]
fn req_input_013_without_a_window_a_recorded_frame_does_not_wait() {
    let mut app = app();
    recorder(&mut app).start();
    let start = Instant::now();
    for _ in 0..600 {
        frame(&mut app, &[WindowReport::RawMotion { x: 1.0, y: 1.0 }]);
    }
    let took = start.elapsed();
    let recording = recorder(&mut app).stop();

    assert_eq!(recording.frame_count(), 600);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn req_scene_045_the_wait_for_the_first_picture_is_no_step_of_a_recording() {
    let down = key(KeyCode::W, true);
    let up = key(KeyCode::W, false);
    let mut app = app();
    recorder(&mut app).start();
    frame(&mut app, &[down]);
    app.world_mut().insert_resource(StepsWait);
    frame(&mut app, &[key(KeyCode::Q, true)]);
    let moved = WindowReport::PointerMoved { x: 5.0, y: 6.0 };
    frame(&mut app, &[up, moved]);
    app.world_mut().remove_resource::<StepsWait>();
    frame(&mut app, &[key(KeyCode::E, true)]);
    let recording = recorder(&mut app).stop();
    assert_eq!(recording.frame_count(), 2);
    assert_eq!(recording.reports(0), &[down]);
    assert_eq!(recording.reports(1), &[up, moved, key(KeyCode::E, true)]);

    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
    app.world_mut().insert_resource(StepsWait);
    let played = |app: &App| app.world().resource::<InputPlayer>().frames_played();
    for _ in 0..3 {
        frame(&mut app, &[]);
        assert_eq!(played(&app), 0);
    }
    app.world_mut().remove_resource::<StepsWait>();
    frame(&mut app, &[]);
    assert_eq!(played(&app), 1);
    frame(&mut app, &[]);
    assert!(app.world().resource::<InputPlayer>().has_ended());
}
