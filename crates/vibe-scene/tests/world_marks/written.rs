//! How a mark is written in a text scene and changed by an instance, and what a game gets
//! of a world with marks.

use serde_json::json;
use vibe_core::ecs::World;
use vibe_scene::{
    derived_id, AlwaysLoaded, ComponentData, EntityIdMap, OverrideData, RuntimeScene,
    SceneDocument, SceneSpawner,
};

use crate::{
    always, block, built, cell, id, marked, parts, point, registry, scene, units, HUT, MARKED,
    OVER, OWL, UNDER, WALLS,
};

/// Criterion 7: the mark is a component without data. A scene that is written and read
/// again has it, and is divided in the same way.
#[test]
fn req_scene_035_the_mark_is_kept_when_a_scene_is_written_and_read() {
    let entities = vec![
        marked(point(1, "Music", 5.0, 5.0)),
        point(2, "Stone", 5.0, 5.0),
    ];
    let written = scene(entities.clone());

    let text = written.to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&text).expect("the scene is read");

    assert!(text.contains("\"AlwaysLoaded\": {}"), "{text}");
    let mark = |scene: &SceneDocument| scene.entities[0].components.get("AlwaysLoaded").cloned();
    assert_eq!(mark(&read), Some(ComponentData::from(json!({}))));
    assert_eq!(mark(&read), mark(&written));
    assert_eq!(read.to_json().expect("it is written again"), text);
    assert_eq!(parts(read.entities), parts(entities));
}

/// The mark is a built-in type, so the description of the component types for the editor
/// has it, with no field.
#[test]
fn req_scene_035_the_editor_is_told_of_the_mark() {
    let types = registry().component_types();

    let mark = types.get("AlwaysLoaded").expect("the mark is described");
    assert_eq!(mark.default, json!({}));
    assert!(mark.fields.is_empty());
}

/// Criterion 7: an instance adds the mark to an entity of its source, and takes it away
/// from one that has it there. The hut has walls, and an owl under them that is marked.
#[test]
fn req_scene_035_an_instance_adds_the_mark_and_takes_it_away() {
    let as_it_is = point(1, "First", 5.0, 5.0).with_instance(HUT);
    let mut no_mark = OverrideData::of(&[id(OWL)]);
    no_mark.remove.push("AlwaysLoaded".to_owned());
    let without = point(2, "Second", 25.0, 5.0)
        .with_instance(HUT)
        .with_override(no_mark);
    let mut mark = OverrideData::of(&[id(WALLS)]);
    let empty = ComponentData::from(json!({}));
    mark.add.insert("AlwaysLoaded".to_owned(), empty);
    let mut no_mark = OverrideData::of(&[id(OWL)]);
    no_mark.remove.push("AlwaysLoaded".to_owned());
    let moved = point(3, "Third", 45.0, 5.0)
        .with_instance(HUT)
        .with_override(mark)
        .with_override(no_mark);

    let world = built(vec![as_it_is, without, moved]);

    // The first hut: the owl is marked, so the entities over it are always loaded, alone.
    // The second: nothing is marked, and the hut is a unit. The third: the walls are
    // marked, and the owl is under them.
    assert_eq!(
        always(&world.parts),
        [
            ("First", OVER),
            ("Walls", OVER),
            ("Owl", MARKED),
            ("Third", OVER),
            ("Walls", MARKED),
            ("Owl", UNDER),
        ]
    );
    let hut = ["Second", "Walls", "Owl"].map(str::to_owned).to_vec();
    assert_eq!(units(&world), [(hut, cell(0, 2, 0))]);
    let owl = derived_id(id(2), &[id(OWL)]);
    assert!(world.parts.units[0].entities.contains(&owl));
}

/// Criterion 9: a scene that is spawned as a scene spawns every entity. The mark is a
/// component of its entity there, and nothing else.
#[test]
fn req_scene_035_a_scene_that_is_spawned_as_a_scene_spawns_every_entity() {
    let scene = scene(vec![
        point(1, "Village", 5.0, 5.0),
        marked(point(2, "Bell", 0.0, 0.0)).with_parent(id(1)),
        block(3, "House", 900.0, 900.0, [2.0, 2.0, 2.0]),
    ]);
    let mut world = World::new();
    world.insert_resource(registry());

    let (spawn, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    assert_eq!(warnings, []);
    let entities = SceneSpawner::entities(&world, spawn).expect("the spawn");
    assert_eq!(entities.len(), 3);
    let bell = world.resource::<EntityIdMap>().get_entity(id(2));
    let bell = bell.expect("the bell is spawned");
    assert_eq!(world.get::<AlwaysLoaded>(bell), Some(&AlwaysLoaded {}));
}

/// Criteria 1 and 4 in a game: the always loaded part alone has the marked content and
/// the entities over it, and each cell is put on top of it without a missing parent.
#[test]
fn req_scene_035_the_always_loaded_part_is_there_before_any_cell() {
    let built = built(vec![
        point(1, "Village", 5.0, 5.0),
        marked(point(2, "Bell", 0.0, 0.0)).with_parent(id(1)),
        block(3, "House", 20.0, 0.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
        block(4, "Barn", 0.0, 0.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
    ]);
    assert_eq!(built.cells.len(), 2);
    assert_eq!((&built.warnings, &built.kept_as_text), (&vec![], &vec![]));

    for cell in &built.cells {
        let mut world = World::new();
        world.insert_resource(registry());
        let put = |world: &mut World, part: &RuntimeScene| {
            let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, None, &part.entities);
            let (_, warnings) = spawned.expect("the part is spawned");
            assert_eq!(warnings, []);
        };
        put(&mut world, &built.always_loaded);
        assert_eq!(world.entity_count(), 2);
        let bell = world.resource::<EntityIdMap>().get_entity(id(2));
        let bell = bell.expect("the bell is spawned");
        assert_eq!(world.get::<AlwaysLoaded>(bell), Some(&AlwaysLoaded {}));
        put(&mut world, cell);
        assert_eq!(world.entity_count(), 3);
    }
}
