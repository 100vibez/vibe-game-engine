//! Mutating the raster entity list while the perforated lid and lamp are carried.

use glam::Vec3;
use vibe_core::{ecs::Entity, Transform};
use vibe_renderer::{
    rays::{RayPreference, RayShadowDenoiser},
    Camera, Material, Mesh,
};

use super::{compare, lid, Harness};

const COUNT: usize = 60;
const SIZE: (u32, u32) = (768, 768);

struct Carried {
    lamp: Entity,
    lid: Entity,
    spare: Vec<Entity>,
}

impl Carried {
    fn new(h: &mut Harness) -> Self {
        let (lamp, lid) = lid::stage(h, 3.0);
        let spare = spawn_meshes(h);
        lid::carry(h, lamp, lid, 0);
        // Both runs start the same blue-noise phase, with the same known mesh and rows.
        while h.state.frame_index() < 40 {
            h.draw();
        }
        Self { lamp, lid, spare }
    }

    fn advance(&mut self, h: &mut Harness, frame: u32, churn: bool) -> f32 {
        if churn {
            for entity in self.spare.drain(..) {
                assert!(h.world.despawn(entity));
            }
            self.spare = spawn_meshes(h);
        }
        lid::carry(h, self.lamp, self.lid, frame)
    }
}

fn spawn_meshes(h: &mut Harness) -> Vec<Entity> {
    // These are entirely outside the lamp's range and the camera's view, so changing
    // their identity must not change the visibility of the carried lid.
    (0..COUNT)
        .map(|i| h.cube(Vec3::new(1000.0 + 2.0 * i as f32, 0.0, -3.0), Vec3::ONE))
        .collect()
}

fn quality(churn: bool) -> Option<(f64, Vec<f32>)> {
    let mut h = Harness::new(
        SIZE,
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    )?;
    let mut carried = Carried::new(&mut h);
    let initial = h.state.rays.stats();
    let mut previous = h.visibility().expect("admitted lid");
    let mut previous_truth = lid::reference_at(SIZE, 3.0, -0.3);
    let mut flicker = 0.0;
    let mut final_picture = Vec::new();
    for frame in 0..60 {
        let movement = carried.advance(&mut h, frame, churn);
        h.draw();
        let actual = h.visibility().expect("carried lid");
        let truth = lid::reference_at(SIZE, 3.0, movement);
        flicker += compare::residual_flicker(&actual, &truth, &previous, &previous_truth);
        if frame == 59 {
            final_picture.clone_from(&actual);
        }
        previous = actual;
        previous_truth = truth;
        assert!(
            !h.state.rays.pending(),
            "known meshes need no admission delay"
        );
    }
    let stats = h.state.rays.stats();
    assert_eq!(
        stats.blas_builds, initial.blas_builds,
        "known mesh BLAS builds"
    );
    assert_eq!(
        stats.geometry_copy_bytes, initial.geometry_copy_bytes,
        "known mesh geometry copies"
    );
    assert_eq!(stats.coverage_packs, initial.coverage_packs);
    println!(
        "carried lid churn={churn}: 60 frames, residual flicker {:.6}, cache {stats:?}",
        flicker / 60.0
    );
    Some((flicker / 60.0, final_picture))
}

#[test]
fn req_rnd_027_known_mesh_churn_preserves_carried_lid_history() {
    let Some((still, baseline)) = quality(false) else {
        return;
    };
    let (churn, changed) = quality(true).expect("same hardware");
    assert!(
        (still - churn).abs() < 0.001,
        "flicker baseline {still}, churn {churn}"
    );
    let delta = baseline
        .iter()
        .zip(changed)
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / baseline.len() as f32;
    assert!(delta < 0.001, "last carried visibility differs by {delta}");
}

#[test]
fn req_rnd_027_despawning_the_blocker_removes_its_shadow() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    ) else {
        return;
    };
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -1.6),
        Camera::orthographic(1.0, 0.01, 100.0),
    ));
    h.cube(Vec3::new(0.0, 0.0, -3.05), Vec3::new(2.0, 2.0, 0.1));
    let blocker = h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -1.0),
        Mesh::cube(),
        Material::default(),
    ));
    h.light(Vec3::ZERO, 0.05);
    h.warm();
    let center = 48 * 96 + 48;
    assert!(h.visibility().expect("blocker shadow")[center] < 0.01);
    assert!(h.world.despawn(blocker));
    h.draw();
    assert!(h.visibility().expect("despawned blocker")[center] > 0.99);
}

mod timing;
