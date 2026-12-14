//! Where the entities are drawn (REQ-EDITOR-069), and how many (REQ-EDITOR-070).

use glam::{Quat, Vec3};
use tempfile::TempDir;
use vibe_core::Transform;
use vibe_editor::session::NoticeLevel;
use vibe_scene::{SceneBuilderExt, SceneDocument};

use super::{assert_as_fresh, assert_same_picture, matte, picture_of_a_game, shell};
use crate::support::viewport::{differing, save, Viewport};

#[test]
fn req_editor_069_a_child_is_drawn_where_a_game_draws_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Family");
    let parent = scene.spawn("Parent").position(5.0, 0.0, 0.0);
    let parent = parent.rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    let parent = parent.uniform_scale(2.0).build();
    let child = scene.spawn_cube().position(1.0, 0.0, 0.0);
    let child = child.material(matte(0.2, 0.6, 0.8)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let unlinked = viewport.render(&mut shell);

    let document = shell.session.active_document_mut().expect("scene");
    document.get_entity_mut(child).expect("child").parent = Some(parent);
    let linked = viewport.render(&mut shell);
    assert!(differing(&unlinked, &linked) > 500, "the parent moves it");
    assert_same_picture(&linked, &picture_of_a_game(&shell.session, 1));

    // The same cube as a root at the place that the parent gives it.
    let document = shell.session.active_document_mut().expect("scene");
    let cube = document.get_entity_mut(child).expect("child");
    cube.parent = None;
    cube.transform = Transform {
        position: Vec3::new(5.0, 0.0, -2.0),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };
    assert_same_picture(&viewport.render(&mut shell), &linked);
}

#[test]
fn req_editor_069_a_child_follows_its_parent() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Family");
    let parent = scene.spawn_empty("Parent").build();
    let child = scene.spawn_cube().position(0.5, 0.0, 0.0).parent(parent);
    let child = child.build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let mut before = viewport.render(&mut shell);
    let own = |shell: &vibe_editor::shell::EditorShell| {
        let document = shell.session.active_document().expect("scene");
        let transform = document.get_entity(child).expect("child").transform;
        (transform.position, transform.rotation, transform.scale)
    };
    let start = own(&shell);

    // With the gizmo, and with the Inspector.
    let moved = Transform::from_xyz(0.0, 1.0, -1.0);
    assert!(shell.session.begin_transform_drag(parent));
    assert!(shell.session.drag_transform(moved));
    let during = viewport.render(&mut shell);
    assert!(differing(&before, &during) > 500, "while it is dragged");
    assert!(shell.session.end_transform_drag());
    before = during;
    for (what, transform) in [
        ("turn", moved.with_rotation(Quat::from_rotation_y(2.0))),
        ("scale", moved.with_scale(Vec3::splat(2.0))),
    ] {
        assert!(shell.session.set_entity_transform(parent, transform, None));
        let after = viewport.render(&mut shell);
        assert!(differing(&before, &after) > 500, "{what}");
        assert_as_fresh(&mut shell, &after, what);
        assert_eq!(own(&shell), start, "{what}");
        before = after;
    }
}

/// `count` small cubes in rows on the ground, all in view.
fn crowd(count: usize) -> SceneDocument {
    let mut scene = SceneDocument::new("Crowd");
    for index in 0..count {
        let (row, column) = (index / 50, index % 50);
        let place = Vec3::new(column as f32 - 25.0, 0.0, row as f32 - 20.0) * 0.3;
        let cube = scene.spawn(format!("Cube {index}")).mesh_cube();
        let cube = cube.position_vec(place).uniform_scale(0.2);
        cube.material(matte(0.8, 0.3, 0.2)).build();
    }
    scene
}

#[test]
fn req_editor_070_two_thousand_cubes_are_drawn() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = shell(&dir, crowd(2000));
    shell.session.camera.distance = 26.0;
    let mut viewport = Viewport::new();
    let whole = viewport.render(&mut shell);
    save("after_2000_cubes", &whole);
    assert_same_picture(&whole, &picture_of_a_game(&shell.session, 1));

    // The last one is there: without it the picture changes.
    let document = shell.session.active_document_mut().expect("scene");
    document.entities.pop();
    let without_last = viewport.render(&mut shell);
    assert!(differing(&whole, &without_last) > 10);
    assert!(shell.session.take_notices().is_empty());
}

#[test]
fn req_editor_070_disabled_entities_take_no_room_from_the_enabled_ones() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = crowd(300);
    for entity in &mut scene.entities {
        entity.enabled = false;
    }
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    // Room for one entity: the disabled ones would fill it.
    viewport.target.set_room(Some(1));
    let disabled_only = viewport.render(&mut shell);

    let document = shell.session.active_document_mut().expect("scene");
    document.spawn_cube().build();
    let with_enabled = viewport.render(&mut shell);
    let drawn = differing(&disabled_only, &with_enabled);
    assert!(drawn > 500, "the 301st entity drew {drawn} pixels");
    assert!(shell.session.take_notices().is_empty());
}

#[test]
fn req_editor_070_one_warning_says_how_many_entities_are_left_out() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = shell(&dir, crowd(10));
    let mut viewport = Viewport::new();
    viewport.target.set_room(Some(7));
    assert!(viewport.draw(&mut shell), "the interface has a message");
    let part = viewport.render(&mut shell);
    let notices = shell.session.take_notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].level, NoticeLevel::Warn);
    assert!(notices[0].message.contains("3 entities"), "{notices:?}");

    // Not in every picture, and the others are drawn.
    shell.session.camera.orbit(5.0, 0.0, 0.01);
    assert!(!viewport.draw(&mut shell));
    assert!(shell.session.take_notices().is_empty());
    shell.session.camera = Default::default();
    let mut rest = crate::support::viewport::shell_with(
        crate::support::session(&TempDir::new().expect("temp dir")),
        crowd(7),
    );
    rest.session.show_grid = false;
    assert_eq!(differing(&viewport.render(&mut rest), &part), 0);
}
