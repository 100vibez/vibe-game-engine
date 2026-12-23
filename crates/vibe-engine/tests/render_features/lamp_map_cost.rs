//! REQ-RND-092. Run this identical workload on develop and the candidate.
use crate::common::*;
use std::time::{Duration, Instant};
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{LampShadows, Mesh, PointLight, RenderConfig};

#[test]
#[ignore = "measures 24 shadow faces on a quiet GPU"]
fn measure_req_rnd_092_lamp_map_cost() {
    let count: usize = std::env::var("VIBE_MOVERS")
        .unwrap_or_else(|_| "512".into())
        .parse()
        .expect("number of movers");
    let (mut renderer, cubes) = require_gpu!(stage());
    renderer.set_measuring(true);
    let mut previous = None;
    let mut elapsed_by_frame = std::collections::BTreeMap::new();
    for frame in 0..154 {
        let start = Instant::now();
        for entity in cubes.iter().take(count) {
            let mut transform = renderer
                .world_mut()
                .get_mut::<Transform>(*entity)
                .expect("caster");
            transform.position.x += if frame % 2 == 0 { 0.03 } else { -0.03 };
        }
        let id = renderer.frame_index();
        renderer.run(1).expect("frame");
        let elapsed = start.elapsed();
        elapsed_by_frame.insert(id, elapsed);
        if let Some(times) = renderer
            .frame_times()
            .filter(|t| t.frame >= 30 && previous != Some(t.frame))
        {
            let pass = times
                .passes
                .iter()
                .find(|p| p.name == "local_shadows")
                .expect("lamp maps");
            let gpu = pass.gpu.expect("GPU timestamps");
            // The interval around an empty pass can be shorter than one timestamp tick.
            // Keep those raw zeros. The separate face-count test checks the pass was empty.
            assert!(
                count == 0 || !gpu.is_zero(),
                "zero GPU time with moving casters"
            );
            println!(
                "MAP_COST,{count},{},{},{},{}",
                times.frame,
                pass.cpu.as_nanos(),
                gpu.as_nanos(),
                elapsed_by_frame[&times.frame].as_nanos()
            );
            previous = Some(times.frame);
        }
        std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(elapsed));
    }
    assert!(previous.is_some());
}

pub(super) fn stage() -> Option<(
    vibe_engine::render::HeadlessRenderer,
    Vec<vibe_engine::ecs::Entity>,
)> {
    let config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..Default::default()
    };
    let scene = TestScene::new(Vec3::new(0.0, 3.0, 12.0), Vec3::ZERO);
    let mut renderer = scene.renderer(&config)?;
    let world = renderer.world_mut();
    for x in [-2.0, -0.5, 0.5, 2.0] {
        world.spawn((
            Transform::from_xyz(x, 0.0, 0.0),
            PointLight::new(Vec3::ONE, 12.0).with_shadows(true),
        ));
    }
    let cubes: Vec<_> = (0..512)
        .map(|i| {
            let coords =
                Vec3::new((i % 8) as f32, ((i / 8) % 8) as f32, (i / 64) as f32) - Vec3::splat(3.5);
            world.spawn((
                Transform::from_position(coords).with_scale(Vec3::splat(0.35)),
                Mesh::cube(),
                matte(0.5, 0.5, 0.5),
            ))
        })
        .collect();
    Some((renderer, cubes))
}
