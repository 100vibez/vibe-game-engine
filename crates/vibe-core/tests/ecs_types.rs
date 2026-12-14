//! The entity, the world and the system parameters of the engine
//! (REQ-CORE-007, REQ-CORE-008, REQ-CORE-009).

use std::collections::{BTreeSet, HashSet};
use vibe_core::ecs::{
    Commands, DetectChanges, Entity, Query, Ref, RemovedComponents, Res, ResMut, SystemOrder, Tick,
    With, World,
};
use vibe_core::{component, resource, App, Parent};

#[derive(Debug, PartialEq)]
struct Health(u32);
component!(Health);

#[derive(Debug, PartialEq)]
struct Armor(u32);
component!(Armor);

struct Player;
component!(Player);

#[derive(Default)]
struct Log(Vec<String>);
resource!(Log);

#[derive(Default)]
struct Seen(Vec<Entity>);
resource!(Seen);

#[test]
fn req_core_007_an_entity_is_small_and_can_be_copied_compared_ordered_hashed_and_printed() {
    assert_eq!(std::mem::size_of::<Entity>(), 8);
    assert_eq!(std::mem::size_of::<Option<Entity>>(), 8);

    let mut world = World::new();
    let first = world.spawn_empty();
    let second = world.spawn_empty();
    let copy = first;

    assert_eq!(first, copy);
    assert_ne!(first, second);
    assert_eq!(HashSet::from([first, second, copy]).len(), 2);
    assert_eq!(BTreeSet::from([second, first, copy]).len(), 2);
    assert_ne!(first.cmp(&second), std::cmp::Ordering::Equal);
    assert!(!format!("{first:?}").is_empty());
    assert_ne!(format!("{first:?}"), format!("{second:?}"));
}

#[test]
fn req_core_008_a_resource_is_not_an_entity_of_the_game() {
    let mut world = World::new();
    world.insert_resource(Log::default());
    world.insert_resource(Seen::default());
    let made = [world.spawn_empty(), world.spawn(Health(1))];

    assert_eq!(world.entity_count(), 2);
    let mut every = world.query::<Entity>();
    assert_eq!(every.iter(&world).collect::<Vec<_>>(), made);

    // Removing a resource removes no entity of the game either.
    world.remove_resource::<Log>();
    assert_eq!(world.entity_count(), 2);
}

#[test]
fn req_core_007_of_two_entities_the_one_that_was_made_later_is_the_greater() {
    let mut world = World::new();
    let made: Vec<Entity> = (0..100).map(|_| world.spawn_empty()).collect();

    assert!(made.windows(2).all(|pair| pair[0] < pair[1]), "{made:?}");

    // An entity that takes the place of a removed one is still the later one.
    world.despawn(made[40]);
    let again = world.spawn_empty();
    assert!(made.iter().all(|entity| *entity < again), "{again:?}");
}

#[test]
fn req_core_007_a_query_gives_the_entities_that_the_world_gave_each_with_its_components() {
    let mut world = World::new();
    let mut expected = Vec::new();
    for number in 0..300_u32 {
        // Three sets of components, so that the rows are in more than one table.
        let entity = match number % 3 {
            0 => world.spawn(Health(number)),
            1 => world.spawn((Health(number), Armor(number))),
            _ => world.spawn((Health(number), Armor(number), Player)),
        };
        expected.push((entity, number));
    }
    world.spawn(Armor(1));
    // Removing rows moves others inside a table.
    for (entity, _) in expected.iter().step_by(7) {
        assert!(world.despawn(*entity));
    }
    let expected: BTreeSet<(Entity, u32)> = expected
        .into_iter()
        .enumerate()
        .filter(|(index, _)| index % 7 != 0)
        .map(|(_, row)| row)
        .collect();

    let mut query = world.query::<(Entity, &Health)>();
    let found: BTreeSet<(Entity, u32)> = query
        .iter(&world)
        .map(|(entity, health)| (entity, health.0))
        .collect();

    assert_eq!(found, expected);
    for (entity, number) in &found {
        assert_eq!(world.get::<Health>(*entity), Some(&Health(*number)));
    }
}

