//! REQ-EDITOR-073: the editor offers the components that the game of the project describes.

use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::NoticeLevel;
use vibe_editor::shell::EditorShell;
use vibe_engine::scene::{ComponentType, ComponentTypes, FieldKind, COMPONENT_TYPES_FILE};
use vibe_renderer::PointLight;

use super::*;

#[test]
fn req_editor_073_the_game_writes_the_types_that_it_describes() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let text = std::fs::read_to_string(root.join(COMPONENT_TYPES_FILE)).expect("the file");
    let written: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(written["version"], json!(1));

    let types = ComponentTypes::from_text(&text).expect("the types");
    let door = types.get("Door").expect("Door is described");
    assert_eq!(door, &door_type());
    assert_eq!(
        door.default,
        serde_json::to_value(Door::default()).expect("json")
    );
    assert_eq!(door.kind_of("opened_by"), Some(&FieldKind::Entity));
    assert!(types.get("Secret").is_none(), "Secret is not described");
    // The engine's own types are in it too, so the file is all that the game reads.
    for name in ["PointLight", "TextOnScreen", "Collider"] {
        assert!(types.get(name).is_some(), "{name}");
    }
}

#[test]
fn req_editor_073_add_component_offers_the_types_of_the_game_after_the_built_in() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let session = session_on_project(&dir, &root);
    let mut harness = harness_of(EditorShell::new(session));

    let items = items_of(&mut harness, "Add Component");
    let place = |name: &str| items.iter().position(|item| item == name);
    let door = place("Door").expect("Door is offered");
    assert!(place("Spot Light").expect("Spot Light") < door, "{items:?}");
    assert_eq!(place("Secret"), None, "a type that is not described");
}

#[test]
fn req_editor_073_a_component_of_the_game_is_added_with_its_default() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let session = session_on_project(&dir, &root);
    let mut harness = harness_of(EditorShell::new(session));
    let steps = undo_count(&harness);

    click(&mut harness, "Add Component");
    // The list is longer than it is tall: the search finds the type of the game.
    harness.get_by_label("Search components").focus();
    harness.run();
    harness.get_by_label("Search components").type_text("door");
    harness.run();
    click(&mut harness, "Door");
    assert_eq!(data(&harness, "Door"), door_type().default);
    assert_eq!(undo_count(&harness), steps + 1);
    assert_eq!(door_of_game(&harness), Door::default());
    harness.get_by_label("Door menu");

    // It is offered once.
    let gate = id_of(&harness.state().session, "Gate");
    let session = &mut harness.state_mut().session;
    assert!(!session
        .addable_game_components(gate)
        .contains(&"Door".to_owned()));
    assert!(!session.add_game_component(gate, "Door"));
    assert!(session.undo());
    assert!(session
        .addable_game_components(gate)
        .contains(&"Door".to_owned()));
}

#[test]
fn req_editor_073_without_the_file_only_the_engine_types_are_offered() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    std::fs::remove_file(root.join(COMPONENT_TYPES_FILE)).expect("removed");
    let mut session = session_on_project(&dir, &root);
    let gate = id_of(&session, "Gate");
    // The described types of the engine that have no place of their own are offered.
    assert!(session
        .addable_game_components(gate)
        .contains(&"CharacterController".to_owned()));
    assert!(offered_of_the_game(&session, gate).is_empty());
    assert!(session.component_type("Door").is_none());
    let notices = session.take_notices();
    assert!(
        notices.iter().all(|n| n.level == NoticeLevel::Info),
        "{notices:?}"
    );
}

#[test]
fn req_editor_073_a_file_that_cannot_be_read_is_reported() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let file = root.join(COMPONENT_TYPES_FILE);
    std::fs::write(&file, r#"{ "version": 9, "components": [] }"#).expect("written");
    let mut session = session_on_project(&dir, &root);

    let gate = id_of(&session, "Gate");
    assert!(offered_of_the_game(&session, gate).is_empty());
    let notices = session.take_notices();
    let warning = notices.iter().find(|n| n.level == NoticeLevel::Warn);
    let warning = warning.unwrap_or_else(|| panic!("a warning: {notices:?}"));
    assert!(
        warning.message.contains(COMPONENT_TYPES_FILE),
        "{warning:?}"
    );
}

#[test]
fn req_editor_073_the_types_are_read_again_when_the_project_opens() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let mut session = session_on_project(&dir, &root);
    let file = root.join(COMPONENT_TYPES_FILE);
    let lever = ComponentType::new("Lever", json!({ "pulled": false }));
    ComponentTypes::new([lever]).write(&file).expect("written");

    assert!(session.component_type("Lever").is_none());
    session.open_project(&root).expect("opens again");
    assert!(session.component_type("Lever").is_some());
    assert!(session.component_type("Door").is_none());
}

#[test]
fn req_editor_073_a_type_of_the_game_does_not_replace_one_of_the_engine() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let mut session = session_on_project(&dir, &root);
    let own = ComponentType::new("PointLight", json!({ "color": "red" }));
    session.set_game_component_types(&ComponentTypes::new([own, door_type()]));

    let gate = id_of(&session, "Gate");
    assert_eq!(offered_of_the_game(&session, gate), ["Door"]);
    let light = session.component_type("PointLight").expect("described");
    let engine = serde_json::to_value(PointLight::default()).expect("json");
    assert_eq!(light.default, engine);
}
