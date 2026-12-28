//! REQ-RND-152, criterion 9: the time of a clear coat on every pixel.

use std::time::Duration;

use vibe_engine::renderer::{ClearCoat, QualityTier, Reflections};

use super::*;

/// Frames before the times count, and frames that count.
const BEFORE: u32 = 30;
const COUNTED: u32 = 200;
/// How often each case is measured, in turns, so that a drift of the GPU meets all alike.
const ROUNDS: usize = 3;

/// A coated wall that fills the picture, under the sun, the sky and so many lamps that each
/// reach all of it.
fn wall(coat: f32, lamps: u32) -> TestScene {
    let mut scene = under_sun(coated(coat));
    scene.sky();
    for lamp in 0..lamps {
        let place = Vec3::new(lamp as f32 - 3.5, 0.0, 1.5);
        let light = PointLight::new(Vec3::ONE, 8.0).with_intensity(5.0);
        let entity = scene.doc.spawn("Lamp").position_vec(place);
        entity.component("PointLight", &light).build();
    }
    scene
}

/// The median time of the passes of a frame together at 1920 × 1080. Not of each pass: some of
/// them overlap on the GPU, and the time they share is counted to one or to the other.
fn time(scene: &TestScene, clear_coat: ClearCoat) -> Option<Duration> {
    let config = RenderConfig {
        clear_coat,
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        ..Default::default()
    };
    let mut renderer = renderer(scene, &config)?;
    renderer.set_measuring(true);
    renderer.run(BEFORE).expect("frames should render");
    let mut times = Vec::new();
    for _ in 0..COUNTED {
        renderer.run(1).expect("a frame should render");
        let passes = &renderer.frame_times().expect("times").passes;
        times.push(passes.iter().filter_map(|pass| pass.gpu).sum());
    }
    Some(median(times))
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    let middle = *times.get(times.len() / 2).expect("times");
    assert!(middle > Duration::ZERO, "the GPU gives no times");
    middle
}

/// Prints the times of each level beside those without a coat. A coat on every pixel may take
/// half a millisecond under the sun alone.
#[test]
#[ignore = "a measurement on a quiet GPU at 1080p"]
fn time_of_a_clear_coat_on_every_pixel() {
    const CASES: [(&str, f32, ClearCoat); 3] = [
        ("no coat", 0.0, ClearCoat::Layer),
        ("the sun and the sky", 1.0, ClearCoat::SunAndSky),
        ("all lights and reflections", 1.0, ClearCoat::Layer),
    ];
    for lamps in [0, 8] {
        let mut rounds = CASES.map(|_| Vec::new());
        for _ in 0..ROUNDS {
            for ((_, coat, level), rounds) in CASES.into_iter().zip(&mut rounds) {
                rounds.push(require_gpu!(time(&wall(coat, lamps), level)));
            }
        }
        let frames = rounds.map(median);
        println!("{lamps} lamps, all passes of a frame:");
        for ((name, ..), frame) in CASES.into_iter().zip(frames) {
            let more = frame.saturating_sub(frames[0]);
            println!("  {name}: {frame:?}, {more:?} more");
        }
        let more = frames[2].saturating_sub(frames[0]);
        let limit = Duration::from_micros(500);
        assert!(lamps > 0 || more <= limit, "a coat takes {more:?} more");
    }
}