#[test]
fn req_core_008_the_world_makes_removes_and_counts_entities() {
    let mut world = World::new();
    let empty = world.spawn_empty();
    let hero = world.spawn((Health(10), Player));

    assert_eq!(world.entity_count(), 2);
    assert!(world.contains(empty));
    assert!(world.despawn(empty));
    assert!(!world.contains(empty));
    assert!(world.contains(hero));
    assert_eq!(world.entity_count(), 1);
}

#[test]
fn req_core_008_the_world_reads_changes_adds_and_removes_components_of_an_entity() {
    let mut world = World::new();
    let hero = world.spawn(Health(10));

    assert_eq!(world.get::<Health>(hero), Some(&Health(10)));
    world
        .get_mut::<Health>(hero)
        .expect("the hero has health")
        .0 = 7;
    assert_eq!(world.get::<Health>(hero), Some(&Health(7)));

    assert!(world.insert(hero, (Armor(3), Health(8))));
    assert_eq!(world.get::<Armor>(hero), Some(&Armor(3)));
    assert_eq!(world.get::<Health>(hero), Some(&Health(8)));

    assert!(world.remove::<Armor>(hero));
    assert_eq!(world.get::<Armor>(hero), None);
    assert_eq!(world.get::<Health>(hero), Some(&Health(8)));
}

#[test]
fn req_core_008_the_world_holds_resources() {
    let mut world = World::new();
    assert!(!world.contains_resource::<Log>());
    assert!(world.get_resource::<Log>().is_none());
    assert!(world.get_resource_mut::<Log>().is_none());

    world.init_resource::<Log>();
    world.resource_mut::<Log>().0.push("first".into());
    world.init_resource::<Log>();
    assert_eq!(world.resource::<Log>().0, ["first"]);

    world.insert_resource(Log(vec!["second".into()]));
    assert_eq!(world.get_resource::<Log>().map(|log| log.0.len()), Some(1));
    if let Some(mut log) = world.get_resource_mut::<Log>() {
        log.0.push("third".into());
    }

    let hero = world.spawn(Health(1));
    let health = world.resource_scope(|world: &mut World, mut log: vibe_core::ecs::Mut<Log>| {
        log.0.push("scope".into());
        world.get::<Health>(hero).map(|health| health.0)
    });
    assert_eq!(health, Some(1));
    assert!(world.contains_resource::<Log>());

    let log = world.remove_resource::<Log>().expect("the log is there");
    assert_eq!(log.0, ["second", "third", "scope"]);
    assert!(!world.contains_resource::<Log>());
}

#[test]
fn req_core_008_the_world_runs_queries() {
    let mut world = World::new();
    let hero = world.spawn((Health(10), Player));
    let other = world.spawn(Health(5));

    let mut healths = world.query::<&mut Health>();
    for mut health in healths.iter_mut(&mut world) {
        health.0 += 1;
    }
    let mut all: Vec<u32> = healths.iter(&world).map(|health| health.0).collect();
    all.sort_unstable();
    assert_eq!(all, [6, 11]);

    let mut players = world.query_filtered::<(Entity, &Health), With<Player>>();
    let found: Vec<(Entity, u32)> = players
        .iter(&world)
        .map(|(entity, health)| (entity, health.0))
        .collect();
    assert_eq!(found, [(hero, 11)]);
    assert!(players.get(&world, other).is_none());
    assert_eq!(
        players.get(&world, hero).map(|(_, health)| health.0),
        Some(11)
    );

    healths.get_mut(&mut world, other).expect("it has health").0 = 1;
    assert_eq!(world.get::<Health>(other), Some(&Health(1)));
}

