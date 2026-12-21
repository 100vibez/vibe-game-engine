//! REQ-EDITOR-072: the values of `RigidBody` and `Collider` are changed in the Inspector.

use egui_kittest::kittest::Queryable;
use serde_json::{json, Value};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::shell::EditorShell;
use vibe_physics::{Collider, ColliderShape, RigidBodyType};
use vibe_scene::{ComponentData, ComponentRegistry, EntityIdMap, SceneSpawner, SpawnWarning};

use crate::support::*;

/// A shell with the selected entity Crate, which has the component `name` with `data`.
fn shell_with(dir: &TempDir, name: &str, data: Value) -> Shell {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Crate");
    let document = session.active_document_mut().expect("a scene is active");
    let entity = &mut document.entities[0];
    let id = entity.id;
    entity
        .components
        .insert(name.to_string(), ComponentData(data));
    session.set_selection(vec![id]);
    harness_of(EditorShell::new(session))
}

/// A collider as a scene has it when every field is written.
fn sphere() -> Value {
    serde_json::to_value(Collider::default()).expect("json")
}

fn component(harness: &Shell, name: &str) -> Value {
    let document = harness.state().session.active_document();
    let entity = &document.expect("a scene is active").entities[0];
    entity.components[name].as_json().clone()
}

fn undo_count(harness: &Shell) -> usize {
    let scene = harness.state().session.scenes.active_scene();
    scene.expect("scene").command_history().undo_count()
}

fn value(harness: &Shell, label: &str) -> String {
    let value = harness.get_by_label(label).value();
    value.unwrap_or_else(|| panic!("{label} has a value"))
}

fn number(harness: &Shell, label: &str) -> f64 {
    let text = value(harness, label);
    text.parse()
        .unwrap_or_else(|_| panic!("{label} shows a number: {text}"))
}

/// Opens the list `name` and clicks `item`.
fn choose(harness: &mut Shell, name: &str, item: &str) {
    click(harness, name);
    click(harness, item);
}

fn type_number(harness: &mut Shell, label: &str, text: &str) {
    click(harness, label);
    harness.get_by_label(label).type_text(text);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

/// Spawns the scene as a game does, with the names that the engine registers.
fn spawn(harness: &Shell) -> (vibe_core::World, vibe_core::ecs::Entity, Vec<SpawnWarning>) {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<RigidBodyType>("RigidBody");
    registry.register_with_defaults::<Collider>("Collider");
    let mut world = vibe_core::World::new();
    world.insert_resource(registry);
    let document = harness.state().session.active_document().expect("scene");
    let id: Uuid = document.entities[0].id;
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, document).expect("spawned");
    let entity = world.resource::<EntityIdMap>().get_entity(id);
    (world, entity.expect("Crate is in the world"), warnings)
}

#[test]
fn req_editor_072_the_kind_of_a_body_is_chosen_from_a_list() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "RigidBody", json!("Dynamic"));
    assert_eq!(value(&harness, "Rigid Body Type"), "Dynamic");

    // Shown in words (REQ-EDITOR-213); the scene keeps the name a game reads.
    let kinds = [
        ("Static", RigidBodyType::Static),
        (
            "Kinematic (position)",
            RigidBodyType::KinematicPositionBased,
        ),
        (
            "Kinematic (velocity)",
            RigidBodyType::KinematicVelocityBased,
        ),
        ("Dynamic", RigidBodyType::Dynamic),
    ];
    for (index, (name, kind)) in kinds.into_iter().enumerate() {
        choose(&mut harness, "Rigid Body Type", name);
        assert_eq!(value(&harness, "Rigid Body Type"), name);
        assert_eq!(undo_count(&harness), index + 1 + created(), "{name}");
        let (world, entity, warnings) = spawn(&harness);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(world.get::<RigidBodyType>(entity), Some(&kind));
    }

    assert!(harness.state_mut().session.undo());
    assert_eq!(
        component(&harness, "RigidBody"),
        json!("KinematicVelocityBased")
    );
}

/// The undo steps of a scene before the test changes anything: the created entity.
fn created() -> usize {
    1
}

#[test]
fn req_editor_072_every_shape_that_is_chosen_is_read_by_a_game() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", sphere());
    assert_eq!(value(&harness, "Collider Shape"), "Sphere");

    for name in ["Box", "Capsule", "Cylinder", "Cone", "Sphere"] {
        let steps = undo_count(&harness);
        choose(&mut harness, "Collider Shape", name);
        assert_eq!(value(&harness, "Collider Shape"), name);
        assert_eq!(undo_count(&harness), steps + 1);

        let (world, entity, warnings) = spawn(&harness);
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        let shape = &world.get::<Collider>(entity).expect("a collider").shape;
        let read = serde_json::to_value(shape).expect("json");
        assert_eq!(read, component(&harness, "Collider")["shape"]);
        assert!(read.get(name).is_some(), "{read}");
    }
}

