//! A scene that a program spawns as an instance (REQ-SCENE-024).

use super::*;
use glam::{Quat, Vec3};
use vibe_scene::{derived_id, InScene};

/// The tree, with its trunk at (1, 0, 0) and its crown at (0, 2, 0) under the trunk.
fn placed_tree() -> SceneDocument {
    let mut tree = tree();
    tree.entities[0].transform = Transform::from_xyz(1.0, 0.0, 0.0);
    tree.entities[1].transform = Transform::from_xyz(0.0, 2.0, 0.0);
    tree
}

fn at(x: f32) -> Transform {
    Transform::from_xyz(x, 0.0, 0.0)
}

fn position_of(world: &World, id: Uuid) -> [f32; 3] {
    let transform = world.get::<Transform>(entity_of(world, id));
    transform.expect("a transform").position.to_array()
}

/// Criteria 1 and 3, and the first part of the verification: one scene a hundred times in
/// one world, each entity with the id of the rule of REQ-SCENE-019.
#[test]
fn req_scene_024_one_scene_is_spawned_a_hundred_times() {
    let mut world = world(no_scenes());
    let tree = placed_tree();

    for number in 0..100 {
        SceneSpawner::spawn_instance(&mut world, &tree, id(1000 + number), at(0.0))
            .expect("the instance spawns");
    }

    assert_eq!(count(&mut world), 200);
    for number in 0..100 {
        let trunk = derived_id(id(1000 + number), &[id(11)]);
        let crown = derived_id(id(1000 + number), &[id(12)]);
        let crown = entity_of(&world, crown);
        let parent = world.get::<Parent>(crown).expect("the crown has a parent");
        assert_eq!(parent.0, entity_of(&world, trunk));
        assert_eq!(
            world.get::<EntityId>(crown).map(|id| id.0),
            Some(derived_id(id(1000 + number), &[id(12)]))
        );
    }
}

/// Criterion 2: an entity without a parent is placed by the transform. An entity with a
/// parent keeps its transform, which is relative to its parent.
#[test]
fn req_scene_024_the_entities_without_a_parent_are_placed_by_the_transform() {
    let mut world = world(no_scenes());
    let transform = Transform::from_xyz(10.0, 0.0, 5.0)
        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(2.0));

    SceneSpawner::spawn_instance(&mut world, &placed_tree(), id(1), transform)
        .expect("the instance spawns");

    // (1, 0, 0) scaled by 2 is (2, 0, 0); a quarter turn about y makes it (0, 0, -2).
    let trunk = entity_of(&world, derived_id(id(1), &[id(11)]));
    let trunk = world.get::<Transform>(trunk).expect("a transform");
    assert!(trunk.position.abs_diff_eq(Vec3::new(10.0, 0.0, 3.0), 1e-5));
    assert!(trunk.rotation.abs_diff_eq(transform.rotation, 1e-6));
    assert_eq!(trunk.scale, Vec3::splat(2.0));
    assert_eq!(
        position_of(&world, derived_id(id(1), &[id(12)])),
        [0.0, 2.0, 0.0]
    );
    assert_eq!(
        world.get::<Health>(entity_of(&world, derived_id(id(1), &[id(11)]))),
        Some(&Health { points: 3 })
    );
}

/// Criterion 4: the function returns a handle that the entities carry, and the removal by
/// it takes this instance and no other.
#[test]
fn req_scene_024_one_instance_is_removed_by_its_handle() {
    let mut world = world(no_scenes());
    let tree = placed_tree();
    let first = SceneSpawner::spawn_instance(&mut world, &tree, id(1), at(1.0)).expect("first");
    let second = SceneSpawner::spawn_instance(&mut world, &tree, id(2), at(2.0)).expect("second");

    let of_second = SceneSpawner::entities(&world, second).expect("the second is spawned");
    assert_eq!(of_second.len(), 2);
    for entity in of_second {
        assert_eq!(world.get::<InScene>(entity), Some(&InScene(second)));
    }

    SceneSpawner::despawn(&mut world, first).expect("the first is removed");

    assert_eq!(count(&mut world), 2);
    let ids = world.resource::<EntityIdMap>();
    assert_eq!(ids.get_entity(derived_id(id(1), &[id(11)])), None);
    assert_eq!(
        position_of(&world, derived_id(id(2), &[id(11)])),
        [3.0, 0.0, 0.0]
    );
    // The instance id is free again.
    SceneSpawner::spawn_instance(&mut world, &tree, id(1), at(1.0)).expect("spawns again");
    assert_eq!(count(&mut world), 4);
}

