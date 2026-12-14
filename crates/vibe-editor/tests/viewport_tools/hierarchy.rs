//! REQ-EDITOR-069: the hit test, the gizmo and Focus place an entity at its world transform,
//! which combines its own transform with those of its ancestors.
//!
//! The scene of the tests is the one of the requirement: Child at (1, 0, 0) under Parent at
//! (5, 0, 0), turned a quarter about Y and scaled 2. A quarter turn about Y takes X to -Z, so
//! Child is at (5, 0, -2) in the world, two units wide, and its X axis points along -Z. The
//! camera looks at Child, so that its gizmo is 1.5 units long, as at the origin.

use glam::{Mat4, Quat, Vec3};
use tempfile::TempDir;
use vibe_core::Transform;
use vibe_editor::session::{EditorSession, GizmoSpace};

use super::{
    assert_near, click_button, click_in_scene, drag_in_scene, harness, id, id_in, screen,
    selection, session, transform, Shell,
};

/// Where Child is in the world.
const CHILD_AT: Vec3 = Vec3::new(5.0, 0.0, -2.0);

fn parent_transform() -> Transform {
    Transform {
        position: Vec3::new(5.0, 0.0, 0.0),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(2.0),
    }
}

/// A session with Parent and Child, Child selected and turned by `rotation` of its own, and
/// the camera looking at Child.
fn family(dir: &TempDir, rotation: Quat, space: GizmoSpace) -> EditorSession {
    let child = Transform {
        rotation,
        ..Transform::from_xyz(1.0, 0.0, 0.0)
    };
    let mut session = session(dir, &[("Parent", parent_transform()), ("Child", child)]);
    let (parent, child_id) = (id_in(&session, "Parent"), id_in(&session, "Child"));
    assert_eq!(session.reparent(&[child_id], Some(parent)), 1);
    let document = session.active_document_mut().expect("a scene is open");
    document.get_entity_mut(child_id).expect("child").transform = child;
    session.set_selection(vec![child_id]);
    session.gizmo_space = space;
    session.camera.target = CHILD_AT;
    session
}

fn shell(dir: &TempDir, space: GizmoSpace) -> Shell {
    harness(family(dir, Quat::IDENTITY, space))
}

/// The world matrix of an entity, from the transforms of the scene, as a game computes it.
fn world(harness: &Shell, name: &str) -> Mat4 {
    let document = harness.state().session.active_document().expect("scene");
    let mut entity = document.get_entity(id(harness, name));
    let mut matrix = Mat4::IDENTITY;
    while let Some(data) = entity {
        matrix = data.transform.to_matrix() * matrix;
        entity = data.parent.and_then(|parent| document.get_entity(parent));
    }
    matrix
}

fn world_position(harness: &Shell, name: &str) -> Vec3 {
    world(harness, name).w_axis.truncate()
}

fn assert_parent_unchanged(harness: &Shell) {
    let parent = transform(harness, "Parent");
    let expected = parent_transform();
    assert_eq!(
        (parent.position, parent.rotation, parent.scale),
        (expected.position, expected.rotation, expected.scale)
    );
}

#[test]
fn req_editor_069_a_click_selects_the_child_where_it_is_drawn() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::World);
    harness.state_mut().session.set_selection(Vec::new());
    harness.run();
    assert_near(world_position(&harness, "Child"), CHILD_AT, 1e-5);

    // The top of the drawn child, which is two units wide.
    click_in_scene(&mut harness, CHILD_AT + Vec3::Y, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [id(&harness, "Child")]);

    // Where its own transform alone would put it nothing is drawn.
    let own = Vec3::new(1.0, 0.0, 0.0);
    let rect = harness.state().viewport.rect;
    assert!(rect.contains(screen(&harness, own)));
    click_in_scene(&mut harness, own, egui::Modifiers::NONE);
    assert!(selection(&harness).is_empty());
}

#[test]
fn req_editor_069_the_handles_follow_the_world_axes_of_the_entity() {
    let dir = TempDir::new().expect("temp dir");
    // The child's own eighth of a turn and the parent's quarter turn take its X axis here.
    let axis = Vec3::new(1.0, 0.0, -1.0).normalize();
    let own = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_4);
    let mut harness = harness(family(&dir, own, GizmoSpace::Local));

    drag_in_scene(&mut harness, CHILD_AT + axis, CHILD_AT + axis * 2.0);

    let moved = world_position(&harness, "Child") - CHILD_AT;
    let along = moved.dot(axis);
    assert!((along - 1.0).abs() < 0.3, "moved {moved}");
    assert_near(moved, axis * along, 1e-4);
    let child = transform(&harness, "Child");
    assert_eq!((child.rotation, child.scale), (own, Vec3::ONE));
    assert_parent_unchanged(&harness);
}

