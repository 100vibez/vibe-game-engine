//! What the build step makes of the marks: which entities are always loaded, and why.

use serde_json::json;
use vibe_scene::{ReferenceEffect, SceneError, TwoMarks, WhyAlwaysLoaded};

use crate::{
    always, block, built, cell, failed, id, in_parts, marked, parts, point, units, with, MARKED,
    OVER, REACHES, SETTING, UNDER,
};

/// Criterion 1: a marked entity and every entity under it are in no cell. They are in the
/// always loaded part, though each of them has a place in the grid.
#[test]
fn req_scene_035_a_marked_entity_is_always_loaded_with_everything_under_it() {
    let world = built(vec![
        marked(point(1, "Music", 5.0, 5.0)),
        block(2, "Speaker", 1.0, 0.0, [1.0, 1.0, 1.0]).with_parent(id(1)),
        point(3, "Cable", 0.0, 0.0).with_parent(id(2)),
        block(4, "House", 5.0, 5.0, [2.0, 2.0, 2.0]),
    ]);

    let whole = [("Music", MARKED), ("Speaker", UNDER), ("Cable", UNDER)];
    assert_eq!(always(&world.parts), whole);
    assert_eq!(units(&world), [(vec!["House".to_owned()], cell(0, 0, 0))]);
    let (always_loaded, cells) = in_parts(&world);
    assert_eq!(always_loaded, ["Music", "Speaker", "Cable"]);
    assert_eq!(cells, [["House"]]);
    // The three are one unit of their part, so a game gets them in one frame.
    let units = world.always_loaded.clone().into_units();
    let units = units.expect("the units of the always loaded part");
    assert_eq!(units.iter().map(Vec::len).collect::<Vec<_>>(), [3]);
}

/// Criterion 3: a mark under a mark is an error that names both entities, also with an
/// entity without a mark between the two.
#[test]
fn req_scene_035_a_mark_under_a_mark_is_an_error_that_names_both() {
    let error = failed(vec![
        marked(point(1, "Music", 5.0, 5.0)),
        point(2, "Speaker", 0.0, 0.0).with_parent(id(1)),
        marked(point(3, "Cable", 0.0, 0.0)).with_parent(id(2)),
    ]);

    let SceneError::MarkUnderMark(marks) = &error else {
        panic!("another error: {error}");
    };
    let wanted = TwoMarks {
        entity: id(3),
        name: "Cable".to_owned(),
        layer: None,
        over: id(1),
        over_name: "Music".to_owned(),
        over_layer: None,
    };
    assert_eq!(**marks, wanted);
    let text = error.to_string();
    assert!(
        text.contains("'Cable'") && text.contains("'Music'"),
        "{text}"
    );
    assert_eq!(text.matches("marked as always loaded").count(), 2, "{text}");
}

