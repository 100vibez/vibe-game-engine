//! Each reader gets each removal of a component once, though the records of removals are
//! dropped (REQ-CORE-009, criteria 4 and 9). The frames are those of the tests of events
//! (REQ-CORE-012), which are dropped by the same rule.

use std::time::Duration;
use vibe_core::ecs::{Commands, Entity, Query, RemovedComponents, ResMut, With};
use vibe_core::{component, resource, App, Clock, FixedTime, Phase};

struct Health(#[allow(dead_code)] u32);
component!(Health);

/// The entities that were removed, in their order, and those that each reader was given.
#[derive(Default)]
struct Seen {
    removed: Vec<Entity>,
    first: Vec<Entity>,
    second: Vec<Entity>,
}
resource!(Seen);

/// Removes the entity that has `Health`, and makes the next one.
fn replace(alive: Query<Entity, With<Health>>, mut commands: Commands, mut seen: ResMut<Seen>) {
    for entity in alive.iter() {
        commands.despawn(entity);
        seen.removed.push(entity);
    }
    commands.spawn(Health(1));
}

fn read_first(mut gone: RemovedComponents<Health>, mut seen: ResMut<Seen>) {
    seen.first.extend(gone.read());
}

fn read_second(mut gone: RemovedComponents<Health>, mut seen: ResMut<Seen>) {
    seen.second.extend(gone.read());
}

const STEP: Duration = Duration::from_millis(10);

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.world_mut().resource_mut::<FixedTime>().set_step(STEP);
    app
}

/// Runs one frame of the given length.
fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

#[test]
fn req_core_009_readers_of_every_frame_get_each_removal_once() {
    let mut app = app();
    app.add_system_in(Phase::Input, read_first);
    app.add_system_in(Phase::Update, replace);
    app.add_system_in(Phase::Draw, read_second);

    for _ in 0..8 {
        frame(&mut app, STEP);
    }

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.removed.len(), 7);
    assert_eq!(seen.second, seen.removed);
    // The first reader runs before the removal of the last frame.
    assert_eq!(seen.first, seen.removed[..6]);
}

#[test]
fn req_core_009_a_removal_of_the_fixed_step_reaches_a_reader_of_update() {
    let mut app = app();
    app.add_system_in(Phase::FixedStep, replace);
    app.add_system(read_first);

    // Three steps in one frame, then frames with none, then one step.
    frame(&mut app, STEP * 3);
    for _ in 0..5 {
        frame(&mut app, STEP / 10);
    }
    frame(&mut app, STEP);

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.removed.len(), 3);
    assert_eq!(seen.first, seen.removed);
}

#[test]
fn req_core_009_a_reader_of_the_fixed_step_gets_each_removal_once() {
    let mut app = app();
    app.add_system(replace);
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
    assert_eq!(seen.removed.len(), 97);
    // The fixed step runs before the removal of the last frame.
    assert_eq!(seen.first, seen.removed[..96]);
}
