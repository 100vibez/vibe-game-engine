//! The edge of the shadow of the sun is as wide as its half degree makes it, by the distance of
//! what casts it (REQ-RND-173).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::{
    DebugSettings, DirectionalLight, QualityTier, RenderConfig, SunShadows,
};

use crate::common::*;

/// The radius of the sun over its distance.
const SUN_RADIUS: f32 = 0.00465;

fn config(cascades: CsmConfig) -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::Cascades(cascades),
        debug: DebugSettings {
            uniform_sky: Some(0.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A floor at 0 under a sun straight above of a part of its light. A slab `height` metres over
/// it covers the half where X is below 0, and none does without a height.
fn scene(height: Option<f32>, part: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.6, 0.8, 0.0), Vec3::ZERO);
    let sun = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(2.0 * part);
    scene.sun(sun.with_shadows(height.is_some()));
    let floor = Vec3::new(40.0, 0.1, 40.0);
    scene.cube(Vec3::Y * -0.05, floor, matte(0.5, 0.5, 0.5));
    if let Some(height) = height {
        let slab = Vec3::new(10.0, 0.1, 20.0);
        let middle = Vec3::new(-5.0, height + 0.05, 0.0);
        scene.cube(middle, slab, matte(0.5, 0.5, 0.5));
    }
    scene
}

/// The part of a disc that a straight edge leaves open, `x` radii beside its middle.
fn open_part(x: f32) -> f32 {
    let x = x.clamp(-1.0, 1.0);
    0.5 + (x * (1.0 - x * x).sqrt() + x.asin()) / std::f32::consts::PI
}

// REQ-RND-173, criterion 1
#[test]
fn req_rnd_173_an_edge_is_as_wide_as_the_sun_makes_it() {
    let config = config(QualityTier::High.csm_config());
    let floor = |part: f32| scene(None, part).shoot("sun_edge_open", &config, 3);
    require_gpu!(floor(1.0));
    let mut wrong = Vec::new();
    for height in [10.0, 40.0] {
        let name = format!("sun_edge_{height}");
        let shot = scene(Some(height), 1.0)
            .shoot(&name, &config, 3)
            .expect("there is a GPU");
        for x in [-0.5_f32, 0.0, 0.5] {
            let place = Vec3::X * (x * height * SUN_RADIUS);
            // The floor without the slab, under a sun of that part of the light.
            let [least, most] = [-0.08, 0.08].map(|by| {
                let part = floor(open_part(x) + by).expect("there is a GPU");
                part.luma(place)
            });
            let luma = shot.luma(place);
            println!("{height} m, {x} radii: {luma:.3}, right is {least:.3} to {most:.3}");
            if !(least..=most).contains(&luma) {
                wrong.push(format!("{height} m, {x} radii"));
            }
        }
    }
    assert!(wrong.is_empty(), "not as the sun makes it: {wrong:?}");
}

// REQ-RND-173, criterion 2
#[test]
fn req_rnd_173_an_edge_is_sharp_where_the_thing_touches() {
    let config = config(QualityTier::High.csm_config());
    let shot = require_gpu!(scene(Some(0.0), 1.0).shoot("sun_edge_touch", &config, 3));
    let open = scene(None, 1.0).shoot("sun_edge_open", &config, 3);
    let place = Vec3::X * 0.03;
    let open = open.expect("there is a GPU").luma(place);
    let luma = shot.luma(place);
    assert!(
        luma > 0.98 * open,
        "{luma} beside the slab, {open} without it"
    );
}

// REQ-RND-173, criterion 3
#[test]
fn req_rnd_173_low_has_the_edge_that_it_had() {
    let low = QualityTier::Low.csm_config();
    assert_eq!((low.edge_taps, low.pcf_kernel_size), (0, 3));
}
