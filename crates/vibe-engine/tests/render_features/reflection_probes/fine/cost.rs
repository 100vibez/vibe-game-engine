//! What the frames of a probe of each size cost the GPU (REQ-RND-182, Notes).

use std::time::Duration;

use vibe_engine::ecs::With;
use vibe_engine::math::Quat;
use vibe_engine::renderer::timing::TimedPass;
use vibe_engine::renderer::Camera;

use super::*;

/// Frames in which each of the seven steps of a probe is measured: six sides and the filter.
const COUNTED: usize = 40;

/// The time that the GPU takes for each of the seven frames of a probe, the median of
/// [`COUNTED`], while a lamp changes in every frame.
fn steps(detail: ProbeDetail, texels: u32) -> Option<[Duration; 7]> {
    let mut scene = barred_room(0.035, 0.07, texels);
    for lamp in 0..8 {
        let light = PointLight::new(Vec3::ONE, 8.0).with_intensity(5.0);
        let place = Vec3::new(lamp as f32 * 0.6 - 2.1, 2.5, 0.0);
        let entity = scene.doc.spawn("Lamp").position_vec(place);
        entity.component("PointLight", &light).build();
    }
    let config = RenderConfig {
        probe_detail: detail,
        ..Default::default()
    };
    let mut renderer = lit_by_sky(&scene, config)?;
    renderer.set_measuring(true);
    let (mut times, mut last) = ([(); 7].map(|()| Vec::new()), None);
    for frame in 0..(SETTLED as usize + 7 * COUNTED) {
        let world = renderer.world_mut();
        for mut lamp in world.query::<&mut PointLight>().iter_mut(world) {
            lamp.intensity = 5.0 + (frame % 2) as f32 * 0.1;
        }
        renderer.run(1).expect("a frame should render");
        let Some((number, passes)) = new_times(&renderer, &mut last) else {
            continue;
        };
        let pass = passes.iter().find(|pass| pass.name == "reflection_probes");
        let time = pass.and_then(|pass| pass.gpu);
        if let Some(time) = time.filter(|_| frame >= SETTLED as usize) {
            times[(number % 7) as usize].push(time);
        }
    }
    Some(times.map(median))
}

/// The time that the GPU takes for a frame at 1920 × 1080 while the eye turns over the polished
/// floor at 25 degrees a second, 60 frames a second, with a probe that stands: what it costs to
/// read one of this size.
fn turning(detail: ProbeDetail, texels: u32) -> Option<Duration> {
    let scene = barred_room(0.035, 0.07, texels);
    let config = RenderConfig {
        probe_detail: detail,
        ..Default::default()
    };
    let mut renderer = lit_by_sky(&scene, config)?;
    renderer.resize(1920, 1080);
    renderer.run(SETTLED).expect("frames should render");
    renderer.set_measuring(true);
    let step = Quat::from_rotation_y((25.0_f32 / 60.0).to_radians());
    let (mut times, mut last) = (Vec::new(), None);
    for frame in 0..30 + 7 * COUNTED {
        let world = renderer.world_mut();
        let mut eyes = world.query_filtered::<&mut Transform, With<Camera>>();
        for mut eye in eyes.iter_mut(world) {
            eye.rotation = step * eye.rotation;
        }
        renderer.run(1).expect("a frame should render");
        let Some((_, passes)) = new_times(&renderer, &mut last) else {
            continue;
        };
        if frame >= 30 {
            times.push(passes.iter().filter_map(|pass| pass.gpu).sum());
        }
    }
    Some(median(times))
}

/// The number of the newest frame whose times are known, and those of its passes. They come some
/// frames late, so the first frames have none; `None` also when `last`, the number of the frame
/// that was read before, is that of the same one.
fn new_times<'a>(
    renderer: &'a HeadlessRenderer,
    last: &mut Option<u64>,
) -> Option<(u64, &'a [TimedPass])> {
    let times = renderer.frame_times()?;
    let is_new = last.replace(times.frame) != Some(times.frame);
    is_new.then_some((times.frame, times.passes.as_slice()))
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    let middle = *times.get(times.len() / 2).expect("times");
    assert!(middle > Duration::ZERO, "the GPU gives no times");
    middle
}

/// Prints what a probe of each size costs the GPU in motion: its own frames while the light
/// changes, and every frame while the eye turns. The sizes go up and down in turns, so that a
/// drift of the GPU meets all alike.
#[test]
#[ignore = "a measurement on a quiet GPU"]
fn time_of_a_probe_of_each_size() {
    let mut sizes = [
        (128, false),
        (256, false),
        (256, true),
        (512, true),
        (1024, true),
    ];
    for round in 0..4 {
        for (size, twice) in sizes {
            let detail = ProbeDetail { most: size, twice };
            let steps = require_gpu!(steps(detail, size));
            let all: Duration = steps.iter().sum();
            let turning = turning(detail, size).expect("there is a GPU");
            println!("round {round}, {size} texels, twice: {twice}: drawn in {all:?}: {steps:?}");
            println!("round {round}, {size} texels, twice: {twice}: a turning eye {turning:?}");
        }
        sizes.reverse();
    }
}
