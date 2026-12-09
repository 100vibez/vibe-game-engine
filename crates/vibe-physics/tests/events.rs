//! Collision events are sent, delivered once and dropped (REQ-PHYS-001, REQ-PHYS-014).
#![cfg(feature = "3d")]

use glam::Vec3;
use std::time::Duration;
use vibe_core::ecs::{Entity, EventReader, ResMut, SystemOrder};
use vibe_core::{resource, App, Clock, FixedTime, Phase, Transform};
use vibe_physics::advanced::rapier3d::na::Vector3;
use vibe_physics::prelude::*;

/// What two readers got: one that runs before the fixed step and one that runs after it.
#[derive(Default)]
struct Heard {
    started_before: Vec<CollisionStarted>,
    started_after: u32,
    stopped_before: Vec<CollisionStopped>,
    stopped_after: u32,
    /// Events of both kinds that the reader after the step got in the last frame.
    in_the_last_frame: u32,
}
resource!(Heard);

fn hear_before(
    mut started: EventReader<CollisionStarted>,
    mut stopped: EventReader<CollisionStopped>,
    mut heard: ResMut<Heard>,
) {
    heard.started_before.extend(started.read().cloned());
    heard.stopped_before.extend(stopped.read().cloned());
}

fn hear_after(
    mut started: EventReader<CollisionStarted>,
    mut stopped: EventReader<CollisionStopped>,
    mut heard: ResMut<Heard>,
) {
    let (started, stopped) = (started.read().count() as u32, stopped.read().count() as u32);
    heard.started_after += started;
    heard.stopped_after += stopped;
    heard.in_the_last_frame = started + stopped;
}

fn app(config: PhysicsConfig) -> App {
    let mut app = App::new();
    app.add_plugin(PhysicsPluginWithConfig::new(config));
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Input, hear_before);
    app.add_system_in(Phase::Update, hear_after);
    app
}

fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

fn step(app: &App) -> Duration {
    app.world().resource::<FixedTime>().step()
}

/// Runs frames that have one fixed step each, with a frame that has none after each.
fn steps_with_empty_frames_between(app: &mut App, count: u32) {
    let step = step(app);
    for _ in 0..count {
        frame(app, step);
        frame(app, Duration::ZERO);
    }
}

fn queued(app: &App) -> (usize, usize) {
    let world = app.world();
    (
        world.event_count::<CollisionStarted>(),
        world.event_count::<CollisionStopped>(),
    )
}

#[test]
fn req_phys_014_a_contact_that_starts_and_stops_gives_one_event_of_each_to_every_reader() {
    let mut app = app(PhysicsConfig::default());
    let world = app.world_mut();
    let floor = world.spawn((
        Transform::default(),
        RigidBodyType::Static,
        Collider::cuboid(5.0, 0.5, 5.0),
    ));
    // The ball starts 0.2 m over the floor.
    let ball = world.spawn((
        Transform::from_xyz(0.0, 1.2, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));

    // The frames without a step between are those of criterion 6: the reader that runs
    // before the step gets the event in a frame in which no step ran.
    steps_with_empty_frames_between(&mut app, 60);

    let heard = app.world().resource::<Heard>();
    assert_eq!(heard.started_before.len(), 1);
    assert_eq!(heard.started_after, 1);
    assert_eq!((heard.stopped_before.len(), heard.stopped_after), (0, 0));
    let event = &heard.started_before[0];
    assert_eq!(event.other(floor), Some(ball));
    assert!(!event.is_sensor_collision());
    assert_eq!(queued(&app), (0, 0));

    // A push upwards takes the ball off the floor.
    app.world_mut()
        .insert(ball, ExternalImpulse::linear(Vec3::Y * 5.0));
    steps_with_empty_frames_between(&mut app, 20);

    let heard = app.world().resource::<Heard>();
    assert_eq!(heard.stopped_before.len(), 1);
    assert_eq!(heard.stopped_after, 1);
    assert_eq!(heard.stopped_before[0].other(ball), Some(floor));
    assert_eq!((heard.started_before.len(), heard.started_after), (1, 1));
    assert_eq!(queued(&app), (0, 0));
}

/// Whether the body of `Hopper` is inside the sensor now.
#[derive(Default)]
struct Hopper {
    entity: Option<Entity>,
    inside: bool,
}
resource!(Hopper);

/// Moves the body into the sensor and out of it, once in each fixed step.
fn hop(mut hopper: ResMut<Hopper>, mut physics: ResMut<PhysicsWorld>) {
    let handle = hopper.entity.and_then(|entity| physics.body_handle(entity));
    // In the first step the body is not made yet.
    let Some(body) = handle.and_then(|handle| physics.bodies_mut().get_mut(handle)) else {
        return;
    };
    hopper.inside = !hopper.inside;
    let x = if hopper.inside { 0.0 } else { 10.0 };
    body.set_translation(Vector3::new(x, 0.0, 0.0), true);
}

fn app_with_a_hopper() -> App {
    let mut app = app(PhysicsConfig::default().with_gravity(Vec3::ZERO));
    app.insert_resource(Hopper::default());
    app.add_system_in(Phase::FixedStep, hop.before(physics_step));
    let world = app.world_mut();
    world.spawn((
        Transform::default(),
        Collider::cuboid(1.0, 1.0, 1.0).sensor(),
    ));
    let body = world.spawn((
        Transform::from_xyz(10.0, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    world.resource_mut::<Hopper>().entity = Some(body);
    app
}

#[test]
fn req_phys_014_the_queues_stay_short_after_a_thousand_contacts() {
    let mut app = app_with_a_hopper();
    let step = step(&app);
    let mut longest = 0;
    for _ in 0..2001 {
        frame(&mut app, step);
        let (started, stopped) = queued(&app);
        longest = longest.max(started).max(stopped);
    }

    let heard = app.world().resource::<Heard>();
    assert_eq!(heard.started_after, 1000);
    assert_eq!(heard.stopped_after, 1000);
    assert_eq!(heard.started_before.len(), 1000);
    assert!(heard
        .started_before
        .iter()
        .all(|event| event.sensor_a != event.sensor_b));
    assert!(longest <= 2, "a queue held {longest} events");
}

#[test]
fn req_phys_014_the_events_of_every_step_of_a_frame_are_delivered() {
    let mut app = app_with_a_hopper();
    let step = step(&app);
    frame(&mut app, step);
    frame(&mut app, step);

    // A frame of three steps: out, in and out again.
    frame(&mut app, step * 3);

    assert_eq!(app.world().resource::<Heard>().in_the_last_frame, 3);
}
