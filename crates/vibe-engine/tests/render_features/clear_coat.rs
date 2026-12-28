//! REQ-RND-152, ADR-0223: a clear coat over a material. What the tests share.

mod cost;
mod files;
mod highlight;
mod levels;
mod surroundings;

use image::Rgba32FImage;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{AmbientLight, DirectionalLight, Material, PointLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::surface_looks::{renderer, Rays, SIZE};

/// The camera looks from here at a plate that faces it.
const EYE: Vec3 = Vec3::new(0.0, 0.0, 3.0);
/// The roughness of a coat, like that of the paint of a car.
const SMOOTH: f32 = 0.05;
/// How far the lamp of the tests is from [`MIDDLE`].
const AWAY: f32 = 4.0;
/// How strongly the light of the tests lights a surface that faces it.
const LIGHT: f32 = 2.0;
/// Where the plate mirrors the light to the camera.
const MIDDLE: Vec3 = Vec3::new(0.6, 0.3, 0.0);

/// A rough metal with a colour under a coat.
fn coated(coat: f32) -> Material {
    Material {
        base_color: Vec4::new(0.9, 0.3, 0.1, 1.0),
        metallic: 1.0,
        roughness: 0.5,
        clearcoat: coat,
        clearcoat_roughness: SMOOTH,
        ..Default::default()
    }
}

/// The direction to a light that the plate mirrors to the camera at [`MIDDLE`].
fn to_light() -> Vec3 {
    let away = (MIDDLE - EYE).normalize();
    Vec3::new(away.x, away.y, -away.z)
}

/// A plate of a material in front of the camera, without a light.
fn plate(material: Material) -> TestScene {
    let mut scene = TestScene::new(EYE, Vec3::ZERO);
    scene.cube(
        Vec3::new(0.0, 0.0, -0.5),
        Vec3::new(8.0, 6.0, 1.0),
        material,
    );
    scene
}

/// The same under the sun.
fn under_sun(material: Material) -> TestScene {
    let mut scene = plate(material);
    scene.sun(DirectionalLight::new(-to_light(), Vec3::ONE).with_intensity(LIGHT));
    scene
}

/// The same under a small lamp far away, which gives the same light at [`MIDDLE`].
fn under_lamp(material: Material) -> TestScene {
    let mut scene = plate(material);
    // Without a sun, the engine adds one of its own.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let lamp = PointLight::new(Vec3::ONE, 100.0).with_intensity(LIGHT * AWAY * AWAY);
    scene
        .doc
        .spawn("Lamp")
        .position_vec(MIDDLE + to_light() * AWAY)
        .component("PointLight", &lamp)
        .build();
    scene
}

/// The light of a scene before the tone curve, with an even sky of a brightness and no other
/// light from the surroundings. `None` without a GPU.
fn light(scene: &TestScene, config: &RenderConfig, sky: f32) -> Option<Rgba32FImage> {
    let mut config = config.clone();
    config.debug.uniform_sky = Some(sky);
    let mut renderer = renderer(scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer.render_hdr(2).expect("a frame should render"))
}

/// The light of a pixel.
fn at(light: &Rgba32FImage, (x, y): (u32, u32)) -> Vec3 {
    Vec3::from_slice(&light.get_pixel(x, y).0)
}

/// The pixels up to `reach` away from the one that shows a place, across and down.
fn around(scene: &TestScene, place: Vec3, reach: u32) -> Vec<(u32, u32)> {
    let (x, y) = scene.pixel(place, SIZE.0, SIZE.1);
    let rows = (y - reach)..=(y + reach);
    rows.flat_map(|y| ((x - reach)..=(x + reach)).map(move |x| (x, y)))
        .collect()
}
