//! Tests of the Inspector pane with no window (REQ-EDITOR-011 to REQ-EDITOR-015).
//!
//! Fields are found by their accessible name, such as "Name" or "Position X".

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use glam::{EulerRot, Quat, Vec3};
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};
use vibe_scene::ComponentData;

type Shell = Harness<'static, EditorShell>;

/// The session behind every test: Crate, with two components, and Barrel.
fn session(dir: &TempDir) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    session.create_entity("Crate");
    session.create_entity("Barrel");
    let crate_id = id(&session, "Crate");
    let entity = session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(crate_id))
        .expect("Crate exists");
    let light = json!({
        "cast_shadows": true,
        "color": [1.0, 0.5, 0.25],
        "count": 3,
        "intensity": 1.5,
        "kind": "point",
        "extra": { "a": 1 }
    });
    entity
        .components
        .insert("Light".to_string(), ComponentData(light));
    entity
        .components
        .insert("Health".to_string(), ComponentData(json!({ "max": 100 })));
    session
}

fn builder() -> egui_kittest::HarnessBuilder<EditorShell> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
}

/// A shell on [`session`] with `selected` selected.
fn shell(dir: &TempDir, selected: &[&str]) -> Shell {
    let mut session = session(dir);
    let ids = selected.iter().map(|name| id(&session, name)).collect();
    session.set_selection(ids);
    let mut harness = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness
}

fn id(session: &EditorSession, name: &str) -> Uuid {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .unwrap_or_else(|| panic!("entity {name} exists"))
        .id
}

fn entity<'a>(harness: &'a Shell, name: &str) -> &'a vibe_scene::EntityData {
    let session = &harness.state().session;
    let document = session.active_document().expect("scene");
    document.get_entity(id(session, name)).expect("entity")
}

fn undo_count(harness: &Shell) -> usize {
    let scene = harness
        .state()
        .session
        .scenes
        .active_scene()
        .expect("scene");
    scene.command_history().undo_count()
}

fn value(harness: &Shell, label: &str) -> String {
    harness
        .get_by_label(label)
        .value()
        .unwrap_or_else(|| panic!("{label} has a value"))
}

fn number(harness: &Shell, label: &str) -> f32 {
    let text = value(harness, label);
    text.parse()
        .unwrap_or_else(|_| panic!("{label} shows a number: {text}"))
}

fn is_checked(harness: &Shell, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    toggled == Some(egui::accesskit::Toggled::True)
}

/// Focuses the text field `label`, replaces its text with `text` and presses `key`.
fn type_into_text(harness: &mut Shell, label: &str, text: &str, key: egui::Key) {
    harness.get_by_label(label).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label(label).type_text(text);
    harness.run();
    harness.key_press(key);
    harness.run();
}

/// Clicks the number field `label`, types `text` over its value and presses `key`.
fn type_into_number(harness: &mut Shell, label: &str, text: &str, key: egui::Key) {
    harness.get_by_label(label).click();
    harness.run();
    harness.get_by_label(label).type_text(text);
    harness.run();
    harness.key_press(key);
    harness.run();
}

/// Drags the field `label` sideways by `distance` points, in several frames.
fn drag_sideways(harness: &mut Shell, label: &str, distance: f32) {
    let start = harness.get_by_label(label).rect().center();
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(distance * step as f32 / 4.0, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(distance, 0.0));
    harness.run();
}

// --- REQ-EDITOR-011: what the pane shows --------------------------------------------------

#[test]
fn req_editor_011_one_entity_shows_its_values() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(&dir, &["Crate"]);

    assert_eq!(value(&harness, "Name"), "Crate");
    assert!(is_checked(&harness, "Enabled"));
    harness.get_by_label("Transform");
    for row in ["Position", "Rotation", "Scale"] {
        for axis in ["X", "Y", "Z"] {
            let expected = if row == "Scale" { 1.0 } else { 0.0 };
            assert_eq!(number(&harness, &format!("{row} {axis}")), expected);
        }
    }

    let top = |label: &str| harness.get_by_label(label).rect().top();
    assert!(
        top("Transform") < top("Health"),
        "the transform comes first"
    );
    assert!(
        top("Health") < top("Light"),
        "components are in alphabetical order"
    );
    assert_eq!(number(&harness, "Health max"), 100.0);
    assert!(is_checked(&harness, "Light cast_shadows"));
    assert_eq!(number(&harness, "Light intensity"), 1.5);
    assert_eq!(number(&harness, "Light count"), 3.0);
    assert_eq!(value(&harness, "Light kind"), "point");
    let color: Vec<f32> = (1..=3)
        .map(|index| number(&harness, &format!("Light color {index}")))
        .collect();
    assert_eq!(color, [1.0, 0.5, 0.25]);
    harness.get_by_label(r#"{"a":1}"#);
}

