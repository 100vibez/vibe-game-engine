//! The light of the probes of a scene, once they rest, depends on the scene and not on when
//! its content arrived (REQ-RND-071).

use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{IndirectLight, Mesh, RenderConfig};

use crate::common::*;

/// Frames after which the probes rest: a grid has at most 4096 probes, 1024 of them are
/// measured in a frame, and each is measured 100 times.
const REST: u32 = 420;
/// Frames after which the content that comes late arrives. By then every probe has been
/// measured and moved out of walls three times, in the scene without it.
const LATE: u32 = 11;
/// Part of the pixels that may differ by more than one step of 8 bits. Before issue #892,
/// 3 % of this picture did, by up to 10 steps.
const DIFFERENT: f32 = 0.005;

/// A room under the sky, with a ceiling 20 cm thick and a window, on a street that makes the
/// probes about 2 m apart, as in the demo's Room: the probes above the ceiling see the sky,
/// and some of their light leaks along the cornice (ADR-0107). The camera looks at the
/// cornice and the window.
fn room() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-2.5, 1.6, 1.0), Vec3::new(2.5, 2.7, -4.0));
    scene.sun(sun_light().with_intensity(0.0));
    let grey = matte(0.6, 0.6, 0.6);
    for (place, size) in [
        (Vec3::new(0.0, -0.6, 0.0), Vec3::new(40.0, 0.2, 40.0)),
        (Vec3::new(0.0, -0.1, 0.0), Vec3::new(11.0, 0.2, 11.0)),
        (Vec3::new(0.0, 3.1, 0.0), Vec3::new(11.0, 0.2, 11.0)),
        (Vec3::new(-5.4, 1.5, 0.0), Vec3::new(0.2, 3.2, 11.0)),
        (Vec3::new(5.4, 1.5, 0.0), Vec3::new(0.2, 3.2, 11.0)),
        (Vec3::new(0.0, 1.5, 5.4), Vec3::new(11.0, 3.2, 0.2)),
        // The front wall, around a window of 1 × 1.3 m.
        (Vec3::new(-3.0, 1.5, -5.4), Vec3::new(5.0, 3.2, 0.2)),
        (Vec3::new(3.0, 1.5, -5.4), Vec3::new(5.0, 3.2, 0.2)),
        (Vec3::new(0.0, 0.4, -5.4), Vec3::new(1.0, 1.0, 0.2)),
        (Vec3::new(0.0, 2.7, -5.4), Vec3::new(1.0, 1.0, 0.2)),
    ] {
        scene.cube(place, size, grey.clone());
    }
    scene
}

/// A crate, a bench and a beam under the ceiling: content that a game may load after the
/// walls, as the demo loads its models.
fn add_content(renderer: &mut HeadlessRenderer) {
    for (position, scale) in [
        (Vec3::new(2.0, 0.5, -3.0), Vec3::new(1.5, 1.0, 1.0)),
        (Vec3::new(-3.0, 0.4, 2.0), Vec3::new(1.0, 0.8, 2.0)),
        (Vec3::new(0.0, 2.8, 0.0), Vec3::new(10.8, 0.4, 0.4)),
    ] {
        let place = Transform {
            position,
            scale,
            ..Default::default()
        };
        renderer
            .world_mut()
            .spawn((place, Mesh::cube(), matte(0.5, 0.4, 0.3)));
    }
}

/// The picture once the probes rest, with the content there from the first frame or arriving
/// after `late` frames. `None` without a GPU.
fn rested(scene: &TestScene, late: u32) -> Option<image::RgbaImage> {
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.run(late).expect("frames should render");
    add_content(&mut renderer);
    renderer.run(REST).expect("frames should render");
    Some(
        scene
            .shoot_with(&mut renderer, &format!("probe_history_{late}"), 1)
            .image,
    )
}

/// Part of the pixels whose colour differs by more than one step.
fn differing(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    let pairs = a.pixels().zip(b.pixels());
    let steps = |(p, q): (&image::Rgba<u8>, &image::Rgba<u8>)| {
        (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0)
    };
    let count = pairs.filter(|pair| steps(*pair) > 1).count();
    count as f32 / (a.width() * a.height()) as f32
}

// REQ-RND-071
#[test]
fn req_rnd_071_the_probes_end_the_same_whenever_the_content_arrived() {
    let scene = room();
    let at_once = require_gpu!(rested(&scene, 0));
    let late = rested(&scene, LATE).expect("there is a GPU");
    let part = differing(&at_once, &late);
    assert!(
        part < DIFFERENT,
        "{:.2} % of the picture differs when the content arrives after {LATE} frames",
        part * 100.0
    );
}
