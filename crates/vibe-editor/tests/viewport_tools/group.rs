//! REQ-EDITOR-062: a gizmo drag changes every selected entity.

use egui::{Key, Modifiers};
use glam::{Quat, Vec3};
use tempfile::TempDir;
use vibe_core::Transform;

use super::{
    assert_near, click_button, drag_in_scene, harness, id, id_in, screen, session, transform, Shell,
};

/// Where the second entity of the tests is.
const FAR: Vec3 = Vec3::new(0.0, 0.0, -3.0);

fn at(position: Vec3) -> Transform {
    Transform {
        position,
        ..Transform::IDENTITY
    }
}

/// A shell with Lead at the origin, Follower at [`FAR`], turned and scaled, and Other; the
/// first two are selected, Lead first.
fn shell_with_two_selected(dir: &TempDir) -> Shell {
    let follower = Transform {
        position: FAR,
        rotation: Quat::from_rotation_x(0.5),
        scale: Vec3::new(2.0, 3.0, 4.0),
    };
    let entities = [
        ("Lead", Transform::IDENTITY),
        ("Follower", follower),
        ("Other", at(Vec3::new(0.0, 0.0, 3.0))),
    ];
    let mut session = session(dir, &entities);
    session.set_selection(vec![id_in(&session, "Lead"), id_in(&session, "Follower")]);
    harness(session)
}

fn mark_clean(harness: &mut Shell) {
    let session = &mut harness.state_mut().session;
    session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();
}

#[test]
fn req_editor_062_move_moves_every_selected_entity_by_the_same_distance() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);
    let (follower, other) = (
        transform(&harness, "Follower"),
        transform(&harness, "Other"),
    );

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);

    let moved = transform(&harness, "Lead").position;
    assert!((moved.x - 1.0).abs() < 0.3, "{moved}");
    let followed = transform(&harness, "Follower");
    assert_near(followed.position, FAR + moved, 1e-5);
    assert_eq!(followed.rotation, follower.rotation);
    assert_eq!(followed.scale, follower.scale);
    assert_eq!(transform(&harness, "Other").position, other.position);
}

#[test]
fn req_editor_062_rotate_turns_every_selected_entity_around_its_own_position() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);
    let follower = transform(&harness, "Follower");
    click_button(&mut harness, "Rotate tool");

    let on_ring = |angle: f32| Vec3::new(angle.sin(), 0.0, angle.cos()) * 1.2;
    let start = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(start), on_ring(start + 0.5));

    let turn = transform(&harness, "Lead").rotation;
    assert!(turn.to_axis_angle().1 > 0.2, "the lead turned");
    let followed = transform(&harness, "Follower");
    assert!(
        followed.rotation.angle_between(turn * follower.rotation) < 1e-4,
        "the follower has the same turn before its own rotation"
    );
    assert_eq!(followed.position, FAR, "it turns in place");
    assert_eq!(followed.scale, follower.scale);
}

#[test]
fn req_editor_062_scale_multiplies_every_selected_scale_by_the_same_factor() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);
    let follower = transform(&harness, "Follower");
    click_button(&mut harness, "Scale tool");

    drag_in_scene(&mut harness, Vec3::X * 1.5, Vec3::X * 2.25);

    let factor = transform(&harness, "Lead").scale.x;
    assert!(factor > 1.25 && factor < 2.0, "{factor}");
    let followed = transform(&harness, "Follower");
    assert_near(
        followed.scale,
        follower.scale * Vec3::new(factor, 1.0, 1.0),
        1e-4,
    );
    assert_eq!(followed.position, FAR);
    assert_eq!(followed.rotation, follower.rotation);
}

#[test]
fn req_editor_062_one_drag_of_several_entities_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);
    let (lead, follower) = (
        transform(&harness, "Lead").position,
        transform(&harness, "Follower").position,
    );

    // One Undo puts both back.
    assert!(harness.state_mut().session.undo());
    assert_eq!(transform(&harness, "Lead").position, Vec3::ZERO);
    assert_eq!(transform(&harness, "Follower").position, FAR);
    assert!(harness.state_mut().session.redo());
    assert_eq!(transform(&harness, "Lead").position, lead);
    assert_eq!(transform(&harness, "Follower").position, follower);
}

#[test]
fn req_editor_062_escape_puts_every_dragged_entity_back() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);
    mark_clean(&mut harness);
    let (from, to) = (screen(&harness, Vec3::X), screen(&harness, Vec3::X * 3.0));

    harness.hover_at(from);
    harness.drag_at(from);
    harness.run();
    harness.hover_at(from.lerp(to, 0.5));
    harness.run();
    assert!(transform(&harness, "Follower").position.x > 0.5);

    harness.key_press_modifiers(Modifiers::NONE, Key::Escape);
    harness.run();
    harness.drop_at(to);
    harness.run();

    assert_eq!(transform(&harness, "Lead").position, Vec3::ZERO);
    assert_eq!(transform(&harness, "Follower").position, FAR);
    assert!(!harness.state().session.is_active_scene_dirty());
}