#[test]
fn req_editor_069_move_along_world_x_is_stored_relative_to_the_parent() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::World);

    drag_in_scene(&mut harness, CHILD_AT + Vec3::X, CHILD_AT + Vec3::X * 2.0);

    let moved = world_position(&harness, "Child") - CHILD_AT;
    assert!((moved.x - 1.0).abs() < 0.3, "moved {moved}");
    assert_near(moved, Vec3::X * moved.x, 1e-4);
    // World X is the parent's Z, and the parent doubles every distance.
    let child = transform(&harness, "Child");
    assert_near(child.position, Vec3::new(1.0, 0.0, moved.x / 2.0), 1e-4);
    assert_eq!((child.rotation, child.scale), (Quat::IDENTITY, Vec3::ONE));
    assert_parent_unchanged(&harness);
}

#[test]
fn req_editor_069_rotate_turns_the_child_around_a_world_axis_in_place() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::World);
    click_button(&mut harness, "Rotate tool");

    // The X ring lies in the plane of the Y and Z axes of the world.
    let on_ring = |angle: f32| CHILD_AT + Vec3::new(0.0, angle.cos(), angle.sin()) * 1.2;
    let from = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(from), on_ring(from + 0.5));

    let parent = parent_transform().rotation;
    let child = transform(&harness, "Child");
    let (axis, angle) = (parent * child.rotation * parent.inverse()).to_axis_angle();
    assert!(angle > 0.2, "turned by {angle}");
    assert!(axis.x.abs() > 0.99, "around {axis} in the world");
    // In the parent's space the world X axis is its Z axis.
    assert!(child.rotation.to_axis_angle().0.z.abs() > 0.99);
    assert_eq!(child.position, Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(child.scale, Vec3::ONE);
    assert_parent_unchanged(&harness);
}

#[test]
fn req_editor_069_scale_grows_the_child_along_its_world_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::Local);
    click_button(&mut harness, "Scale tool");

    // The child's X axis points along -Z in the world.
    drag_in_scene(
        &mut harness,
        CHILD_AT - Vec3::Z * 1.5,
        CHILD_AT - Vec3::Z * 2.25,
    );

    let child = transform(&harness, "Child");
    assert!(
        child.scale.x > 1.25 && child.scale.x < 2.0,
        "{}",
        child.scale
    );
    assert_eq!((child.scale.y, child.scale.z), (1.0, 1.0));
    assert_eq!(child.position, Vec3::new(1.0, 0.0, 0.0));
    assert_parent_unchanged(&harness);
}

#[test]
fn req_editor_069_focus_brings_the_world_bounds_into_view() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = family(&dir, Quat::IDENTITY, GizmoSpace::World);
    session.camera.target = Vec3::ZERO;
    let mut harness = harness(session);

    click_button(&mut harness, "Focus on selection");

    let camera = harness.state().session.camera.clone();
    assert_near(camera.target, CHILD_AT, 1e-4);
    let rect = harness.state().viewport.rect;
    let child = world(&harness, "Child");
    for corner in 0..8 {
        let sign = |bit: u32| if corner & bit == 0 { -0.5 } else { 0.5 };
        let point = screen(
            &harness,
            child.transform_point3(Vec3::new(sign(1), sign(2), sign(4))),
        );
        assert!(rect.contains(point), "{point:?} is outside {rect:?}");
    }
}

// --- REQ-EDITOR-113 and REQ-EDITOR-114: hidden and locked entities in the viewport --------

#[test]
fn req_editor_114_a_click_does_not_select_a_locked_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::World);
    harness.state_mut().session.set_selection(Vec::new());
    // Locking the parent locks the child under it.
    let parent = id(&harness, "Parent");
    harness.state_mut().session.set_locked(parent, true);
    harness.run();

    click_in_scene(&mut harness, CHILD_AT + Vec3::Y, egui::Modifiers::NONE);
    assert!(selection(&harness).is_empty());

    harness.state_mut().session.set_locked(parent, false);
    click_in_scene(&mut harness, CHILD_AT + Vec3::Y, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [id(&harness, "Child")]);
}

#[test]
fn req_editor_113_a_click_does_not_select_a_hidden_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, GizmoSpace::World);
    harness.state_mut().session.set_selection(Vec::new());
    let child = id(&harness, "Child");
    harness.state_mut().session.set_hidden(child, true);
    harness.run();

    click_in_scene(&mut harness, CHILD_AT + Vec3::Y, egui::Modifiers::NONE);
    assert!(selection(&harness).is_empty());
}