#[test]
fn req_core_008_an_entity_that_does_not_exist_gives_nothing_and_does_not_panic() {
    let mut world = World::new();
    let gone = world.spawn(Health(1));
    assert!(world.despawn(gone));

    assert!(!world.despawn(gone));
    assert!(!world.contains(gone));
    assert!(world.get::<Health>(gone).is_none());
    assert!(world.get_mut::<Health>(gone).is_none());
    assert!(!world.insert(gone, Armor(1)));
    assert!(!world.remove::<Health>(gone));
    assert!(world.query::<&Health>().get(&world, gone).is_none());
    assert_eq!(world.entity_count(), 0);
}

/// The moment at which the health of `entity` was last changed, read by code that holds
/// the world.
fn health_changed_at(world: &mut World, entity: Entity) -> Tick {
    world
        .query::<Ref<Health>>()
        .get(world, entity)
        .expect("the entity has health")
        .last_changed()
}

#[test]
fn req_core_008_the_world_starts_a_new_moment_for_what_changed() {
    let mut world = World::new();
    let hero = world.spawn(Health(10));
    let spawned = health_changed_at(&mut world, hero);

    // Without a new moment, a change is as old as the one before it.
    world
        .get_mut::<Health>(hero)
        .expect("the hero has health")
        .0 = 9;
    let first = health_changed_at(&mut world, hero);
    assert_eq!(first, spawned);

    world.increment_change_tick();
    world
        .get_mut::<Health>(hero)
        .expect("the hero has health")
        .0 = 8;
    let second = health_changed_at(&mut world, hero);
    assert!(
        second.get() > first.get(),
        "a change after the new moment is newer: {} after {}",
        second.get(),
        first.get()
    );

    world.increment_change_tick();
    assert_eq!(
        health_changed_at(&mut world, hero),
        second,
        "a new moment alone changes nothing"
    );
}

fn note_pre_startup(world: &mut World) {
    world.resource_mut::<Log>().0.push("before startup".into());
}

fn note_startup(world: &mut World) {
    world.resource_mut::<Log>().0.push("startup".into());
}

fn note_frame(world: &mut World) {
    let entities = world.entity_count();
    world
        .resource_mut::<Log>()
        .0
        .push(format!("frame with {entities}"));
}

#[test]
fn req_core_008_a_function_and_a_closure_of_the_world_are_systems() {
    let mut app = App::new();
    app.insert_resource(Log::default());
    app.add_pre_startup_system(note_pre_startup);
    app.add_startup_system(note_startup);
    app.add_system(note_frame);
    app.add_system(|world: &mut World| {
        world.spawn_empty();
    });
    // A function with parameters is added in the same way.
    app.add_system(|log: Res<Log>| assert!(!log.0.is_empty()));

    app.update();
    app.update();

    let log = &app.world().resource::<Log>().0;
    assert_eq!(log[..2], ["before startup", "startup"]);
    assert_eq!(log.len(), 4);
    assert_eq!(app.world().entity_count(), 2);
}

#[test]
fn req_core_009_a_query_in_a_system_reads_and_changes_rows() {
    fn work(
        mut healths: Query<(Entity, &mut Health)>,
        players: Query<Entity, With<Player>>,
        nobody: Query<&Armor>,
        mut log: ResMut<Log>,
    ) {
        assert!(nobody.is_empty());
        assert!(nobody.single().is_none());
        assert!(!healths.is_empty());
        // Two rows match, so there is no only row.
        assert!(healths.single().is_none());

        let player = players.single().expect("there is one player");
        assert!(players.get(player).is_some());
        for (_, mut health) in &mut healths {
            health.0 += 1;
        }
        for (_, mut health) in healths.iter_mut() {
            health.0 += 1;
        }
        let (_, mut health) = healths.get_mut(player).expect("the player has health");
        health.0 += 100;
        let total: u32 = healths.iter().map(|(_, health)| health.0).sum();
        let (found, health) = healths.get(player).expect("the player has health");
        assert_eq!(found, player);
        log.0.push(format!("player {} total {total}", health.0));
        for (entity, _) in &healths {
            assert!(healths.get(entity).is_some());
        }
    }
    fn only(mut players: Query<&mut Health, With<Player>>) {
        players.single_mut().expect("there is one player").0 += 1000;
    }
    let mut app = App::new();
    app.insert_resource(Log::default());
    let player = app.world_mut().spawn((Health(10), Player));
    app.world_mut().spawn(Health(20));
    app.add_system((work, only).chain());

    app.update();
    assert_eq!(app.world().resource::<Log>().0, ["player 112 total 134"]);
    assert_eq!(app.world().get::<Health>(player), Some(&Health(1112)));
}

