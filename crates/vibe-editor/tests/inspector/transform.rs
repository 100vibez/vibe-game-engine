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

/// The values of the row `row`, by axis.
fn row_values(harness: &super::Shell, row: &str) -> Vec<String> {
    ["X", "Y", "Z"]
        .iter()
        .map(|axis| super::value(harness, &format!("{row} {axis}")))
        .collect()
}

/// REQ-EDITOR-216: two decimals in every row of a wide pane, one count for a row of a narrow
/// one, the text at the left of its field with room at both ends, and all the decimals of a
/// typed value.
#[test]
fn req_editor_216_numbers_show_two_decimals_at_the_left() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    harness.set_size(egui::vec2(1600.0, 900.0));
    harness.run();
    let crate_id = super::id(&harness.state().session, "Crate");
    let mut transform = entity(&harness, "Crate").transform.clone();
    transform.position = glam::Vec3::new(0.0, 1.5, -16.25);
    let session = &mut harness.state_mut().session;
    assert!(session.set_entity_transform(crate_id, transform, None));
    harness.run();
    assert_eq!(row_values(&harness, "Position"), ["0.00", "1.50", "-16.25"]);
    assert_eq!(row_values(&harness, "Rotation"), ["0.00", "0.00", "0.00"]);
    assert_eq!(row_values(&harness, "Scale"), ["1.00", "1.00", "1.00"]);

    // A narrow pane gives up a decimal for the whole row, and uses an ellipsis where even the integer cannot fit.
    harness.set_size(egui::vec2(700.0, 900.0));
    harness.run();
    let narrow = row_values(&harness, "Position");
    let decimals = |text: &String| text.split('.').nth(1).map_or(0, str::len);
    assert!(
        narrow
            .iter()
            .all(|text| decimals(text) == decimals(&narrow[0])),
        "{narrow:?}"
    );
    assert_eq!(narrow, ["0", "2", "…"]);

    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    harness.set_size(egui::vec2(1600.0, 900.0));
    harness.run();
    super::type_into_number(&mut harness, "Position X", "1.23456", egui::Key::Enter);
    let x = entity(&harness, "Crate").transform.position.x;
    assert!((x - 1.23456).abs() < 1e-6, "{x}");
    assert_eq!(super::value(&harness, "Position X"), "1.23");
    // While typed into, the field shows every decimal of the value.
    harness.get_by_label("Position X").click();
    harness.run();
    harness.run();
    assert_eq!(super::value(&harness, "Position X"), "1.23456");
    harness.key_press(egui::Key::Escape);
    harness.run();
}

#[test]
fn req_editor_281_focus_and_cancel_preserve_more_than_six_places() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = shell(&dir, &["Crate"]);
    let id = super::id(&h.state().session, "Crate");
    let mut t = entity(&h, "Crate").transform.clone();
    t.position.x = 0.123_456_78;
    assert!(h
        .state_mut()
        .session
        .set_entity_transform(id, t.clone(), None));
    h.run();
    let count = undo_count(&h);
    h.get_by_label("Position X").click();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    super::type_into_number(&mut h, "Position X", "8888", egui::Key::Escape);
    assert_eq!(entity(&h, "Crate").transform.position.x, t.position.x);
    assert_eq!(undo_count(&h), count);
}
