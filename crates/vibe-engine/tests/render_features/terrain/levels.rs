//! The levels of the ground in the picture (REQ-RND-162).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{QualityTier, RenderConfig};

use super::posts::Posts;
use super::{ground, reds, rough, scene, views_down};
use crate::common::require_gpu;

// REQ-RND-162, criteria 3 and 4
#[test]
fn req_rnd_162_every_level_draws_the_ground_without_a_gap_and_off_draws_none() {
    let folder = ground(rough).write("levels");
    let (_, eye, target) = views_down()[1];
    let scene = scene(eye, target, &folder);
    let tiers = [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ];
    for tier in tiers {
        let config = RenderConfig {
            terrain: Some(Detail::of(tier)),
            ..Default::default()
        };
        let name = format!("terrain_level_{tier:?}");
        let shot = require_gpu!(scene.shoot(&name, &config, 2));
        assert_eq!(reds(&shot), 0, "{tier:?}: ground everywhere");
    }
    let none = RenderConfig {
        terrain: None,
        ..Default::default()
    };
    let shot = require_gpu!(scene.shoot("terrain_level_off", &none, 2));
    assert!(
        reds(&shot) > 100_000,
        "no ground, so the plane under it: {}",
        reds(&shot)
    );
}

/// A height without order for each post of the finest level, from 4 m to 5 m.
fn rough_posts([x, z]: [i32; 2]) -> f32 {
    rough(x as f32 * 0.5, z as f32 * 0.5)
}

fn at(tier: Option<QualityTier>) -> RenderConfig {
    RenderConfig {
        terrain: tier.map(Detail::of),
        ..Default::default()
    }
}

// REQ-RND-162, criteria 1, 3 and 4
#[test]
fn req_rnd_162_each_level_draws_its_own_triangles_and_off_frees_the_maps() {
    use QualityTier::{High, Low, Medium, Ultra};
    // Tiles of 128 cells, so that a piece has the cells of its level: 64 m by 64 m of posts
    // 0.25 m apart in the middle of 128 m by 128 m of posts 1 m apart.
    let ground = Posts {
        cells: 128,
        spacing: 0.25,
        levels: vec![vec![[1, 1], [2, 1], [1, 2], [2, 2]], vec![[0, 0]]],
        height: rough_posts,
    };
    let folder = ground.write("levels-128");
    // From before the end of the finest posts down onto it and 45 m along them: further
    // than the finest posts reach at High, and not as far as they reach at Ultra.
    let eye = Vec3::new(26.0, 12.0, 64.0);
    let scene = scene(eye, Vec3::new(33.66, 5.57, 64.0), &folder);
    let mut renderer = require_gpu!(scene.renderer(&at(Some(High))));
    // One renderer, as a game that changes the setting while it runs, in no order.
    let mut drawn = |tier: Option<QualityTier>| {
        renderer.set_config(scene.with_light(&at(tier)));
        let name = format!("terrain_level_128_{tier:?}");
        let shot = scene.shoot_with(&mut renderer, &name, 3);
        let triangles = renderer.frame_counts().triangles;
        (reds(&shot), triangles, renderer.terrain_memory())
    };
    let [high, low, ultra, medium] = [High, Low, Ultra, Medium].map(|tier| drawn(Some(tier)));
    let levels = [low, medium, high, ultra];
    assert!(
        levels
            .iter()
            .all(|(reds, _, memory)| *reds == 0 && *memory > 0),
        "ground everywhere, and its maps on the GPU: {levels:?}"
    );
    assert!(
        levels.windows(2).all(|pair| pair[0].1 < pair[1].1),
        "each level draws fewer triangles than the one above it: {levels:?}"
    );
    let off = drawn(None);
    assert!(
        off.0 > 100_000 && off.2 == 0,
        "no ground and no maps on the GPU: {off:?}"
    );
    assert!(off.1 < low.1, "no triangles of the ground: {off:?}");
    // Switched on again it is the ground that it was.
    assert_eq!(drawn(Some(High)), high);
}
