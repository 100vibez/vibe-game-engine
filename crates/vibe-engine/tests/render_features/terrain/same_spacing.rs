//! Where the picture and the map of the sun have the ground with the same posts, it lies in the map
//! where it is (REQ-RND-161, criterion 7): how near the eye is says nothing about it where the
//! terrain has no finer posts.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::terrain::Detail;
use vibe_engine::renderer::{DirectionalLight, QualityTier, RenderConfig, SunShadows};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use super::posts::Posts;
use crate::common::{luma, matte, require_gpu, TestScene};

/// The light on the top of a slab 0.9 m under level ground, which takes the sun from it, in a
/// terrain with these tiles of 0.25 m. The posts over the slab are 1 m apart.
fn under_the_ground(fine: Vec<[i32; 2]>, shadows: bool) -> Option<f32> {
    let name = format!("same-spacing-{}-{shadows}", fine.len());
    let posts = Posts {
        cells: 128,
        spacing: 0.25,
        levels: vec![fine, vec![[0, 0]]],
        height: |_| 5.0,
    };
    let top = Vec3::new(44.0, 4.1, 44.0);
    let mut scene = TestScene::new(Vec3::new(44.0, 4.9, 39.0), top);
    let ground = scene.doc.spawn("Ground");
    let ground = ground.component("Terrain", &Terrain::new(posts.write(&name)));
    ground.build();
    let (at, size) = (Vec3::new(44.0, 4.0, 44.0), Vec3::new(4.0, 0.2, 4.0));
    scene.cube(at, size, matte(0.5, 0.5, 0.5));
    let to = Vec3::new(-0.2, -1.0, 0.0).normalize();
    let mut sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(2.0);
    sun = sun.with_shadows(shadows);
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    let cascades = CsmConfig {
        cascade_count: 1,
        shadow_distance: 32.0,
        cascade_resolution: 2048,
        ..QualityTier::High.csm_config()
    };
    let config = RenderConfig {
        terrain: Some(Detail::of(QualityTier::High)),
        sun_shadows: SunShadows::Cascades(cascades),
        ..Default::default()
    };
    let shot = scene.shoot(&format!("terrain_{name}"), &config, 3)?;
    Some(luma(shot.color(top)))
}

// REQ-RND-161, criterion 7
#[test]
fn req_rnd_161_a_finer_tile_far_away_does_not_sink_the_ground_in_a_map_of_the_sun() {
    // A tile 32 m wide whose nearest corner is 73 m from the slab.
    let far = vec![[3, 3]];
    let open = require_gpu!(under_the_ground(far.clone(), false));
    let alone = require_gpu!(under_the_ground(Vec::new(), true));
    let beside = require_gpu!(under_the_ground(far, true));
    assert!(
        alone < 0.8 * open,
        "{alone} in the shade, {open} without it"
    );
    assert!(
        (alone - beside).abs() < 0.004,
        "{alone} alone, {beside} with a finer tile far away"
    );
}
