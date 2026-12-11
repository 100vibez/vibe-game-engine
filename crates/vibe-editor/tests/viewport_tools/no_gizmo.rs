//! REQ-EDITOR-025, criterion 4: no handles and no drag with nothing selected or while paused.

use glam::Vec3;
use tempfile::TempDir;
use vibe_editor::session::PlayState;

use super::{click_button, drag_in_scene, screen, shell_with_selected_cube, transform, Shell};

/// Whether the last frame drew a handle: the lines of the Move gizmo start at the projected
/// position of the entity, here the origin.
fn handles_drawn(harness: &Shell) -> bool {
    let centre = screen(harness, Vec3::ZERO);
    let mut shapes: Vec<&egui::Shape> = harness
        .output()
        .shapes
        .iter()
        .map(|clipped| &clipped.shape)
        .collect();
    while let Some(shape) = shapes.pop() {
        match shape {
            egui::Shape::Vec(inner) => shapes.extend(inner),
            egui::Shape::LineSegment { points, .. } if points[0].distance(centre) < 0.5 => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Drags from the X arrow of the gizmo, where it would be, along X.
fn drag_along_x(harness: &mut Shell) {
    drag_in_scene(harness, Vec3::X * 1.0, Vec3::X * 2.0);
}

#[test]
fn req_editor_025_no_gizmo_with_no_selection_or_while_paused() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    assert!(
        handles_drawn(&harness),
        "the Move gizmo on the selected cube"
    );
    let cube = harness.state().session.selection().to_vec();

    harness.state_mut().session.set_selection(Vec::new());
    harness.run();
    assert!(!handles_drawn(&harness), "nothing is selected");
    drag_along_x(&mut harness);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);

    harness.state_mut().session.set_selection(cube);
    click_button(&mut harness, "Play");
    click_button(&mut harness, "Pause");
    assert_eq!(harness.state().session.play_state(), PlayState::Paused);
    assert!(!handles_drawn(&harness), "paused");
    drag_along_x(&mut harness);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    assert!(!harness.state().session.is_dragging_transform());
}
