//! Several scenes in one world, and the removal of one of them (REQ-SCENE-023).

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Name, Parent};
use vibe_scene::{EntityIdMap, InScene, SceneDocument, SceneError, SceneHandle, SceneSpawner};

/// A scene with a root and a child of it. Returns the scene and the two ids.
fn scene(name: &str) -> (SceneDocument, Uuid, Uuid) {
    let mut scene = SceneDocument::new(name);
    let root = scene.create_entity(format!("{name} root"));
    let child = scene
        .create_child_entity(root, format!("{name} child"))
        .expect("the root is in the scene");
    (scene, root, child)
}

fn spawn(world: &mut World, scene: &SceneDocument) -> SceneHandle {
    SceneSpawner::spawn(world, scene).expect("the scene spawns")
}

fn entity_of(world: &World, id: Uuid) -> Option<Entity> {
    world.resource::<EntityIdMap>().get_entity(id)
}

fn entities(world: &World, handle: SceneHandle) -> Vec<Entity> {
    SceneSpawner::entities(world, handle).expect("the spawn is in the world")
}

/// Criteria 1, 2, 3 and 7: two spawns give two handles, every entity carries the handle
/// of its spawn, one map finds the entities of both, and a handle lists its entities.
#[test]
fn req_scene_023_two_scenes_live_in_one_world() {
    let mut world = World::new();
    let (level, level_root, level_child) = scene("Level");
    let (menu, menu_root, menu_child) = scene("Menu");

    let first = spawn(&mut world, &level);
    let second = spawn(&mut world, &menu);
    assert_ne!(first, second);

    let of = |ids: [Uuid; 2]| ids.map(|id| entity_of(&world, id).expect("in the map"));
    let (level_entities, menu_entities) =
        (of([level_root, level_child]), of([menu_root, menu_child]));
    assert_eq!(entities(&world, first), level_entities);
    assert_eq!(entities(&world, second), menu_entities);
    for (handle, spawned) in [(first, level_entities), (second, menu_entities)] {
        for entity in spawned {
            assert_eq!(world.get::<InScene>(entity), Some(&InScene(handle)));
        }
    }
    assert_eq!(world.resource::<EntityIdMap>().len(), 4);
}

/// Criteria 4 and 5: removing a spawn removes its entities that are alive and their
/// entries of the map, and nothing else: not an entity of another scene, and not one that
/// the game made in code, also when that one is a child of a removed entity.
#[test]
fn req_scene_023_one_scene_is_removed_without_the_others() {
    let mut world = World::new();
    let (level, level_root, level_child) = scene("Level");
    let (menu, menu_root, menu_child) = scene("Menu");
    let first = spawn(&mut world, &level);
    let second = spawn(&mut world, &menu);
    let own = world.spawn(Name::new("Made in code"));
    let own_child = world.spawn(Name::new("Made in code, under the level"));
    let level_root_entity = entity_of(&world, level_root).expect("in the map");
    world
        .set_parent(own_child, level_root_entity)
        .expect("a parent");
    // The game removed one entity of the level itself.
    let removed_before = entity_of(&world, level_child).expect("in the map");
    world.despawn(removed_before);

    SceneSpawner::despawn(&mut world, first).expect("the level is removed");

    assert!(!world.contains(level_root_entity));
    assert_eq!(entity_of(&world, level_root), None);
    assert_eq!(entity_of(&world, level_child), None);
    assert!(world.contains(own));
    assert!(world.contains(own_child));
    assert!(world.get::<Parent>(own_child).is_none());
    let menu_entities = [menu_root, menu_child].map(|id| entity_of(&world, id).expect("it stays"));
    assert!(menu_entities.iter().all(|entity| world.contains(*entity)));
    assert_eq!(entities(&world, second), menu_entities);
    assert_eq!(world.resource::<EntityIdMap>().len(), 2);

    SceneSpawner::despawn(&mut world, second).expect("the menu is removed");
    assert!(world.resource::<EntityIdMap>().is_empty());
    assert_eq!(world.entity_count(), 2, "the two entities made in code");
}

/// Criterion 6: a scene with an id that is in the world is refused, with the id in the
/// error, and the world has no new entity. After the first spawn is removed, the scene is
/// spawned again.
#[test]
fn req_scene_023_an_id_that_is_in_the_world_is_refused() {
    let mut world = World::new();
    let (level, level_root, _) = scene("Level");
    let first = spawn(&mut world, &level);
    let before = world.entity_count();

    let error = SceneSpawner::spawn(&mut world, &level).expect_err("the ids are in the world");
    match error {
        SceneError::IdInWorld { entity, name } => {
            assert_eq!(entity, level_root);
            assert_eq!(name, "Level root");
        }
        other => panic!("another error: {other}"),
    }
    assert_eq!(world.entity_count(), before);
    assert_eq!(entities(&world, first).len(), 2);

    SceneSpawner::despawn(&mut world, first).expect("removed");
    let again = spawn(&mut world, &level);
    assert_ne!(again, first);
    assert_eq!(entities(&world, again).len(), 2);
}

/// Criterion 6: an id whose entity the game removed is free again.
#[test]
fn req_scene_023_an_id_of_an_entity_that_is_gone_is_free() {
    let mut world = World::new();
    let mut one = SceneDocument::new("One");
    let id = one.create_entity("Coin");
    spawn(&mut world, &one);
    let coin = entity_of(&world, id).expect("in the map");
    world.despawn(coin);

    let second = spawn(&mut world, &one);
    let new_coin = entity_of(&world, id).expect("in the map");
    assert_ne!(new_coin, coin);
    assert_eq!(entities(&world, second), [new_coin]);
}

/// Criterion 8: a handle whose spawn was removed gives an error, and removes nothing.
#[test]
fn req_scene_023_a_handle_that_was_removed_is_refused() {
    let mut world = World::new();
    let (level, ..) = scene("Level");
    let (menu, ..) = scene("Menu");
    let first = spawn(&mut world, &level);
    let second = spawn(&mut world, &menu);
    SceneSpawner::despawn(&mut world, first).expect("removed");
    let before = world.entity_count();

    let error = SceneSpawner::despawn(&mut world, first).expect_err("removed before");
    assert!(matches!(error, SceneError::NotSpawned(handle) if handle == first));
    let error = SceneSpawner::entities(&world, first).expect_err("removed before");
    assert!(matches!(error, SceneError::NotSpawned(handle) if handle == first));
    assert_eq!(world.entity_count(), before);
    assert_eq!(entities(&world, second).len(), 2);

    // A handle of another world names no spawn of an empty one.
    let error = SceneSpawner::despawn(&mut World::new(), second).expect_err("another world");
    assert!(matches!(error, SceneError::NotSpawned(_)));
}
