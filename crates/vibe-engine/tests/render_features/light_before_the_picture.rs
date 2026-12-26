//! The light that bounces is measured before a picture is shown (REQ-RND-105).

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{IndirectLight, PointLight, RenderConfig, SceneBouncedLight};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

const EYE: Vec3 = Vec3::new(0.0, 2.0, 6.0);

fn lit_floor() -> Option<HeadlessRenderer> {
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    let light = PointLight::new(Vec3::ONE, 10.0).with_intensity(40.0);
    let lamp = scene.doc.spawn("Lamp").position(0.0, 2.0, 0.0);
    let _ = lamp.component("PointLight", &light).build();
    scene.renderer(&RenderConfig {
        indirect_light: IndirectLight::Probes,
        ..RenderConfig::default()
    })
}

#[test]
fn req_rnd_105_every_probe_is_measured_often_enough_before_the_picture() {
    let mut renderer = require_gpu!(lit_floor());
    assert_eq!(renderer.probe_rounds(), None, "no frame was drawn");
    let frames = renderer.measure_light().expect("the light is measured");
    assert!(frames > 0);
    let rounds = renderer.probe_rounds().expect("there are probes");
    assert!(rounds >= SceneBouncedLight::default().rounds_before_picture);
    // It is measured, so one frame is enough to find that out.
    assert_eq!(renderer.measure_light(), Ok(1));
    renderer.hand_over_scene();
    assert!(renderer.measure_light().expect("measured again") > 1);
}

#[test]
fn req_rnd_105_without_probes_nothing_is_waited_for() {
    let scene = TestScene::with_floor(EYE, Vec3::ZERO);
    let config = RenderConfig {
        indirect_light: IndirectLight::SkyOnly,
        ..RenderConfig::default()
    };
    let mut renderer = require_gpu!(scene.renderer(&config));
    // One frame tells whether there are any.
    assert_eq!(renderer.measure_light(), Ok(1));
}
