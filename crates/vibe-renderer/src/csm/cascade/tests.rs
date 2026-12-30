use super::*;

#[test]
fn cascades_reach_further_one_after_the_other() {
    for config in [CsmConfig::medium(), CsmConfig::high(), CsmConfig::ultra()] {
        let reaches = config.reaches();
        assert_eq!(reaches.len(), config.cascade_count as usize);
        assert!(reaches.windows(2).all(|pair| pair[0] < pair[1]));
        assert!((reaches[reaches.len() - 1] - config.shadow_distance).abs() < 0.01);
    }
    assert!(CsmConfig::disabled().reaches().is_empty());
}

// REQ-RND-006
#[test]
fn shadow_texels_stay_fixed_in_the_world() {
    // If a point keeps its place inside a texel, shadow edges do not crawl
    // while the camera moves.
    let point = Vec3::new(1.0, 0.0, -3.0);
    let light = Vec3::new(0.5, 1.0, 0.3).normalize();
    let config = CsmConfig::high();
    for reach in config.reaches() {
        let texels = |eye: Vec3| {
            let cascade = Cascade::new(eye, reach, light, config.cascade_resolution);
            let place = cascade.view_proj.project_point3(point).truncate();
            (place * 0.5 + 0.5) * config.cascade_resolution as f32
        };
        let reference = texels(Vec3::Y * 2.0);
        for step in 1..20 {
            let eye = Vec3::new(0.013 * step as f32, 2.0, 0.007 * step as f32);
            let shift = texels(eye) - reference;
            let error = (shift - shift.round()).abs().max_element();
            assert!(error < 0.05, "reach {reach}, step {step}: {error} texels");
        }
    }
}

/// The view and the projection of a camera at `eye` that looks along -Z.
fn camera(eye: Vec3, orthographic: bool) -> (Mat4, Mat4) {
    let view = look_to_mat4(eye, Vec3::NEG_Z, Vec3::Y);
    let projection = if orthographic {
        directx::orthographic(-8.0, 8.0, -4.5, 4.5, 0.1, 1000.0)
    } else {
        directx::perspective(1.0, 16.0 / 9.0, 0.1, 1000.0)
    };
    (view, projection)
}

// REQ-RND-006, criterion 5
#[test]
fn orthographic_cascades_are_centred_where_the_view_meets_the_scene() {
    // A floor, a box in front of it, and a box beside the view, which does not count.
    let shown = [
        (Vec3::ZERO, 40.0),
        (Vec3::new(1.0, 2.0, 3.0), 1.5),
        (Vec3::new(50.0, 0.0, 10.0), 1.0),
    ];
    for back in [10.0, 20.0, 200.0] {
        let (view, projection) = camera(Vec3::new(0.0, 0.0, back), true);
        let eye = Vec3::new(0.0, 0.0, back);
        let center = cascade_center(eye, (&view, &projection), (0.1, 1000.0), shown);
        assert!(
            center.distance(Vec3::new(0.0, 0.0, 3.0)) < 1e-3,
            "{back}: {center}"
        );
    }
}

// REQ-RND-006, criterion 5
#[test]
fn orthographic_cascades_without_a_shown_object_are_centred_at_the_near_plane() {
    let eye = Vec3::new(0.0, 0.0, 200.0);
    let (view, projection) = camera(eye, true);
    let planes = (0.1, 1000.0);
    let beside = [(Vec3::new(50.0, 0.0, 0.0), 1.0)];
    for shown in [&beside[..], &[]] {
        let center = cascade_center(eye, (&view, &projection), planes, shown.iter().copied());
        assert!(
            center.distance(Vec3::new(0.0, 0.0, 199.9)) < 1e-3,
            "{center}"
        );
    }
    // The middle of an object that reaches into the view from behind the near plane.
    let behind = [(Vec3::new(0.0, 0.0, 201.0), 2.0)];
    let center = cascade_center(eye, (&view, &projection), planes, behind);
    assert!(
        center.distance(Vec3::new(0.0, 0.0, 199.9)) < 1e-3,
        "{center}"
    );
}

#[test]
fn perspective_cascades_are_centred_on_the_camera() {
    let eye = Vec3::new(0.0, 0.0, 200.0);
    let (view, projection) = camera(eye, false);
    let shown = [(Vec3::ZERO, 1.0)];
    assert_eq!(
        cascade_center(eye, (&view, &projection), (0.1, 1000.0), shown),
        eye
    );
}

/// The floor of a new scene of the editor, 2000 m wide with its top at 0, and boxes on it
/// up to 4 m high.
fn floor_with_boxes() -> [Bounds; 3] {
    let slab = |center: Vec3, size: Vec3| Bounds {
        center,
        radius: size.length() / 2.0,
        half_size: size / 2.0,
    };
    [
        slab(Vec3::new(0.0, -0.05, 0.0), Vec3::new(2000.0, 0.1, 2000.0)),
        slab(Vec3::new(10.0, 2.0, -10.0), Vec3::new(3.0, 4.0, 3.0)),
        slab(Vec3::new(-8.0, 1.5, -6.0), Vec3::new(10.0, 3.0, 0.5)),
    ]
}

