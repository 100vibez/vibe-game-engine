//! The clock of the frame and what the window reported (REQ-CORE-013).

use std::time::Duration;
use vibe_core::ecs::{Events, IntoSystemConfigs, Res, ResMut};
use vibe_core::{resource, App, Clock, PendingResize, Phase, StartOfFrame, Time, WindowReport};

#[derive(Default)]
struct Deltas(Vec<Duration>);
resource!(Deltas);

fn record(time: Res<Time>, mut deltas: ResMut<Deltas>) {
    deltas.0.push(time.delta());
}

fn run(frames: &[u64]) -> (Vec<Duration>, Duration, u64) {
    let mut app = App::new();
    app.insert_resource(Deltas::default());
    // In the first phase, after the systems of the engine that start the frame.
    app.add_system_in(Phase::Input, record.after(StartOfFrame));
    for millis in frames {
        app.world_mut()
            .resource_mut::<Clock>()
            .set_frame(Duration::from_millis(*millis));
        app.update();
    }
    let time = app.world().resource::<Time>();
    (
        app.world().resource::<Deltas>().0.clone(),
        time.elapsed(),
        time.frame_count(),
    )
}

#[test]
fn req_core_013_a_system_writes_the_time_first_in_the_frame() {
    let mut app = App::new();
    let systems = app.systems();
    assert!(systems[0].1[0].ends_with("advance_time"), "{systems:?}");

    let (deltas, elapsed, frames) = run(&[16, 33, 7]);

    // A system of the first phase reads the time of this frame, not of the one before.
    let millis = Duration::from_millis;
    assert_eq!(deltas, [millis(16), millis(33), millis(7)]);
    assert_eq!(elapsed, millis(56));
    assert_eq!(frames, 3);
}

#[test]
fn req_core_013_a_test_sets_the_length_of_each_frame_and_two_runs_are_the_same() {
    let frames = [16, 16, 40, 1, 100];

    assert_eq!(run(&frames), run(&frames));
}

#[test]
fn req_core_013_a_clock_made_with_a_length_gives_it_to_every_frame() {
    let mut app = App::new();
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));

    for _ in 0..3 {
        app.update();
    }

    let time = app.world().resource::<Time>();
    assert_eq!(time.delta(), Duration::from_millis(20));
    assert_eq!(time.elapsed(), Duration::from_millis(60));
}

#[test]
fn req_core_013_a_frame_is_cut_to_the_upper_limit() {
    assert_eq!(Clock::default().max_frame(), Duration::from_millis(250));
    let (deltas, elapsed, _) = run(&[250, 251, 5000]);
    assert_eq!(deltas, [Duration::from_millis(250); 3]);
    assert_eq!(elapsed, Duration::from_millis(750));

    let mut app = App::new();
    let mut clock = app.world_mut().resource_mut::<Clock>();
    clock.set_max_frame(Duration::from_millis(50));
    clock.set_frame(Duration::from_secs(1));
    app.update();
    assert_eq!(
        app.world().resource::<Time>().delta(),
        Duration::from_millis(50)
    );
}

#[test]
fn req_core_013_without_a_set_length_the_clock_of_the_machine_is_read() {
    let mut app = App::new();

    app.update();
    assert_eq!(app.world().resource::<Time>().delta(), Duration::ZERO);

    std::thread::sleep(Duration::from_millis(5));
    app.update();
    let delta = app.world().resource::<Time>().delta();
    assert!(delta >= Duration::from_millis(5), "{delta:?}");
    assert!(delta <= Duration::from_millis(250), "{delta:?}");
}

#[test]
fn req_core_013_a_new_size_of_the_window_reaches_the_renderer_as_a_resource() {
    let mut app = App::new();
    assert!(!app.world().contains_resource::<PendingResize>());

    app.world_mut()
        .resource_mut::<Events<WindowReport>>()
        .send(WindowReport::Resized {
            width: 800,
            height: 600,
        });
    app.update();

    let size = app.world().resource::<PendingResize>();
    assert_eq!((size.0, size.1), (800, 600));
}
