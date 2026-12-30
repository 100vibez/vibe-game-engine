//! A crest of the finest posts that no wider post has (REQ-RND-161, criterion 8): it hides
//! what is behind it, also from an eye that sees nothing of the wider tile's own heights.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{QualityTier, RenderConfig};

use super::posts::Posts;
use super::scene;
use crate::common::{glowing, require_gpu};

fn flat(_: [i32; 2]) -> f32 {
    5.0
}

/// Level ground at 5 m with one post of the finest level at 8 m, at x = 48.25 m and
/// z = 0.25 m: no post of the wider level is there.
fn crest(post: [i32; 2]) -> f32 {
    if post == [193, 1] {
        8.0
    } else {
        5.0
    }
}

/// The same with a post of the wider level at 8 m too, far from the crest at x = z = 2 m,
/// where the finest level has no tile.
fn crest_and_far_post(post: [i32; 2]) -> f32 {
    if post == [8, 8] {
        8.0
    } else {
        crest(post)
    }
}

/// Whether a blue cube behind the place of the crest is seen from an eye that stands
/// before the ground, half a metre over it, and looks up over it.
fn sees_the_cube(height: fn([i32; 2]) -> f32, name: &str, tier: QualityTier) -> Option<bool> {
    let ground = Posts {
        cells: 128,
        spacing: 0.25,
        levels: vec![vec![[1, 0]], vec![[0, 0]]],
        height,
    };
    let folder = ground.write(name);
    let cube = Vec3::new(48.25, 8.5, 1.25);
    let mut scene = scene(Vec3::new(48.25, 5.5, -0.75), cube, &folder);
    scene.cube(cube, Vec3::splat(0.5), glowing(Vec3::Z, 4.0));
    let config = RenderConfig {
        terrain: Some(Detail::of(tier)),
        ..Default::default()
    };
    let shot = scene.shoot(&format!("terrain_{name}_{tier:?}"), &config, 2)?;
    let colour = shot.color(cube);
    Some(colour.z > 0.6 && colour.x < 0.4)
}

// REQ-RND-161, criterion 8
#[test]
fn req_rnd_161_a_crest_of_the_finest_posts_hides_what_is_behind_it() {
    let mut wrong = Vec::new();
    for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
        let cases: [(&str, fn([i32; 2]) -> f32, bool); 3] = [
            ("crest-flat", flat, true),
            ("crest", crest, false),
            ("crest-far-post", crest_and_far_post, false),
        ];
        for (name, height, should_see) in cases {
            let sees = require_gpu!(sees_the_cube(height, name, tier));
            if sees != should_see {
                wrong.push(format!("{name} at {tier:?}: the cube is seen: {sees}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
