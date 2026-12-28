//! What is drawn when no level is chosen by its size: the finest that has a mesh.

use super::*;

/// A picture, and what the first frame drew for the camera and for each shadow map.
fn drawn(renderer: &mut HeadlessRenderer) -> (RgbaImage, Vec<ViewCounts>) {
    let first = frame(renderer);
    let views = first.sun_maps.into_iter().chain([first.camera]);
    (picture(renderer), views.collect())
}

// REQ-RND-155, criterion 7
#[test]
fn req_rnd_155_off_draws_the_first_level_that_has_a_mesh() {
    let off = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(MeshLevels::Finest)
    };
    let by_size = RenderConfig {
        mesh_levels: at_once(1.0),
        ..off.clone()
    };
    let mut levels = model(
        &[level(8, GREEN), level(16, RED), level(8, GREEN)],
        &[0.9, 0.3],
    );
    levels.nodes[0].mesh = None;
    let mut plain = model(&[level(16, RED)], &[]);
    plain.nodes[0].name = None;
    let start = |model: &Model, config: &RenderConfig| {
        let mut renderer = scene(model.clone(), &[Vec3::ZERO], config)?;
        let (middle, size) = (Vec3::Y * -1.2, Vec3::new(6.0, 0.1, 6.0));
        add_box(&mut renderer, middle, size, Material::default());
        show_at(&mut renderer, 0.5);
        Some(renderer)
    };
    let Some(mut expected) = start(&plain, &off) else {
        return;
    };
    let expected = drawn(&mut expected);
    assert!(colours(&expected.0)[0] > 500, "{:?}", colours(&expected.0));

    let mut from_the_start = start(&levels, &off).expect("a GPU");
    let from_the_start = drawn(&mut from_the_start);
    assert!(from_the_start.0 == expected.0);
    assert_eq!(from_the_start.1, expected.1);

    // After each level, and after the empty one, which stays empty where the size chooses it.
    for (size, colour) in [(0.5, RED), (0.2, GREEN), (0.95, [0.0; 3])] {
        let mut switched = start(&levels, &by_size).expect("a GPU");
        show_at(&mut switched, size);
        let [red, green] = colours(&picture(&mut switched));
        assert_eq!([red > 0, green > 0], [colour == RED, colour == GREEN]);
        show_at(&mut switched, 0.5);
        switched.set_config(off.clone());
        frame(&mut switched);
        assert!(picture(&mut switched) == expected.0, "from {size}");
    }
}

/// Three balls that are seen through, one behind the other: a red one, a green one before it and
/// a red one before that. `near` names the last, and `material` is the one that it has.
fn seen_through(near: Option<&str>, material: usize) -> Model {
    let mut model = model(&[level(8, RED), level(8, GREEN), level(8, RED)], &[0.001]);
    for material in &mut model.materials {
        material.alpha_mode = AlphaMode::Blend;
        material.base_color[3] = 0.5;
    }
    for (node, far) in model.nodes.iter_mut().zip([6.0, 3.0, 2.0]) {
        // Each as large on the picture as the others.
        let place = Mat4::from_translation(Vec3::NEG_Z * far);
        let place = place * Mat4::from_scale(Vec3::splat(far * 0.2));
        node.transform = place.to_cols_array_2d();
        node.name = None;
    }
    model.nodes[2].name = near.map(str::to_owned);
    model.meshes[2].parts[0].material_index = Some(material);
    model
}

// REQ-RND-155, criterion 7
#[test]
fn req_rnd_155_what_is_seen_through_is_sorted_with_the_parts_of_its_levels() {
    let mut in_levels = seen_through(Some("near_LOD0"), 0);
    in_levels.nodes.push(ModelNode {
        name: Some("near_LOD1".to_owned()),
        mesh: None,
        ..in_levels.nodes[2].clone()
    });
    // The two red ones share a material. Without levels they are sorted as one thing, whose
    // middle is behind the green one. In different levels each has a place of its own, as if it
    // had a material of its own.
    let as_one = seen_through(None, 0);
    let apart = seen_through(None, 2);
    let mut pictures = Vec::new();
    for (model, parts) in [(in_levels, 3), (apart, 3), (as_one, 2)] {
        let off = config(MeshLevels::Finest);
        let Some(mut renderer) = scene(model, &[Vec3::ZERO], &off) else {
            return;
        };
        assert_eq!(frame(&mut renderer).camera.draw_calls, parts);
        pictures.push(picture(&mut renderer));
    }
    assert!(pictures[0] == pictures[1]);
    let green_is_before = |picture: &RgbaImage| {
        let middle = picture.get_pixel(SIZE / 2, SIZE / 2).0;
        middle[1] > middle[0]
    };
    assert!(!green_is_before(&pictures[0]) && green_is_before(&pictures[2]));
}
