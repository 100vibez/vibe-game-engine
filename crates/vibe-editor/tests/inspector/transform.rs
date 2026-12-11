//! REQ-EDITOR-013: the transform is changed in the Inspector, while a drag goes on, when the
//! focus leaves a typed number, and as angles when a rotation is dragged.

use egui_kittest::kittest::Queryable;
use glam::{EulerRot, Quat};
use tempfile::TempDir;

use super::{drag_sideways, entity, number, shell, undo_count};

#[test]
fn req_editor_013_the_value_and_the_scene_change_while_the_drag_goes_on() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    let start = harness.get_by_label("Position X").rect().center();
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    let mut last = 0.0;
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(10.0 * step as f32, 0.0));
        harness.run();
        // The button is still held: the scene and the field have the new value already.
        let x = entity(&harness, "Crate").transform.position.x;
        assert!(x > last, "step {step}: {last} -> {x}");
        let shown = number(&harness, "Position X");
        assert!(
            (shown - x).abs() < 1e-3,
            "the field shows {shown}, the scene {x}"
        );
        last = x;
    }
    harness.drop_at(start + egui::vec2(40.0, 0.0));
    harness.run();
}

#[test]
fn req_editor_013_a_typed_number_is_applied_when_the_focus_moves_elsewhere() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    harness.get_by_label("Position Y").click();
    harness.run();
    harness.get_by_label("Position Y").type_text("4");
    harness.run();
    assert_eq!(entity(&harness, "Crate").transform.position.y, 0.0);
    harness.get_by_label("Name").click();
    harness.run();

    assert_eq!(entity(&harness, "Crate").transform.position.y, 4.0);
    assert_eq!(undo_count(&harness), steps + 1);
}

#[test]
fn req_editor_013_a_dragged_rotation_keeps_the_angles_as_dragged() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    // Past 90 degrees about Y, where the same rotation has other angles about X and Z.
    drag_sideways(&mut harness, "Rotation Y", -260.0);

    let y = number(&harness, "Rotation Y");
    assert!(y < -90.0, "the drag turned the entity by {y} degrees");
    assert_eq!(number(&harness, "Rotation X"), 0.0);
    assert_eq!(number(&harness, "Rotation Z"), 0.0);
    let rotation = entity(&harness, "Crate").transform.rotation;
    let expected = Quat::from_euler(EulerRot::XYZ, 0.0, y.to_radians(), 0.0);
    assert!(rotation.angle_between(expected) < 1e-3, "{rotation}");
}