#[test]
fn req_core_009_commands_make_and_change_entities_and_give_the_entity_at_once() {
    fn make(mut commands: Commands, mut seen: ResMut<Seen>) {
        if !seen.0.is_empty() {
            return;
        }
        let hero = commands.spawn(Health(10));
        let empty = commands.spawn_empty();
        let doomed = commands.spawn(Health(1));
        // The entities are used in the same system, before they are in the world.
        commands.insert(hero, (Armor(2), Player));
        commands.remove::<Player>(hero);
        commands.insert(empty, Parent::new(hero));
        commands.despawn(doomed);
        commands.insert_resource(Log(vec!["made".into()]));
        seen.0 = vec![hero, empty, doomed];
    }
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.add_system(make);

    app.update();

    let world = app.world();
    let [hero, empty, doomed] = world.resource::<Seen>().0[..] else {
        panic!("the system gave three entities");
    };
    assert_eq!(world.get::<Health>(hero), Some(&Health(10)));
    assert_eq!(world.get::<Armor>(hero), Some(&Armor(2)));
    assert!(world.get::<Player>(hero).is_none());
    assert_eq!(world.get::<Parent>(empty).map(Parent::get), Some(hero));
    assert!(!world.contains(doomed));
    assert_eq!(world.resource::<Log>().0, ["made"]);
    assert_eq!(world.entity_count(), 2);
}

#[test]
fn req_core_009_commands_for_an_entity_that_is_gone_do_nothing() {
    fn late(mut commands: Commands, seen: Res<Seen>) {
        let gone = seen.0[0];
        commands.insert(gone, Armor(1));
        commands.remove::<Health>(gone);
        commands.despawn(gone);
    }
    let mut app = App::new();
    let gone = app.world_mut().spawn(Health(1));
    assert!(app.world_mut().despawn(gone));
    app.insert_resource(Seen(vec![gone]));
    app.add_system(late);

    app.update();

    assert_eq!(app.world().entity_count(), 0);
}

#[test]
fn req_core_009_removals_give_each_entity_that_lost_the_component_once() {
    fn watch(
        mut removed: RemovedComponents<Health>,
        left: Query<Entity>,
        mut commands: Commands,
        mut seen: ResMut<Seen>,
    ) {
        for entity in removed.read() {
            // The entity goes from the removals to a query, to commands and to a resource.
            if left.get(entity).is_some() {
                commands.insert(entity, Armor(0));
            }
            seen.0.push(entity);
        }
    }
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.add_system(watch);
    let stays = app.world_mut().spawn((Health(1), Player));
    let goes = app.world_mut().spawn(Health(2));
    app.world_mut().spawn(Health(3));
    app.update();
    assert!(app.world().resource::<Seen>().0.is_empty());

    assert!(app.world_mut().remove::<Health>(stays));
    assert!(app.world_mut().despawn(goes));
    app.update();
    app.update();

    let seen: HashSet<Entity> = app.world().resource::<Seen>().0.iter().copied().collect();
    assert_eq!(app.world().resource::<Seen>().0.len(), 2);
    assert_eq!(seen, HashSet::from([stays, goes]));
    assert_eq!(app.world().get::<Armor>(stays), Some(&Armor(0)));
}
