//! REQ-EDITOR-075: a field that names another entity is chosen from the entities of the
//! scene.

use serde_json::json;
use tempfile::TempDir;
use vibe_scene::ComponentData;

use super::*;

#[test]
fn req_editor_075_the_list_has_none_and_every_entity_of_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    assert_eq!(value(&harness, "Door Opened By"), "None");
    assert_eq!(
        items_of(&mut harness, "Door Opened By"),
        ["None", "Lever", "Gate"]
    );
}

#[test]
fn req_editor_075_the_chosen_entity_is_the_one_that_a_game_gets() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let steps = undo_count(&harness);
    let lever = id_of(&harness.state().session, "Lever");

    choose(&mut harness, "Door Opened By", "Lever");
    assert_eq!(value(&harness, "Door Opened By"), "Lever");
    assert_eq!(
        data(&harness, "Door")["opened_by"],
        json!(lever.to_string())
    );
    assert_eq!(undo_count(&harness), steps + 1);

    let (world, gate, warnings) = spawn(&harness);
    assert!(warnings.is_empty(), "{warnings:?}");
    let door = world.get::<Door>(gate).expect("a Door");
    let named = door.opened_by.expect("an entity");
    assert_eq!(named.id(), lever);
    let in_world = world.resource::<EntityIdMap>().get_entity(lever);
    assert_eq!(Some(named.entity()), in_world);

    choose(&mut harness, "Door Opened By", "None");
    assert_eq!(data(&harness, "Door")["opened_by"], json!(null));
    assert_eq!(door_of_game(&harness).opened_by, None);
    assert!(harness.state_mut().session.undo());
    harness.run();
    assert_eq!(value(&harness, "Door Opened By"), "Lever");
}

#[test]
fn req_editor_075_an_id_of_no_entity_of_the_scene_is_shown_as_missing() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let gate = id_of(&harness.state().session, "Gate");
    let gone = Uuid::new_v4();
    let mut door = door_type().default;
    door["opened_by"] = json!(gone.to_string());
    let session = &mut harness.state_mut().session;
    assert!(session.set_component(gate, "Door", ComponentData(door), None));
    harness.run();

    assert_eq!(value(&harness, "Door Opened By"), format!("Missing {gone}"));
}

#[test]
fn req_editor_075_a_renamed_entity_is_shown_by_its_new_name() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    choose(&mut harness, "Door Opened By", "Lever");
    let lever = id_of(&harness.state().session, "Lever");
    let session = &mut harness.state_mut().session;
    session.rename_entity(lever, "Lever".to_owned(), "Switch".to_owned());
    harness.run();

    assert_eq!(value(&harness, "Door Opened By"), "Switch");
    assert_eq!(
        data(&harness, "Door")["opened_by"],
        json!(lever.to_string())
    );
}
