//! What the build step makes of the entities of a world that name a layer.

use serde_json::json;
use uuid::Uuid;
use vibe_scene::{
    AxisBox, BuiltWorld, CellOfWorld, EntityData, SceneError, TwoMarks, WhyAlwaysLoaded,
    WorldHeader,
};

use crate::{
    always, block, built, built_with, cell, failed, id, in_layer, in_parts, marked, parts, point,
    registry, scene, with, MARKED, OVER_LAYER, REACHES, SETTING, UNDER,
};

/// The units of a built world, by the name of their root, each with its layer.
fn layers_of(entities: Vec<EntityData>) -> Vec<(String, Option<String>)> {
    let units = parts(entities).units.into_iter();
    units.map(|unit| (unit.name, unit.layer)).collect()
}

fn some(layer: &str) -> Option<String> {
    Some(layer.to_owned())
}

/// Criterion 2: the entity that names a layer and every entity under it belong to the
/// layer. They are one unit of it, in the cell of their box.
#[test]
fn req_scene_035_an_entity_that_names_a_layer_is_of_it_with_everything_under_it() {
    let world = built(vec![
        in_layer(point(1, "Ruins", 5.0, 5.0), "after the fire"),
        block(2, "Wall", 1.0, 0.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
        point(3, "Ash", 0.0, 0.0).with_parent(id(2)),
        block(4, "Well", 5.0, 5.0, [2.0, 2.0, 2.0]),
    ]);

    let units = &world.parts.units;
    assert_eq!(units.len(), 2);
    assert_eq!(units[0].root, id(1));
    assert_eq!(units[0].entities, [id(1), id(2), id(3)]);
    assert_eq!(units[0].layer, some("after the fire"));
    assert_eq!(units[0].cell, cell(0, 0, 0));
    assert_eq!((units[1].root, &units[1].layer), (id(4), &None));
    assert_eq!(always(&world.parts), []);
}

/// Criterion 2: the content of a layer is divided into units and put into cells as other
/// content is, apart from the content of other layers and of no layer. Two cells have
/// content of no layer and of the layer "before"; one of them has content of the layer
/// "after" too.
#[test]
fn req_scene_035_a_cell_has_the_content_of_each_layer_apart() {
    let world = built(vec![
        block(1, "Well", 5.0, 5.0, [2.0, 2.0, 2.0]),
        block(2, "Rock", 25.0, 5.0, [2.0, 2.0, 2.0]),
        in_layer(block(3, "House", 4.0, 4.0, [2.0, 2.0, 2.0]), "before"),
        point(4, "Door", 0.0, 0.0).with_parent(id(3)),
        in_layer(block(5, "Barn", 24.0, 4.0, [2.0, 2.0, 2.0]), "before"),
        in_layer(block(6, "Cart", 6.0, 6.0, [1.0, 1.0, 1.0]), "before"),
        in_layer(block(7, "Ruin", 4.0, 4.0, [2.0, 2.0, 2.0]), "after"),
    ]);

    // The names of the layers are in their order as texts, and the cells of no layer
    // come first.
    let header = &world.header;
    assert_eq!(header.layers, ["after", "before"]);
    let of_header = |of: &CellOfWorld| (header.layer_of(of), of.cell, of.entities);
    assert_eq!(
        header.cells.iter().map(of_header).collect::<Vec<_>>(),
        [
            (None, cell(0, 0, 0), 1),
            (None, cell(0, 2, 0), 1),
            (Some("after"), cell(0, 0, 0), 1),
            (Some("before"), cell(0, 0, 0), 3),
            (Some("before"), cell(0, 2, 0), 1),
        ]
    );
    assert_eq!(
        header.cells.iter().map(|of| of.layer).collect::<Vec<_>>(),
        [None, None, Some(0), Some(1), Some(1)]
    );
    assert_eq!(header.place_of_layer("before"), Some(1));
    assert_eq!(header.place_of_layer("never"), None);
    let (always_loaded, cells) = in_parts(&world);
    assert_eq!(always_loaded, Vec::<&str>::new());
    assert_eq!(
        cells,
        [
            vec!["Well"],
            vec!["Rock"],
            vec!["Ruin"],
            vec!["House", "Door", "Cart"],
            vec!["Barn"],
        ]
    );
    // The box of a part is around its own units, and not around those of another layer.
    let around = AxisBox {
        min: [3.0, -1.0, 3.0].into(),
        max: [6.5, 1.0, 6.5].into(),
    };
    assert_eq!(header.cells[3].bounds, around);
}

/// The same scene is built to the same world, with its layers.
#[test]
fn req_scene_035_the_same_scene_gives_the_same_layers() {
    let scene = scene(vec![
        in_layer(block(1, "House", 4.0, 4.0, [2.0, 2.0, 2.0]), "b"),
        in_layer(block(2, "Ruin", 4.0, 4.0, [2.0, 2.0, 2.0]), "a"),
        in_layer(block(3, "Barn", 24.0, 4.0, [2.0, 2.0, 2.0]), "c"),
    ]);

    let first = built_with(&scene, &registry());
    let second = built_with(&scene, &registry());

    assert_eq!(first, second);
    let bytes = |world: &BuiltWorld| world.header.to_bytes().expect("the header");
    assert_eq!(bytes(&first), bytes(&second));
    let read = WorldHeader::from_bytes(&bytes(&first)).expect("the header is read");
    assert_eq!(read, first.header);
}

/// Criterion 3: an entity with a mark under an entity with a mark is an error that names
/// both, whichever of the two marks each has.
#[test]
fn req_scene_035_a_mark_of_a_layer_under_a_mark_is_an_error_that_names_both() {
    type Mark = fn(EntityData) -> EntityData;
    let ruins: Mark = |entity| in_layer(entity, "ruins");
    let ashes: Mark = |entity| in_layer(entity, "ashes");
    let cases: [(Mark, Option<&str>, Mark, Option<&str>); 4] = [
        (ruins, Some("ruins"), ruins, Some("ruins")),
        (ruins, Some("ruins"), ashes, Some("ashes")),
        (marked, None, ruins, Some("ruins")),
        (ruins, Some("ruins"), marked, None),
    ];
    for (mark_over, wanted_over, mark_under, wanted_under) in cases {
        let error = failed(vec![
            mark_over(point(1, "Village", 5.0, 5.0)),
            point(2, "Street", 0.0, 0.0).with_parent(id(1)),
            mark_under(point(3, "House", 0.0, 0.0)).with_parent(id(2)),
        ]);

        let SceneError::MarkUnderMark(marks) = &error else {
            panic!("another error: {error}");
        };
        let wanted = TwoMarks {
            entity: id(3),
            name: "House".to_owned(),
            layer: wanted_under.map(str::to_owned),
            over: id(1),
            over_name: "Village".to_owned(),
            over_layer: wanted_over.map(str::to_owned),
        };
        assert_eq!(**marks, wanted);
        let text = error.to_string();
        let said = |layer: Option<&str>| match layer {
            Some(layer) => format!("marked as of the layer '{layer}'"),
            None => "marked as always loaded".to_owned(),
        };
        assert!(text.contains(&format!("'House' ({}) is {}", id(3), said(wanted_under))));
        assert!(text.contains(&format!(
            "'Village' ({}) over it is {}",
            id(1),
            said(wanted_over)
        )));
    }
}

/// Criterion 4: an entity of no layer that has an entity under it that names a layer is
/// always loaded, alone. The entities under it are looked at one by one: the one is a
/// unit of the layer, and the other a unit of no layer.
#[test]
fn req_scene_035_an_entity_over_a_layer_is_always_loaded_alone() {
    let world = built(vec![
        point(1, "Village", 5.0, 5.0),
        point(2, "Street", 0.0, 0.0).with_parent(id(1)),
        in_layer(block(3, "Ruin", 0.0, 0.0, [2.0, 2.0, 2.0]), "after").with_parent(id(2)),
        block(4, "Well", 20.0, 0.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
    ]);

    assert_eq!(
        always(&world.parts),
        [("Village", OVER_LAYER), ("Street", OVER_LAYER)]
    );
    let (always_loaded, cells) = in_parts(&world);
    assert_eq!(always_loaded, ["Village", "Street"]);
    assert_eq!(cells, [vec!["Well"], vec!["Ruin"]]);
    let units = world.parts.units.iter();
    let layers: Vec<_> = units.map(|unit| unit.layer.as_deref()).collect();
    assert_eq!(layers, [Some("after"), None]);
}

/// An entity over always loaded content and over a layer has the reason of the always
/// loaded content.
#[test]
fn req_scene_035_an_entity_over_both_kinds_has_the_reason_of_the_always_loaded_one() {
    let parts = parts(vec![
        point(1, "Village", 5.0, 5.0),
        in_layer(point(2, "Ruin", 0.0, 0.0), "after").with_parent(id(1)),
        marked(point(3, "Bell", 0.0, 0.0)).with_parent(id(1)),
    ]);

    assert_eq!(always(&parts), [("Village", crate::OVER), ("Bell", MARKED)]);
}

/// What stops the build for an entity of a layer that would be always loaded: the
/// entity, its layer and the reason.
fn without_place(entities: Vec<EntityData>) -> (Uuid, String, WhyAlwaysLoaded, String) {
    let error = failed(entities);
    let text = error.to_string();
    let SceneError::LayerWithoutPlace {
        entity, layer, why, ..
    } = error
    else {
        panic!("another error: {text}");
    };
    (entity, layer, why, text)
}

/// The content of a layer has a place. An entity of a layer that is too large for the
/// grid, or that the grid has no cell for, stops the build: it is not made always loaded
/// as an entity of no layer is (REQ-SCENE-034), because it would then be in the running
/// world while its layer is off.
#[test]
fn req_scene_035_an_entity_of_a_layer_that_does_not_fit_the_grid_stops_the_build() {
    let flood = in_layer(block(1, "Flood", 0.0, 0.0, [100.0, 1.0, 4.0]), "flood");
    let (entity, layer, why, text) = without_place(vec![flood]);
    assert_eq!((entity, layer.as_str()), (id(1), "flood"));
    assert_eq!(why, WhyAlwaysLoaded::TooLarge);
    assert!(
        text.contains("'Flood'") && text.contains("of the layer 'flood'"),
        "{text}"
    );
    assert!(
        text.contains("longer than a cell of the highest level"),
        "{text}"
    );

    // The entities under it do not fit one cell together.
    let (entity, _, why, _) = without_place(vec![
        in_layer(point(1, "Camps", 0.0, 0.0), "war"),
        block(2, "North", 0.0, -40.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
        block(3, "South", 0.0, 40.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
    ]);
    assert_eq!((entity, why), (id(1), WhyAlwaysLoaded::TooLarge));

    let far = in_layer(point(1, "Star", 1.0e30, 0.0), "night");
    let (entity, _, why, _) = without_place(vec![far]);
    assert_eq!((entity, why), (id(1), WhyAlwaysLoaded::OutOfTheGrid));
}

/// An entity that is always loaded for what it has cannot be of a layer: with the mark of
/// a layer itself, or under an entity that has it.
#[test]
fn req_scene_035_what_is_always_loaded_for_what_it_has_cannot_be_of_a_layer() {
    let sun = |entity| with(entity, "DirectionalLight", json!({}));
    let light = |entity| with(entity, "AmbientLight", json!({ "intensity": 0.5 }));
    type Has = fn(EntityData) -> EntityData;
    let cases: [(Has, WhyAlwaysLoaded); 3] = [(sun, REACHES), (light, SETTING), (marked, MARKED)];
    for (has, wanted) in cases {
        let both = has(in_layer(point(1, "Night", 5.0, 5.0), "night"));
        let (entity, layer, why, _) = without_place(vec![both]);
        assert_eq!((entity, layer.as_str(), why), (id(1), "night", wanted));
    }
    for (has, wanted) in [(sun as Has, REACHES), (light as Has, SETTING)] {
        let (entity, layer, why, text) = without_place(vec![
            in_layer(point(1, "Night", 5.0, 5.0), "night"),
            point(2, "Sky", 0.0, 0.0).with_parent(id(1)),
            has(point(3, "Moon", 0.0, 0.0)).with_parent(id(2)),
        ]);
        assert_eq!((entity, layer.as_str(), why), (id(3), "night", wanted));
        assert!(
            text.contains("'Moon'") && text.contains("'night'"),
            "{text}"
        );
    }
}

/// An entity that names a layer under an entity with a component that reaches everywhere
/// would be always loaded with that entity. Under an entity with a setting of the scene,
/// which is always loaded alone, it is a unit of its layer.
#[test]
fn req_scene_035_a_layer_under_a_sun_stops_the_build_and_under_a_setting_does_not() {
    let (entity, layer, why, _) = without_place(vec![
        with(point(1, "Sun", 5.0, 5.0), "DirectionalLight", json!({})),
        in_layer(point(2, "Flare", 0.0, 0.0), "noon").with_parent(id(1)),
    ]);
    assert_eq!((entity, layer.as_str(), why), (id(2), "noon", UNDER));

    let light = with(
        point(1, "Light", 5.0, 5.0),
        "AmbientLight",
        json!({ "intensity": 0.5 }),
    );
    let glow = in_layer(point(2, "Glow", 0.0, 0.0), "noon").with_parent(id(1));
    let parts = parts(vec![light, glow]);
    assert_eq!(always(&parts), [("Light", SETTING)]);
    assert_eq!(parts.units[0].layer, some("noon"));
}

/// A mark of a layer has the name of the layer: a text that is not empty.
#[test]
fn req_scene_035_a_mark_of_a_layer_without_a_name_stops_the_build() {
    for data in [json!({}), json!({ "name": "" }), json!({ "name": 5 })] {
        let error = failed(vec![with(point(1, "Ruin", 5.0, 5.0), "InLayer", data)]);

        let text = error.to_string();
        let SceneError::LayerName { entity, name, .. } = error else {
            panic!("another error: {text}");
        };
        assert_eq!((entity, name.as_str()), (id(1), "Ruin"));
        assert!(text.contains("names no layer"), "{text}");
    }
    // Any other text is a name, and two texts are two layers.
    let layers = layers_of(vec![
        in_layer(point(1, "One", 5.0, 5.0), "../a/b"),
        in_layer(point(2, "Two", 5.0, 5.0), " "),
        in_layer(point(3, "Three", 5.0, 5.0), "After"),
        in_layer(point(4, "Four", 5.0, 5.0), "after"),
    ]);
    let names: Vec<_> = layers.into_iter().map(|(_, layer)| layer).collect();
    assert_eq!(
        names,
        [some("../a/b"), some(" "), some("After"), some("after")]
    );
}

/// Criterion 8: the report of the build has the number of the entities that are always
/// loaded, and each layer with the number of its units.
#[test]
fn req_scene_035_the_report_has_each_layer_with_the_number_of_its_units() {
    let parts = parts(vec![
        point(1, "Village", 5.0, 5.0),
        in_layer(point(2, "House", 0.0, 0.0), "before").with_parent(id(1)),
        point(3, "Door", 0.0, 0.0).with_parent(id(2)),
        in_layer(point(4, "Barn", 20.0, 0.0), "before").with_parent(id(1)),
        in_layer(point(5, "Ruin", 0.0, 0.0), "after").with_parent(id(1)),
        point(6, "Well", 0.0, 0.0).with_parent(id(1)),
        marked(point(7, "Music", 0.0, 0.0)),
    ]);

    assert_eq!(parts.layers(), [("after", 1), ("before", 2)]);
    assert_eq!(parts.always_loaded.len(), 2);
    assert_eq!(parts.units.len(), 4);
    // A world without a layer has none in its report.
    assert_eq!(crate::parts(vec![point(1, "Well", 5.0, 5.0)]).layers(), []);
}

/// An entity that is not enabled is not spawned (REQ-SCENE-004), so its mark names no
/// layer, and the entities under it are in none.
#[test]
fn req_scene_035_the_mark_of_an_entity_that_is_not_spawned_names_no_layer() {
    let mut off = in_layer(point(1, "Ruin", 5.0, 5.0), "after");
    off.enabled = false;
    let world = built(vec![
        off,
        point(2, "Ash", 0.0, 0.0).with_parent(id(1)),
        point(3, "Well", 5.0, 5.0),
    ]);

    assert_eq!(world.header.layers, Vec::<String>::new());
    assert_eq!(world.parts.units.len(), 1);
    assert_eq!(world.parts.units[0].layer, None);
}