/// The distance from `eye` to the nearest box of `floor_with_boxes`.
fn nearest(eye: Vec3) -> f32 {
    floor_with_boxes()
        .map(|bounds| bounds.box_distance(eye))
        .into_iter()
        .fold(f32::INFINITY, f32::min)
}

fn scale_at(config: &CsmConfig, eye: Vec3, orthographic: bool) -> f32 {
    let (_, projection) = camera(eye, orthographic);
    reach_scale(config, (eye, &projection), 1000.0, floor_with_boxes())
}

// REQ-RND-072, criterion 1
#[test]
fn a_camera_near_the_scene_keeps_the_reaches_of_the_settings() {
    for config in [CsmConfig::low(), CsmConfig::medium(), CsmConfig::high()] {
        let first = config.reaches()[0].min(config.shadow_distance / 2.0);
        for height in [0.5, 1.7, first] {
            let eye = Vec3::new(3.0, height, 4.0);
            assert_eq!(scale_at(&config, eye, false), 1.0, "{height}");
        }
        // Inside the box of an object, and beside a wall.
        let beside = Vec3::new(-8.0, 2.0, -5.75 + 0.5 * first);
        for eye in [Vec3::new(10.0, 3.0, -10.0), beside] {
            assert_eq!(scale_at(&config, eye, false), 1.0, "{eye}");
        }
    }
}

// REQ-RND-072, criterion 2
#[test]
fn the_first_cascade_of_a_high_camera_reaches_the_nearest_object() {
    // The distances of the sun of the Courtyard and of a new scene.
    for shadow_distance in [40.0, 50.0] {
        let config = CsmConfig {
            shadow_distance,
            ..CsmConfig::high()
        };
        for height in [15.0, 30.0, 60.0] {
            let eye = Vec3::new(0.0, height, 0.0);
            let scale = scale_at(&config, eye, false);
            let reaches: Vec<f32> = config.reaches().iter().map(|r| r * scale).collect();
            let nearest = nearest(eye);
            assert!((reaches[0] - nearest).abs() < 1e-3, "{height}: {reaches:?}");
            // The ground straight below and 1.5 times as far away has shadows.
            assert!(reaches[3] > 1.5 * height, "{height}: {reaches:?}");
        }
    }
}

// REQ-RND-072, criterion 2
#[test]
fn a_single_cascade_of_a_high_camera_reaches_beyond_the_nearest_object() {
    let config = CsmConfig::low();
    let eye = Vec3::new(0.0, 104.0, 0.0);
    let reach = config.reaches()[0] * scale_at(&config, eye, false);
    assert!((reach - 2.0 * nearest(eye)).abs() < 1e-3, "{reach}");
}

// REQ-RND-072, criterion 3
#[test]
fn cascades_reach_no_further_than_the_far_plane() {
    let config = CsmConfig {
        shadow_distance: 50.0,
        ..CsmConfig::high()
    };
    let eye = Vec3::new(0.0, 5000.0, 0.0);
    assert_eq!(scale_at(&config, eye, false), 1000.0 / 50.0);
    // Settings that reach further already are kept.
    let far = CsmConfig {
        shadow_distance: 2000.0,
        ..config
    };
    assert_eq!(scale_at(&far, eye, false), 1.0);
}

// REQ-RND-072, criterion 4
#[test]
fn the_cascades_of_an_orthographic_camera_reach_the_corners_of_its_picture() {
    // The picture of `camera` is 16 × 9 units, 9.18 from its middle to a corner.
    let corner = Vec2::new(8.0, 4.5).length();
    let short = CsmConfig {
        shadow_distance: 4.0,
        ..CsmConfig::high()
    };
    let scale = scale_at(&short, Vec3::new(0.0, 0.0, 200.0), true);
    assert!((scale * 4.0 - corner).abs() < 1e-3, "{scale}");
    assert_eq!(scale_at(&CsmConfig::high(), Vec3::Z * 200.0, true), 1.0);
}

#[test]
fn objects_beside_the_map_throw_no_shadow_into_it() {
    let cascade = Cascade::new(Vec3::ZERO, 10.0, Vec3::Y, 1024);
    assert!(cascade.sees(Vec3::new(0.0, 50.0, 0.0), 1.0));
    assert!(cascade.sees(Vec3::new(10.5, 0.0, 0.0), 1.0));
    assert!(!cascade.sees(Vec3::new(11.5, 0.0, 0.0), 1.0));
}

#[test]
fn no_distance_means_no_cascades() {
    for shadow_distance in [0.0, -1.0, f32::NAN] {
        let config = CsmConfig {
            shadow_distance,
            ..Default::default()
        };
        assert!(config.reaches().is_empty(), "{shadow_distance}");
    }
}
