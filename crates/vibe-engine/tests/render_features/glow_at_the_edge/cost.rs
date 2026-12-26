//! What the border around the picture costs (REQ-RND-106, criterion 7).

use super::*;
use vibe_engine::renderer::{Sprite, SpriteFacing};

/// Frames before the times count, and frames that count.
const BEFORE: u32 = 60;
const COUNTED: u32 = 200;

/// Balls in rows just over the upper edge of the picture, 10 m away. A row of 100 reaches from one
/// corner to the other, so its lamps are at three sides. The first `glow` of them are lamps, and the
/// others hide what is behind them. They stand at one depth, or at seven depths, `deeper` metres
/// apart: then many of the lamps have another one
/// before them: 470 of 1,000, and about 8,500 of 10,000.
fn balls(count: usize, glow: usize, deeper: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.cube(
        Vec3::NEG_Z * 12.0,
        Vec3::new(20.0, 10.0, 0.1),
        matte(0.5, 0.5, 0.5),
    );
    let edge = 10.0 * 30f32.to_radians().tan();
    let row = count.min(100) as f32 * 0.1 - 0.1;
    // All of them stay in the band, however many there are.
    let apart = (0.5 / count.div_ceil(100).max(1) as f32).min(0.05);
    for i in 0..count {
        let across = (i % 100) as f32 * 0.2 - row;
        let up = edge + 0.1 + (i / 100) as f32 * apart;
        let material = if i < glow {
            glowing(Vec3::ONE, LIGHT)
        } else {
            matte(0.3, 0.3, 0.3)
        };
        let deep = 10.0 + (i % 7) as f32 * deeper;
        scene.sphere(Vec3::new(across, up, -deep), 0.04, material);
    }
    scene
}

/// The median time of bloom on the GPU at 1440 lines, in milliseconds.
fn time_of_bloom(scene: &TestScene, edge: f32) -> Option<f64> {
    let config = RenderConfig {
        bloom: Bloom::Glow(BloomSettings {
            edge,
            ..BloomSettings::default()
        }),
        ..RenderConfig::default()
    };
    let mut renderer = scene.renderer(&config)?;
    renderer.resize(2560, 1440);
    renderer.set_measuring(true);
    renderer.run(BEFORE).expect("frames should render");
    let mut times = Vec::new();
    for _ in 0..COUNTED {
        renderer.run(1).expect("a frame should render");
        let passes = &renderer.frame_times().expect("times").passes;
        let bloom = passes.iter().filter(|pass| pass.name.contains("bloom"));
        let time: f64 = bloom
            .filter_map(|pass| pass.gpu)
            .map(|time| time.as_secs_f64())
            .sum();
        times.push(time * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    Some(times[times.len() / 2])
}

// REQ-RND-106, criterion 7
#[test]
#[ignore = "a measurement on a quiet GPU at 1440p"]
fn time_of_the_glow_beside_the_picture() {
    let flat = |count| balls(count, count, 0.0);
    let deep = |count| balls(count, count, 0.1);
    // How much more each may take on an RTX 2080 SUPER, in milliseconds, at a clock of 1650 MHz.
    // With 10,000 lamps the clock goes up to 1995 on a quiet machine, and the time is a fifth less.
    // When this fails, look at the clock first.
    let cases = [
        ("nothing glows beside the edge", balls(0, 0, 0.0), 0.04),
        ("30 lamps at one side", balls(30, 30, 0.0), 0.13),
        ("1,000 bodies, one is a lamp", balls(1_000, 1, 0.0), 0.25),
        ("1,000 lamps at three sides", flat(1_000), 0.5),
        ("1,000 at many depths", deep(1_000), 0.7),
        ("10,000 lamps at three sides", flat(10_000), 3.5),
        ("10,000 at many depths", deep(10_000), 6.5),
    ];
    within_their_limits(&cases, &cases[3].1);
}

/// Prints how much more bloom takes with the border in each scene, and compares it with its limit.
/// `first` brings the clocks of the GPU up, and does not count.
fn within_their_limits(cases: &[(&str, TestScene, f64)], first: &TestScene) {
    let _ = require_gpu!(time_of_bloom(first, 6.0));
    let mut over = Vec::new();
    for (name, scene, limit) in cases {
        let without = time_of_bloom(scene, 0.0).expect("a GPU");
        assert!(without > 0.0, "the GPU gives no times");
        let with = time_of_bloom(scene, 6.0).expect("a GPU");
        let more = with - without;
        println!("{name}: {without:.3} ms, with the border {with:.3} ms, {more:.3} ms more");
        if more > *limit {
            over.push(format!(
                "{name}: {more:.3} ms more, and {limit} is the limit"
            ));
        }
    }
    assert!(over.is_empty(), "limits of an RTX 2080 SUPER: {over:#?}");
}

/// `count` sprites where [`balls`] has its balls, `strength` times as bright as white, of `size`
/// metres.
fn with_sprites(mut scene: TestScene, count: usize, strength: f32, size: f32) -> TestScene {
    let sprite = Sprite {
        color: Vec3::splat(strength).extend(0.5).into(),
        pixels_per_unit: 1.0 / size,
        facing: SpriteFacing::Camera,
        ..Sprite::default()
    };
    let edge = 10.0 * 30f32.to_radians().tan();
    for i in 0..count {
        let across = (i % 100) as f32 * 0.2 - 9.9;
        let up = edge + 0.1 + (i / 100) as f32 * 0.05;
        let entity = scene.doc.spawn("Sprite");
        let entity = entity.position_vec(Vec3::new(across, up, -9.0));
        entity.component("Sprite", &sprite).build();
    }
    scene
}

// REQ-RND-111, criterion 5
#[test]
#[ignore = "a measurement on a quiet GPU at 1440p"]
fn time_of_the_glow_of_what_is_seen_through_beside_the_picture() {
    let lamps = || balls(30, 30, 0.0);
    let mut glass = lamps();
    let mut pane = matte(0.1, 0.1, 0.1);
    pane.base_color.w = 0.3;
    glass.cube(Vec3::NEG_Z * 8.0, Vec3::new(30.0, 30.0, 0.01), pane);
    let mut sun = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    // Just over the upper edge.
    let towards = Vec3::new(0.0, 30.5f32.to_radians().sin(), -30.5f32.to_radians().cos());
    sun.sun(DirectionalLight::new(-towards, Vec3::ONE).with_intensity(3.0));
    let cases = [
        ("30 lamps", lamps(), 0.13),
        (
            "1,000 sparks",
            with_sprites(balls(0, 0, 0.0), 1_000, LIGHT, 0.04),
            0.35,
        ),
        (
            "30 lamps, 1,000 dark sprites",
            with_sprites(lamps(), 1_000, 0.0, 0.04),
            0.35,
        ),
        ("30 lamps behind a pane over all", glass, 0.4),
        ("the sun", sun, 0.08),
    ];
    within_their_limits(&cases, &cases[1].1);
}
