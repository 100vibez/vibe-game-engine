//! A camera that moves past lamps leaves the light of the probes alone (#1356).

use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{IndirectLight, LampShadows, QualityTier, RenderConfig, SpotLight};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// More frames than the probes of this scene need to rest.
const AT_MOST: u32 = 1200;
const EYE: Vec3 = Vec3::new(0.0, 2.0, 6.0);

/// The shadow maps are given in the order of the distance to the camera. When the camera
/// passes the middle between two lamps, each gets the number of the other, and no light
/// changes.
#[test]
fn a_camera_that_passes_between_two_lamps_leaves_the_probes_at_rest() {
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    for side in [-3.0, 3.0] {
        let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.6)
            .with_intensity(40.0)
            .with_shadows(true);
        let lamp = scene.doc.spawn("Lamp").position(side, 3.0, 0.0);
        lamp.component("SpotLight", &light).build();
    }
    let config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..RenderConfig::default()
    };
    let mut renderer = require_gpu!(scene.renderer(&config));
    let left = EYE - Vec3::X * 0.2;
    renderer.move_camera(left, Quat::IDENTITY);
    renderer.run(2).expect("frames should render");
    let mut frames = 2;
    while renderer.probes_rest() == Some(false) {
        assert!(frames < AT_MOST, "the probes do not rest");
        renderer.run(1).expect("a frame should render");
        frames += 1;
    }
    for step in 1..=8 {
        let place = left + Vec3::X * 0.05 * step as f32;
        renderer.move_camera(place, Quat::IDENTITY);
        renderer.run(1).expect("a frame should render");
        assert_eq!(renderer.probes_rest(), Some(true), "at {place}");
    }
}
