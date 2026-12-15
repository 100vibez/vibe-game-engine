//! The 2D mode of the viewport (REQ-EDITOR-148): the sprites that a click selects by their
//! rectangles, and the gizmo of the plane. Nothing here draws the scene.

use std::f32::consts::FRAC_PI_2;

use vibe_renderer::Sprite;

use super::two_d::{card, shell_2d};
use super::*;

/// Criterion 4: a click selects a sprite anywhere in its rectangle, at the place, turn and
/// scale of its entity, and nothing beside it.
#[test]
fn req_editor_148_a_click_selects_a_sprite_by_its_rectangle() {
    let dir = TempDir::new().expect("temp dir");
    // Turned a quarter and twice as wide: 4 units along Y, 1 along X, standing on its
    // anchor at the middle of its lower edge, which is now at its right.
    let tall = Transform {
        position: Vec3::new(-3.0, 0.0, 0.0),
        rotation: Quat::from_rotation_z(FRAC_PI_2),
        scale: Vec3::new(2.0, 1.0, 1.0),
    };
    let mut harness = shell_2d(
        &dir,
        &[
            ("Card", Transform::IDENTITY, card()),
            ("Tall", tall, card().with_anchor([0.5, 1.0])),
        ],
    );
    let (card, tall) = (id(&harness, "Card"), id(&harness, "Tall"));
    let clicks = [
        (Vec3::new(0.9, 0.45, 0.0), vec![card]),
        (Vec3::new(-0.9, -0.45, 0.0), vec![card]),
        (Vec3::new(1.1, 0.0, 0.0), vec![]),
        (Vec3::new(0.0, 0.55, 0.0), vec![]),
        (Vec3::new(-3.5, 1.9, 0.0), vec![tall]),
        (Vec3::new(-3.9, -1.9, 0.0), vec![tall]),
        (Vec3::new(-2.9, 0.0, 0.0), vec![]),
        (Vec3::new(-3.5, 2.1, 0.0), vec![]),
    ];
    for (point, expected) in clicks {
        harness.state_mut().session.clear_selection();
        click_in_scene(&mut harness, point, egui::Modifiers::NONE);
        assert_eq!(selection(&harness), expected, "a click at {point}");
    }
}

/// Criterion 4: where sprites overlap, the one drawn in front is selected: the nearer, and of
/// two at the same depth the later.
#[test]
fn req_editor_148_where_sprites_overlap_the_one_in_front_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(
        &dir,
        &[
            ("Front", Transform::from_xyz(0.0, 0.0, 1.0), card()),
            ("Back", Transform::IDENTITY, card()),
            ("Later", Transform::from_xyz(0.5, 0.0, 1.0), card()),
        ],
    );
    let ids = ["Front", "Back", "Later"].map(|name| id(&harness, name));
    let clicks = [(-0.8, ids[0]), (0.8, ids[2]), (1.3, ids[2])];
    for (x, expected) in clicks {
        harness.state_mut().session.clear_selection();
        click_in_scene(&mut harness, Vec3::new(x, 0.0, 0.0), egui::Modifiers::NONE);
        assert_eq!(selection(&harness), [expected], "a click at x = {x}");
    }
}

/// Criterion 4: the rectangle of a sprite that shows all of its picture has the size of the
/// picture, also where the picture is transparent.
#[test]
fn req_editor_148_the_whole_picture_counts_also_where_it_is_transparent() {
    let dir = TempDir::new().expect("temp dir");
    // 20 by 10 pixels, transparent but for its left half.
    let file = dir.path().join("half.png");
    let picture = image::RgbaImage::from_fn(20, 10, |x, _| {
        image::Rgba([255, 0, 0, if x < 10 { 255 } else { 0 }])
    });
    picture.save(&file).expect("a picture");
    let sprite = Sprite::new(file.to_string_lossy()).with_pixels_per_unit(10.0);
    let mut harness = shell_2d(&dir, &[("Half", Transform::IDENTITY, sprite)]);
    let half = id(&harness, "Half");
    click_in_scene(
        &mut harness,
        Vec3::new(0.9, 0.4, 0.0),
        egui::Modifiers::NONE,
    );
    assert_eq!(selection(&harness), [half], "the transparent half counts");
    harness.state_mut().session.clear_selection();
    click_in_scene(
        &mut harness,
        Vec3::new(1.1, 0.0, 0.0),
        egui::Modifiers::NONE,
    );
    assert!(selection(&harness).is_empty());
}

/// Criterion 5: the square in the middle of the gizmo moves in the plane, and an arrow along
/// its axis; Z stays.
#[test]
fn req_editor_148_the_gizmo_moves_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let at = Transform::from_xyz(0.0, 0.0, 2.0);
    let mut harness = shell_2d(&dir, &[("Card", at, card())]);
    let card_id = id(&harness, "Card");
    harness.state_mut().session.set_selection(vec![card_id]);

    // The square in the middle moves in X and Y.
    click_button(&mut harness, "Move tool");
    drag_in_scene(
        &mut harness,
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(1.0, -0.5, 2.0),
    );
    assert_near(
        transform(&harness, "Card").position,
        Vec3::new(1.0, -0.5, 2.0),
        0.02,
    );
    // The arrow of X moves along X only.
    drag_in_scene(
        &mut harness,
        Vec3::new(2.0, -0.5, 2.0),
        Vec3::new(2.5, 0.5, 2.0),
    );
    assert_near(
        transform(&harness, "Card").position,
        Vec3::new(1.5, -0.5, 2.0),
        0.02,
    );
}

/// Criterion 5: the ring turns about Z and the square in the middle scales X and Y.
#[test]
fn req_editor_148_the_gizmo_turns_and_scales_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let centre = Vec3::new(1.5, -0.5, 2.0);
    let at = Transform::from_xyz(centre.x, centre.y, centre.z);
    let mut harness = shell_2d(&dir, &[("Card", at, card())]);
    let card_id = id(&harness, "Card");
    harness.state_mut().session.set_selection(vec![card_id]);

    // The ring turns about Z; where the rings of X and Y would be seen edge on, nothing.
    click_button(&mut harness, "Rotate tool");
    drag_in_scene(
        &mut harness,
        centre + Vec3::new(0.0, 0.6, 0.0),
        centre + Vec3::new(0.6, 0.6, 0.0),
    );
    assert_eq!(
        transform(&harness, "Card").rotation,
        Quat::IDENTITY,
        "no ring of X"
    );
    let radius = 1.2;
    drag_in_scene(
        &mut harness,
        centre + Vec3::X * radius,
        centre + Vec3::Y * radius,
    );
    let (axis, angle) = transform(&harness, "Card").rotation.to_axis_angle();
    assert!(
        axis.abs_diff_eq(Vec3::Z, 1e-3) && (angle - FRAC_PI_2).abs() < 0.05,
        "{axis} {angle}"
    );

    // The square in the middle scales X and Y together: a drag of a handle's length to the
    // right doubles them.
    click_button(&mut harness, "Scale tool");
    let size = 1.5;
    drag_in_scene(&mut harness, centre, centre + Vec3::X * size);
    let scale = transform(&harness, "Card").scale;
    assert_near(scale, Vec3::new(2.0, 2.0, 1.0), 0.03);
    assert_eq!(transform(&harness, "Card").position.z, 2.0);
}
