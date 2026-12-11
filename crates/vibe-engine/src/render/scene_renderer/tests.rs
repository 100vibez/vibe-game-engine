use vibe_core::ecs::Entity;

use super::*;

fn entity(world: &World, scene: &SceneDocument, index: usize) -> Option<Entity> {
    let ids = world.get_resource::<EntityIdMap>()?;
    let entity = ids.get_entity(scene.entities[index].id)?;
    world.contains(entity).then_some(entity)
}

fn scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Shown");
    scene.create_entity("First");
    scene.create_entity("Second");
    scene
}

#[test]
fn req_rnd_036_an_entity_that_moves_stays_the_same_entity() {
    let (mut world, mut shown, mut scene) = (World::new(), None, scene());
    show(&mut world, &mut shown, &scene).expect("spawned");
    let before = entity(&world, &scene, 1).expect("spawned");

    for x in [2.0, 3.0] {
        scene.entities[1].transform.position.x = x;
        show(&mut world, &mut shown, &scene).expect("moved");
        assert_eq!(entity(&world, &scene, 1), Some(before));
        let place = world.get::<Transform>(before).expect("a transform");
        assert_eq!(place.position.x, x);
    }
}

#[test]
fn req_rnd_036_another_change_spawns_the_scene_again() {
    let (mut world, mut shown, mut scene) = (World::new(), None, scene());
    show(&mut world, &mut shown, &scene).expect("spawned");
    let before = entity(&world, &scene, 0).expect("spawned");

    scene.entities[0].tags.push("new".to_owned());
    show(&mut world, &mut shown, &scene).expect("spawned again");
    let after = entity(&world, &scene, 0).expect("spawned again");
    assert_ne!(after, before);
    assert!(!world.contains(before), "the spawn before is still there");

    scene.entities[0].enabled = false;
    show(&mut world, &mut shown, &scene).expect("spawned again");
    assert_eq!(entity(&world, &scene, 0), None);
    // An entity without a spawn can be moved, and is then spawned at its new place.
    scene.entities[0].transform.position.y = 4.0;
    show(&mut world, &mut shown, &scene).expect("moved");
    scene.entities[0].enabled = true;
    show(&mut world, &mut shown, &scene).expect("spawned again");
    let back = entity(&world, &scene, 0).expect("enabled again");
    let place = world.get::<Transform>(back).expect("a transform");
    assert_eq!(place.position.y, 4.0);
}
