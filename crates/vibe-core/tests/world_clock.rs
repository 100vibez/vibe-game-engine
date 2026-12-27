//! The time of the world (REQ-CORE-035).

use std::time::Duration;
use vibe_core::ecs::{Res, ResMut};
use vibe_core::{hold_time, resource, App, Clock, FixedTime, Phase, Time, WorldClock};

const STEP: Duration = Duration::from_millis(10);

#[derive(Default)]
struct Read(Vec<Duration>);
resource!(Read);

fn read(clock: Res<WorldClock>, mut read: ResMut<Read>) {
    read.0.push(clock.now());
}

/// An app whose fixed step is [`STEP`], with a system of that phase that reads the clock.
fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Read::default());
    app.add_system_in(Phase::FixedStep, read);
    app.world_mut().resource_mut::<FixedTime>().set_step(STEP);
    app
}

/// Runs one frame of the given length.
fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

fn now(app: &App) -> Duration {
    app.world().resource::<WorldClock>().now()
}

fn drawn(app: &App) -> Duration {
    let world = app.world();
    world
        .resource::<WorldClock>()
        .drawn(world.resource::<FixedTime>())
}

fn clock(app: &mut App) -> impl std::ops::DerefMut<Target = WorldClock> + '_ {
    app.world_mut().resource_mut::<WorldClock>()
}

fn millis(time: u64) -> Duration {
    Duration::from_millis(time)
}

/// Whether two times are within a microsecond: what is between two steps is rounded.
fn close(a: Duration, b: Duration) -> bool {
    a.abs_diff(b) < Duration::from_micros(1)
}

#[test]
fn req_core_035_the_clock_moves_by_one_step_before_the_systems_of_each_step() {
    let mut app = app();
    assert_eq!(now(&app), Duration::ZERO);

    frame(&mut app, millis(35));
    assert_eq!(
        app.world().resource::<Read>().0,
        [millis(10), millis(20), millis(30)]
    );
    // Half a step is left: no step, and the clock stands.
    frame(&mut app, millis(4));
    assert_eq!(now(&app), millis(30));
}

#[test]
fn req_core_035_the_same_steps_give_the_same_time_at_any_frame_rate() {
    let mut times = Vec::new();
    for length in [2, 5, 20] {
        let mut app = app();
        for _ in 0..200 / length {
            frame(&mut app, millis(length));
        }
        times.push(now(&app));
    }
    assert_eq!(times, [millis(200); 3]);
}

#[test]
fn req_core_035_time_that_no_step_used_is_not_in_the_clock() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<Clock>()
        .set_max_frame(Duration::MAX);

    // At most eight steps in a frame; the rest of its time is dropped.
    frame(&mut app, Duration::from_secs(5));
    assert_eq!(now(&app), STEP * 8);

    // Nor does it move while the time of the game is held.
    hold_time(app.world_mut(), true);
    frame(&mut app, millis(50));
    assert_eq!(now(&app), STEP * 8);
}

#[test]
fn req_core_035_a_stopped_clock_stands_while_the_steps_and_the_program_go_on() {
    let mut app = app();
    frame(&mut app, millis(20));
    clock(&mut app).pause();
    assert!(clock(&mut app).is_paused());

    frame(&mut app, millis(30));
    assert_eq!(now(&app), millis(20));
    assert_eq!(app.world().resource::<Read>().0.len(), 5);
    assert_eq!(app.world().resource::<Time>().elapsed(), millis(50));

    clock(&mut app).resume();
    frame(&mut app, millis(10));
    assert_eq!(now(&app), millis(30));
}

#[test]
fn req_core_035_a_saved_time_set_in_another_app_gives_the_same_times_as_a_run_that_went_on() {
    let mut whole = app();
    frame(&mut whole, millis(40));
    let saved = now(&whole);
    frame(&mut whole, millis(30));

    let mut later = app();
    frame(&mut later, millis(10));
    clock(&mut later).set(saved);
    assert_eq!((now(&later), drawn(&later)), (saved, saved));
    frame(&mut later, millis(30));

    let last = |app: &App| app.world().resource::<Read>().0[..].to_vec();
    assert_eq!(last(&whole)[4..], last(&later)[1..]);

    // Back to an earlier time as well.
    clock(&mut later).set(millis(5));
    frame(&mut later, millis(10));
    assert_eq!(now(&later), millis(15));
}

#[test]
fn req_core_035_the_time_of_the_picture_is_between_the_last_two_steps() {
    let mut app = app();
    frame(&mut app, millis(25));
    assert_eq!(now(&app), millis(20));
    assert!(close(drawn(&app), millis(15)), "{:?}", drawn(&app));
    frame(&mut app, millis(3));
    assert!(close(drawn(&app), millis(18)), "{:?}", drawn(&app));
}

#[test]
fn req_core_035_the_time_of_the_picture_never_goes_back_when_the_clock_stops_and_goes_on() {
    let mut app = app();
    let mut last = Duration::ZERO;
    for number in 0..60 {
        match number {
            20 => clock(&mut app).pause(),
            40 => clock(&mut app).resume(),
            _ => {}
        }
        frame(&mut app, millis(7));
        let drawn = drawn(&app);
        assert!(drawn >= last, "frame {number}: {drawn:?} after {last:?}");
        // One frame moves the picture by its own length at most.
        assert!(
            drawn <= last + millis(7) + Duration::from_micros(1),
            "frame {number}"
        );
        last = drawn;
    }
}
