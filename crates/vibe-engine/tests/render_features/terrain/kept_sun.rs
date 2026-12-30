//! The kept maps of the sun when the level of the ground changes (REQ-RND-161, criterion 7;
//! REQ-RND-162): a map shows the ground at the spacing of the level that is set, not of the
//! level that was set when it was drawn.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{DirectionalLight, QualityTier, RenderConfig, SunShadows};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use super::posts::Posts;
use crate::common::{luma, require_gpu, TestScene};

/// Level ground at 5 m with a ridge to 8 m that is one post of the finest level wide, at
/// x = 48.25 m from z = 36 m to z = 60 m: posts 0.5 m apart do not have it.
fn thin_ridge([x, z]: [i32; 2]) -> f32 {
    if x == 193 && z > 144 && z < 240 {
        8.0
    } else {
        5.0
    }
}

/// The ground behind the ridge, seen from the sun, where its shadow falls.
const BEHIND: Vec3 = Vec3::new(43.0, 5.0, 45.0);

fn scene(folder: &str) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(43.0, 10.0, 38.0), BEHIND);
    let ground = scene.doc.spawn("Ground");
    ground.component("Terrain", &Terrain::new(folder)).build();
    // A sun 19 degrees over the horizon, from behind the ridge.
    let to = Vec3::new(-1.0, -0.35, 0.0).normalize();
    let mut sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(2.0);
    sun = sun.with_shadows(true);
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    scene
}

/// One map of 512 pixels that reaches 32 m: pieces of 16 cells are drawn into it with
/// posts 0.5 m apart, pieces of 64 cells with the finest.
fn config(tier: QualityTier) -> RenderConfig {
    let cascades = CsmConfig {
        cascade_count: 1,
        shadow_distance: 32.0,
        cascade_resolution: 512,
        ..QualityTier::High.csm_config()
    };
    RenderConfig {
        terrain: Some(Detail::of(tier)),
        sun_shadows: SunShadows::Cascades(cascades),
        ..Default::default()
    }
}

/// The brightness behind the ridge after four frames at a level, in a renderer that drew
/// three frames at the level `before` first, or in a new one.
fn behind(scene: &TestScene, before: Option<QualityTier>, tier: QualityTier) -> Option<f32> {
    let first = before.unwrap_or(tier);
    let mut renderer = scene.renderer(&config(first))?;
    if before.is_some() {
        scene.shoot_with(&mut renderer, &format!("terrain_kept_sun_{first:?}"), 3);
        renderer.set_config(scene.with_light(&config(tier)));
    }
    let kind = before.map_or("new", |_| "switched");
    let name = format!("terrain_kept_sun_{tier:?}_{kind}");
    let shot = scene.shoot_with(&mut renderer, &name, 4);
    Some(luma(shot.color(BEHIND)))
}

#[test]
fn req_rnd_162_a_change_of_the_level_draws_the_maps_of_the_sun_again() {
    use QualityTier::{High, Low};
    let ground = Posts {
        cells: 128,
        spacing: 0.25,
        levels: vec![vec![[1, 1]], vec![[0, 0]]],
        height: thin_ridge,
    };
    let scene = scene(&ground.write("kept-sun"));
    let new_low = require_gpu!(behind(&scene, None, Low));
    let new_high = require_gpu!(behind(&scene, None, High));
    // The two levels differ here: only the finest posts have the ridge and its shadow.
    assert!(
        new_high < new_low * 0.85,
        "behind the ridge at High {new_high}, at Low {new_low}"
    );
    let to_high = require_gpu!(behind(&scene, Some(Low), High));
    let to_low = require_gpu!(behind(&scene, Some(High), Low));
    let same = |switched: f32, new: f32| (switched - new).abs() < 0.004;
    assert!(
        same(to_high, new_high) && same(to_low, new_low),
        "from Low to High {to_high}, a new renderer at High {new_high}; \
         from High to Low {to_low}, a new renderer at Low {new_low}"
    );
}
