use super::*;

const SIZE: Vec2 = Vec2::new(1600.0, 900.0);

fn cameras() -> [(&'static str, Camera); 2] {
    [
        ("deep", Camera::perspective(60.0, 1.0, 0.5, 200.0)),
        ("flat", Camera::orthographic(9.0, 0.5, 200.0)),
    ]
}

/// A camera that is moved and turned around every axis.
fn turned() -> Mat4 {
    let rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.2);
    Mat4::from_rotation_translation(rotation, Vec3::new(30.0, -12.0, 8.0))
}

/// Points of the picture: its middle, its corners, the middle of an edge, and one outside.
fn points() -> [Vec2; 7] {
    [
        SIZE / 2.0,
        Vec2::ZERO,
        SIZE,
        Vec2::new(SIZE.x, 0.0),
        Vec2::new(0.0, SIZE.y),
        Vec2::new(SIZE.x, 300.0),
        Vec2::new(-200.0, 1100.0),
    ]
}

// REQ-RND-042, criterion 1
#[test]
fn req_rnd_042_the_edges_of_the_picture_are_the_edges_of_the_view() {
    let eye = Mat4::from_translation(Vec3::new(1.0, 2.0, 10.0));
    let flat = CameraView::new(&Camera::orthographic(9.0, 0.5, 200.0), eye, SIZE);
    let corner = flat.ray(Vec2::ZERO);
    assert!(corner.origin.abs_diff_eq(Vec3::new(-7.0, 6.5, 9.5), 1e-5));
    assert!(corner.direction.abs_diff_eq(Vec3::NEG_Z, 1e-6));

    // 90 degrees high, so the view is as high as twice the depth.
    let deep = CameraView::new(&Camera::perspective(90.0, 1.0, 0.5, 200.0), eye, SIZE);
    let corner = deep.ray(SIZE);
    let on_plane = corner.meets_plane(Vec3::ZERO, Vec3::Z);
    let expected = Vec3::new(1.0 + 10.0 * 16.0 / 9.0, 2.0 - 10.0, 0.0);
    assert!(on_plane.is_some_and(|point| point.abs_diff_eq(expected, 1e-4)));
}

// REQ-RND-042, criterion 2
#[test]
fn req_rnd_042_every_point_of_a_ray_is_shown_where_the_ray_was_asked_for() {
    for (name, camera) in cameras() {
        let view = CameraView::new(&camera, turned(), SIZE);
        for (point, distance) in points().into_iter().flat_map(|p| [(p, 0.01), (p, 60.0)]) {
            let world = view.ray(point).point_at(distance);
            let shown = view.point_of(world);
            assert!(
                shown.is_some_and(|shown| shown.abs_diff_eq(point, 0.05)),
                "{name}, {point}, {distance}: {shown:?}"
            );
        }
    }
}

// REQ-RND-042, criterion 2
#[test]
fn req_rnd_042_a_point_is_where_the_matrices_of_the_picture_put_it() {
    for (name, camera) in cameras() {
        let view = CameraView::new(&camera, turned(), SIZE);
        let matrix = camera.projection_matrix(SIZE.x / SIZE.y) * turned().inverse();
        for at in [Vec3::new(0.0, 0.0, -3.0), Vec3::new(4.0, -2.5, -50.0)] {
            let world = turned().transform_point3(at);
            let drawn = matrix.project_point3(world);
            let drawn = Vec2::new(drawn.x + 1.0, 1.0 - drawn.y) * SIZE / 2.0;
            let shown = view.point_of(world);
            assert!(
                shown.is_some_and(|shown| shown.abs_diff_eq(drawn, 0.05)),
                "{name}, {at}: {shown:?} and {drawn}"
            );
        }
    }
}

// REQ-RND-042, criterion 3
#[test]
fn req_rnd_042_what_is_before_the_near_plane_has_no_place_in_the_picture() {
    for (name, camera) in cameras() {
        let view = CameraView::new(&camera, turned(), SIZE);
        let at_depth = |depth: f32| {
            let at = Vec3::new(0.1, 0.1, -depth);
            view.point_of(turned().transform_point3(at))
        };
        for depth in [-100.0, -1.0, 0.0, 0.4] {
            assert_eq!(at_depth(depth), None, "{name}, {depth}");
        }
        for depth in [0.6, 100.0, 1000.0] {
            assert!(at_depth(depth).is_some(), "{name}, {depth}");
        }
    }
}

