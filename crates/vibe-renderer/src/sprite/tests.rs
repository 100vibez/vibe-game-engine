//! REQ-RND-044: what the GPU gets for a sprite.

use glam::{Mat4, Quat, Vec3, Vec4};

use glam::camera::rh::view::look_at_mat4;

use super::{PictureRect, Sprite, SpriteFacing, SpriteRow};

fn row(sprite: &Sprite) -> SpriteRow {
    SpriteRow::new(sprite, &Mat4::IDENTITY).expect("a valid sprite")
}

/// The place in the world of a pixel of a picture, counted from the top left corner.
fn place_of(row: &SpriteRow, size: [f32; 2], pixel: [f32; 2]) -> Vec3 {
    let place = row.place;
    let [x, y] = [0, 1].map(|axis| pixel[axis] - row.anchor[axis] * size[axis]);
    Vec3::from(place.anchor) + Vec3::from(place.right) * x + Vec3::from(place.down) * y
}

// REQ-RND-044, criterion 2
#[test]
fn req_rnd_044_the_anchor_is_at_the_place_of_the_entity() {
    let sprite = Sprite::new("a.png").with_pixels_per_unit(10.0);
    let entity = Mat4::from_translation(Vec3::new(5.0, 6.0, 7.0));
    let corners = |sprite: &Sprite| {
        let row = SpriteRow::new(sprite, &entity).expect("a valid sprite");
        [[0.0, 0.0], [40.0, 20.0]].map(|pixel| place_of(&row, [40.0, 20.0], pixel))
    };
    let middle = corners(&sprite);
    let expected = [Vec3::new(3.0, 7.0, 7.0), Vec3::new(7.0, 5.0, 7.0)];
    assert!(middle[0].distance(expected[0]) < 1e-5, "{middle:?}");
    assert!(middle[1].distance(expected[1]) < 1e-5, "{middle:?}");

    let standing = corners(&sprite.with_anchor([0.5, 1.0]));
    assert!(standing[1].distance(Vec3::new(7.0, 6.0, 7.0)) < 1e-5);
}

// REQ-RND-044, criterion 2
#[test]
fn req_rnd_044_the_entity_turns_and_scales_the_sprite() {
    let entity = Mat4::from_scale_rotation_translation(
        Vec3::new(2.0, 3.0, 4.0),
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::ZERO,
    );
    let sprite = Sprite::new("a.png").with_pixels_per_unit(1.0);
    let row = SpriteRow::new(&sprite, &entity).expect("a valid sprite");
    assert!(Vec3::from(row.place.right).distance(Vec3::Y * 2.0) < 1e-5);
    assert!(Vec3::from(row.place.down).distance(Vec3::X * 3.0) < 1e-5);
}

// REQ-RND-044, criterion 2
#[test]
fn req_rnd_044_a_mirrored_sprite_keeps_its_anchor() {
    let sprite = Sprite {
        mirror_x: true,
        mirror_y: true,
        ..Sprite::new("a.png").with_anchor([0.25, 1.0])
    };
    let (plain, mirrored) = (
        row(&Sprite::new("a.png").with_anchor([0.25, 1.0])),
        row(&sprite),
    );
    let anchor = |row| place_of(row, [40.0, 20.0], [10.0, 20.0]);
    assert!(anchor(&plain).length() < 1e-5 && anchor(&mirrored).length() < 1e-5);
    let corner = |row| place_of(row, [40.0, 20.0], [0.0, 0.0]);
    assert!((corner(&plain) + corner(&mirrored)).length() < 1e-5);
}

// REQ-RND-044, criterion 7
#[test]
fn req_rnd_044_a_sprite_with_a_number_that_means_nothing_has_no_row() {
    let sprite = || Sprite::new("a.png");
    let pixels = |pixels| sprite().with_pixels_per_unit(pixels);
    let wrong = [
        pixels(0.0),
        pixels(-1.0),
        pixels(f32::NAN),
        pixels(f32::INFINITY),
        // One pixel would be larger than any number.
        pixels(1e-40),
        sprite().with_rect(PictureRect::new(0, 0, 0, 5)),
        sprite().with_rect(PictureRect::new(0, 0, 5, 0)),
        sprite().with_anchor([f32::NAN, 0.0]),
        sprite().with_color([1.0, f32::INFINITY, 1.0, 1.0]),
    ];
    for sprite in wrong {
        let row = SpriteRow::new(&sprite, &Mat4::IDENTITY);
        assert!(row.is_err(), "{sprite:?}");
    }
    let nowhere = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    assert!(SpriteRow::new(&sprite(), &nowhere).is_err());
}

