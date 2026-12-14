//! How the mark of a layer is written in a text scene and changed by an instance, and
//! what is spawned of a scene with layers.

use serde_json::json;
use vibe_core::ecs::World;
use vibe_core::Name;
use vibe_scene::{
    ComponentData, EntityData, EntityIdMap, InLayer, OverrideData, SceneDocument, SceneError,
    SceneSpawner,
};

use crate::{
    always, block, built, cell, failed, id, in_layer, parts, point, registry, scene, sources, HUT,
    MARKED, OVER, OVER_LAYER, OWL, WALLS,
};

/// Criterion 7: the mark is a component with the name of the layer. A scene that is
/// written and read again has it, and is divided in the same way.
#[test]
fn req_scene_035_the_mark_of_a_layer_is_kept_when_a_scene_is_written_and_read() {
    let entities = vec![
        in_layer(point(1, "Ruin", 5.0, 5.0), "after the fire"),
        point(2, "Stone", 5.0, 5.0),
    ];
    let written = scene(entities.clone());

    let text = written.to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&text).expect("the scene is read");

    let mark = |scene: &SceneDocument| scene.entities[0].components.get("InLayer").cloned();
    let wanted = ComponentData::from(json!({ "name": "after the fire" }));
    assert_eq!(mark(&read), Some(wanted));
    assert_eq!(mark(&read), mark(&written));
    assert_eq!(read.to_json().expect("it is written again"), text);
    // The data of the mark is what the component type writes.
    let of_type = ComponentData::from_value(&InLayer::new("after the fire"));
    assert_eq!(mark(&read), of_type.ok());
    assert_eq!(parts(read.entities), parts(entities));
}

/// The mark is a built-in type, so the description of the component types for the editor
/// has it, with its name as a text.
#[test]
fn req_scene_035_the_editor_is_told_of_the_mark_of_a_layer() {
    let types = registry().component_types();

    let mark = types.get("InLayer").expect("the mark is described");
    assert_eq!(mark.default, json!({ "name": "" }));
}

/// An instance of the hut that takes the mark "always loaded" away from its owl.
fn hut(number: u128, name: &str, x: f32) -> EntityData {
    let mut no_mark = OverrideData::of(&[id(OWL)]);
    no_mark.remove.push("AlwaysLoaded".to_owned());
    let hut = point(number, name, x, 5.0).with_instance(HUT);
    hut.with_override(no_mark)
}

/// A change of an instance to the walls of the hut.
fn walls(change: impl FnOnce(&mut OverrideData)) -> OverrideData {
    let mut walls = OverrideData::of(&[id(WALLS)]);
    change(&mut walls);
    walls
}

/// The data of the mark of a layer.
fn layer(name: &str) -> ComponentData {
    ComponentData::from(json!({ "name": name }))
}

/// Criterion 7: an instance adds the mark to an entity of its source, gives the layer
/// another name, and takes the mark away. The hut has walls, and an owl under them.
#[test]
fn req_scene_035_an_instance_adds_the_mark_of_a_layer_changes_it_and_takes_it_away() {
    let mark = "InLayer".to_owned();
    let add = walls(|walls| drop(walls.add.insert(mark.clone(), layer("ruins"))));
    // The instance itself names a layer, and an entity under it has no mark of its own.
    let whole = in_layer(hut(2, "Second", 25.0), "ruins");
    let other_name = walls(|walls| drop(walls.set.insert(mark.clone(), layer("ashes"))));
    let renamed = hut(3, "Third", 45.0)
        .with_override(add.clone())
        .with_override(other_name);
    let take_away = walls(|walls| walls.remove.push(mark.clone()));
    let taken = hut(4, "Fourth", 65.0)
        .with_override(add.clone())
        .with_override(take_away);

    let world = built(vec![
        hut(1, "First", 5.0).with_override(add),
        whole,
        renamed,
        taken,
    ]);

    assert_eq!((&world.warnings, &world.kept_as_text), (&vec![], &vec![]));
    assert_eq!(
        always(&world.parts),
        [("First", OVER_LAYER), ("Third", OVER_LAYER)]
    );
    let units = world.parts.units.iter();
    let units: Vec<_> = units
        .map(|unit| {
            (
                unit.name.as_str(),
                unit.layer.as_deref(),
                unit.entities.len(),
                unit.cell,
            )
        })
        .collect();
    assert_eq!(
        units,
        [
            ("Walls", Some("ruins"), 2, cell(0, 0, 0)),
            ("Second", Some("ruins"), 3, cell(0, 2, 0)),
            ("Walls", Some("ashes"), 2, cell(0, 4, 0)),
            ("Fourth", None, 3, cell(0, 6, 0)),
        ]
    );
    assert_eq!(world.header.layers, ["ashes", "ruins"]);
}