// REQ-RND-042, criterion 3: a camera in the plane of a flat game, which draws behind itself.
#[test]
fn req_rnd_042_a_negative_near_plane_shows_what_is_behind_the_position() {
    let camera = Camera::orthographic(10.0, -5.0, 5.0);
    let view = CameraView::new(&camera, Mat4::IDENTITY, Vec2::splat(100.0));
    let middle = Vec2::splat(50.0);
    assert_eq!(view.point_of(Vec3::new(0.0, 0.0, 4.0)), Some(middle));
    assert_eq!(view.point_of(Vec3::new(0.0, 0.0, 6.0)), None);
    let met = view.ray(middle).meets_plane(Vec3::ZERO, Vec3::Z);
    assert_eq!(met, Some(Vec3::ZERO));
}

// REQ-RND-042, criterion 4
#[test]
fn req_rnd_042_a_ray_meets_only_the_planes_in_front_of_it() {
    let ray = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 0.0, -4.0));
    assert_eq!(ray.direction, Vec3::NEG_Z);
    let met = Some(Vec3::new(1.0, 2.0, -1.0));
    assert_eq!(ray.meets_plane(Vec3::NEG_Z, Vec3::Z), met);
    assert_eq!(ray.meets_plane(Vec3::NEG_Z, Vec3::NEG_Z * 7.0), met);
    assert_eq!(ray.meets_plane(Vec3::Z * 4.0, Vec3::Z), None);
    assert_eq!(ray.meets_plane(Vec3::ZERO, Vec3::Y), None);
    assert_eq!(ray.meets_plane(ray.origin, Vec3::Y), None);
}

// REQ-RND-042, criterion 5
#[test]
fn req_rnd_042_the_scale_of_the_camera_does_not_count() {
    for (name, camera) in cameras() {
        let scaled = turned() * Mat4::from_scale(Vec3::splat(3.0));
        let (plain, scaled) = (
            CameraView::new(&camera, turned(), SIZE).ray(Vec2::ZERO),
            CameraView::new(&camera, scaled, SIZE).ray(Vec2::ZERO),
        );
        assert!(plain.origin.abs_diff_eq(scaled.origin, 1e-4), "{name}");
        assert!(
            plain.direction.abs_diff_eq(scaled.direction, 1e-5),
            "{name}"
        );
    }
}

// REQ-RND-042, criterion 5
#[test]
fn req_rnd_042_a_picture_without_a_size_gives_finite_numbers() {
    for (name, camera) in cameras() {
        for size in [Vec2::ZERO, Vec2::new(0.0, 900.0), Vec2::new(-4.0, 3.0)] {
            let view = CameraView::new(&camera, turned(), size);
            let ray = view.ray(Vec2::ZERO);
            assert!(ray.origin.is_finite(), "{name}, {size}");
            assert!(ray.direction.is_finite(), "{name}, {size}");
        }
    }
}

// REQ-RND-057, criterion 6
#[test]
fn req_rnd_057_a_picture_shown_by_a_factor_maps_points_of_the_window() {
    let picture = Vec2::new(320.0, 180.0);
    for (name, camera) in cameras() {
        let alone = CameraView::new(&camera, turned(), picture);
        for (corner, factor) in [(Vec2::new(43.0, 24.0), 4.0), (Vec2::new(61.0, 0.0), 0.55)] {
            let shown = alone.shown_at(corner, factor);
            assert_eq!(shown.corner(), corner, "{name}");
            assert_eq!(shown.size(), picture * factor, "{name}");
            for point in [Vec2::ZERO, picture / 2.0, picture, Vec2::new(-20.0, 200.0)] {
                let on_window = corner + point * factor;
                let (expected, found) = (alone.ray(point), shown.ray(on_window));
                assert!(found.origin.abs_diff_eq(expected.origin, 1e-3), "{name}");
                assert!(found.direction.abs_diff_eq(expected.direction, 1e-5));
                let world = expected.point_at(5.0);
                let back = shown.point_of(world).expect("in front of the camera");
                assert!(back.abs_diff_eq(on_window, 1e-2), "{name}: {back}");
            }
        }
        for factor in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                alone.shown_at(Vec2::ZERO, factor),
                alone,
                "{name}, {factor}"
            );
        }
    }
}
