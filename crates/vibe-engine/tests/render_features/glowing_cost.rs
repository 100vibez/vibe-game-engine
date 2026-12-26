//! The time of looking at glowing surfaces (REQ-RND-102, criterion 8).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{IndirectLight, Material, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// Frames before the times count, and frames that count. The probes measure in all of them.
const BEFORE: u32 = 30;
const COUNTED: u32 = 200;

/// A closed room with `count` small glowing balls under its ceiling.
fn room(count: u32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-2.7, 3.3, 2.7), Vec3::new(1.0, 0.4, 0.0));
    for side in [Vec3::X, Vec3::Y, Vec3::Z] {
        for way in [-3.25, 3.25] {
            let size = Vec3::splat(7.0) - side * 6.5;
            let place = Vec3::Y * 3.0 + side * way;
            scene.cube(place, size, matte(0.5, 0.5, 0.5));
        }
    }
    let across = (count as f32).sqrt().ceil().max(1.0);
    for i in 0..count {
        let (x, z) = (i as f32 % across, (i as f32 / across).floor());
        let place = Vec3::new(x + 0.5, 0.0, z + 0.5) / across * 5.0 - Vec3::new(2.5, -5.0, 2.5);
        let glass = Material {
            emissive: Vec3::ONE,
            emissive_intensity: 2_000.0 / count as f32,
            ..matte(0.0, 0.0, 0.0)
        };
        let ball = scene.doc.spawn_sphere().position_vec(place);
        let _ = ball.uniform_scale(0.04).material(glass).build();
    }
    scene
}

#[test]
#[ignore = "a measurement on a quiet GPU at 1440p"]
fn time_of_measuring_with_glowing_bodies() {
    for count in [0, 1, 100, 1_000] {
        let config = RenderConfig {
            indirect_light: IndirectLight::Probes,
            ..Default::default()
        };
        let mut renderer = require_gpu!(room(count).renderer(&config));
        renderer.resize(2560, 1440);
        renderer.set_measuring(true);
        renderer.run(BEFORE).expect("frames should render");
        let mut times = Vec::new();
        for _ in 0..COUNTED {
            renderer.run(1).expect("a frame should render");
            let passes = &renderer.frame_times().expect("times").passes;
            let pass = passes.iter().find(|pass| pass.name == "indirect_light");
            times.extend(pass.and_then(|pass| pass.gpu));
        }
        times.sort();
        let median = times.get(times.len() / 2);
        println!(
            "{count} glowing bodies: {median:?}, measured in {:?} rounds",
            renderer.probe_rounds()
        );
    }
}
