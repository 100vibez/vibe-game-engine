//! Lamps near the brightest light that the picture can hold.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

const SIZE: (u32, u32) = (960, 540);
const FAR: f32 = 20.0;
const NEAR: f32 = 0.6;
/// 5 % more than this is still below 65504, the most that the picture holds.
const BRIGHTEST: f32 = 60_000.0;

/// Groups of small lamps side by side, and a row of near poles of several widths before them.
fn lamps(poles: bool) -> TestScene {
    let mut scene = dark();
    let far = pixel_at(FAR, SIZE.1);
    let near = pixel_at(NEAR, SIZE.1);
    for group in 0..8 {
        let x = group as f32 * 60.0 - 210.0;
        for (i, size) in [1.0, 2.0, 3.0, 6.0, 12.0].into_iter().enumerate() {
            let y = i as f32 * 60.0 - 120.0;
            for beside in 0..3 {
                let place = Vec3::new((x + beside as f32 * size) * far, y * far, -FAR);
                scene.sphere(place, size * far, glowing(Vec3::ONE, BRIGHTEST));
            }
        }
        if poles {
            // Each pole hides another part of its group.
            let place = Vec3::new((x + group as f32 * 2.0 - 7.0) * near, 0.0, -NEAR);
            let size = Vec3::new((2.0 + 3.0 * group as f32) * near, 1.0, 0.001);
            scene.cube(place, size, glowing(Vec3::ONE, 0.02));
        }
    }
    scene
}

/// What is wrong with the picture of the lamps, if anything.
fn fault(lens: &CameraLens, poles: bool, smoothing: Smoothing) -> Option<String> {
    let scene = seen_through(lamps(poles), lens);
    let mut renderer = open(&scene, &config(smoothing), SIZE).expect("a GPU");
    let light = light_of(&mut renderer, 4);
    let is_light = |l: &&f32| l.is_finite() && **l >= 0.0;
    let odd = light.pixels.len() - light.pixels.iter().filter(is_light).count();
    let most = light.pixels.iter().copied().fold(0.0, f32::max);
    (odd > 0 || most > BRIGHTEST * 1.05).then(|| {
        format!(
            "focus {}, f/{}, poles {poles}, {smoothing:?}: {odd} pixels are no light, the most is {most}",
            lens.focus_distance, lens.aperture
        )
    })
}

// REQ-RND-099, criteria 8 and 10
#[test]
fn req_rnd_099_the_brightest_lamps_stay_numbers_and_get_no_brighter() {
    require_gpu!(open(&dark(), &config(Smoothing::None), SIZE));
    let mut faults = Vec::new();
    for (focus, aperture) in [(1.5, 1.4), (1.0, 5.6), (2.0, 1.4), (3.0, 1.4), (5.0, 2.8)] {
        let lens = lens(focus, aperture);
        for poles in [true, false] {
            faults.extend(fault(&lens, poles, Smoothing::None));
            faults.extend(fault(&lens, poles, Smoothing::Temporal));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
