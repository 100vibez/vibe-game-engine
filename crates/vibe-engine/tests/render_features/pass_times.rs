//! The renderer measures the time of every pass (REQ-RND-014).
//!
//! The tests look at which times there are and which frame they belong to, and at their size
//! only to tell a time from zero. Criterion 3 (no GPU timers) is tested in `vibe_renderer::timing`, where the device
//! can be made without them.

use vibe_engine::math::Vec3;
use vibe_engine::render::{HeadlessRenderer, PREPARE_FRAME, READ_WORLD};
use vibe_engine::renderer::timing::FrameTimes;
use vibe_engine::renderer::{Bloom, BloomSettings, Occlusion, QualityTier, RenderConfig};

use crate::common::*;

fn scene() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
    scene.sun(sun_light());
    scene.cube(Vec3::new(0.0, 0.5, 0.0), Vec3::ONE, matte(0.8, 0.3, 0.2));
    scene
}

fn config(ssao: bool) -> RenderConfig {
    let mut config = RenderConfig {
        bloom: Bloom::Glow(BloomSettings::default()),
        ..Default::default()
    };
    cast_shadows(&mut config);
    if ssao {
        config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    }
    config
}

/// Draws frames that each wait for the GPU, until a report has arrived.
fn report(renderer: &mut HeadlessRenderer) -> FrameTimes {
    for _ in 0..4 {
        renderer.run(1).expect("frame should render");
        if let Some(times) = renderer.frame_times() {
            return times.clone();
        }
    }
    panic!("no report after four frames");
}

fn names(times: &FrameTimes) -> Vec<&str> {
    times.passes.iter().map(|pass| pass.name.as_str()).collect()
}

fn position(times: &FrameTimes, name: &str) -> usize {
    let names = names(times);
    let found = names.iter().position(|pass| *pass == name);
    found.unwrap_or_else(|| panic!("no pass {name} in {names:?}"))
}

// REQ-RND-014, criteria 1, 2 and 4
#[test]
fn every_pass_that_ran_is_listed_once_in_order() {
    let scene = scene();
    let Some(mut renderer) = scene.renderer(&config(true)) else {
        return;
    };
    renderer.set_measuring(true);
    let times = report(&mut renderer);

    assert!(
        times.frame < renderer.frame_index(),
        "a report names a frame that is done"
    );
    let steps: Vec<_> = times.steps.iter().map(|step| step.name).collect();
    assert_eq!(steps, [READ_WORLD, PREPARE_FRAME]);

    let names = names(&times);
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        names.len(),
        "a pass is listed once: {names:?}"
    );
    assert!(position(&times, "shadows") < position(&times, "ssao"));
    assert!(position(&times, "ssao") < position(&times, "tonemap"));

    // Without GPU timers all are missing. With them, only a pass that gives the GPU no work in this
    // still scene may have none: its shadow maps are kept, and nothing in it is transparent.
    let without: Vec<_> = (times.passes.iter())
        .filter(|pass| pass.gpu.is_none())
        .map(|pass| pass.name.as_str())
        .collect();
    if without.len() < names.len() {
        let idle = ["shadows", "local_shadows", "transparent"];
        assert!(
            without.iter().all(|name| idle.contains(name)),
            "passes without a GPU time: {without:?}"
        );
        for name in ["ssao", "opaque", "tonemap"] {
            let gpu = times.passes[position(&times, name)].gpu;
            assert!(gpu.is_some_and(|gpu| !gpu.is_zero()), "{name}: {gpu:?}");
        }
    }
}

// REQ-RND-014, criterion 1: a pass that is switched off is not listed
#[test]
fn a_pass_that_is_off_is_not_listed() {
    let scene = scene();
    let Some(mut renderer) = scene.renderer(&config(false)) else {
        return;
    };
    renderer.set_measuring(true);
    let times = report(&mut renderer);
    assert!(!names(&times).contains(&"ssao"), "{:?}", names(&times));

    renderer.set_config(scene.with_light(&config(true)));
    let mut times = report(&mut renderer);
    // Reports of frames before the change may still arrive.
    for _ in 0..4 {
        if names(&times).contains(&"ssao") {
            break;
        }
        renderer.run(1).expect("frame should render");
        times = renderer.frame_times().expect("measuring is on").clone();
    }
    assert!(position(&times, "shadows") < position(&times, "ssao"));
}

// REQ-RND-014, criterion 5
#[test]
fn measuring_is_off_at_first_and_can_be_switched_while_running() {
    let scene = scene();
    let Some(mut renderer) = scene.renderer(&config(true)) else {
        return;
    };
    renderer.run(3).expect("frames should render");
    assert!(renderer.frame_times().is_none(), "off at first");

    renderer.set_measuring(true);
    let times = report(&mut renderer);
    assert!(times.frame >= 3, "frames before measuring have no report");

    renderer.set_measuring(false);
    renderer.run(2).expect("frames should render");
    assert!(renderer.frame_times().is_none());

    renderer.set_measuring(true);
    let before = report(&mut renderer).frame;
    assert!(before >= 5);

    // A new size makes a new graph; measuring goes on.
    renderer.resize(WIDTH / 2, HEIGHT / 2);
    renderer.run(2).expect("frames should render");
    let after = report(&mut renderer).frame;
    assert!(after > before, "frame {after} after frame {before}");
}

// REQ-RND-014, criterion 5
#[test]
fn measuring_does_not_change_the_picture() {
    let scene = scene();
    let (Some(mut plain), Some(mut measured)) =
        (scene.renderer(&config(true)), scene.renderer(&config(true)))
    else {
        return;
    };
    measured.set_measuring(true);
    let without = scene.shoot_with(&mut plain, "pass_times_off", 3);
    let with = scene.shoot_with(&mut measured, "pass_times_on", 3);
    assert!(
        without.image.as_raw() == with.image.as_raw(),
        "pictures differ by {}",
        without.difference(&with)
    );
}
