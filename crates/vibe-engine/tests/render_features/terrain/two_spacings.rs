//! Where the picture draws the ground with wider posts than the map of the sun does
//! (REQ-RND-161, criterion 7): a fine brow in the map must not shade the coarse wall behind it
//! in the picture.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{DirectionalLight, QualityTier, RenderConfig, SunShadows};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use super::posts::Posts;
use crate::common::{luma, require_gpu, Shot, TestScene};

/// The eye, before the wall and over its foot.
const EYE: Vec3 = Vec3::new(40.0, 9.0, 64.0);

/// A wall of 75 degrees, 16 m high, whose foot runs along z at x = 70 m and swings by a
/// metre, so that it lies between the posts. The finest posts are 0.5 m apart.
fn wall([x, z]: [i32; 2]) -> f32 {
    let along = (z % 10).min(10 - z % 10) as f32 / 5.0;
    let from_foot = x as f32 * 0.5 - 70.0 - along;
    4.0 + (from_foot * 3.73).clamp(0.0, 16.0)
}

/// The wall in the light of a sun 42 degrees high behind the eye, with maps of the sun or
/// without. With `block`, a body in front of the wall throws its shadow on it.
fn shot(folder: &str, shadows: bool, block: bool) -> Option<Shot> {
    let mut scene = TestScene::new(EYE, Vec3::new(72.0, 11.0, 64.0));
    let ground = scene.doc.spawn("Ground");
    ground.component("Terrain", &Terrain::new(folder)).build();
    if block {
        let (at, size) = (Vec3::new(66.0, 16.0, 64.0), Vec3::new(1.0, 4.0, 4.0));
        scene.cube(at, size, crate::common::matte(0.5, 0.5, 0.5));
    }
    let to = Vec3::new(0.74, -0.67, 0.0).normalize();
    let mut sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(2.0);
    sun = sun.with_shadows(shadows);
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    // Pieces of 16 cells: in the picture the finest posts reach 16 m, and the wall has posts
    // 1 m and 2 m apart. The map reaches 32 m, and has the finest posts.
    let cascades = CsmConfig {
        cascade_count: 1,
        shadow_distance: 32.0,
        cascade_resolution: 2048,
        ..QualityTier::High.csm_config()
    };
    let config = RenderConfig {
        terrain: Some(Detail::of(QualityTier::Low)),
        sun_shadows: SunShadows::Cascades(cascades),
        ..Default::default()
    };
    scene.shoot(
        &format!("terrain_two_spacings_{shadows}_{block}"),
        &config,
        3,
    )
}

/// Places on the face of the wall, by their height and z.
fn face() -> impl Iterator<Item = Vec3> {
    let rows = (0..12).map(|row| 6.0 + row as f32);
    rows.flat_map(|y| {
        (0..45).map(move |i| Vec3::new(70.5 + (y - 4.0) / 3.73, y, 53.0 + i as f32 * 0.5))
    })
}

// REQ-RND-161, criterion 7
#[test]
fn req_rnd_161_a_fine_brow_does_not_shade_the_coarse_wall_behind_it() {
    let posts = Posts {
        cells: 128,
        spacing: 0.5,
        levels: vec![vec![[0, 0], [1, 0], [0, 1], [1, 1]]],
        height: wall,
    };
    let folder = posts.write("two-spacings");
    let open = require_gpu!(shot(&folder, false, false));
    let shaded = require_gpu!(shot(&folder, true, false));
    let light = |shot: &Shot, place: Vec3| luma(shot.color(place));
    let all = face().count();
    let dark = face().filter(|&p| light(&shaded, p) < 0.9 * light(&open, p));
    let dark = dark.count();
    assert!(
        dark * 200 <= all,
        "{dark} of {all} places on a wall in the sun are dark"
    );
    // What stands before the wall still shades it.
    let blocked = require_gpu!(shot(&folder, true, true));
    let behind = Vec3::new(72.2, 10.6, 64.0);
    let (behind, free) = (light(&blocked, behind), light(&shaded, behind));
    assert!(
        behind < 0.8 * free,
        "{behind} behind a body, {free} without it"
    );
}
