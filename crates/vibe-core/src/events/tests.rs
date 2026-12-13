//! How many records of removed components the world keeps (REQ-CORE-009, criterion 9).
//! The tests are here because only the crate can count the records.

use std::time::Duration;

use crate::ecs::{Changed, Entity, World};
use crate::{component, App, Clock, FixedTime, GlobalTransform, Transform};

struct Health(#[allow(dead_code)] u32);
component!(Health);

const STEP: Duration = Duration::from_millis(10);

/// An app whose fixed step is as long as the frames that [`frame`] runs.
fn app() -> App {
    let mut app = App::new();
    app.world_mut().resource_mut::<FixedTime>().set_step(STEP);
    app
}

/// Runs one frame of the given length.
fn frame(app: &mut App, length: Duration) {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

/// The records of removals that the world has, of all component types.
fn records(world: &mut World) -> usize {
    let lists = world.library_mut().removed_components().iter();
    lists.map(|(_, records)| records.len()).sum()
}

/// Makes an entity with three components and removes it: three records.
fn remove_one(world: &mut World) {
    let entity = world.spawn((Health(1), Transform::default()));
    assert!(world.get::<GlobalTransform>(entity).is_some());
    assert!(world.despawn(entity));
}

#[test]
fn req_core_009_a_record_of_a_removal_is_dropped_two_frames_after_it() {
    let mut app = app();
    remove_one(app.world_mut());
    assert_eq!(records(app.world_mut()), 3);

    frame(&mut app, STEP);
    frame(&mut app, STEP);
    assert_eq!(records(app.world_mut()), 3, "the readers of two rounds");
    frame(&mut app, STEP);

    assert_eq!(records(app.world_mut()), 0);
}

#[test]
fn req_core_009_the_records_do_not_grow_with_the_number_of_frames() {
    let mut app = app();

    for _ in 0..1000 {
        remove_one(app.world_mut());
        frame(&mut app, STEP);
        assert!(records(app.world_mut()) <= 6);
    }
}

/// The cost that REQ-CORE-012 states for events: while the fixed step does not run, a
/// system of it has not had its turn, and the records are kept for it.
#[test]
fn req_core_009_the_records_are_kept_while_the_fixed_step_does_not_run() {
    let mut app = app();
    frame(&mut app, STEP);

    for _ in 0..5 {
        remove_one(app.world_mut());
        frame(&mut app, STEP / 10);
    }
    assert_eq!(records(app.world_mut()), 15);

    frame(&mut app, STEP);
    frame(&mut app, STEP);
    frame(&mut app, STEP);
    assert_eq!(records(app.world_mut()), 0);
}

/// Code that reads the world outside a system sees as changed what it saw before the
/// records were dropped: the drop moves no start of its own.
#[test]
fn req_core_009_dropping_the_records_leaves_what_the_world_reads_as_changed() {
    let mut world = World::new();
    let entity = world.spawn(Health(1));

    world.end_round_of_removals();
    world.end_round_of_removals();

    let mut changed = world.query_filtered::<Entity, Changed<Health>>();
    assert_eq!(changed.iter(&world).collect::<Vec<Entity>>(), [entity]);
}