#[test]
fn req_editor_072_sizes_of_the_same_name_stay_when_the_shape_changes() {
    let dir = TempDir::new().expect("temp dir");
    let mut data = sphere();
    data["shape"] = json!({ "Capsule": { "half_height": 1.5, "radius": 0.25 } });
    let mut harness = shell_with(&dir, "Collider", data);

    choose(&mut harness, "Collider Shape", "Cylinder");
    let shape = |harness: &Shell| component(harness, "Collider")["shape"].clone();
    assert_eq!(
        shape(&harness),
        json!({ "Cylinder": { "half_height": 1.5, "radius": 0.25 } })
    );
    choose(&mut harness, "Collider Shape", "Sphere");
    assert_eq!(shape(&harness), json!({ "Sphere": { "radius": 0.25 } }));
}

#[test]
fn req_editor_072_a_size_changes_alone_and_stays_above_zero() {
    let dir = TempDir::new().expect("temp dir");
    let mut data = sphere();
    data["shape"] = json!({ "Box": { "half_extents": [1, 2.0, 3.0] } });
    let mut harness = shell_with(&dir, "Collider", data.clone());
    let extents =
        |harness: &Shell| component(harness, "Collider")["shape"]["Box"]["half_extents"].clone();

    // The first one is written without a fraction, and can still get one.
    type_number(&mut harness, "Collider Half Extents X", "1.25");
    assert_eq!(extents(&harness), json!([1.25, 2.0, 3.0]));
    type_number(&mut harness, "Collider Half Extents Z", "-4");
    let smallest = extents(&harness)[2].as_f64().expect("a number");
    assert!(smallest > 0.0 && smallest < 0.01, "{smallest}");
    // A pane wide enough for its decimals shows it, not zero (REQ-EDITOR-216).
    harness.set_size(egui::vec2(1600.0, 900.0));
    harness.run();
    assert_eq!(number(&harness, "Collider Half Extents Z"), smallest);
    assert_eq!(undo_count(&harness), created() + 2);

    // The other fields are as they were.
    let mut now = component(&harness, "Collider");
    now["shape"] = data["shape"].clone();
    assert_eq!(now, data);
}

#[test]
fn req_editor_072_the_surface_and_the_sensor_switch_are_changed() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", sphere());

    click(&mut harness, "Collider Sensor");
    type_number(&mut harness, "Collider Friction", "1.5");
    type_number(&mut harness, "Collider Restitution", "7");
    type_number(&mut harness, "Collider Density", "-1");

    let (world, entity, warnings) = spawn(&harness);
    assert!(warnings.is_empty(), "{warnings:?}");
    let collider = world.get::<Collider>(entity).expect("a collider");
    assert!(collider.sensor);
    assert_eq!(collider.friction, 1.5);
    assert_eq!(collider.restitution, 1.0, "at most 1");
    assert_eq!(collider.density, 0.0, "at least 0");
    assert_eq!(undo_count(&harness), created() + 4);
}

/// REQ-PHYS-032: a collider asks for the contacts that start with force, from a threshold of
/// impulse that is not below zero.
#[test]
fn req_phys_032_the_impacts_of_a_collider_are_changed() {
    let dir = TempDir::new().expect("temp dir");
    let shape = json!({ "Sphere": { "radius": 0.5 } });
    let mut harness = shell_with(&dir, "Collider", json!({ "shape": shape }));
    assert_eq!(number(&harness, "Collider Impact Threshold"), 0.5);

    click(&mut harness, "Collider Impact Events");
    type_number(&mut harness, "Collider Impact Threshold", "2");
    let (world, entity, warnings) = spawn(&harness);
    assert!(warnings.is_empty(), "{warnings:?}");
    let collider = world.get::<Collider>(entity).expect("a collider");
    assert!(collider.impact_events);
    assert_eq!(collider.impact_threshold, 2.0);

    type_number(&mut harness, "Collider Impact Threshold", "-1");
    let (world, entity, _) = spawn(&harness);
    let collider = world.get::<Collider>(entity).expect("a collider");
    assert_eq!(collider.impact_threshold, 0.0, "at least 0");
    assert_eq!(undo_count(&harness), created() + 3);
}

