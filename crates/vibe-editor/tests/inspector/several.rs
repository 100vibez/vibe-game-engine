//! REQ-EDITOR-124: several selected entities are changed together in the Inspector.

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;
use vibe_scene::ComponentData;

use super::{builder, entity, is_checked, type_into_number, undo_count, value, Shell};

/// Two walls with a light each that differ in intensity and in green, apart along X, and a
/// crate with a component that the walls do not share; both walls are selected.
fn walls(dir: &TempDir) -> Shell {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    for (name, x, intensity, green) in [("WallA", 1.0, 1.0, 0.5), ("WallB", 2.0, 2.0, 0.9)] {
        session.create_entity(name);
        let id = super::id(&session, name);
        let document = session.active_document_mut().expect("a scene");
        let wall = document.get_entity_mut(id).expect("the wall");
        wall.transform.position = Vec3::new(x, 0.0, 0.0);
        let light = json!({ "color": [1.0, green, 0.25], "intensity": intensity, "kind": "point" });
        wall.components.insert("Light".into(), ComponentData(light));
        if name == "WallA" {
            let health = ComponentData(json!({ "max": 100 }));
            wall.components.insert("Health".into(), health);
        }
    }
    let ids = ["WallA", "WallB"].map(|name| super::id(&session, name));
    session.set_selection(ids.to_vec());
    let mut harness = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness
}

fn light(harness: &Shell, name: &str) -> serde_json::Value {
    entity(harness, name).components["Light"].0.clone()
}

#[test]
fn req_editor_124_the_shared_components_are_shown_with_mixed_values() {
    let dir = TempDir::new().expect("temp dir");
    let harness = walls(&dir);

    harness.get_by_label("2 entities selected");
    harness.get_by_label("Light");
    assert!(
        harness.query_by_label("Health").is_none(),
        "only WallA has it"
    );
    assert_eq!(value(&harness, "Light Intensity"), "—");
    assert_eq!(value(&harness, "Light Color X"), "1.00");
    assert_eq!(value(&harness, "Light Color Y"), "—");
    assert_eq!(value(&harness, "Light Kind"), "point");
    assert_eq!(value(&harness, "Position X"), "—");
    assert_eq!(value(&harness, "Position Y"), "0.00");
    assert!(harness.query_by_label("Name").is_none());
}

#[test]
fn req_editor_124_a_value_set_goes_to_each_entity_as_one_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = walls(&dir);
    let steps = undo_count(&harness);

    type_into_number(&mut harness, "Light Intensity", "3", egui::Key::Enter);
    for wall in ["WallA", "WallB"] {
        assert_eq!(light(&harness, wall)["intensity"], json!(3.0), "{wall}");
    }
    assert_eq!(undo_count(&harness), steps + 1);

    // Only the part that was set changes: green stays as each wall had it.
    type_into_number(&mut harness, "Light Color Z", "0.75", egui::Key::Enter);
    assert_eq!(light(&harness, "WallA")["color"], json!([1.0, 0.5, 0.75]));
    assert_eq!(light(&harness, "WallB")["color"], json!([1.0, 0.9, 0.75]));

    harness.state_mut().session.undo();
    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(light(&harness, "WallA")["intensity"], json!(1.0));
    assert_eq!(light(&harness, "WallB")["intensity"], json!(2.0));
}

#[test]
fn req_editor_124_one_axis_of_the_transform_is_set_on_each() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = walls(&dir);
    let steps = undo_count(&harness);

    type_into_number(&mut harness, "Position Y", "2", egui::Key::Enter);

    assert_eq!(
        entity(&harness, "WallA").transform.position,
        Vec3::new(1.0, 2.0, 0.0)
    );
    assert_eq!(
        entity(&harness, "WallB").transform.position,
        Vec3::new(2.0, 2.0, 0.0)
    );
    assert_eq!(undo_count(&harness), steps + 1);
    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(entity(&harness, "WallB").transform.position.y, 0.0);
}

