//! The fixed step of the frame (REQ-CORE-002).

use std::time::Duration;
use vibe_core::ecs::{Res, ResMut};
use vibe_core::{resource, App, Clock, FixedTime, Phase, Time};

#[derive(Default)]
struct Steps(u32);
resource!(Steps);

#[derive(Default)]
struct Deltas {
    fixed: Vec<Duration>,
    frame: Vec<Duration>,
}
resource!(Deltas);

fn count(mut steps: ResMut<Steps>) {
    steps.0 += 1;
}

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Steps::default());
    app.add_system_in(Phase::FixedStep, count);
    // These tests use frames of any length.
    app.world_mut()
        .resource_mut::<Clock>()
        .set_max_frame(Duration::MAX);
    app
}

/// Runs one frame of the given length.
fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

fn steps(app: &App) -> u32 {
    app.world().resource::<Steps>().0
}

#[test]
fn req_core_002_the_fixed_step_runs_sixty_times_in_a_second_at_any_frame_rate() {
    for frames_per_second in [30_u32, 60, 144, 1000] {
        let mut app = app();
        for _ in 0..frames_per_second {
            frame(&mut app, Duration::from_secs(1) / frames_per_second);
        }
        let steps = steps(&app);
        assert!(
            (59..=61).contains(&steps),
            "{steps} steps at {frames_per_second} frames per second"
        );
    }
}

#[test]
fn req_core_002_a_frame_shorter_than_a_step_runs_no_step_and_its_time_is_kept() {
    let mut app = app();
    let step = app.world().resource::<FixedTime>().step();

    frame(&mut app, step / 2);
    assert_eq!(steps(&app), 0);
    frame(&mut app, step / 2);
    assert_eq!(steps(&app), 1);
}

#[test]
fn req_core_002_a_long_frame_runs_the_largest_number_of_steps_and_drops_the_rest() {
    let mut app = app();
    assert_eq!(app.world().resource::<FixedTime>().max_steps(), 8);

    frame(&mut app, Duration::from_secs(5));
    assert_eq!(steps(&app), 8);
    assert_eq!(app.world().resource::<FixedTime>().interpolation(), 0.0);

    // Nothing of the long frame is left for later frames.
    frame(&mut app, Duration::ZERO);
    assert_eq!(steps(&app), 8);

    app.world_mut().resource_mut::<FixedTime>().set_max_steps(2);
    frame(&mut app, Duration::from_secs(5));
    assert_eq!(steps(&app), 10);
}

#[test]
fn req_core_002_a_system_of_the_fixed_step_reads_the_step_as_the_time_of_the_frame() {
    fn fixed(time: Res<Time>, mut deltas: ResMut<Deltas>) {
        deltas.fixed.push(time.delta());
    }
    fn every_frame(time: Res<Time>, mut deltas: ResMut<Deltas>) {
        deltas.frame.push(time.delta());
    }
    let mut app = App::new();
    app.insert_resource(Deltas::default());
    app.add_system_in(Phase::FixedStep, fixed);
    app.add_system(every_frame);
    let step = Duration::from_millis(10);
    app.world_mut().resource_mut::<FixedTime>().set_step(step);

    let long = Duration::from_millis(35);
    frame(&mut app, long);
    frame(&mut app, Duration::from_millis(1));

    let deltas = app.world().resource::<Deltas>();
    assert_eq!(deltas.fixed, [step, step, step]);
    assert_eq!(deltas.frame, [long, Duration::from_millis(1)]);
}

#[test]
fn req_core_002_the_place_between_two_steps_is_known_to_systems_that_draw() {
    let mut app = app();
    let step = Duration::from_millis(10);
    app.world_mut().resource_mut::<FixedTime>().set_step(step);

    frame(&mut app, Duration::from_millis(15));
    assert_eq!(steps(&app), 1);
    let between = app.world().resource::<FixedTime>().interpolation();
    assert!((between - 0.5).abs() < 1e-6, "{between}");

    frame(&mut app, Duration::from_millis(3));
    assert_eq!(steps(&app), 1);
    let between = app.world().resource::<FixedTime>().interpolation();
    assert!((between - 0.8).abs() < 1e-6, "{between}");
}