#[test]
fn req_editor_072_a_field_that_is_left_out_shows_its_default() {
    let dir = TempDir::new().expect("temp dir");
    let shape = json!({ "Sphere": { "radius": 2.0 } });
    let mut harness = shell_with(&dir, "Collider", json!({ "shape": shape }));

    assert_eq!(number(&harness, "Collider Friction"), 0.5);
    assert_eq!(number(&harness, "Collider Density"), 1.0);
    assert_eq!(undo_count(&harness), created(), "showing changes nothing");
    assert_eq!(component(&harness, "Collider"), json!({ "shape": shape }));

    // Only the field that was changed is written.
    type_number(&mut harness, "Collider Friction", "0.75");
    assert_eq!(
        component(&harness, "Collider"),
        json!({ "shape": shape, "friction": 0.75 })
    );
}

#[test]
fn req_editor_072_a_value_the_editor_cannot_set_is_shown_and_kept() {
    let dir = TempDir::new().expect("temp dir");
    let points = json!([
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0]
    ]);
    let data = json!({
        "shape": { "ConvexHull": { "points": points } },
        "restitution": 3.0,
        "colour": "red"
    });
    let mut harness = shell_with(&dir, "Collider", data.clone());

    assert_eq!(value(&harness, "Collider Shape"), "Convex hull");
    harness.get_by_label("4 points");
    assert_eq!(number(&harness, "Collider Restitution"), 3.0);
    assert_eq!(value(&harness, "Collider Colour"), "red");
    assert_eq!(component(&harness, "Collider"), data);

    // Another shape can be chosen, and undo brings the points back.
    choose(&mut harness, "Collider Shape", "Box");
    let (world, entity, _) = spawn(&harness);
    let shape = &world.get::<Collider>(entity).expect("a collider").shape;
    assert!(matches!(shape, ColliderShape::Box { .. }), "{shape:?}");
    assert!(harness.state_mut().session.undo());
    assert_eq!(component(&harness, "Collider"), data);
}

#[test]
fn req_editor_072_data_that_a_game_cannot_read_is_shown_and_can_be_replaced() {
    let dir = TempDir::new().expect("temp dir");
    // The shape that the scene builder wrote before REQ-SCENE-003.
    let old = json!({ "type": "Box", "half_x": 1.0 });
    let mut harness = shell_with(&dir, "Collider", json!({ "shape": old }));
    assert_eq!(value(&harness, "Collider Shape"), "Unknown");
    harness.get_by_label(&old.to_string());
    choose(&mut harness, "Collider Shape", "Sphere");
    assert!(spawn(&harness).2.is_empty());

    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "RigidBody", json!({ "mass": 2 }));
    assert_eq!(value(&harness, "Rigid Body Type"), r#"{"mass":2}"#);
    choose(&mut harness, "Rigid Body Type", "Static");
    assert_eq!(component(&harness, "RigidBody"), json!("Static"));
}

#[test]
fn req_editor_072_a_drag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", sphere());
    let start = harness.get_by_label("Collider Radius").rect().center();
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(10.0 * step as f32, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(40.0, 0.0));
    harness.run();

    let radius = component(&harness, "Collider")["shape"]["Sphere"]["radius"].as_f64();
    assert!(radius > Some(0.5), "{radius:?}");
    assert_eq!(undo_count(&harness), created() + 1);
    assert!(harness.state_mut().session.undo());
    assert_eq!(component(&harness, "Collider"), sphere());
}

#[test]
fn req_editor_072_nothing_is_changed_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", sphere());
    assert!(harness.state_mut().session.play());
    harness.run();
    for field in ["Collider Shape", "Collider Radius", "Collider Friction"] {
        assert!(is_disabled(&harness, field), "{field}");
    }
}

/// REQ-PHYS-025, criterion 6: the editor adds the shapes made from a model.
#[test]
fn req_phys_025_the_editor_offers_the_shapes_made_from_models() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", sphere());

    for (shown, name) in [
        ("Model (triangles)", "ModelTriMesh"),
        ("Model (convex hull)", "ModelConvexHull"),
    ] {
        choose(&mut harness, "Collider Shape", shown);
        assert_eq!(value(&harness, "Collider Shape"), shown);
        harness.get_by_label("the model of the Mesh");
        let written = component(&harness, "Collider")["shape"].clone();
        assert_eq!(written, json!({ name: { "model": null, "mesh": null } }));
        let (world, entity, warnings) = spawn(&harness);
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        let shape = &world.get::<Collider>(entity).expect("a collider").shape;
        assert_eq!(serde_json::to_value(shape).expect("json"), written);
    }

    // The model and the mesh stay when the kind changes.
    let mut data = sphere();
    data["shape"] = json!({ "ModelConvexHull": { "model": "models/rock.glb", "mesh": "Rock" } });
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "Collider", data);
    harness.get_by_label("models/rock.glb, mesh 'Rock'");
    choose(&mut harness, "Collider Shape", "Model (triangles)");
    let shape = component(&harness, "Collider")["shape"].clone();
    let kept = json!({ "ModelTriMesh": { "model": "models/rock.glb", "mesh": "Rock" } });
    assert_eq!(shape, kept);
}