/// Criterion 3 through an instance: the mark that an instance adds over the marked owl
/// of its source is a mark over a mark.
#[test]
fn req_scene_035_a_mark_that_an_instance_adds_over_a_mark_stops_the_build() {
    let hut = in_layer(point(1, "First", 5.0, 5.0), "ruins").with_instance(HUT);

    let error = failed(vec![hut]);

    let text = error.to_string();
    let SceneError::MarkUnderMark(marks) = error else {
        panic!("another error: {text}");
    };
    assert_eq!((marks.name.as_str(), &marks.layer), ("Owl", &None));
    assert_eq!(
        (marks.over, marks.over_layer.as_deref()),
        (id(1), Some("ruins"))
    );
}

fn spawned_names(world: &mut World) -> Vec<String> {
    let mut named = world.query::<&Name>();
    let mut names: Vec<String> = named.iter(world).map(|name| name.0.clone()).collect();
    names.sort();
    names
}

/// A village with a house of the layer "before" and a door under it, a ruin of the layer
/// "after", a well of no layer, and a hut whose owl is marked as always loaded.
fn village() -> SceneDocument {
    scene(vec![
        point(1, "Village", 5.0, 5.0),
        in_layer(block(2, "House", 0.0, 0.0, [2.0, 2.0, 2.0]), "before").with_parent(id(1)),
        point(3, "Door", 0.0, 0.0).with_parent(id(2)),
        in_layer(point(4, "Ruin", 0.0, 0.0), "after").with_parent(id(1)),
        point(5, "Well", 0.0, 0.0).with_parent(id(1)),
        point(6, "Hut", 30.0, 0.0).with_instance(HUT),
    ])
}

fn world() -> World {
    let mut world = World::new();
    world.insert_resource(registry());
    world.insert_resource(sources());
    world
}

/// Criterion 9: a scene that is spawned as a scene spawns every entity, of a layer or
/// not. The mark is a component of its entity there, and nothing else.
#[test]
fn req_scene_035_a_scene_that_is_spawned_as_a_scene_spawns_the_content_of_its_layers() {
    let mut world = world();

    let (spawn, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &village()).expect("the scene spawns");

    assert_eq!(warnings, []);
    let entities = SceneSpawner::entities(&world, spawn).expect("the spawn");
    assert_eq!(entities.len(), 8);
    let house = world.resource::<EntityIdMap>().get_entity(id(2));
    let house = house.expect("the house is spawned");
    assert_eq!(world.get::<InLayer>(house), Some(&InLayer::new("before")));
}

/// A world whose layers are off is spawned from its text scene without the content of
/// its layers: each entity with the mark and every entity under it. The rest is spawned
/// as the scene has it, with the entities of its instances.
#[test]
fn req_scene_035_a_world_whose_layers_are_off_is_spawned_without_their_content() {
    let mut world = world();
    let mut village = village();
    // An instance puts its walls, and the owl under them, into a layer.
    let add = walls(|walls| drop(walls.add.insert("InLayer".to_owned(), layer("after"))));
    village
        .entities
        .push(hut(7, "Camp", 60.0).with_override(add));

    let spawned = SceneSpawner::spawn_without_layers_reporting(&mut world, &village);

    let (spawn, warnings) = spawned.expect("the world spawns");
    assert_eq!(warnings, []);
    assert_eq!(
        spawned_names(&mut world),
        ["Camp", "Hut", "Owl", "Village", "Walls", "Well"]
    );
    let entities = SceneSpawner::entities(&world, spawn).expect("the spawn");
    assert_eq!(entities.len(), 6);
    // The build step leaves the same entities out of the parts of no layer.
    let built = built(village.entities);
    let mut of_no_layer: Vec<&str> = (built.always_loaded.entities.iter())
        .chain(
            built
                .cells
                .iter()
                .zip(&built.header.cells)
                .flat_map(|(part, of)| {
                    let entities = part.entities.iter();
                    entities.filter(|_| of.layer.is_none())
                }),
        )
        .map(|entity| entity.name.as_str())
        .collect();
    of_no_layer.sort_unstable();
    assert_eq!(of_no_layer, spawned_names(&mut world));
    assert_eq!(
        always(&built.parts),
        [
            ("Village", OVER_LAYER),
            ("Hut", OVER),
            ("Walls", OVER),
            ("Owl", MARKED),
            ("Camp", OVER_LAYER)
        ]
    );
}