#[test]
fn req_editor_011_without_one_entity_the_pane_says_what_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &[]);
    harness.get_by_label("Nothing is selected");
    assert!(harness.query_by_label("Name").is_none());

    let both = vec![
        id(&harness.state().session, "Crate"),
        id(&harness.state().session, "Barrel"),
    ];
    harness.state_mut().session.set_selection(both);
    harness.run();
    harness.get_by_label("2 entities selected");
    assert!(harness.query_by_label("Name").is_none());

    let asset = dir.path().join("models").join("chair.glb");
    harness.state_mut().session.selected_asset_path = Some(asset.clone());
    harness.run();
    harness.get_by_label(&asset.display().to_string());
    assert!(harness.query_by_label("Name").is_none());
}

#[test]
fn req_editor_011_an_asset_of_the_project_is_shown_from_the_project_folder() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut harness = shell(&dir, &[]);
    let session = &mut harness.state_mut().session;
    session.open_project(&root).expect("project opens");

    let inside = std::path::Path::new("Content").join("chair.glb");
    session.select_asset(root.join(&inside));
    harness.run();

    harness.get_by_label(&inside.display().to_string());
}

#[test]
fn req_editor_011_an_entity_that_is_gone_is_not_shown() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &[]);
    harness.state_mut().session.create_entity("Ghost");
    let ghost = id(&harness.state().session, "Ghost");
    harness.state_mut().session.set_selection(vec![ghost]);
    harness.run();
    assert_eq!(value(&harness, "Name"), "Ghost");

    harness.state_mut().session.undo();
    harness.run();
    harness.get_by_label("Nothing is selected");
}

#[test]
fn req_editor_011_without_a_scene_nothing_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness.get_by_label("Nothing is selected");
}

#[test]
fn req_editor_011_the_pane_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.set_selection(vec![id(&session, "Crate")]);
    let mut harness = builder().wgpu().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness.snapshot("inspector_entity");
}

// --- REQ-EDITOR-012: name and Enabled -----------------------------------------------------

#[test]
fn req_editor_012_enter_renames_and_undo_brings_the_name_back() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    type_into_text(&mut harness, "Name", "  Box  ", egui::Key::Enter);
    assert_eq!(entity(&harness, "Box").name, "Box");
    assert_eq!(value(&harness, "Name"), "Box");

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(value(&harness, "Name"), "Crate");
}

#[test]
fn req_editor_012_escape_and_an_empty_name_change_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    type_into_text(&mut harness, "Name", "Box", egui::Key::Escape);
    assert_eq!(entity(&harness, "Crate").name, "Crate");
    assert_eq!(value(&harness, "Name"), "Crate");

    type_into_text(&mut harness, "Name", "   ", egui::Key::Enter);
    assert_eq!(entity(&harness, "Crate").name, "Crate");
    assert_eq!(undo_count(&harness), steps);
}

#[test]
fn req_editor_012_a_click_on_another_entity_renames_the_first() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    harness.get_by_label("Name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Name").type_text("Box");
    harness.run();
    harness.get_by_label("Barrel").click();
    harness.run();

    assert_eq!(
        entity(&harness, "Box").id,
        id(&harness.state().session, "Box")
    );
    assert_eq!(value(&harness, "Name"), "Barrel");
}

#[test]
fn req_editor_012_the_enabled_checkbox_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    harness.get_by_label("Enabled").click();
    harness.run();
    assert!(!entity(&harness, "Crate").enabled);
    assert!(!is_checked(&harness, "Enabled"));

    harness.state_mut().session.undo();
    harness.run();
    assert!(entity(&harness, "Crate").enabled);
    assert!(is_checked(&harness, "Enabled"));
}

// --- REQ-EDITOR-013: the transform --------------------------------------------------------

#[test]
fn req_editor_013_one_drag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    drag_sideways(&mut harness, "Position X", 40.0);
    let first = entity(&harness, "Crate").transform.position.x;
    assert!(first > 0.5, "the drag moved the entity: {first}");
    assert_eq!(undo_count(&harness), steps + 1);

    drag_sideways(&mut harness, "Position X", 40.0);
    let second = entity(&harness, "Crate").transform.position.x;
    assert!(second > first, "{first} -> {second}");
    assert_eq!(undo_count(&harness), steps + 2);

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(entity(&harness, "Crate").transform.position.x, first);
    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(entity(&harness, "Crate").transform.position.x, 0.0);
    assert_eq!(number(&harness, "Position X"), 0.0);
}

#[test]
fn req_editor_013_a_typed_number_is_one_undo_step_and_escape_cancels() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    type_into_number(&mut harness, "Scale Y", "2.5", egui::Key::Enter);
    assert_eq!(
        entity(&harness, "Crate").transform.scale,
        Vec3::new(1.0, 2.5, 1.0)
    );
    assert_eq!(undo_count(&harness), steps + 1);

    type_into_number(&mut harness, "Scale Y", "7", egui::Key::Escape);
    assert_eq!(entity(&harness, "Crate").transform.scale.y, 2.5);
    assert_eq!(undo_count(&harness), steps + 1);

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(entity(&harness, "Crate").transform.scale, Vec3::ONE);
}

