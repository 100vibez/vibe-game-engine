//! REQ-EDITOR-076: the path of an asset is chosen from the files of the project.

use serde_json::json;
use tempfile::TempDir;

use super::*;

/// Puts files into the content folder of the project of `harness`.
fn add_files(harness: &Shell, names: &[&str]) {
    let project = harness.state().session.project.as_ref().expect("a project");
    for name in names {
        let file = project.root.join("Content").join(name);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("folder");
        std::fs::write(file, b"").expect("file");
    }
}

#[test]
fn req_editor_076_the_list_has_the_files_with_the_endings_of_the_field() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    add_files(
        &harness,
        &["Models/gate.glb", "Models/gate.png", "Models/Old/lever.GLB"],
    );
    assert_eq!(value(&harness, "Door Model"), "None");

    assert_eq!(
        items_of(&mut harness, "Door Model"),
        ["Content/Models/Old/lever.GLB", "Content/Models/gate.glb"]
    );
}

#[test]
fn req_editor_076_the_chosen_path_is_the_one_that_a_game_reads() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    add_files(&harness, &["Models/gate.glb"]);
    let steps = undo_count(&harness);

    choose(&mut harness, "Door Model", "Content/Models/gate.glb");
    // The field shows the name of the file; the scene keeps its path.
    assert_eq!(value(&harness, "Door Model"), "gate.glb");
    assert_eq!(
        data(&harness, "Door")["model"],
        json!("Content/Models/gate.glb")
    );
    let model = door_of_game(&harness).model;
    assert_eq!(model.as_deref(), Some("Content/Models/gate.glb"));
    assert_eq!(undo_count(&harness), steps + 1);

    assert!(harness.state_mut().session.undo());
    harness.run();
    assert_eq!(value(&harness, "Door Model"), "None");
}

#[test]
fn req_editor_076_without_a_project_the_list_is_empty() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let mut session = session(&dir);
    let game = vibe_engine::scene::ComponentTypes::read(&root.join(COMPONENT_TYPES_FILE));
    session.set_game_component_types(&game.expect("the types"));
    session.new_scene();
    session.create_entity("Gate");
    let gate = id_of(&session, "Gate");
    assert!(session.add_game_component(gate, "Door"));
    session.set_selection(vec![gate]);
    let mut harness = harness_of(EditorShell::new(session));

    assert!(harness.state().session.project_assets(&[]).is_empty());
    assert_eq!(items_of(&mut harness, "Door Model"), Vec::<String>::new());
}