/// Criterion 5: the function without an id makes a new instance id each time.
#[test]
fn req_scene_024_without_an_id_each_spawn_is_a_new_instance() {
    let mut world = world(no_scenes());
    let tree = placed_tree();

    let first = SceneSpawner::spawn_new_instance(&mut world, &tree, at(0.0)).expect("first");
    let second = SceneSpawner::spawn_new_instance(&mut world, &tree, at(0.0)).expect("second");

    assert_ne!(first, second);
    assert_eq!(count(&mut world), 4);
    let ids: std::collections::HashSet<Uuid> =
        seen(&mut world).iter().map(|seen| seen.id).collect();
    assert_eq!(ids.len(), 4);
    assert!(!ids.contains(&id(11)) && !ids.contains(&id(12)));
}

/// Criterion 6: an instance id that gives an id of the world is refused, and nothing is
/// spawned.
#[test]
fn req_scene_024_the_same_instance_id_is_refused_the_second_time() {
    let mut world = world(no_scenes());
    let tree = placed_tree();
    SceneSpawner::spawn_instance(&mut world, &tree, id(1), at(0.0)).expect("the first spawns");

    let second = SceneSpawner::spawn_instance(&mut world, &tree, id(1), at(5.0));

    let trunk = derived_id(id(1), &[id(11)]);
    assert!(matches!(second, Err(SceneError::IdInWorld { entity, .. }) if entity == trunk));
    assert_eq!(count(&mut world), 2);
    assert_eq!(position_of(&world, trunk), [1.0, 0.0, 0.0]);
}

/// Criterion 1, for a scene that has an instance: the ids follow the rule level by level,
/// as for a scene inside a scene inside a scene.
#[test]
fn req_scene_024_an_instance_inside_the_scene_follows_the_rule() {
    let mut world = world(vec![(TREE, placed_tree())]);
    let garden = scene(
        "Garden",
        vec![entity(5, "Tree").with_instance(TREE), entity(6, "Rock")],
    );

    SceneSpawner::spawn_instance(&mut world, &garden, id(1), at(4.0)).expect("the garden spawns");

    assert_eq!(count(&mut world), 4);
    let tree = derived_id(id(1), &[id(5)]);
    let trunk = derived_id(id(1), &[id(5), id(11)]);
    assert_eq!(position_of(&world, tree), [4.0, 0.0, 0.0]);
    assert_eq!(
        position_of(&world, derived_id(id(1), &[id(6)])),
        [4.0, 0.0, 0.0]
    );
    // The trunk is under the instance, with the transform of its source.
    assert_eq!(position_of(&world, trunk), [1.0, 0.0, 0.0]);
    let parent = world
        .get::<Parent>(entity_of(&world, trunk))
        .expect("a parent");
    assert_eq!(parent.0, entity_of(&world, tree));
}

/// A scene that is not valid is refused with its own ids, not with derived ones.
#[test]
fn req_scene_024_a_scene_that_is_not_valid_is_refused_with_its_own_ids() {
    let mut world = world(no_scenes());
    let broken = scene("Broken", vec![entity(1, "Child").with_parent(id(9))]);

    let result = SceneSpawner::spawn_new_instance(&mut world, &broken, at(0.0));

    let named = matches!(result, Err(SceneError::DanglingParent { entity, parent, .. }) if entity == id(1) && parent == id(9));
    assert!(named, "{result:?}");
    assert_eq!(count(&mut world), 0);
}
