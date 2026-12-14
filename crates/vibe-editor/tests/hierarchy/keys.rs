//! REQ-EDITOR-118: the keys of the Hierarchy.

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use super::{click, click_viewport, is_rename_field, selected_names, shell, Shell};

fn press(harness: &mut Shell, key: egui::Key) {
    harness.key_press(key);
    harness.run();
}

#[test]
fn req_editor_118_f2_renames_the_selected_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Sphere");

    press(&mut harness, egui::Key::F2);

    let field = harness.get_by(is_rename_field);
    assert_eq!(field.value().as_deref(), Some("Sphere"));
    assert!(field.accesskit_node().is_focused());
}

#[test]
fn req_editor_118_up_and_down_move_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");

    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected_names(&harness), ["Wheel"]);
    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected_names(&harness), ["Sphere"]);
    press(&mut harness, egui::Key::ArrowUp);
    assert_eq!(selected_names(&harness), ["Wheel"]);
}

#[test]
fn req_editor_118_left_and_right_close_open_and_walk_the_tree() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Wheel");

    press(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(selected_names(&harness), ["Cube"]);
    press(&mut harness, egui::Key::ArrowLeft);
    assert!(harness.query_by_label("Wheel").is_none(), "Cube is closed");
    press(&mut harness, egui::Key::ArrowRight);
    harness.get_by_label("Wheel");
    press(&mut harness, egui::Key::ArrowRight);
    assert_eq!(selected_names(&harness), ["Wheel"]);
}

#[test]
fn req_editor_118_the_keys_need_the_focus_of_the_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");
    click_viewport(&mut harness);
    harness.state_mut().session.set_selection(Vec::new());
    harness.run();
    let cube = super::id(&harness.state().session, "Cube");
    harness.state_mut().session.set_selection(vec![cube]);
    harness.run();

    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected_names(&harness), ["Cube"]);
}
