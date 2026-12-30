//! Where two levels of the ground end at one line and only a third goes on (REQ-RND-161,
//! criteria 2 and 4): the finest piece meets one that is two levels wider.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{DirectionalLight, QualityTier, RenderConfig, SunShadows};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use super::posts::Posts;
use super::scene;
use crate::common::{luma, matte, require_gpu, Shot, TestScene};

/// The levels at which a piece has 16, 32 and 64 cells along a side.
const TIERS: [QualityTier; 3] = [QualityTier::Low, QualityTier::Medium, QualityTier::High];

/// Ground at 5.001 m that rises to 5.769 m and falls again every 4 m along z, from z = 8 m
/// to z = 24 m, on straight lines between: the posts 4 m apart are all at 5.001 m, and the
/// posts between them are not on the line between two of those.
fn zigzag([_, z]: [i32; 2]) -> f32 {
    if !(32..=96).contains(&z) {
        return 5.001;
    }
    let along = (z - 32) % 16;
    5.001 + 0.096 * along.min(16 - along) as f32
}

/// Tiles of 128 cells with posts 0.25 m, 1 m and 4 m apart. The tile of the finest posts
/// and the tile of the 1 m posts both end at x = 128 m, where only the 4 m posts go on.
/// With `beyond`, the 1 m posts go on there too: the border that was always closed.
fn ground(beyond: bool) -> Posts {
    let middle = if beyond {
        vec![[0, 0], [1, 0]]
    } else {
        vec![[0, 0]]
    };
    Posts {
        cells: 128,
        spacing: 0.25,
        levels: vec![vec![[3, 0]], middle, vec![[0, 0]]],
        height: zigzag,
    }
}

fn at(tier: QualityTier) -> RenderConfig {
    RenderConfig {
        terrain: Some(Detail::of(tier)),
        ..Default::default()
    }
}

/// The pixels of the part of the picture that shows the border which show the red plane
/// under the ground.
fn reds_at_the_border(shot: &Shot) -> usize {
    let part = (60..420).flat_map(|x| (83..145).map(move |y| (x, y)));
    let red = |pixel: &image::Rgba<u8>| pixel.0[0] > 150 && pixel.0[1] < 90 && pixel.0[2] < 90;
    part.filter(|(x, y)| red(shot.image.get_pixel(*x, *y)))
        .count()
}

// REQ-RND-161, criterion 4
#[test]
fn req_rnd_161_the_ground_has_no_gap_where_two_levels_end_at_one_line() {
    // From over the 4 m posts, 4 m from the border, down onto it.
    let (eye, target) = (Vec3::new(132.0, 7.08, 18.0), Vec3::new(128.0, 5.0, 18.0));
    let mut open = Vec::new();
    for (name, beyond) in [("ends", false), ("ends-beyond", true)] {
        let folder = ground(beyond).write(name);
        let scene = scene(eye, target, &folder);
        for tier in TIERS {
            let name = format!("terrain_{name}_{tier:?}");
            let shot = require_gpu!(scene.shoot(&name, &at(tier), 2));
            let reds = reds_at_the_border(&shot);
            if reds > 0 {
                open.push(format!("{name}: {reds} pixels show the plane under it"));
            }
        }
    }
    assert!(open.is_empty(), "{open:#?}");
}

/// The brightness of a slab under the finest ground, 2.75 m from the border and a metre
/// under it, where the sun shines only if the ground over the border is open. The eye is
/// under the ground too. Without a terrain setting no ground is drawn at all.
fn under_the_border(folder: &str, terrain: Option<Detail>, name: &str) -> Option<f32> {
    let slab = Vec3::new(125.25, 4.0, 18.0);
    let mut scene = TestScene::new(Vec3::new(122.0, 4.7, 18.0), slab);
    let ground = scene.doc.spawn("Ground");
    ground.component("Terrain", &Terrain::new(folder)).build();
    let size = Vec3::new(2.0, 0.2, 2.0);
    scene.cube(slab - Vec3::Y * 0.1, size, matte(0.5, 0.5, 0.5));
    // The sun 27 degrees over the horizon, from over the 4 m posts.
    let to = Vec3::new(-1.0, -0.52, 0.0).normalize();
    let mut sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(2.0);
    sun = sun.with_shadows(true);
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    // One map that reaches 12 m: the finest posts are drawn into it.
    let cascades = CsmConfig {
        cascade_count: 1,
        shadow_distance: 12.0,
        cascade_resolution: 512,
        ..QualityTier::High.csm_config()
    };
    let config = RenderConfig {
        terrain,
        sun_shadows: SunShadows::Cascades(cascades),
        ..Default::default()
    };
    let shot = scene.shoot(name, &config, 3)?;
    Some(luma(shot.color(slab)))
}

// REQ-RND-161, criteria 2 and 7
#[test]
fn req_rnd_161_the_sun_does_not_shine_through_where_two_levels_end_at_one_line() {
    let ends = ground(false).write("ends-sun");
    let beyond = ground(true).write("ends-sun-beyond");
    // The reading tells sun from shadow: without the ground the slab lies in the sun.
    let open = require_gpu!(under_the_border(&ends, None, "terrain_ends_sun_open"));
    let mut apart = Vec::new();
    for tier in TIERS {
        let detail = Some(Detail::of(tier));
        let shoot = |folder: &str, kind: &str| {
            under_the_border(folder, detail, &format!("terrain_ends_sun_{kind}_{tier:?}"))
        };
        let closed = require_gpu!(shoot(&beyond, "beyond"));
        let shown = require_gpu!(shoot(&ends, "ends"));
        assert!(
            closed < open * 0.85,
            "{tier:?}: under closed ground {closed}, without ground {open}"
        );
        // As dark as under the border that was always closed, within a step of a picture.
        if (shown - closed).abs() > 0.01 {
            apart.push(format!(
                "{tier:?}: {shown} under the border, {closed} with it closed"
            ));
        }
    }
    assert!(apart.is_empty(), "{apart:#?}, without ground {open}");
}