// REQ-RND-044, criterion 7
#[test]
fn req_rnd_044_colours_and_rectangles_stay_in_their_limits() {
    let sprite = Sprite::new("a.png")
        .with_color(Vec4::new(-1.0, 3.0, 0.5, 7.0))
        .with_rect(PictureRect::new(70_000, 1, 2, 3));
    let row = row(&sprite);
    assert_eq!(row.color, [0.0, 3.0, 0.5, 1.0]);
    assert_eq!(row.rect, [u16::MAX, 1, 2, 3]);
    assert!(!PictureRect::new(u32::MAX, 0, 2, 1).is_inside([8, 8]));
    assert!(PictureRect::new(4, 4, 4, 4).is_inside([8, 8]));
}

#[test]
fn req_rnd_045_a_row_is_small() {
    assert_eq!(std::mem::size_of::<SpriteRow>(), 72);
}

fn close(a: [f32; 3], b: Vec3) -> bool {
    Vec3::from(a).distance(b) < 1e-5
}

// REQ-RND-068, criterion 3
#[test]
fn req_rnd_068_a_facing_row_keeps_its_sides_in_the_plane_it_faces() {
    let place = Vec3::new(1.0, 2.0, 3.0);
    let turn = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(0.5);
    let entity = Mat4::from_scale_rotation_translation(Vec3::new(2.0, 3.0, 1.0), turn, place);
    let facing = |facing| {
        Sprite::new("a.png")
            .with_pixels_per_unit(1.0)
            .with_facing(facing)
    };
    let mirrored = Sprite {
        mirror_x: true,
        ..facing(SpriteFacing::Camera)
    };
    // The turn of the entity is left out, its scale and the mirror are kept.
    let row = SpriteRow::new(&mirrored, &entity).expect("a valid sprite");
    assert!(close(row.place.right, Vec3::NEG_X * 2.0), "{row:?}");
    assert!(close(row.place.down, Vec3::NEG_Y * 3.0), "{row:?}");
    assert_eq!(row.place.anchor, place.to_array());
    assert_eq!(row.facing, SpriteFacing::Camera as u16);
    // Seen from +X, the right of the camera is -Z.
    let from_x = look_at_mat4(place + Vec3::X * 10.0, place, Vec3::Y);
    let seen = row.place_seen_from(&from_x);
    assert!(close(seen.right, Vec3::Z * 2.0), "{seen:?}");
    assert!(close(seen.down, Vec3::NEG_Y * 3.0), "{seen:?}");
    assert_eq!(seen.anchor, row.place.anchor);

    // Upright, seen from high above on the side of +Z: up stays +Y, and the right is +X.
    let row = SpriteRow::new(&facing(SpriteFacing::CameraUpright), &entity);
    let row = row.expect("a valid sprite");
    let from_above = look_at_mat4(place + Vec3::new(0.0, 10.0, 1.0), place, Vec3::Y);
    let seen = row.place_seen_from(&from_above);
    assert!(close(seen.right, Vec3::X * 2.0), "{seen:?}");
    assert!(close(seen.down, Vec3::NEG_Y * 3.0), "{seen:?}");
    // Straight from above, the right of the camera, made level.
    let straight = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let seen = row.place_seen_from(&straight);
    assert!(close(seen.right, Vec3::X * 2.0), "{seen:?}");

    // A sprite that faces its entity is seen where its entity puts it.
    let row = SpriteRow::new(&facing(SpriteFacing::Entity), &entity).expect("a valid sprite");
    assert_eq!(row.place_seen_from(&from_x), row.place);
    assert!(close(row.place.right, entity.x_axis.truncate()));
}
