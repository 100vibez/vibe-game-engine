//! References and the layers of a world (REQ-SCENE-040, criterion 6): the content of a
//! layer can be off while other content is loaded.

use serde_json::json;
use vibe_scene::{EntityData, LayerReference, ModelBoxes, SceneError, WhyAlwaysLoaded, WorldParts};

use crate::{
    always, built, cell, id, lock, point, registry, report, scene, sources, street, units, with,
    GRID,
};

fn in_layer(entity: EntityData, layer: &str) -> EntityData {
    with(entity, "InLayer", json!({ "name": layer }))
}

fn failed(entities: Vec<EntityData>) -> SceneError {
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let parts = WorldParts::of(&scene(entities), &sources(), &registry(), &models, GRID);
    parts.expect_err("the world is not divided")
}

/// Criterion 6: a reference between an entity of a layer and an entity of a unit that is
/// not of that layer stops the build, whichever of the two has the component. The error
/// names both entities, their layers and the component.
#[test]
fn req_scene_040_a_reference_into_a_layer_or_out_of_it_is_an_error() {
    type Put = fn(EntityData) -> EntityData;
    let none: Put = |entity| entity;
    let ruins: Put = |entity| in_layer(entity, "ruins");
    let ashes: Put = |entity| in_layer(entity, "ashes");
    let cases: [(Put, Option<&str>, Put, Option<&str>); 3] = [
        (none, None, ruins, Some("ruins")),
        (ruins, Some("ruins"), none, None),
        (ruins, Some("ruins"), ashes, Some("ashes")),
    ];
    for (of_door, door_layer, of_key, key_layer) in cases {
        // The two are in one cell: the place plays no part.
        let error = failed(vec![
            of_door(lock(point(1, "Door", 5.0, 5.0), id(2))),
            of_key(point(2, "Key", 5.0, 5.0)),
        ]);

        let text = error.to_string();
        let SceneError::ReferenceOutOfLayer(reference) = error else {
            panic!("another error: {text}");
        };
        let wanted = LayerReference {
            entity: id(1),
            name: "Door".to_owned(),
            component: "Lock".to_owned(),
            layer: door_layer.map(str::to_owned),
            named: id(2),
            named_name: "Key".to_owned(),
            named_layer: key_layer.map(str::to_owned),
        };
        assert_eq!(*reference, wanted);
        let said = |layer: Option<&str>| match layer {
            Some(layer) => format!("which is of the layer '{layer}'"),
            None => "which is of no layer".to_owned(),
        };
        assert!(
            text.contains(&format!("'Door' ({}), {}", id(1), said(door_layer))),
            "{text}"
        );
        assert!(
            text.contains(&format!("'Key' ({}), {}", id(2), said(key_layer))),
            "{text}"
        );
        assert!(text.contains("The component 'Lock'"), "{text}");
    }
}

/// Criterion 6: an entity that is always loaded is not of a layer, so its reference to an
/// entity of a layer is an error too. Without the layer it would make the unit always
/// loaded (criterion 5).
#[test]
fn req_scene_040_an_always_loaded_entity_cannot_name_an_entity_of_a_layer() {
    let error = failed(vec![
        lock(street(1), id(2)),
        in_layer(point(2, "Key", 5.0, 5.0), "ruins"),
    ]);

    let text = error.to_string();
    let SceneError::ReferenceOutOfLayer(reference) = error else {
        panic!("another error: {text}");
    };
    assert_eq!((reference.entity, &reference.layer), (id(1), &None));
    assert_eq!(
        (reference.named, reference.named_layer.as_deref()),
        (id(2), Some("ruins"))
    );
}

/// Criterion 6: it is no error when the entity that is referred to is always loaded. The
/// reference joins nothing (criterion 4), and the unit stays in its layer.
#[test]
fn req_scene_040_an_entity_of_a_layer_names_one_that_is_always_loaded() {
    let world = built(vec![
        street(1),
        in_layer(lock(point(2, "Door", 5.0, 5.0), id(1)), "ruins"),
    ]);

    assert_eq!(units(&world.parts), [(vec![2], cell(0, 0, 0))]);
    assert_eq!(world.parts.units[0].layer.as_deref(), Some("ruins"));
    assert_eq!(always(&world.parts), [(1, WhyAlwaysLoaded::TooLarge)]);
    assert_eq!(report(&world.parts), []);
}

/// Two units of one layer with a reference become one unit of that layer (criterion 1),
/// in a cell of its own beside the content of no layer.
#[test]
fn req_scene_040_units_of_one_layer_with_a_reference_become_one_unit_of_it() {
    let world = built(vec![
        in_layer(lock(point(1, "Door", 2.0, 5.0), id(2)), "ruins"),
        in_layer(point(2, "Key", 14.0, 5.0), "ruins"),
        point(3, "Well", 2.0, 5.0),
    ]);

    // The box of the two is 12 long: a cell of level 1.
    assert_eq!(
        units(&world.parts),
        [(vec![1, 2], cell(1, 0, 0)), (vec![3], cell(0, 0, 0))]
    );
    assert_eq!(world.parts.units[0].layer.as_deref(), Some("ruins"));
    assert_eq!(world.header.layers, ["ruins"]);
    let of_header: Vec<_> = world
        .header
        .cells
        .iter()
        .map(|of| (of.layer, of.cell))
        .collect();
    assert_eq!(of_header, [(None, cell(0, 0, 0)), (Some(0), cell(1, 0, 0))]);
    // The part of the layer says that the two are put into a world together.
    assert_eq!(world.cells[0].together, []);
    assert_eq!(world.cells[1].together, [(id(1), id(2))]);
}

/// The content of a layer has a place (REQ-SCENE-035): units of a layer that a reference
/// joins into one that no longer fits the grid stop the build. Without the layer the
/// joined unit would be always loaded (criterion 3).
#[test]
fn req_scene_040_units_of_a_layer_that_are_joined_have_to_fit_the_grid() {
    let error = failed(vec![
        in_layer(lock(point(1, "Door", 0.0, 5.0), id(2)), "ruins"),
        in_layer(point(2, "Key", 90.0, 5.0), "ruins"),
    ]);

    let text = error.to_string();
    let SceneError::LayerWithoutPlace {
        entity, layer, why, ..
    } = error
    else {
        panic!("another error: {text}");
    };
    assert_eq!((entity, layer.as_str()), (id(1), "ruins"));
    assert_eq!(why, WhyAlwaysLoaded::JoinedTooLarge);
    assert!(
        text.contains("references join its unit with others"),
        "{text}"
    );
}
