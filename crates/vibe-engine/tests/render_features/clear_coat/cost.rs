//! REQ-RND-152, criterion 9: the time of a clear coat on every pixel.

use std::time::Duration;

use vibe_engine::renderer::{ClearCoat, QualityTier, Reflections};

use super::*;

/// Frames before the times count, and frames that count.
const BEFORE: u32 = 30;
const COUNTED: u32 = 200;
/// How often each case is measured, in turns, so that a drift of the GPU meets all alike.
const ROUNDS: usize = 3;
/// The passes that a coat reaches.
const PASSES: [&str; 3] = ["gbuffer", "opaque", "ssr"];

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

/// The median times of [`PASSES`] at 1920 × 1080.
fn times(scene: &TestScene, clear_coat: ClearCoat) -> Option<[Duration; 3]> {
    let config = RenderConfig {
        clear_coat,
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        ..Default::default()
    };
    let mut renderer = renderer(scene, &config)?;
    renderer.set_measuring(true);
    renderer.run(BEFORE).expect("frames should render");
    let mut times = PASSES.map(|_| Vec::new());
    for _ in 0..COUNTED {
        renderer.run(1).expect("a frame should render");
        let passes = &renderer.frame_times().expect("times").passes;
        for (name, times) in PASSES.into_iter().zip(&mut times) {
            let pass = passes.iter().find(|pass| pass.name == name);
            times.extend(pass.and_then(|pass| pass.gpu));
        }
    }
    Some(times.map(median))
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    *times.get(times.len() / 2).expect("the GPU gives times")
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
                rounds.push(require_gpu!(times(&wall(coat, lamps), level)));
            }
        }
        let sums = rounds.map(|rounds| {
            [0, 1, 2].map(|pass| median(rounds.iter().map(|times| times[pass]).collect()))
        });
        println!("{lamps} lamps, {PASSES:?}:");
        for ((name, ..), times) in CASES.into_iter().zip(sums) {
            let sum: Duration = times.iter().sum();
            println!("  {name}: {times:?}, {sum:?} together");
        }
        let sum = |case: usize| sums[case].iter().sum::<Duration>();
        let more = sum(2).saturating_sub(sum(0));
        let limit = Duration::from_micros(500);
        assert!(lamps > 0 || more <= limit, "a coat takes {more:?} more");
    }
}
