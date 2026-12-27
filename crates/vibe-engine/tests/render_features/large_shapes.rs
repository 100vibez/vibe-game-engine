//! REQ-RND-120: a built-in shape that is scaled to a large size is drawn in triangles that
//! are short enough for a graphics card to place a pixel on them exactly (ADR-0198).
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Mesh, RenderConfig};

/// A renderer with one cube of `size` metres along X and Z under the camera.
fn slab(size: f32) -> Option<(HeadlessRenderer, Entity)> {
    let scene = TestScene::new(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
    let mut renderer = scene.renderer(&scene.with_light(&RenderConfig::default()))?;
    let place = Transform::from_xyz(0.0, -0.05, 0.0).with_scale(Vec3::new(size, 0.1, size));
    let slab = renderer
        .world_mut()
        .spawn((place, Mesh::cube(), matte(0.3, 0.3, 0.3)));
    Some((renderer, slab))
}

/// The triangles of one frame.
fn triangles(renderer: &mut HeadlessRenderer) -> u64 {
    renderer.run(2).expect("frames");
    renderer.frame_counts().triangles
}

#[test]
fn req_rnd_120_a_large_cube_is_drawn_in_short_triangles() {
    let (mut small, _) = require_gpu!(slab(90.0));
    let (mut large, _) = require_gpu!(slab(2000.0));
    let (few, many) = (triangles(&mut small), triangles(&mut large));
    // Each pass that draws the cube draws its 12 triangles, or 12 × 23 × 23 of the cube of
    // 2000 m, whose diagonal of 2828 m is divided into 23 edges of at most 128 m.
    let passes = (many - few) / (12 * (23 * 23 - 1));
    assert!(passes >= 1, "{few} and {many} triangles");
    assert_eq!(
        many - few,
        passes * 12 * (23 * 23 - 1),
        "{few} and {many} triangles"
    );
}

#[test]
fn req_rnd_120_a_cube_is_divided_again_when_its_scale_changes() {
    let (mut renderer, slab) = require_gpu!(slab(90.0));
    let few = triangles(&mut renderer);
    let scale = |renderer: &mut HeadlessRenderer, size: f32| {
        let world = renderer.world_mut();
        let mut place = world.get_mut::<Transform>(slab).expect("it has a place");
        place.scale = Vec3::new(size, 0.1, size);
    };
    scale(&mut renderer, 2000.0);
    let many = triangles(&mut renderer);
    assert!(
        many >= few + 12 * (23 * 23 - 1),
        "{few}, then {many} triangles"
    );
    scale(&mut renderer, 90.0);
    assert_eq!(triangles(&mut renderer), few);
}

#[test]
fn req_rnd_120_the_picture_of_a_divided_cube_is_that_of_the_cube() {
    // The same slab seen from the same place, as one cube of 180 m in 2 × 2 parts and as
    // four cubes of 90 m that are not divided: the same surface, so the same picture.
    let scene = TestScene::new(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
    let config = scene.with_light(&RenderConfig::default());
    let mut one = require_gpu!(scene.renderer(&config));
    let place = Transform::from_xyz(0.0, -0.05, 0.0);
    one.world_mut().spawn((
        place.with_scale(Vec3::new(180.0, 0.1, 180.0)),
        Mesh::cube(),
        matte(0.3, 0.3, 0.3),
    ));
    let mut four = require_gpu!(scene.renderer(&config));
    for (x, z) in [(-45.0, -45.0), (45.0, -45.0), (-45.0, 45.0), (45.0, 45.0)] {
        four.world_mut().spawn((
            Transform::from_xyz(x, -0.05, z).with_scale(Vec3::new(90.0, 0.1, 90.0)),
            Mesh::cube(),
            matte(0.3, 0.3, 0.3),
        ));
    }
    let (a, b) = (one.render(2).expect("one"), four.render(2).expect("four"));
    let differing = a
        .pixels()
        .zip(b.pixels())
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 1));
    assert_eq!(differing.count(), 0);
    let lit = a.pixels().filter(|p| p[1] > 40).count();
    assert!(lit > 1000, "the slab is in the picture: {lit}");
}