#[test]
fn req_editor_013_rotation_keeps_the_angles_as_entered() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    type_into_number(&mut harness, "Rotation Y", "120", egui::Key::Enter);
    let rotation = entity(&harness, "Crate").transform.rotation;
    let expected = Quat::from_euler(EulerRot::XYZ, 0.0, 120f32.to_radians(), 0.0);
    assert!(rotation.angle_between(expected) < 1e-4, "{rotation}");
    assert_eq!(number(&harness, "Rotation X"), 0.0);
    assert_eq!(number(&harness, "Rotation Y"), 120.0);
    assert_eq!(number(&harness, "Rotation Z"), 0.0);

    // Set elsewhere, the rotation is shown as angles that describe it.
    let mut transform = entity(&harness, "Crate").transform;
    transform.rotation = Quat::from_rotation_z(30f32.to_radians());
    let crate_id = id(&harness.state().session, "Crate");
    harness
        .state_mut()
        .session
        .set_entity_transform(crate_id, transform, None);
    harness.run();
    assert_eq!(number(&harness, "Rotation Y"), 0.0);
    assert_eq!(number(&harness, "Rotation Z"), 30.0);
}

// --- REQ-EDITOR-014: component values -----------------------------------------------------

#[test]
fn req_editor_014_a_flag_and_a_number_change_one_value() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let light = |harness: &Shell| entity(harness, "Crate").components["Light"].0.clone();

    harness.get_by_label("Light cast_shadows").click();
    harness.run();
    assert_eq!(light(&harness)["cast_shadows"], json!(false));

    type_into_number(&mut harness, "Light intensity", "2.25", egui::Key::Enter);
    assert_eq!(light(&harness)["intensity"], json!(2.25));
    assert_eq!(light(&harness)["kind"], json!("point"));
    assert_eq!(
        entity(&harness, "Crate").components["Health"].0,
        json!({ "max": 100 })
    );

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(light(&harness)["intensity"], json!(1.5));
    assert_eq!(light(&harness)["cast_shadows"], json!(false));
}

#[test]
fn req_editor_014_a_whole_number_stays_whole_and_a_drag_is_one_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    drag_sideways(&mut harness, "Health max", 40.0);
    let max = entity(&harness, "Crate").components["Health"].0["max"].clone();
    assert!(max.is_i64(), "{max}");
    assert!(max.as_i64() > Some(100), "{max}");
    assert_eq!(undo_count(&harness), steps + 1);

    drag_sideways(&mut harness, "Light color 2", 30.0);
    let color = entity(&harness, "Crate").components["Light"].0["color"].clone();
    assert_eq!(color[0], json!(1.0));
    assert!(color[1].as_f64() > Some(0.5), "{color}");
    assert_eq!(undo_count(&harness), steps + 2);
}

#[test]
fn req_editor_014_a_text_is_applied_on_enter_and_kept_on_escape() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let kind = |harness: &Shell| entity(harness, "Crate").components["Light"].0["kind"].clone();

    type_into_text(&mut harness, "Light kind", "spot", egui::Key::Escape);
    assert_eq!(kind(&harness), json!("point"));

    type_into_text(&mut harness, "Light kind", "spot", egui::Key::Enter);
    assert_eq!(kind(&harness), json!("spot"));

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(kind(&harness), json!("point"));
    assert_eq!(value(&harness, "Light kind"), "point");
}

// --- REQ-EDITOR-015: following the selection and the scene --------------------------------

#[test]
fn req_editor_015_a_click_in_the_hierarchy_shows_the_entity_in_the_same_frame() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    harness.get_by_label("Barrel").click();
    harness.step();
    assert_eq!(value(&harness, "Name"), "Barrel");
    assert!(harness.query_by_label("Light intensity").is_none());
}

#[test]
fn req_editor_015_undo_redo_and_changes_elsewhere_are_shown() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    type_into_number(&mut harness, "Position Z", "3", egui::Key::Enter);
    assert_eq!(number(&harness, "Position Z"), 3.0);
    harness.state_mut().session.undo();
    harness.step();
    assert_eq!(number(&harness, "Position Z"), 0.0);
    harness.state_mut().session.redo();
    harness.step();
    assert_eq!(number(&harness, "Position Z"), 3.0);

    let crate_id = id(&harness.state().session, "Crate");
    let session = &mut harness.state_mut().session;
    session.set_entity_enabled(crate_id, false);
    session.rename_entity(crate_id, "Crate".to_string(), "Box".to_string());
    harness.step();
    assert!(!is_checked(&harness, "Enabled"));
    assert_eq!(value(&harness, "Name"), "Box");
}
