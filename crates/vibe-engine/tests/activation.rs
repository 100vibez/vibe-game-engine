//! Runtime choices are applied together before Input. An initial choice is immediate.
use std::time::Duration;
use vibe_engine::core::{App, Clock, Parent, Phase};
use vibe_engine::ecs::{world_system, Active, World};
use vibe_engine::scene::{EntityIdMap, SceneDocument, SceneSpawner};

struct Lamp(u32);
vibe_engine::component!(Lamp);

fn count(world: &mut World) -> usize {
    world.query_filtered::<&Lamp, Active>().iter(world).count()
}

#[test]
fn req_core_028_requests_are_deferred_through_draw() {
    for seconds in [0.0, 0.017, 0.08] {
        let mut app = App::new();
        app.world_mut()
            .resource_mut::<Clock>()
            .set_frame(Duration::from_secs_f32(seconds));
        let lamp = app.world_mut().spawn(Lamp(0));
        app.add_system_in(
            Phase::Input,
            world_system(move |world: &mut World| {
                let frame = world.get::<Lamp>(lamp).expect("live").0;
                assert_eq!(world.is_active(lamp), frame.is_multiple_of(2));
                assert_eq!(world.is_locally_active(lamp), world.is_active(lamp));
            }),
        );
        app.add_system(world_system(move |world: &mut World| {
            let on = world.is_active(lamp);
            world.set_active(lamp, on);
            world.set_active(lamp, !on);
            world.get_mut::<Lamp>(lamp).expect("live").0 += 1;
            assert_eq!(world.is_locally_active(lamp), on);
        }));
        for phase in [Phase::Derive, Phase::Collect, Phase::Draw] {
            app.add_system_in(
                phase,
                world_system(move |world: &mut World| {
                    let frame = world.get::<Lamp>(lamp).expect("live").0;
                    assert_eq!(count(world), (frame % 2) as usize);
                    assert_eq!(world.is_locally_active(lamp), world.is_active(lamp));
                    assert!(!world.start_inactive(lamp));
                }),
            );
        }
        for _ in 0..3 {
            app.update();
        }
    }
}

#[test]
fn req_core_028_loaded_during_input_starts_dark_and_keeps_its_id() {
    let mut app = App::new();
    app.world_mut()
        .insert_resource(vibe_engine::component_registry());
    let mut scene = SceneDocument::new("Archive");
    let id = scene.create_entity("Power");
    app.add_system_in(
        Phase::Input,
        world_system(move |world: &mut World| {
            if world.get_resource::<EntityIdMap>().is_some() {
                return;
            }
            SceneSpawner::spawn_reporting(world, &scene).expect("loaded");
            let parent = world
                .resource::<EntityIdMap>()
                .get_entity(id)
                .expect("live");
            let lamp = world.spawn((Parent(parent), Lamp(1)));
            assert!(world.start_inactive(parent));
            assert!(!world.is_active(lamp));
            let child = world.spawn((Parent(parent), Lamp(2)));
            assert!(!world.is_active(child));
            assert_eq!(count(world), 0);
            world.set_active(child, false);
            world.set_active(parent, true);
        }),
    );
    app.update();
    let world = app.world_mut();
    let root = world
        .resource::<EntityIdMap>()
        .get_entity(id)
        .expect("live");
    assert_eq!(count(world), 0);
    assert_eq!(world.query::<&Lamp>().iter(world).count(), 2);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.resource::<EntityIdMap>().get_entity(id), Some(root));
    assert_eq!(count(world), 1);
    assert_eq!(
        world
            .query_filtered::<&Lamp, Active>()
            .iter(world)
            .next()
            .expect("lamp")
            .0,
        1
    );
}

#[test]
fn req_core_028_moves_edits_and_reused_slots() {
    let mut app = App::new();
    let world = app.world_mut();
    let parent = world.spawn_empty();
    world.set_active(parent, false);
    let lamp = world.spawn(Lamp(0));
    let gone = world.spawn_empty();
    world.set_active(gone, false);
    world.despawn(gone);
    let replacement = world.spawn_empty();
    app.add_system(world_system(move |world: &mut World| {
        if world.get::<Parent>(lamp).is_none() {
            world.set_parent(lamp, parent).expect("parent");
            assert!(world.is_active(lamp));
        }
    }));
    app.update();
    assert!(app.world().is_active(replacement));
    app.update();
    let world = app.world_mut();
    assert!(!world.is_active(lamp));
    assert!(world.is_locally_active(lamp));
    world.get_mut::<Lamp>(lamp).expect("editable").0 = 9;
    world.set_active(parent, true);
    app.update();
    assert!(app.world().is_active(lamp));
    assert_eq!(app.world().get::<Lamp>(lamp).expect("same lamp").0, 9);
    assert!(!app.world().is_active(gone));
}

#[test]
fn req_core_028_startup_commands_and_children_keep_independent_choices() {
    use vibe_engine::ecs::Commands;

    fn load(mut commands: Commands) {
        let power = commands.spawn(Lamp(0));
        let row = commands.spawn((Parent(power), Lamp(1)));
        let backup = commands.spawn((Parent(row), Lamp(2)));
        commands.start_inactive(backup);
        commands.set_active(power, false);
        commands.spawn(Lamp(3));
    }

    let mut app = App::new();
    app.add_startup_system(load);
    app.update();
    let world = app.world_mut();
    let mut lamps: Vec<_> = world
        .query::<(vibe_engine::ecs::Entity, &Lamp)>()
        .iter(world)
        .map(|(entity, lamp)| (lamp.0, entity))
        .collect();
    lamps.sort_unstable();
    let [(_, power), (_, row), (_, backup), (_, sibling)] = lamps[..] else {
        panic!("four live lamps");
    };
    assert_eq!(count(world), 1);
    assert!(world.is_active(sibling));
    assert!(world.is_locally_active(row));
    assert!(!world.is_locally_active(backup));
    world.set_active(power, true);
    app.update();
    let world = app.world_mut();
    assert_eq!(count(world), 3);
    assert!(!world.is_active(backup));
    world.set_active(row, false);
    world.set_active(backup, true);
    app.update();
    let world = app.world_mut();
    assert!(world.is_locally_active(backup));
    assert!(!world.is_active(backup));
    world.set_active(row, true);
    app.update();
    assert_eq!(count(app.world_mut()), 4);
}

#[test]
fn req_core_028_initial_changes_reach_integrations_once_even_after_reparenting() {
    let mut world = World::new();
    let off = world.spawn_empty();
    assert!(world.start_inactive(off));
    world.apply_activation();
    let row = world.spawn_empty();
    let lamp = world.spawn((Parent(row), Lamp(0)));
    world.set_parent(row, off).expect("new branch");
    assert!(!world.is_active(lamp));
    assert!(world.remove_parent(row));
    assert!(world.is_active(lamp));
    let dark = world.spawn(Lamp(1));
    assert!(world.start_inactive(dark));
    world.apply_activation();
    let mut expected = [row, lamp, dark];
    expected.sort_unstable();
    assert_eq!(world.activation_changes(), expected);
    assert!(!world.is_active(dark));
    assert!(world.is_active(lamp));
    world.apply_activation();
    assert!(world.activation_changes().is_empty());
}
