//! REQ-RND-174: a body near the camera that the rays of a floor only pass behind does not
//! change the reflection of the floor (#1753). On the screen such a ray runs up behind the
//! body and never comes out in front of anything, so the search cannot tell what it met. That
//! is not an answer, and the rays beside it on the same floor have one.

use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, QualityTier, Reflections, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::gpu_driver;

/// The size of the pictures, in pixels.
const SIZE: (u32, u32) = (960, 540);

/// The place on the floor whose mirror ray meets the wall at the height of the camera, right
/// behind the middle of the body.
const SEEN: Vec3 = Vec3::new(0.0, 0.0, 1.0);

/// A dark thing one metre before the camera: its middle and its size, in metres.
#[derive(Clone, Copy)]
struct Body(Vec3, Vec3);

/// A box of 165 by 165 pixels in the picture. The rays behind it come out above it.
const BOX: Body = Body(Vec3::new(0.0, 0.95, 3.0), Vec3::new(0.35, 0.35, 0.02));

/// A pillar, 47 pixels wide, that goes out of the picture at the top. The rays behind it
/// never come out.
const PILLAR: Body = Body(Vec3::new(0.0, 2.3, 3.0), Vec3::new(0.1, 3.0, 0.02));

/// A rough metal floor before a wall that glows with `glow`, with a body or without.
fn light(tier: QualityTier, glow: f32, body: Option<Body>) -> Option<Rgba32FImage> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    let metal = Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness: 0.35,
        ..Default::default()
    };
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(metal)
        .build();
    let wall = Vec3::new(20.0, 4.0, 0.1);
    scene.cube(Vec3::new(0.0, 2.0, -2.0), wall, glowing(Vec3::ONE, glow));
    if let Some(Body(middle, size)) = body {
        // Too rough to send a ray, and dark.
        let dark = Material {
            base_color: Vec3::splat(0.02).extend(1.0),
            roughness: 1.0,
            ..Default::default()
        };
        scene.cube(middle, size, dark);
    }
    let config = RenderConfig {
        reflections: Reflections::ScreenSpace(tier.ssr_settings()),
        ..Default::default()
    };
    let (doc, config) = (scene.doc.clone(), scene.with_light(&config));
    let renderer = gpu_driver::open(|| HeadlessRenderer::new(doc, config, SIZE.0, SIZE.1));
    Some(renderer?.render_hdr(8).expect("frames should render"))
}

/// The light of the floor along the row through [`SEEN`], from well left of the body to well
/// right of it.
fn row(light: &Rgba32FImage) -> Vec<f32> {
    let camera = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    let (middle, y) = camera.pixel(SEEN, SIZE.0, SIZE.1);
    let brightness = |x: u32| {
        let p = light.get_pixel(x, y).0;
        luma(Vec3::new(p[0], p[1], p[2]))
    };
    (middle - 160..=middle + 160).map(brightness).collect()
}

/// The most that the floor differs with the body from the floor without it, as a part of the
/// light that the wall gives it.
fn differs(tier: QualityTier, glow: f32, body: Body, name: &str) -> Option<f32> {
    let (with, without) = (light(tier, glow, Some(body))?, light(tier, glow, None)?);
    let (with, without) = (row(&with), row(&without));
    let of_the_wall = row(&light(tier, 4.0, None)?);
    let dark = row(&light(tier, 0.0, None)?);
    let gives = of_the_wall.iter().zip(&dark).map(|(lit, dark)| lit - dark);
    let gives = gives.fold(f32::INFINITY, f32::min);
    assert!(gives > 0.1, "the floor mirrors the wall: {gives}");
    let away = with
        .iter()
        .zip(&without)
        .map(|(a, b)| (a - b).abs() / gives);
    let parts: Vec<f32> = away.collect();
    println!(
        "{name}: {:.3?}",
        parts.iter().step_by(16).collect::<Vec<_>>()
    );
    Some(parts.into_iter().fold(0.0, f32::max))
}

/// The floor under the body keeps the image of the wall, at the medium and at the high level.
#[test]
fn req_rnd_174_a_near_body_keeps_no_reflection_from_the_floor_under_it() {
    for (tier, name) in [(QualityTier::Medium, "medium"), (QualityTier::High, "high")] {
        let most = require_gpu!(differs(tier, 4.0, BOX, name));
        assert!(most < 0.15, "{name}: {most:.3} of the wall's light is lost");
    }
}

/// The rays that stay hidden to the edge of the picture have no answer, and those beside them
/// on the floor have one.
#[test]
fn req_rnd_174_a_pillar_keeps_no_reflection_from_the_floor_under_it() {
    for (tier, name) in [(QualityTier::Medium, "medium"), (QualityTier::High, "high")] {
        let most = require_gpu!(differs(tier, 4.0, PILLAR, name));
        assert!(most < 0.15, "{name}: {most:.3} of the wall's light is lost");
    }
}

/// A ray that nobody can follow brings nothing of its own: before a wall without light the
/// floor stays dark under the body.
#[test]
fn req_rnd_174_a_near_body_adds_no_light_to_the_floor_under_it() {
    for (body, name) in [(BOX, "box, dark wall"), (PILLAR, "pillar, dark wall")] {
        let most = require_gpu!(differs(QualityTier::Medium, 0.0, body, name));
        assert!(most < 0.02, "{name}: {most:.3} of a wall's light is added");
    }
}