#[test]
fn req_editor_124_enabled_and_remove_go_to_each() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = walls(&dir);
    let wall_b = super::id(&harness.state().session, "WallB");
    harness
        .state_mut()
        .session
        .set_entity_enabled(wall_b, false);
    harness.run();
    assert!(!is_checked(&harness, "Enabled"), "mixed is not checked");

    harness.get_by_label("Enabled").click();
    harness.run();
    assert!(entity(&harness, "WallA").enabled && entity(&harness, "WallB").enabled);

    harness.get_by_label("Light menu").click();
    harness.run();
    harness.get_by_label("Remove Component").click();
    harness.run();
    for wall in ["WallA", "WallB"] {
        assert!(!entity(&harness, wall).components.contains_key("Light"));
    }
}

fn sprites(dir: &TempDir, colours: &[[f64; 4]]) -> Shell {
    let mut s = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
    s.new_scene();
    let mut ids = Vec::new();
    for (i, color) in colours.iter().enumerate() {
        let name = format!("Sprite{i}");
        s.create_entity(&name);
        let id = super::id(&s, &name);
        ids.push(id);
        let entity = s
            .active_document_mut()
            .expect("scene")
            .get_entity_mut(id)
            .expect("sprite");
        entity
            .components
            .insert("Sprite".into(), ComponentData(json!({"color":color})));
    }
    s.set_selection(ids);
    shell_for(s)
}

fn shell_for(s: EditorSession) -> Shell {
    let mut h = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(s),
    );
    h.run();
    h.get_by_label("Sprite Color picker").scroll_to_me();
    h.run();
    h.get_by_label("Sprite Color picker").click();
    h.run();
    h
}

fn enter(h: &mut Shell, label: &str, text: &str) {
    h.get_by_label(label).click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

fn tint(h: &Shell, name: &str) -> serde_json::Value {
    entity(h, name).components["Sprite"].0["color"].clone()
}

#[test]
fn req_editor_283_mixed_channels_and_one_undo_even_when_the_first_already_matches() {
    let dir = TempDir::new().expect("temp dir");
    let a = [1., 0., 0., 0.75];
    let b = [0., 0.123_456_789, 0., 0.25];
    let mut h = sprites(&dir, &[a, b]);
    let count = undo_count(&h);
    assert_eq!(value(&h, "Hex"), "—");
    enter(&mut h, "Hex", "#ff0000");
    assert_eq!(value(&h, "Hex"), "—");
    assert_eq!(tint(&h, "Sprite1"), json!([1., 0., 0., 0.25]));
    enter(&mut h, "sRGB G", "255");
    assert_eq!(tint(&h, "Sprite0"), json!([1., 1., 0., 0.75]));
    assert_eq!(tint(&h, "Sprite1"), json!([1., 1., 0., 0.25]));
    assert_eq!(undo_count(&h), count + 1);
    assert!(h.state_mut().session.undo());
    assert_eq!(tint(&h, "Sprite0"), json!(a));
    assert_eq!(tint(&h, "Sprite1"), json!(b));
    assert!(h.state_mut().session.redo());
    assert_eq!(tint(&h, "Sprite1"), json!([1., 1., 0., 0.25]));
}

#[test]
fn req_editor_283_hdr_and_transparent_red_survive_reopening() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = sprites(&dir, &[[2.5, 0., 0., 1.]]);
    assert!(h.query_by_label("Hex").is_none());
    assert_eq!(value(&h, "Linear R"), "2.5");
    enter(&mut h, "Linear A", "0");
    assert_eq!(tint(&h, "Sprite0"), json!([2.5, 0., 0., 0.]));
    enter(&mut h, "Linear R", "1");
    assert_eq!(value(&h, "Hex"), "#FF000000");
    let file = dir.path().join("red.vscene");
    h.state()
        .session
        .active_document()
        .expect("scene")
        .save(&file)
        .expect("save");
    let mut s = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
    assert!(s.open_scene(&file));
    s.set_selection(vec![super::id(&s, "Sprite0")]);
    let mut h = shell_for(s);
    enter(&mut h, "Linear A", "1");
    assert_eq!(tint(&h, "Sprite0"), json!([1., 0., 0., 1.]));
}
