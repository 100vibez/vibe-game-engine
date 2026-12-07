//! Events of an app (REQ-CORE-012).

use std::time::Duration;
use vibe_core::ecs::{EventReader, EventWriter, Events, IntoSystemConfigs, ResMut};
use vibe_core::{event, resource, App, Clock, FixedTime, Phase};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Hit(u32);
event!(Hit);

struct NeverAdded;
event!(NeverAdded);

/// The events that each reader got, and the number of the next event to send.
#[derive(Default)]
struct Seen {
    first: Vec<u32>,
    second: Vec<u32>,
    next: u32,
}
resource!(Seen);

fn send(mut hits: EventWriter<Hit>, mut seen: ResMut<Seen>) {
    hits.send(Hit(seen.next));
    seen.next += 1;
}

fn read_first(mut hits: EventReader<Hit>, mut seen: ResMut<Seen>) {
    seen.first.extend(hits.read().map(|hit| hit.0));
}

fn read_second(mut hits: EventReader<Hit>, mut seen: ResMut<Seen>) {
    seen.second.extend(hits.read().map(|hit| hit.0));
}

const STEP: Duration = Duration::from_millis(10);

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.add_event::<Hit>();
    app.world_mut().resource_mut::<FixedTime>().set_step(STEP);
    app
}

/// Runs one frame of the given length.
fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

fn sent(app: &App) -> Vec<u32> {
    (0..app.world().resource::<Seen>().next).collect()
}

#[test]
fn req_core_012_adding_an_event_type_twice_is_the_same_as_adding_it_once() {
    let mut app = app();
    app.world_mut().resource_mut::<Events<Hit>>().send(Hit(7));

    app.add_event::<Hit>();

    assert_eq!(app.world().resource::<Events<Hit>>().len(), 1);
}

#[test]
fn req_core_012_each_reader_gets_each_event_once_before_and_after_the_sender() {
    let mut app = app();
    app.add_system(read_first.before(send));
    app.add_system(send);
    app.add_system(read_second.after(send));

    for _ in 0..5 {
        frame(&mut app, STEP);
    }

    // The reader before the sender gets the event of a frame in the next frame.
    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.second, [0, 1, 2, 3, 4]);
    assert_eq!(seen.first, [0, 1, 2, 3]);
}

#[test]
fn req_core_012_readers_in_other_phases_get_each_event_once() {
    let mut app = app();
    app.add_system_in(Phase::Input, read_first);
    app.add_system_in(Phase::Update, send);
    app.add_system_in(Phase::Draw, read_second);

    for _ in 0..6 {
        frame(&mut app, STEP);
    }

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.second, [0, 1, 2, 3, 4, 5]);
    assert_eq!(seen.first, [0, 1, 2, 3, 4]);
}

#[test]
fn req_core_012_an_event_is_dropped_two_frames_after_it_was_sent() {
    let mut app = app();
    app.world_mut().resource_mut::<Events<Hit>>().send(Hit(1));

    frame(&mut app, STEP);
    frame(&mut app, STEP);
    frame(&mut app, STEP);

    assert_eq!(app.world().resource::<Events<Hit>>().len(), 0);
}

#[test]
fn req_core_012_the_list_does_not_grow_with_the_number_of_frames() {
    let mut app = app();
    app.add_system(send);
    app.add_system(read_first);

    for _ in 0..1000 {
        frame(&mut app, STEP);
        assert!(app.world().resource::<Events<Hit>>().len() <= 2);
    }
    // The reader may run before the sender, and then the last event is not read yet.
    assert!(app.world().resource::<Seen>().first.len() >= 999);
}

#[test]
fn req_core_012_an_event_of_the_fixed_step_reaches_a_reader_of_update() {
    let mut app = app();
    app.add_system_in(Phase::FixedStep, send);
    app.add_system(read_first);

    // Three steps in one frame, then frames with none, then one step.
    frame(&mut app, STEP * 3);
    for _ in 0..5 {
        frame(&mut app, STEP / 10);
    }
    frame(&mut app, STEP);

    assert_eq!(app.world().resource::<Seen>().first, sent(&app));
    assert_eq!(sent(&app).len(), 4);
}

#[test]
fn req_core_012_a_reader_of_the_fixed_step_gets_each_event_once() {
    let mut app = app();
    app.add_system(send);
    app.add_system_in(Phase::FixedStep, read_first);

    // Ten frames to a step: the reader runs in one frame of ten.
    for _ in 0..95 {
        frame(&mut app, STEP / 10);
    }
    // Several steps in a frame, and one step in a frame.
    frame(&mut app, STEP * 4);
    frame(&mut app, STEP);
    frame(&mut app, STEP);

    let seen = app.world().resource::<Seen>();
    // The fixed step runs before the sender, so the event of the last frame is not read yet.
    assert_eq!(seen.first.len(), sent(&app).len() - 1);
    assert_eq!(seen.first, sent(&app)[..seen.first.len()]);
    assert!(app.world().resource::<Events<Hit>>().len() <= 3);
}

#[test]
fn req_core_012_a_system_with_an_event_type_that_was_not_added_fails_at_the_first_update() {
    fn listen(mut never: EventReader<NeverAdded>) {
        never.clear();
    }
    let mut app = App::new();
    app.add_system(listen);

    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.update()))
        .expect_err("the event type was not added");

    let message = panic.downcast_ref::<String>().expect("the error is a text");
    assert!(message.contains("NeverAdded"), "{message}");
    assert!(message.contains("listen"), "{message}");
    assert!(message.contains("App::add_event"), "{message}");
}

#[test]
fn req_core_012_a_writer_of_an_event_type_that_was_not_added_fails_too() {
    fn shout(mut never: EventWriter<NeverAdded>) {
        never.send(NeverAdded);
    }
    let mut app = App::new();
    app.add_system_in(Phase::Derive, shout);

    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.update()))
        .expect_err("the event type was not added");

    let message = panic.downcast_ref::<String>().expect("the error is a text");
    assert!(message.contains("the phase Derive cannot run"), "{message}");
    assert!(message.contains("NeverAdded"), "{message}");
}
