//! REQ-EDITOR-067: components are added and removed in the Inspector. REQ-RND-039: the
//! height of an orthographic camera is changed there.

use egui_kittest::kittest::Queryable;
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::{EditorSession, NewComponent};
use vibe_editor::shell::EditorShell;
use vibe_engine::{component_registry, CameraLens, Parallax, SpriteAnimation, TileLayer};
use vibe_physics::{Collider, RigidBodyType};
use vibe_renderer::{
    Camera, DirectionalLight, Material, Mesh, PixelArtView, PointLight, Skybox, SpotLight, Sprite,
    TextInWorld, TextOnScreen,
};
use vibe_scene::{ComponentData, EntityData, EntityIdMap, SceneSpawner};

use crate::support::*;

/// A session with the selected entity Lamp, which has a component the editor cannot add.
fn session_with_lamp(dir: &TempDir) -> (EditorSession, Uuid) {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Lamp");
    let document = session.active_document_mut().expect("a scene is active");
    let id = document.entities[0].id;
    let health = ComponentData(json!({ "max": 100 }));
    let entity = document.get_entity_mut(id).expect("Lamp exists");
    entity.components.insert("Health".to_string(), health);
    session.set_selection(vec![id]);
    (session, id)
}

fn shell_with_lamp(dir: &TempDir) -> (Shell, Uuid) {
    let (session, id) = session_with_lamp(dir);
    let mut harness = harness_of(EditorShell::new(session));
    harness.run();
    (harness, id)
}

fn lamp(session: &EditorSession) -> &EntityData {
    let document = session.active_document().expect("a scene is active");
    document.entities.first().expect("Lamp exists")
}

fn component_names(session: &EditorSession) -> Vec<String> {
    let mut names: Vec<String> = lamp(session).components.keys().cloned().collect();
    names.sort();
    names
}

fn add(harness: &mut Shell, component: &str) {
    // A component with sky alignment controls can push the button below the fold.
    harness.get_by_label("Add Component").scroll_to_me();
    harness.run();
    click(harness, "Add Component");
    click(harness, component);
}

/// Removes the component `section` with the menu of its section.
fn remove(harness: &mut Shell, section: &str) {
    click(harness, &format!("{section} menu"));
    click(harness, "Remove Component");
}

#[test]
fn req_editor_067_add_component_adds_the_default_values_of_the_engine() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_lamp(&dir);

    add(&mut harness, "Point Light");

    let session = &harness.state().session;
    assert_eq!(component_names(session), ["Health", "PointLight"]);
    let light = &lamp(session).components["PointLight"];
    let default = serde_json::to_value(PointLight::default()).expect("json");
    assert_eq!(light.as_json(), &default);
    assert!(session.is_active_scene_dirty());
    // The section of the new component is shown, with its menu.
    harness.get_by_label("Point Light menu");
}

#[test]
fn req_editor_067_every_added_component_is_read_by_a_game() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_lamp(&dir);
    for component in NewComponent::ALL {
        assert!(session.add_component(id, component), "{component:?}");
    }
    assert!(session.addable_components(id).is_empty());
    let document = session.active_document().expect("a scene is active");

    // The names of a game.
    let mut world = vibe_core::World::new();
    world.insert_resource(component_registry());
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, document).expect("spawned");
    let ids = world.resource::<EntityIdMap>().clone();

    // "Health" is a component of a game, which is not registered here (REQ-SCENE-006). No
    // component that the editor adds gives a warning.
    let reported: Vec<&str> = warnings.iter().map(|w| w.component.as_str()).collect();
    assert_eq!(reported, ["Health"], "{warnings:?}");
    let lamp = ids.get_entity(id).expect("Lamp is in the world");
    assert!(world.get::<Camera>(lamp).is_some());
    assert_eq!(
        world.get::<CameraLens>(lamp).copied(),
        Some(CameraLens::default())
    );
    assert!(world.get::<Collider>(lamp).is_some());
    assert!(world.get::<DirectionalLight>(lamp).is_some());
    assert!(world.get::<Material>(lamp).is_some());
    assert!(world.get::<Mesh>(lamp).is_some());
    assert!(world.get::<Parallax>(lamp).is_some());
    assert!(world.get::<PixelArtView>(lamp).is_some());
    assert!(world.get::<PointLight>(lamp).is_some());
    assert!(world.get::<RigidBodyType>(lamp).is_some());
    assert!(world.get::<Skybox>(lamp).is_some());
    assert!(world.get::<SpotLight>(lamp).is_some());
    assert!(world.get::<Sprite>(lamp).is_some());
    assert!(world.get::<SpriteAnimation>(lamp).is_some());
    assert!(world.get::<TextInWorld>(lamp).is_some());
    assert!(world.get::<TextOnScreen>(lamp).is_some());
    assert!(world.get::<TileLayer>(lamp).is_some());
}

