//! The parts of the engine that comparing with a reference needs.

use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{AmbientLight, DirectionalLight, Material, RenderPipelineConfig};

use crate::common::*;

/// Draws a sphere that fills the middle of the picture, and returns the light
/// from its centre. `sky` is the brightness of a uniform sky.
fn light_from_sphere(material: Material, sky: f32, sun: f32) -> Option<Vec3> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(sun));
    scene.sphere(Vec3::ZERO, 2.0, material);
    let mut config = RenderPipelineConfig::default();
    config.debug.uniform_sky = Some(sky);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let image = renderer.render_hdr(1).expect("frame should render");
    let pixel = image.get_pixel(WIDTH / 2, HEIGHT / 2).0;
    Some(Vec3::new(pixel[0], pixel[1], pixel[2]))
}

fn white(metallic: f32, roughness: f32) -> Material {
    Material {
        base_color: Vec4::ONE,
        metallic,
        roughness,
        ..Default::default()
    }
}

// REQ-RND-019, criterion 5
#[test]
fn parts_of_the_light_can_be_drawn_alone() {
    let dark = require_gpu!(light_from_sphere(white(0.0, 1.0), 0.0, 0.0));
    assert_eq!(dark, Vec3::ZERO, "there is light without a source");

    let light = |sky, sun| light_from_sphere(white(0.0, 1.0), sky, sun).expect("there is a GPU");
    let (sky, sun, both) = (light(1.0, 0.0), light(0.0, 1.0), light(1.0, 1.0));
    assert!(sky.x > 0.5 && sun.x > 0.2, "sky {sky}, sun {sun}");
    assert!(
        (sky + sun).abs_diff_eq(both, 0.002),
        "sky {sky} and sun {sun} do not add up to {both}"
    );
}

// REQ-RND-019, criterion 3
#[test]
fn light_is_read_before_tone_mapping() {
    // A smooth metal shows the sky as it is, and twice the light is twice the value.
    for sky in [0.25, 1.0, 20.0] {
        let light = require_gpu!(light_from_sphere(white(1.0, 0.05), sky, 0.0));
        assert!(
            (light / sky - Vec3::ONE).abs().max_element() < 0.02,
            "a mirror shows {light} in a sky of {sky}"
        );
    }
}