/// Opens Add Component and searches for `text`.
fn search_to_add(harness: &mut Shell, text: &str) {
    click(harness, "Add Component");
    harness.get_by_label("Search components").focus();
    harness.run();
    harness.get_by_label("Search components").type_text(text);
    harness.run();
}

/// REQ-PHYS-007, criterion 10: Add Component offers the components of the physics in 2D,
/// and adds each with the default of its type, which a game with them reads: those of a body,
/// the character and the one-way colliders.
#[test]
fn req_phys_007_add_component_offers_the_components_of_the_physics_in_2d() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with(&dir, "RigidBody", json!("Dynamic"));

    // The tile colliders first: the section of the collider, which is taller, would push the
    // button out of view.
    search_to_add(&mut harness, "tile colliders");
    click(&mut harness, "Tile Colliders");
    search_to_add(&mut harness, "2d");
    for shown in [
        "Rigid Body 2D",
        "Collider 2D",
        "Character Controller 2D",
        "Velocity 2D",
        "Gravity Scale 2D",
        "Damping 2D",
        "Locked Axes 2D",
        "Ccd 2D",
        "Collision Groups 2D",
        "External Force 2D",
    ] {
        harness.get_by_label(shown);
    }
    click(&mut harness, "Collider 2D");

    // A circle is a shape of 2D only.
    let collider = component(&harness, "Collider2d");
    assert_eq!(collider["shape"], json!({ "Circle": { "radius": 0.5 } }));
    assert_eq!(
        component(&harness, "TileColliders"),
        json!({ "friction": 0.5, "one_way": false })
    );
    expect_read_by_a_2d_game(&harness);

    // The character and the one-way colliders, on an entity of their own, so that the button
    // stays in view: the longest last.
    let mut harness = shell_with(&dir, "RigidBody2d", json!("KinematicPositionBased"));
    for (search, shown) in [
        ("one way", "One Way"),
        ("pass one way", "Pass One Way"),
        ("character controller 2d", "Character Controller 2D"),
    ] {
        search_to_add(&mut harness, search);
        click(&mut harness, shown);
    }
    // The default step of the controller, 0.3 m, as an `f32`.
    let controller = component(&harness, "CharacterController2d");
    let step = controller["max_step_height"].as_f64().expect("a number");
    assert!((step - 0.3).abs() < 1e-6, "{controller}");
    let normal = json!({ "normal": [0.0, 1.0] });
    assert_eq!(component(&harness, "OneWay"), normal);
    assert_eq!(component(&harness, "PassOneWay"), json!({}));
    expect_read_by_a_2d_game(&harness);
}

/// Checks that the registry of a 2D game spawns the open scene without a warning.
fn expect_read_by_a_2d_game(harness: &Shell) {
    let mut registry = vibe_engine::component_registry();
    vibe_engine::register_physics_2d(&mut registry);
    let mut world = vibe_core::World::new();
    world.insert_resource(registry);
    let document = harness.state().session.active_document().expect("scene");
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, document).expect("spawned");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn req_editor_281_collider_number_edges_survive_filter_and_divider_drag() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = shell_with(&dir, "Collider", sphere());
    let field = "Collider Impact Threshold";
    let right = |h: &Shell| h.get_by_label(field).rect().right();
    let edge = right(&h);
    assert!((edge - h.get_by_label("Collider Friction").rect().right()).abs() <= 1.);
    assert!(h.get_by_label("N·s").rect().left() > edge);
    let at = h.get_by_label(field).rect().left_center() - egui::vec2(3., 0.);
    h.hover_at(at);
    h.drag_at(at);
    h.run();
    h.hover_at(at + egui::vec2(24., 0.));
    h.run();
    h.drop_at(at + egui::vec2(24., 0.));
    h.run();
    assert!((right(&h) - edge).abs() <= 1.);
    h.get_by_label("Search properties").focus();
    h.run();
    h.get_by_label("Search properties").type_text("friction");
    h.run();
    assert!(h.query_by_label(field).is_none());
    assert!((edge - h.get_by_label("Collider Friction").rect().right()).abs() <= 1.);
}

#[path = "inspector_physics/offsets.rs"]
mod offsets;
