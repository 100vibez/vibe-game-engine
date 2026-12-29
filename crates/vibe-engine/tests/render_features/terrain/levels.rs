//! The levels of the ground in the picture (REQ-RND-162).

use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{QualityTier, RenderConfig};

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
