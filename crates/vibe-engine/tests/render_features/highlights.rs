//! REQ-RND-057, ADR-0098: the curvature of a surface widens its highlight, when the material
//! turns it on.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{Material, RenderConfig, Surface};

/// A smooth metal that shows the sun as a small highlight.
fn polished(curvature: bool) -> Material {
    Material {
        roughness: 0.15,
        curvature_widens_highlights: curvature,
        ..mirror(Vec3::new(0.9, 0.9, 0.9))
    }
}

fn drawn(
    scene: impl Fn(&mut TestScene, Material),
    curvature: bool,
    surface: Surface,
) -> Option<Shot> {
    let mut built = TestScene::new(Vec3::new(0.0, 1.0, 6.0), Vec3::ZERO);
    built.sun(sun_light());
    scene(&mut built, polished(curvature));
    let config = RenderConfig {
        surface,
        ..Default::default()
    };
    built.shoot(&format!("highlights_{curvature}_{surface:?}"), &config, 1)
}

/// Cubes turned towards the camera at different angles: only flat faces.
fn cubes(scene: &mut TestScene, material: Material) {
    for x in [-1.8, 0.0, 1.8] {
        scene.cube(
            Vec3::new(x, 0.0, -x.abs()),
            Vec3::splat(1.2),
            material.clone(),
        );
    }
}

/// Small spheres, whose normals turn a lot from one pixel to the next.
fn spheres(scene: &mut TestScene, material: Material) {
    for x in [-1.5, -0.5, 0.5, 1.5] {
        scene.sphere(Vec3::new(x, 0.0, 0.0), 0.3, material.clone());
    }
}

/// Criterion 7: on a flat surface without a normal map the curvature adds nothing, so the
/// picture is the same with it and without it, bit for bit.
#[test]
fn req_rnd_057_curvature_leaves_a_flat_surface_as_it_is() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let without = require_gpu!(drawn(cubes, false, surface));
        let with = require_gpu!(drawn(cubes, true, surface));
        assert!(
            with.image == without.image,
            "{surface:?}: the flat faces changed"
        );
    }
}

/// The curvature widens the highlights of small spheres, and only where it is turned on.
#[test]
fn req_rnd_057_curvature_widens_the_highlight_of_a_curved_surface() {
    let without = require_gpu!(drawn(spheres, false, Surface::Deferred));
    let with = require_gpu!(drawn(spheres, true, Surface::Deferred));
    let changed = with.changed_pixels(&without);
    assert!(changed > 0, "the highlights of the spheres did not change");
}

/// Criterion 8: deferred and forward drawing widen the roughness alike. The pictures of the
/// two ways are as close with the curvature as without it.
#[test]
fn req_rnd_057_deferred_and_forward_widen_alike() {
    let apart = |curvature| -> Option<f32> {
        let deferred = drawn(spheres, curvature, Surface::Deferred)?;
        let forward = drawn(spheres, curvature, Surface::Forward)?;
        Some(deferred.difference(&forward))
    };
    let without = require_gpu!(apart(false));
    let with = require_gpu!(apart(true));
    assert!(
        with <= without + 0.0005,
        "deferred and forward differ by {with} with the curvature, {without} without"
    );
}