#[test]
fn req_editor_062_an_entity_with_a_selected_ancestor_is_not_changed() {
    let dir = TempDir::new().expect("temp dir");
    let entities = [
        ("Parent", Transform::IDENTITY),
        ("Child", at(Vec3::Y)),
        ("Grandchild", at(Vec3::Y)),
    ];
    let mut session = session(&dir, &entities);
    let (parent, child, grandchild) = (
        id_in(&session, "Parent"),
        id_in(&session, "Child"),
        id_in(&session, "Grandchild"),
    );
    assert_eq!(session.reparent(&[child], Some(parent)), 1);
    assert_eq!(session.reparent(&[grandchild], Some(child)), 1);
    // The grandchild is selected first, and its parent is not selected: only the
    // grandparent is.
    session.set_selection(vec![grandchild, parent]);
    assert_eq!(session.gizmo_entities(), vec![parent]);
    let mut harness = harness(session);

    // The gizmo is on Parent, at the origin, and not on the first selected entity.
    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);

    assert!(transform(&harness, "Parent").position.x > 0.5);
    assert_eq!(transform(&harness, "Child").position, Vec3::Y);
    assert_eq!(transform(&harness, "Grandchild").position, Vec3::Y);
}

#[test]
fn req_editor_062_a_drag_of_an_entity_that_is_not_selected_changes_only_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_selected(&dir);
    let other = id(&harness, "Other");
    let session = &mut harness.state_mut().session;

    assert!(session.begin_transform_drag(other));
    assert!(session.drag_transform(at(Vec3::splat(5.0))));
    assert!(session.end_transform_drag());

    assert_eq!(transform(&harness, "Other").position, Vec3::splat(5.0));
    assert_eq!(transform(&harness, "Lead").position, Vec3::ZERO);
    assert_eq!(transform(&harness, "Follower").position, FAR);
}

/// A shell with Lead at the origin and Follower under Turned, a parent at [`FAR`] turned a
/// quarter about Z; Lead and Follower are selected, Lead first.
fn shell_with_a_follower_under_a_turned_parent(dir: &TempDir) -> Shell {
    let turned = Transform {
        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ..at(FAR)
    };
    let entities = [
        ("Lead", Transform::IDENTITY),
        ("Turned", turned),
        ("Follower", Transform::IDENTITY),
    ];
    let mut session = session(dir, &entities);
    let (turned, follower) = (id_in(&session, "Turned"), id_in(&session, "Follower"));
    assert_eq!(session.reparent(&[follower], Some(turned)), 1);
    let document = session.active_document_mut().expect("scene");
    document
        .get_entity_mut(follower)
        .expect("follower")
        .transform = Transform::IDENTITY;
    session.set_selection(vec![id_in(&session, "Lead"), follower]);
    harness(session)
}

/// The rotation of Turned, which the drags of the follower are taken through.
fn turned_rotation() -> Quat {
    Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
}

#[test]
fn req_editor_062_a_follower_under_a_turned_parent_moves_the_same_way_in_the_world() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_a_follower_under_a_turned_parent(&dir);

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);

    let moved = transform(&harness, "Lead").position;
    assert!((moved.x - 1.0).abs() < 0.3, "{moved}");
    let followed = turned_rotation() * transform(&harness, "Follower").position;
    assert_near(followed, moved, 1e-5);
    assert_eq!(transform(&harness, "Turned").position, FAR);
}

#[test]
fn req_editor_062_a_follower_under_a_turned_parent_turns_around_the_same_world_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_a_follower_under_a_turned_parent(&dir);
    click_button(&mut harness, "Rotate tool");

    let on_ring = |angle: f32| Vec3::new(angle.sin(), 0.0, angle.cos()) * 1.2;
    let start = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(start), on_ring(start + 0.5));

    let turn = transform(&harness, "Lead").rotation;
    let parent = turned_rotation();
    let followed = parent * transform(&harness, "Follower").rotation * parent.inverse();
    assert!(turn.to_axis_angle().1 > 0.2, "the lead turned");
    // Not the angle between them: it comes from an arc cosine, which makes 0.0007 of the
    // last bit of a number.
    assert!(
        followed.abs_diff_eq(turn, 1e-5),
        "the same turn in the world: {followed} and {turn}"
    );
    assert_eq!(transform(&harness, "Follower").position, Vec3::ZERO);
}
