//! REQ-RND-079: a ray of the reflections on the screen brings back the light of the cone of
//! the surface's lobe, so a rough floor spreads a small bright light instead of mirroring it
//! in a few sharp pixels, and a mirror stays sharp (#1030). The light hangs in front of a dark
//! wall, as a lamp on the wall of a room does: the rays around its mirror image hit the wall.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{Material, QualityTier, Reflections, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

/// A metal floor of `roughness` under a small, very bright light in front of a dark wall.
fn lit_floor(roughness: f32, reflections: bool) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    // Exposed for the light, so that the floor in the scene's even light is dark.
    scene.exposed(EXPOSURE);
    let floor = Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness,
        ..Default::default()
    };
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(floor)
        .build();
    let wall = Vec3::new(0.0, 2.0, LIGHT.z - 0.3);
    scene.cube(wall, Vec3::new(20.0, 4.0, 0.1), matte(0.05, 0.05, 0.05));
    scene.sphere(LIGHT, 0.25, glowing(Vec3::ONE, 400.0));
    let config = RenderConfig {
        reflections: if reflections {
            Reflections::ScreenSpace(QualityTier::Medium.ssr_settings())
        } else {
            Reflections::SkyOnly
        },
        ..Default::default()
    };
    scene.shoot(
        &format!("reflection_cones_{roughness}_{reflections}"),
        &config,
        8,
    )
}

/// The exposure of the camera, in EV100.
const EXPOSURE: f32 = 4.0;

/// Where the light hangs.
const LIGHT: Vec3 = Vec3::new(0.0, 0.6, -1.5);

/// Where the camera sees the light's mirror image on the floor.
const MIRRORED: Vec3 = Vec3::new(0.0, 0.0, 0.5625);

/// The brightness of each pixel of a block of the picture around the mirror image.
fn block(shot: &Shot) -> Vec<Vec<f32>> {
    let (cx, cy) = shot.pixel(MIRRORED);
    let rows = cy.saturating_sub(30)..(cy + 40).min(HEIGHT);
    rows.map(|y| {
        let columns = cx.saturating_sub(60)..(cx + 60).min(WIDTH);
        columns
            .map(|x| {
                let p = shot.image.get_pixel(x, y).0;
                luma(Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])) / 255.0)
            })
            .collect()
    })
    .collect()
}

/// Pixels brighter than twice the median of the 7 × 7 around them, and not dark.
fn sparkles(block: &[Vec<f32>]) -> usize {
    let mut count = 0;
    for y in 3..block.len() - 3 {
        for x in 3..block[y].len() - 3 {
            let mut around: Vec<f32> = (y - 3..=y + 3)
                .flat_map(|row| block[row][x - 3..=x + 3].to_vec())
                .collect();
            around.sort_by(f32::total_cmp);
            let median = around[around.len() / 2];
            count += usize::from(block[y][x] > 2.0 * median && block[y][x] > 0.1);
        }
    }
    count
}

fn mean(block: &[Vec<f32>]) -> f32 {
    let all: Vec<f32> = block.iter().flatten().copied().collect();
    all.iter().sum::<f32>() / all.len() as f32
}

fn brightest(block: &[Vec<f32>]) -> f32 {
    block.iter().flatten().copied().fold(0.0, f32::max)
}

/// Criteria 1 and 2: a rough floor spreads the light, with no sparkles, and still reflects it.
#[test]
fn req_rnd_079_a_rough_floor_spreads_a_small_bright_light() {
    let shot = require_gpu!(lit_floor(0.45, true));
    let without = require_gpu!(lit_floor(0.45, false));
    let (reflected, sky_only) = (block(&shot), block(&without));
    let (count, gained) = (sparkles(&reflected), mean(&reflected) - mean(&sky_only));
    println!(
        "sparkles {count}, mean {} against {}",
        mean(&reflected),
        mean(&sky_only)
    );
    assert_eq!(count, 0, "sparkles in the reflection of a rough floor");
    assert!(gained > 0.002, "the light is still reflected: {gained}");
}

/// Criterion 3: a mirror keeps the light's reflection sharp.
#[test]
fn req_rnd_079_a_mirror_stays_sharp() {
    let shot = require_gpu!(lit_floor(0.05, true));
    let reflected = block(&shot);
    let (peak, average) = (brightest(&reflected), mean(&reflected));
    println!("brightest {peak}, mean {average}");
    assert!(
        peak > 4.0 * average,
        "a sharp reflection: {peak} against {average}"
    );
}
