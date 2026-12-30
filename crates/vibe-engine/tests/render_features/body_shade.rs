//! REQ-RND-171: a body takes the even and the mirrored light of the sky from the road under
//! and behind it, also where no camera sees its underside (#1744).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, Material, Occlusion, Reflections, RenderConfig,
};

use crate::common::*;
use crate::surface_looks::{renderer, SIZE};

/// The body: a black box, 0.25 m over the road.
const LOW: Vec3 = Vec3::new(-0.95, 0.25, -2.2);
const HIGH: Vec3 = Vec3::new(0.95, 1.15, 2.2);

/// How far behind the body the light is measured, in metres, and what is left there of the
/// even and of the mirrored light: counted with 30,000 rays for each place, outside of the
/// engine.
const LEFT: [(f32, f32, f32); 6] = [
    (-0.3, 0.14, 0.01),
    (0.05, 0.54, 0.01),
    (0.3, 0.66, 0.02),
    (0.7, 0.81, 0.05),
    (1.1, 0.89, 0.23),
    (1.6, 0.95, 0.87),
];

/// How far the picture may be from what was counted. Named before the first picture.
const NEAR: f32 = 0.05;

fn polished(color: f32) -> Material {
    Material {
        base_color: Vec3::splat(color).extend(1.0),
        roughness: 0.3,
        metallic: 0.0,
        ..Default::default()
    }
}

/// The light of the road at each place, under an even sky, on a road of a colour. A black road
/// has only mirrored light.
fn light(color: f32, with_body: bool) -> Option<Vec<f32>> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.9, 5.6), Vec3::new(0.0, 0.3, 1.0));
    let ground = Vec3::new(300.0, 2.0, 300.0);
    scene.cube(Vec3::NEG_Y, ground, polished(color));
    if with_body {
        scene.cube((LOW + HIGH) / 2.0, HIGH - LOW, polished(0.0));
    }
    // Without a sun, the engine adds one of its own.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let mut config = RenderConfig {
        occlusion: Occlusion::None,
        reflections: Reflections::SkyOnly,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = renderer(&scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let picture = renderer.render_hdr(4).expect("a frame should render");
    let at = |behind: f32| {
        let (x, y) = scene.pixel(Vec3::new(0.0, 0.0, HIGH.z + behind), SIZE.0, SIZE.1);
        picture.get_pixel(x, y).0[1]
    };
    Some(LEFT.iter().map(|(behind, ..)| at(*behind)).collect())
}

#[test]
fn req_rnd_171_a_road_has_the_light_that_a_body_over_it_leaves() {
    let Some(mirrored) = light(0.0, true) else {
        return;
    };
    let whole = light(0.3, true).expect("a GPU");
    let free_mirrored = light(0.0, false).expect("a GPU");
    let free_whole = light(0.3, false).expect("a GPU");
    let mut wrong = Vec::new();
    for (i, (behind, even_left, mirrored_left)) in LEFT.into_iter().enumerate() {
        let free_even = free_whole[i] - free_mirrored[i];
        assert!(free_even > 0.01 && free_mirrored[i] > 0.01, "a free road");
        let even = (whole[i] - mirrored[i]) / free_even;
        let mirror = mirrored[i] / free_mirrored[i];
        println!(
            "{behind:5} m: even {even:.3} of {even_left}, mirrored {mirror:.3} of {mirrored_left}"
        );
        if (even - even_left).abs() > NEAR || (mirror - mirrored_left).abs() > NEAR {
            wrong.push(behind);
        }
    }
    assert!(wrong.is_empty(), "wrong at {wrong:?} m behind the body");
}
