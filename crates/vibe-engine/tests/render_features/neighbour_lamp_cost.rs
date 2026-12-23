//! REQ-RND-092. A still point lamp beside a moving one at 1440p.
use crate::common::*;
use std::time::{Duration, Instant};
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::LampMapRedraw;
use vibe_engine::renderer::{LampShadows, Mesh, PointLight, RenderConfig};

fn stage(neighbour: &str) -> Option<(HeadlessRenderer, Entity)> {
    let scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
    let mut renderer = scene.renderer(&RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..Default::default()
    })?;
    renderer.resize(2560, 1440);
    let world = renderer.world_mut();
    let lamp = PointLight::new(Vec3::ONE, 14.0).with_intensity(48.0);
    let moving = world.spawn((
        Transform::from_xyz(0.0, 2.5, 2.5),
        lamp.clone().with_shadows(true),
    ));
    match neighbour {
        "absent" => {}
        "unshadowed" | "shadowed" => {
            world.spawn((
                Transform::from_xyz(-2.0, 3.0, -2.0),
                lamp.with_shadows(neighbour == "shadowed"),
            ));
        }
        _ => panic!("VIBE_NEIGHBOUR must be absent, unshadowed or shadowed"),
    }
    for i in 0..64 {
        let x = (i % 8) as f32 - 3.5;
        let z = (i / 8) as f32 - 3.5;
        world.spawn((
            Transform::from_xyz(x, 0.5, z).with_scale(Vec3::new(0.4, 1.0, 0.4)),
            Mesh::cube(),
            matte(0.5, 0.5, 0.5),
        ));
    }
    Some((renderer, moving))
}

#[test]
#[ignore = "compares a moving lamp with and without a still neighbour on a quiet GPU"]
fn measure_req_rnd_092_still_neighbour() {
    let neighbour = std::env::var("VIBE_NEIGHBOUR").unwrap_or_else(|_| "shadowed".into());
    let (mut renderer, moving) = require_gpu!(stage(&neighbour));
    renderer.set_measuring(true);
    let mut samples = std::collections::BTreeMap::new();
    let mut reported = None;
    for frame in 0..154 {
        let start = Instant::now();
        renderer
            .world_mut()
            .get_mut::<Transform>(moving)
            .expect("hand lamp")
            .position
            .x = 0.3 * (frame as f32 * 0.04).sin();
        let id = renderer.frame_index();
        renderer.run(1).expect("frame and GPU completion");
        let elapsed = start.elapsed();
        let counts = renderer.frame_counts();
        let faces = counts.lamp_maps.iter().sum::<u64>();
        if frame == 0 {
            assert_eq!(faces, if neighbour == "shadowed" { 12 } else { 6 });
        } else {
            assert_eq!(faces, 6, "only the hand lamp should redraw");
            assert_eq!(counts.lamp_maps[LampMapRedraw::Projection as usize], 6);
        }
        samples.insert(id, (elapsed, faces, counts.draw_calls));
        if let Some(times) = renderer
            .frame_times()
            .filter(|t| t.frame >= 30 && reported != Some(t.frame))
        {
            print_sample(times, &neighbour, samples[&times.frame]);
            reported = Some(times.frame);
        }
        std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(start.elapsed()));
    }
    assert!(reported.is_some(), "no frame reports");
}

fn print_sample(
    times: &vibe_engine::renderer::timing::FrameTimes,
    neighbour: &str,
    sample: (Duration, u64, u64),
) {
    let pass = times
        .passes
        .iter()
        .find(|p| p.name == "local_shadows")
        .expect("lamp pass");
    let (elapsed, faces, draws) = sample;
    // #1281: some Metal devices return zero for the profiler's timestamps.
    // Wall time above includes completion on the GPU in every mode.
    let gpu = pass
        .gpu
        .filter(|t| !t.is_zero())
        .map_or_else(|| "NA".into(), |t| t.as_nanos().to_string());
    println!(
        "NEIGHBOUR,{neighbour},{},{faces},{draws},{},{gpu},{}",
        times.frame,
        pass.cpu.as_nanos(),
        elapsed.as_nanos()
    );
}
