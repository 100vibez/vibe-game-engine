//! The ids of the entities of an instance (REQ-SCENE-019).

use super::*;
use vibe_scene::derived_id;

/// A forest with two instances of the tree (1 and 2) and an entity of its own (3).
fn forest() -> SceneDocument {
    scene(
        "Forest",
        vec![
            entity(1, "First").with_instance(TREE),
            entity(2, "Second").with_instance(TREE),
            entity(3, "Rock"),
        ],
    )
}

/// Criteria 1 and 7: the function gives the UUID of version 5 of the instance id and the
/// source id, level by level. The expected ids were computed outside the engine, from
/// SHA-1 of the 16 bytes of the namespace followed by the 16 bytes of the name, with the
/// version and variant bits of RFC 9562. A change of the rule fails here.
#[test]
fn req_scene_019_the_rule_gives_the_ids_that_were_computed_by_hand() {
    let instance = id(0xa1);
    let inner_instance = id(0xb1);
    let entity = id(0xc1);
    let expect = |text: &str| Uuid::parse_str(text).expect("a uuid");

    assert_eq!(
        derived_id(instance, &[entity]),
        expect("37045b51-d6a8-5fec-9594-8994b141f0ca")
    );
    assert_eq!(
        derived_id(instance, &[inner_instance]),
        expect("c3f2238e-ded1-54d1-b2e2-b7daa37e8383")
    );
    assert_eq!(
        derived_id(instance, &[inner_instance, entity]),
        expect("83711c8d-89b5-52f5-9ea9-bc0008794b37")
    );
    assert_eq!(derived_id(instance, &[]), instance);
    assert_eq!(derived_id(instance, &[entity]).get_version_num(), 5);
}

/// Criterion 2: the same scene spawned in two worlds gives the same ids.
#[test]
fn req_scene_019_two_spawns_of_a_scene_give_the_same_ids() {
    let ids = || {
        let mut world = world(vec![(TREE, tree())]);
        SceneSpawner::spawn(&mut world, &forest()).expect("the forest spawns");
        seen(&mut world)
    };
    let (first, second) = (ids(), ids());
    assert_eq!(first.len(), 7);
    assert_eq!(first, second);
}

/// Criteria 3, 5 and 6: two instances of one source give different ids for the same
/// entity of the source. An entity that is written in the scene, the instance included,
/// keeps its id. The map finds each entity by its id, and `EntityId` has it.
#[test]
fn req_scene_019_each_instance_gives_its_own_ids() {
    let mut world = world(vec![(TREE, tree())]);
    SceneSpawner::spawn(&mut world, &forest()).expect("the forest spawns");

    let trunks = [1, 2].map(|instance| derived_id(id(instance), &[id(11)]));
    assert_ne!(trunks[0], trunks[1]);
    let expected = [
        (id(1), "First"),
        (id(2), "Second"),
        (id(3), "Rock"),
        (trunks[0], "Trunk"),
        (trunks[1], "Trunk"),
        (derived_id(id(1), &[id(12)]), "Crown"),
        (derived_id(id(2), &[id(12)]), "Crown"),
    ];
    for (id, name) in expected {
        let entity = entity_of(&world, id);
        assert_eq!(world.get::<EntityId>(entity), Some(&EntityId(id)));
        assert_eq!(world.get::<Name>(entity).map(Name::as_str), Some(name));
    }
    assert_eq!(world.resource::<EntityIdMap>().len(), 7);
}

/// Criterion 4: for an instance inside an instance the rule is applied at each level. The
/// id of the inner instance is derived first, and it is the namespace of its entities.
#[test]
fn req_scene_019_an_instance_inside_an_instance_derives_at_each_level() {
    let grove = scene("Grove", vec![entity(21, "Old tree").with_instance(TREE)]);
    let park = scene(
        "Park",
        vec![entity(1, "Grove").with_instance("grove.scene.json")],
    );
    let mut world = world(vec![(TREE, tree()), ("grove.scene.json", grove)]);
    SceneSpawner::spawn(&mut world, &park).expect("the park spawns");

    let inner = derived_id(id(1), &[id(21)]);
    assert_eq!(inner, Uuid::new_v5(&id(1), id(21).as_bytes()));
    let trunk = derived_id(id(1), &[id(21), id(11)]);
    assert_eq!(trunk, Uuid::new_v5(&inner, id(11).as_bytes()));

    let name_of = |id: Uuid| {
        let name = world.get::<Name>(entity_of(&world, id));
        name.map(|name| name.as_str().to_owned())
    };
    assert_eq!(name_of(inner).as_deref(), Some("Old tree"));
    assert_eq!(name_of(trunk).as_deref(), Some("Trunk"));
    assert_eq!(world.resource::<EntityIdMap>().len(), 4);
}