#[test]
fn req_editor_067_the_menu_lists_only_the_components_the_entity_lacks() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, id) = shell_with_lamp(&dir);
    add(&mut harness, "Camera");
    // Its section and the kind of the entity under its name.
    let cameras = harness.query_all_by_label("Camera").count();

    click(&mut harness, "Add Component");
    // The menu has no item named Camera any more.
    assert_eq!(harness.query_all_by_label("Camera").count(), cameras);
    assert_eq!(harness.query_all_by_label("Spot Light").count(), 1);
    harness.key_press(egui::Key::Escape);
    harness.run();

    let session = &mut harness.state_mut().session;
    assert!(!session.add_component(id, NewComponent::Camera), "twice");
    // One after another, as a user adds them: each section needs a few frames for its size.
    for component in session.addable_components(id) {
        assert!(harness.state_mut().session.add_component(id, component));
        harness.run();
    }
    // The described types of the engine are in the menu too (REQ-EDITOR-073).
    for name in harness.state().session.addable_game_components(id) {
        let session = &mut harness.state_mut().session;
        assert!(session.add_game_component(id, &name));
        harness.run();
    }
    assert!(is_disabled(&harness, "Add Component"));
}

#[test]
fn req_editor_067_remove_takes_any_component_away() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_lamp(&dir);
    add(&mut harness, "Mesh");

    remove(&mut harness, "Health");

    assert_eq!(component_names(&harness.state().session), ["Mesh"]);
    assert!(harness.query_by_label("Health menu").is_none());
}

#[test]
fn req_editor_067_add_and_remove_are_one_undo_step_each() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_lamp(&dir);
    add(&mut harness, "Skybox");
    remove(&mut harness, "Health");

    let session = &mut harness.state_mut().session;
    assert!(session.undo());
    assert_eq!(component_names(session), ["Health", "Skybox"]);
    let health = &lamp(session).components["Health"];
    assert_eq!(health.as_json(), &json!({ "max": 100 }));
    assert!(session.undo());
    assert_eq!(component_names(session), ["Health"]);
    assert!(session.redo());
    assert_eq!(component_names(session), ["Health", "Skybox"]);
}

#[test]
fn req_editor_067_nothing_is_added_or_removed_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, id) = shell_with_lamp(&dir);
    assert!(harness.state_mut().session.play());
    harness.run();

    assert!(is_disabled(&harness, "Add Component"));
    assert!(is_disabled(&harness, "Health menu"));
    let session = &mut harness.state_mut().session;
    assert!(!session.add_component(id, NewComponent::Camera));
    assert!(!session.remove_component(id, "Health"));
    assert_eq!(component_names(session), ["Health"]);
}

/// Criterion 6.
#[test]
fn req_rnd_039_the_height_of_an_orthographic_camera_is_a_number_field() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_lamp(&dir);
    let camera = ComponentData::from_value(&Camera::orthographic(10.0, 0.5, 100.0)).expect("json");
    let document = session.active_document_mut().expect("a scene is active");
    let entity = document.get_entity_mut(id).expect("Lamp exists");
    entity.components.insert("Camera".to_string(), camera);
    let mut harness = harness_of(EditorShell::new(session));
    harness.run();

    let field = "Camera Projection Orthographic Height";
    click(&mut harness, field);
    harness.get_by_label(field).type_text("24");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    let data = &lamp(&harness.state().session).components["Camera"];
    let orthographic = json!({ "height": 24.0, "near": 0.5, "far": 100.0 });
    assert_eq!(
        data.as_json()["projection"],
        json!({ "Orthographic": orthographic })
    );
}

#[test]
fn req_editor_088_the_inspector_shows_the_unit_next_to_the_field() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_lamp(&dir);
    assert_eq!(harness.query_all_by_label("lux").count(), 0);

    add(&mut harness, "Directional Light");
    add(&mut harness, "Camera Exposure");

    assert_eq!(harness.query_all_by_label("lux").count(), 1);
    // The name of the field says the unit of the exposure already: it is not said twice.
    assert_eq!(harness.query_all_by_label("EV100").count(), 1);
    harness.get_by_label("Camera Exposure EV100");
    // The field of the intensity is still there, before its unit.
    harness.get_by_label("Directional Light Intensity");
}

// REQ-RND-099, criterion 9
#[test]
fn req_rnd_099_a_lens_is_added_shown_with_its_units_and_undone() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_lamp(&dir);
    add(&mut harness, "Camera Lens");

    let lens = &lamp(&harness.state().session).components["CameraLens"];
    let shown = json!({
        "focus_distance": 5.0, "aperture": lens.as_json()["aperture"], "focus_on": null,
        "pull_seconds": lens.as_json()["pull_seconds"],
    });
    assert_eq!(
        lens.as_json(),
        &shown,
        "the limit of the blur is not in a scene"
    );
    for field in ["Focus Distance", "Aperture", "Focus On", "Pull Seconds"] {
        harness.get_by_label(&format!("Camera Lens {field}"));
    }
    assert_eq!(harness.query_all_by_label("f/").count(), 1);

    harness.state_mut().session.undo();
    assert_eq!(component_names(&harness.state().session), ["Health"]);
    harness.state_mut().session.redo();
    assert_eq!(
        component_names(&harness.state().session),
        ["CameraLens", "Health"]
    );
}
