//! REQ-RND-144, criterion 9, and REQ-RND-148, criterion 9: the time of a look on every pixel.

use std::time::Duration;

use super::*;
use crate::common::require_gpu;
use vibe_engine::renderer::{LookHighlight, PointLight};

/// Frames before the times count, and frames that count.
const BEFORE: u32 = 30;
const COUNTED: u32 = 200;

/// A wall that fills the picture, under the sun and so many lamps that each reach all of it.
/// The scene has a look if `looks`, with a highlight with an edge if `edged`, and the wall
/// names it if `named`.
fn wall(looks: bool, named: bool, lamps: u32, edged: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    scene.sun(sun_light());
    let grey = matte(0.5, 0.5, 0.5);
    let material = if named { banded(grey) } else { grey };
    scene.cube(Vec3::ZERO, Vec3::new(20.0, 12.0, 0.2), material);
    for lamp in 0..lamps {
        let place = Vec3::new(lamp as f32 - 3.5, 0.0, 1.5);
        let light = PointLight::new(Vec3::ONE, 8.0).with_intensity(5.0);
        let entity = scene.doc.spawn("Lamp").position_vec(place);
        entity.component("PointLight", &light).build();
    }
    if looks {
        let look = SurfaceLook {
            highlight: edged.then(LookHighlight::default),
            ..look(&[(0.0, 0.02), (0.5, 0.02)])
        };
        add_looks(&mut scene, vec![look]);
    }
    scene
}

/// The median times of the G-buffer and of the light of the surfaces at 2560 × 1440.
fn times(scene: &TestScene) -> Option<[Duration; 2]> {
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    renderer.resize(2560, 1440);
    renderer.set_measuring(true);
    renderer.run(BEFORE).expect("frames should render");
    let mut times = [Vec::new(), Vec::new()];
    for _ in 0..COUNTED {
        renderer.run(1).expect("a frame should render");
        let passes = &renderer.frame_times().expect("times").passes;
        for (name, times) in ["gbuffer", "opaque"].into_iter().zip(&mut times) {
            let pass = passes.iter().find(|pass| pass.name == name);
            times.extend(pass.and_then(|pass| pass.gpu));
        }
    }
    Some(times.map(|mut times| {
        times.sort();
        *times.get(times.len() / 2).expect("the GPU gives times")
    }))
}

/// What a look adds under the sun alone is held to the limits, without and with a highlight
/// with an edge. The times with eight lamps that each reach every pixel, and of a wall
/// without a look in a scene with looks, are printed.
#[test]
#[ignore = "a measurement on a quiet GPU at 1440p"]
fn time_of_a_look_on_every_pixel() {
    for lamps in [0, 8] {
        let without = require_gpu!(times(&wall(false, false, lamps, false)));
        let beside = times(&wall(true, false, lamps, false)).expect("there is a GPU");
        let with = times(&wall(true, true, lamps, false)).expect("there is a GPU");
        let edged = times(&wall(true, true, lamps, true)).expect("there is a GPU");
        println!("{lamps} lamps, G-buffer and light of the surfaces:");
        println!("  no look in the scene {without:?}");
        println!("  a look in the scene, none on the wall {beside:?}");
        println!("  the look on the wall {with:?}");
        println!("  the look with a highlight with an edge on the wall {edged:?}");
        if lamps == 0 {
            let more = |pass: usize| with[pass].saturating_sub(without[pass]);
            let (gbuffer, light) = (more(0), more(1));
            assert!(
                gbuffer <= Duration::from_micros(100),
                "G-buffer: {gbuffer:?} more"
            );
            assert!(light <= Duration::from_micros(150), "light: {light:?} more");
            let light = edged[1].saturating_sub(without[1]);
            assert!(
                light <= Duration::from_micros(150),
                "light with the highlight: {light:?} more"
            );
        }
    }
}
