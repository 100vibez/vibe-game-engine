//! A game declares its ECS types and writes systems with names of the engine only
//! (REQ-CORE-006). This file imports nothing of the library under the engine.

use std::marker::PhantomData;

use vibe_engine::core::App;
use vibe_engine::ecs::{Added, EventReader, EventWriter};
use vibe_engine::prelude::*;

#[derive(Debug, PartialEq)]
struct Health(u32);
component!(Health);

struct Poison(u32);
resource!(Poison);

struct Hurt(u32);
event!(Hurt);

/// A component with a parameter.
struct Slot<T>(PhantomData<T>, u32);
component!(<T> Slot<T>);

/// A resource with a parameter. One type is a component or a resource, not both.
struct Shelf<T>(PhantomData<T>, u32);
resource!(<T> Shelf<T>);

#[derive(Default)]
struct Seen {
    hurts: Vec<u32>,
    new_entities: usize,
}
resource!(Seen);

fn poison(poison: Res<Poison>, mut healths: Query<&mut Health>, mut hurts: EventWriter<Hurt>) {
    for mut health in &mut healths {
        health.0 -= poison.0;
        hurts.send(Hurt(poison.0));
    }
}

fn watch(
    mut seen: ResMut<Seen>,
    mut hurts: EventReader<Hurt>,
    new_entities: Query<Entity, Added<Health>>,
) {
    seen.hurts.extend(hurts.read().map(|hurt| hurt.0));
    seen.new_entities += new_entities.iter().count();
}

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Poison(3));
    app.insert_resource(Seen::default());
    app.add_event::<Hurt>();
    app
}

#[test]
fn req_core_006_a_component_and_a_resource_of_a_game_work_in_a_system() {
    let mut app = app();
    let hero = app.world_mut().spawn(Health(10));
    app.add_system((poison, watch).chain());

    app.update();

    assert_eq!(app.world().get::<Health>(hero), Some(&Health(7)));
}

#[test]
fn req_core_006_an_event_of_a_game_is_sent_and_read() {
    let mut app = app();
    app.world_mut().spawn(Health(10));
    app.world_mut().spawn(Health(20));
    app.add_system((poison, watch).chain());

    app.update();

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.hurts, [3, 3]);
    assert_eq!(seen.new_entities, 2);
}

#[test]
fn req_core_006_a_type_with_a_parameter_is_a_component_or_a_resource() {
    let mut app = app();
    let entity = app.world_mut().spawn(Slot::<u8>(PhantomData, 4));
    app.insert_resource(Shelf::<String>(PhantomData, 5));

    assert_eq!(
        app.world().get::<Slot<u8>>(entity).map(|slot| slot.1),
        Some(4)
    );
    assert_eq!(app.world().resource::<Shelf<String>>().1, 5);
    // The same type with another parameter is another component.
    assert!(app.world().get::<Slot<u16>>(entity).is_none());
}

#[test]
fn req_core_006_a_component_declared_by_the_engine_is_the_same_kind_of_thing() {
    // A type of the engine and a type of the game on one entity, in one query.
    let mut app = app();
    app.world_mut()
        .spawn((Health(1), vibe_engine::core::Transform::default()));
    app.world_mut().spawn(Health(2));

    let mut query = app
        .world_mut()
        .query_filtered::<&Health, With<vibe_engine::core::Transform>>();
    let found: Vec<&Health> = query.iter(app.world()).collect();

    assert_eq!(found, [&Health(1)]);
}