/// Criterion 4: an entity that is not marked and has a marked entity somewhere under it
/// is always loaded, alone. The entities directly under it are looked at one by one: the
/// house is a unit in its cell.
#[test]
fn req_scene_035_an_entity_over_a_marked_one_is_always_loaded_alone() {
    let world = built(vec![
        point(1, "Village", 5.0, 5.0),
        point(2, "Square", 0.0, 0.0).with_parent(id(1)),
        marked(point(3, "Bell", 0.0, 0.0)).with_parent(id(2)),
        point(4, "Rope", 0.0, 0.0).with_parent(id(3)),
        block(5, "House", 20.0, 0.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
        point(6, "Door", 0.0, 0.0).with_parent(id(5)),
        point(7, "Bench", 1.0, 0.0).with_parent(id(2)),
    ]);

    assert_eq!(
        always(&world.parts),
        [
            ("Village", OVER),
            ("Square", OVER),
            ("Bell", MARKED),
            ("Rope", UNDER),
        ]
    );
    let house = vec!["House".to_owned(), "Door".to_owned()];
    assert_eq!(
        units(&world),
        [
            (vec!["Bench".to_owned()], cell(0, 0, 0)),
            (house, cell(0, 2, 0)),
        ]
    );
}

/// Criterion 5: an entity with a `DirectionalLight` or a `Skybox` is always loaded with
/// everything under it, and so is one with a component type of a game that says so when
/// it is registered. A `PointLight` has a place.
#[test]
fn req_scene_035_a_sun_and_a_sky_are_always_loaded_without_a_mark() {
    let sun = with(point(1, "Sun", 5.0, 5.0), "DirectionalLight", json!({}));
    let sky = with(point(3, "Sky", 5.0, 5.0), "Skybox", json!({}));
    let weather = with(
        point(4, "Weather", 5.0, 5.0),
        "Weather",
        json!({ "rain": 0.5 }),
    );
    let lamp = with(
        point(5, "Lamp", 5.0, 5.0),
        "PointLight",
        json!({ "range": 2.0 }),
    );
    let world = built(vec![
        sun,
        point(2, "Halo", 0.0, 0.0).with_parent(id(1)),
        sky,
        weather,
        lamp,
    ]);

    assert_eq!(
        always(&world.parts),
        [
            ("Sun", REACHES),
            ("Halo", UNDER),
            ("Sky", REACHES),
            ("Weather", REACHES),
        ]
    );
    assert_eq!(units(&world), [(vec!["Lamp".to_owned()], cell(0, 0, 0))]);
}

/// Criterion 5: a type that says nothing when it is registered has a place.
#[test]
fn req_scene_035_a_type_that_does_not_say_so_has_a_place() {
    let mut registry = vibe_scene::ComponentRegistry::with_builtins();
    registry.register::<crate::Weather>("Weather");
    let weather = with(
        point(1, "Weather", 5.0, 5.0),
        "Weather",
        json!({ "rain": 0.5 }),
    );

    let world = crate::built_with(&crate::scene(vec![weather]), &registry);

    assert_eq!(always(&world.parts), []);
    assert_eq!(units(&world), [(vec!["Weather".to_owned()], cell(0, 0, 0))]);
}

/// Criteria 3 and 5: only a mark under a mark is an error. A sun under a marked entity, a
/// marked entity under a sun and an entity with both are always loaded, and the mark is
/// the reason where the entity has it.
#[test]
fn req_scene_035_a_component_that_reaches_everywhere_is_no_mark() {
    let sun = |number, name| with(point(number, name, 5.0, 5.0), "DirectionalLight", json!({}));
    let parts = parts(vec![
        marked(point(1, "Sky", 5.0, 5.0)),
        sun(2, "Sun").with_parent(id(1)),
        sun(3, "Moon"),
        marked(point(4, "Stars", 0.0, 0.0)).with_parent(id(3)),
        marked(sun(5, "Lantern")),
    ]);

    assert_eq!(
        always(&parts),
        [
            ("Sky", MARKED),
            ("Sun", UNDER),
            ("Moon", REACHES),
            ("Stars", UNDER),
            ("Lantern", MARKED),
        ]
    );
    assert_eq!(parts.units, []);
}

/// Criterion 6: an entity that carries a setting of the scene is always loaded, wherever
/// it is, alone: the stone under it has its cell. The entity over it is always loaded too.
#[test]
fn req_scene_035_an_entity_with_a_setting_of_the_scene_is_always_loaded() {
    let light = json!({ "color": [1.0, 1.0, 1.0], "intensity": 0.25 });
    let fog = json!({ "color": [0.5, 0.5, 0.5], "density": 0.1 });
    let world = built(vec![
        point(1, "Weather", 5.0, 5.0),
        with(point(2, "Light", 0.0, 0.0), "AmbientLight", light).with_parent(id(1)),
        point(3, "Stone", 0.0, 0.0).with_parent(id(2)),
        with(point(4, "Fog", 25.0, 5.0), "FogSettings", fog),
        point(5, "Tree", 5.0, 5.0),
    ]);

    assert_eq!(
        always(&world.parts),
        [("Weather", OVER), ("Light", SETTING), ("Fog", SETTING)]
    );
    let (always_loaded, cells) = in_parts(&world);
    assert_eq!(always_loaded, ["Weather", "Light", "Fog"]);
    assert_eq!(cells, [["Stone", "Tree"]]);
    let light = &world.always_loaded.entities[1];
    assert!(light
        .components
        .iter()
        .any(|(name, _)| name == "AmbientLight"));
}

/// Criterion 8: the report has every entity that is always loaded with its reason, so
/// their number is its length. The reasons of the marks stand beside that of the size.
#[test]
fn req_scene_035_the_report_says_why_each_entity_is_always_loaded() {
    let parts = parts(vec![
        block(1, "Road", 0.0, 0.0, [100.0, 1.0, 1.0]),
        point(2, "Region", 5.0, 5.0),
        marked(point(3, "Music", 0.0, 0.0)).with_parent(id(2)),
        point(4, "Speaker", 0.0, 0.0).with_parent(id(3)),
        with(point(5, "Sun", 5.0, 5.0), "DirectionalLight", json!({})),
        point(6, "Stone", 5.0, 5.0),
    ]);

    assert_eq!(
        always(&parts),
        [
            ("Road", WhyAlwaysLoaded::TooLarge),
            ("Region", OVER),
            ("Music", MARKED),
            ("Speaker", UNDER),
            ("Sun", REACHES),
        ]
    );
    assert_eq!(parts.always_loaded.len(), 5);
    assert_eq!(parts.units.len(), 1);
}

/// A marked entity is always loaded for the references too (REQ-SCENE-040, criteria 4
/// and 5): a reference to it joins nothing, and a unit that it names is always loaded.
#[test]
fn req_scene_035_a_reference_treats_a_marked_entity_as_always_loaded() {
    let lock = |entity, key: u128| with(entity, "Lock", json!({ "key": id(key) }));
    let world = built(vec![
        lock(marked(point(1, "Keeper", 5.0, 5.0)), 2),
        point(2, "Gate", 5.0, 5.0),
        lock(point(3, "Door", 25.0, 5.0), 1),
    ]);

    assert_eq!(
        always(&world.parts),
        [
            ("Keeper", MARKED),
            ("Gate", WhyAlwaysLoaded::NamedByAlwaysLoaded),
        ]
    );
    assert_eq!(units(&world), [(vec!["Door".to_owned()], cell(0, 2, 0))]);
    let made: Vec<(&str, &str, ReferenceEffect)> = world
        .parts
        .references
        .iter()
        .map(|it| (it.entity.as_str(), it.named.as_str(), it.effect))
        .collect();
    assert_eq!(
        made,
        [("Keeper", "Gate", ReferenceEffect::MadeAlwaysLoaded)]
    );
}

/// An entity that is not enabled is not spawned (REQ-SCENE-004), so its mark and its sun
/// make nothing always loaded.
#[test]
fn req_scene_035_the_mark_of_an_entity_that_is_not_spawned_counts_for_nothing() {
    let mut ghost = marked(point(2, "Ghost", 0.0, 0.0)).with_parent(id(1));
    ghost.enabled = false;
    let mut sun = with(point(3, "Sun", 5.0, 5.0), "DirectionalLight", json!({}));
    sun.enabled = false;
    let world = built(vec![point(1, "House", 5.0, 5.0), ghost, sun]);

    assert_eq!(always(&world.parts), []);
    assert_eq!(units(&world), [(vec!["House".to_owned()], cell(0, 0, 0))]);
}
