//! REQ-EDITOR-063: the handles of the gizmo can follow the rotation of the entity.

use glam::{Quat, Vec3};
use tempfile::TempDir;
use vibe_core::Transform;
use vibe_editor::session::GizmoSpace;

use super::{
    assert_near, click_button, drag_in_scene, harness, id_in, is_shown_selected, session,
    transform, Shell,
};

/// Where the X axis of an entity turned by [`turned_cube`] points: between the X and the Y
/// axis of the world, where no handle of the world axes is.
const LOCAL_X: Vec3 = Vec3::new(
    std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
    0.0,
);

fn rotated(rotation: Quat) -> Transform {
    Transform {
        rotation,
        ..Transform::IDENTITY
    }
}

/// A shell with Cube at the origin with `rotation`, selected, and Other, and with the
/// handles in `space`.
fn shell(dir: &TempDir, rotation: Quat, space: GizmoSpace) -> Shell {
    let other = Transform {
        position: Vec3::new(0.0, 0.0, -3.0),
        ..Transform::IDENTITY
    };
    let mut session = session(dir, &[("Cube", rotated(rotation)), ("Other", other)]);
    session.set_selection(vec![id_in(&session, "Cube")]);
    session.gizmo_space = space;
    harness(session)
}

/// Cube turned by an eighth of a turn around Z.
fn turned_cube(dir: &TempDir, space: GizmoSpace) -> Shell {
    let rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    shell(dir, rotation, space)
}

#[test]
fn req_editor_063_the_toolbar_switches_between_world_and_local_axes() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = turned_cube(&dir, GizmoSpace::World);
    assert!(!is_shown_selected(&harness, "Local axes"));

    click_button(&mut harness, "Local axes");
    assert_eq!(harness.state().session.gizmo_space, GizmoSpace::Local);
    assert!(is_shown_selected(&harness, "Local axes"));

    click_button(&mut harness, "Local axes");
    assert_eq!(harness.state().session.gizmo_space, GizmoSpace::World);
    assert!(!is_shown_selected(&harness, "Local axes"));
}

#[test]
fn req_editor_063_the_move_arrow_moves_along_the_axis_of_the_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = turned_cube(&dir, GizmoSpace::Local);
    let start = transform(&harness, "Cube");

    drag_in_scene(&mut harness, LOCAL_X * 1.0, LOCAL_X * 2.0);

    let moved = transform(&harness, "Cube");
    let along = moved.position.dot(LOCAL_X);
    assert!((along - 1.0).abs() < 0.3, "{}", moved.position);
    assert_near(moved.position, LOCAL_X * along, 1e-4);
    assert_eq!(moved.rotation, start.rotation);
    assert_eq!(moved.scale, Vec3::ONE);
}

#[test]
fn req_editor_063_with_world_axes_there_is_no_handle_along_the_axis_of_the_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = turned_cube(&dir, GizmoSpace::World);

    drag_in_scene(&mut harness, LOCAL_X * 1.0, LOCAL_X * 2.0);

    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
}

#[test]
fn req_editor_063_the_scale_handle_scales_the_axis_it_points_along() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = turned_cube(&dir, GizmoSpace::Local);
    click_button(&mut harness, "Scale tool");

    drag_in_scene(&mut harness, LOCAL_X * 1.5, LOCAL_X * 2.25);

    let scaled = transform(&harness, "Cube");
    assert!(
        scaled.scale.x > 1.25 && scaled.scale.x < 2.0,
        "{}",
        scaled.scale
    );
    assert_eq!((scaled.scale.y, scaled.scale.z), (1.0, 1.0));
    assert_eq!(scaled.position, Vec3::ZERO);
}

#[test]
fn req_editor_063_the_rotate_ring_turns_around_the_axis_of_the_entity() {
    let dir = TempDir::new().expect("temp dir");
    // The Y axis of the entity points along the Z axis of the world.
    let start = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut harness = shell(&dir, start, GizmoSpace::Local);
    click_button(&mut harness, "Rotate tool");

    // Its Y ring lies in the plane of the X and Y axes of the world.
    let on_ring = |angle: f32| Vec3::new(angle.cos(), angle.sin(), 0.0) * 1.2;
    let from = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(from), on_ring(from + 0.5));

    let turned = transform(&harness, "Cube");
    let (axis, angle) = (turned.rotation * start.inverse()).to_axis_angle();
    assert!(angle > 0.2, "turned by {angle}");
    assert!(axis.z.abs() > 0.99, "around {axis}");
    assert_eq!(turned.position, Vec3::ZERO);
    assert_eq!(turned.scale, Vec3::ONE);
}

#[test]
fn req_editor_063_the_other_selected_entities_get_the_same_change() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = turned_cube(&dir, GizmoSpace::Local);
    let session = &mut harness.state_mut().session;
    let both = vec![id_in(session, "Cube"), id_in(session, "Other")];
    session.set_selection(both);
    harness.run();
    let other = transform(&harness, "Other");

    drag_in_scene(&mut harness, LOCAL_X * 1.0, LOCAL_X * 2.0);

    let moved = transform(&harness, "Cube").position;
    assert!(moved.length() > 0.5, "{moved}");
    let followed = transform(&harness, "Other");
    assert_near(followed.position, other.position + moved, 1e-5);
    assert_eq!(followed.rotation, other.rotation);
}
