//! REQ-EDITOR-115: rows dropped between two rows.

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::{drag, names, parent_name, shell, undo_steps, Shell};

/// A point in the top quarter of the row `name`.
fn top_of(harness: &Shell, name: &str) -> egui::Pos2 {
    let rect = harness.get_by_label(name).rect();
    egui::pos2(rect.center().x, rect.top() + rect.height() * 0.1)
}

/// A point in the bottom quarter of the row `name`.
fn bottom_of(harness: &Shell, name: &str) -> egui::Pos2 {
    let rect = harness.get_by_label(name).rect();
    egui::pos2(rect.center().x, rect.bottom() - rect.height() * 0.1)
}

#[test]
fn req_editor_115_a_drop_at_the_top_of_a_row_puts_the_entity_before_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    let target = top_of(&harness, "Light");
    drag(&mut harness, "Wheel", target);

    assert_eq!(parent_name(&harness, "Wheel"), None);
    assert_eq!(names(&harness), ["Cube", "Sphere", "Wheel", "Light"]);
    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(names(&harness), ["Cube", "Wheel", "Sphere", "Light"]);
    assert_eq!(parent_name(&harness, "Wheel").as_deref(), Some("Cube"));
}

#[test]
fn req_editor_115_a_drop_at_the_bottom_of_an_open_parent_makes_a_first_child() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    let target = bottom_of(&harness, "Cube");
    drag(&mut harness, "Light", target);

    assert_eq!(parent_name(&harness, "Light").as_deref(), Some("Cube"));
    assert_eq!(names(&harness), ["Cube", "Light", "Wheel", "Sphere"]);
}

#[test]
fn req_editor_115_a_drop_at_the_bottom_of_a_row_puts_the_entity_after_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    let target = bottom_of(&harness, "Light");
    drag(&mut harness, "Cube", target);

    assert_eq!(names(&harness), ["Wheel", "Sphere", "Light", "Cube"]);
    assert_eq!(parent_name(&harness, "Wheel").as_deref(), Some("Cube"));
}

#[test]
fn req_editor_115_an_entity_already_in_place_adds_no_step_of_undo() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let steps = undo_steps(&harness);

    let target = top_of(&harness, "Light");
    drag(&mut harness, "Sphere", target);

    assert_eq!(names(&harness), ["Cube", "Wheel", "Sphere", "Light"]);
    assert_eq!(undo_steps(&harness), steps);
}

#[test]
fn req_editor_115_an_entity_cannot_go_between_its_own_children() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let steps = undo_steps(&harness);

    let target = top_of(&harness, "Wheel");
    drag(&mut harness, "Cube", target);

    assert_eq!(parent_name(&harness, "Cube"), None);
    assert_eq!(undo_steps(&harness), steps);
}
