//! The crate alone, without `vibe-core`: what it has for the core of the engine, and the
//! component that brings another (REQ-CORE-017).

use vibe_ecs::engine::{children_by_hand, EngineWorld, Systems};
use vibe_ecs::{
    component, component_with, event, resource, Children, Parent, Query, ResMut, SystemOrder, World,
};

#[derive(Default, Debug, PartialEq)]
struct Shadow(u32);
component!(Shadow);

struct Body;
component_with!(Body, Shadow);

struct Hit;
event!(Hit);

#[derive(Default)]
struct Log(Vec<&'static str>);
resource!(Log);

fn first(mut log: ResMut<Log>) {
    log.0.push("first");
}

fn second(mut log: ResMut<Log>) {
    log.0.push("second");
}

fn count(bodies: Query<&Body>, mut log: ResMut<Log>) {
    if bodies.iter().count() == 1 {
        log.0.push("one body");
    }
}

#[test]
fn req_core_017_a_component_brings_the_one_that_it_was_declared_with() {
    let mut world = World::new();

    let alone = world.spawn(Body);
    let with_its_own = world.spawn((Body, Shadow(7)));
    let later = world.spawn_empty();
    world.insert(later, Body);

    assert_eq!(world.get::<Shadow>(alone), Some(&Shadow(0)));
    assert_eq!(world.get::<Shadow>(with_its_own), Some(&Shadow(7)));
    assert_eq!(world.get::<Shadow>(later), Some(&Shadow(0)));
}

#[test]
fn req_core_017_systems_run_in_the_order_that_they_ask_for() {
    let mut world = World::new();
    world.insert_resource(Log::default());
    let mut systems = Systems::default();
    systems.add(second.after(first));
    systems.add(first);

    systems.prepare(&mut world, false).expect("an order");
    systems.run(&mut world);

    assert_eq!(world.resource::<Log>().0, ["first", "second"]);
    assert_eq!(systems.names().len(), 2);
}

#[test]
fn req_core_017_a_system_is_run_on_a_world_directly() {
    let mut world = World::new();
    world.insert_resource(Log::default());
    world.spawn(Body);

    world.run_kept(count);

    assert_eq!(world.resource::<Log>().0, ["one body"]);
}

#[test]
fn req_core_017_a_list_of_events_keeps_two_rounds() {
    let mut world = World::new();
    assert!(!world.has_event_list::<Hit>());

    world.add_event_list::<Hit>();
    world.add_event_list::<Hit>();
    assert!(world.has_event_list::<Hit>());

    world.send_event(Hit);
    world.end_round_of_events::<Hit>();
    assert_eq!(world.event_count::<Hit>(), 1);
    world.end_round_of_events::<Hit>();
    assert_eq!(world.event_count::<Hit>(), 0);
}

#[test]
fn req_core_017_the_records_of_removals_are_counted_and_dropped() {
    let mut world = World::new();
    let entity = world.spawn(Body);
    assert_eq!(world.records_of_removals(), 0);

    world.despawn(entity);
    assert_eq!(world.records_of_removals(), 2);

    world.end_round_of_removals();
    world.end_round_of_removals();
    assert_eq!(world.records_of_removals(), 0);
}

#[test]
fn req_core_017_a_list_of_children_can_be_written_by_hand_for_a_test() {
    let mut world = World::new();
    let root = world.spawn_empty();
    let child = world.spawn(Parent(root));
    let gone = world.spawn_empty();
    world.despawn(gone);

    world.insert(root, children_by_hand(vec![gone, child, child]));

    let listed: Vec<_> = world
        .get::<Children>(root)
        .expect("a list")
        .iter()
        .copied()
        .collect();
    assert_eq!(listed, [gone, child, child]);
}
