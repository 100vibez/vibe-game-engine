//! Where a text in the world is drawn.

use glam::camera::rh::proj::directx::perspective;
use vibe_renderer::TextLook;

use super::*;

const HEIGHT: f32 = 600.0;

/// A camera that looks to -X from a point.
fn camera(position: Vec3) -> CameraData {
    let rotation = Quat::from_rotation_y(90f32.to_radians());
    CameraData {
        view: Mat4::from_rotation_translation(rotation, position).inverse(),
        projection: perspective(90f32.to_radians(), 1.5, 0.1, 100.0),
        position,
        near: 0.1,
        far: 100.0,
        art_grid: None,
        followed: None,
    }
}

/// The place of a text at `entity`, for a camera at X = 10.
fn place(text: &TextInWorld, entity: Mat4) -> Option<(Mat4, f32)> {
    let camera = camera(Vec3::new(10.0, 0.0, 0.0));
    let view = View {
        camera: &camera,
        order: BlendOrder::of(&camera.view),
        unit: 1.0 / HEIGHT,
    };
    view.place(text, entity)
}

fn text(size: f32) -> TextInWorld {
    TextInWorld::new("A").with_look(TextLook::new(size))
}

fn about(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn req_text_006_1_a_text_has_the_transform_of_its_entity() {
    let entity = Mat4::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_z(90f32.to_radians()),
        Vec3::new(4.0, 1.0, 0.0),
    );
    let (to_world, depth) = place(&text(0.5), entity).expect("it is seen");
    // The camera looks to -X.
    assert!((depth + 4.0).abs() < 1e-4, "{depth}");
    // The size of the font is FIELD_SIZE texels, to the right and down.
    let right = to_world.transform_vector3(Vec3::X * FIELD_SIZE);
    let down = to_world.transform_vector3(Vec3::Y * FIELD_SIZE);
    assert!(about(right, Vec3::Y), "{right}");
    assert!(about(down, Vec3::X), "{down}");
    let origin = to_world.transform_point3(Vec3::ZERO);
    assert!(about(origin, Vec3::new(4.0, 1.0, 0.0)), "{origin}");
}

#[test]
fn req_text_006_2_a_text_that_faces_the_camera_keeps_its_place_and_scale() {
    let entity = Mat4::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_x(1.0),
        Vec3::new(4.0, 1.0, 0.0),
    );
    let (to_world, _) = place(&text(0.5).facing_camera(), entity).expect("it is seen");
    let right = to_world.transform_vector3(Vec3::X * FIELD_SIZE);
    let down = to_world.transform_vector3(Vec3::Y * FIELD_SIZE);
    // A camera that looks to -X has -Z to its right.
    assert!(about(right, Vec3::NEG_Z), "{right}");
    assert!(about(down, Vec3::NEG_Y), "{down}");
    let origin = to_world.transform_point3(Vec3::ZERO);
    assert!(about(origin, Vec3::new(4.0, 1.0, 0.0)), "{origin}");
}

#[test]
fn req_text_006_2_a_size_on_the_screen_grows_with_the_distance() {
    let height = |distance: f32| {
        let entity = Mat4::from_translation(Vec3::new(10.0 - distance, 0.0, 0.0));
        let (to_world, _) = place(&text(60.0).sized_on_screen(), entity)?;
        Some(to_world.transform_vector3(Vec3::Y * FIELD_SIZE).length())
    };
    // The picture shows 2 units at a distance of 1, and the text takes a tenth of it.
    for distance in [1.0, 5.0, 80.0] {
        let height = height(distance).expect("it is seen");
        assert!(
            (height / distance - 0.2).abs() < 1e-4,
            "{distance}: {height}"
        );
    }
    // Behind the camera there is no size.
    assert_eq!(height(0.0), None);
    assert_eq!(height(-1.0), None);
}

#[test]
fn a_text_without_a_size_or_a_place_is_not_drawn() {
    for size in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(place(&text(size), Mat4::IDENTITY), None, "{size}");
    }
    let nowhere = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    assert_eq!(place(&text(1.0), nowhere), None);
    assert!(
        place(&text(1.0).facing_camera(), Mat4::from_scale(Vec3::ZERO))
            .is_none_or(|(to_world, _)| to_world.is_finite())
    );
}
