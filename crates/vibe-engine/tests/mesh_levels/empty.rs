//! A model whose last level is an empty node, so that it is not drawn when it is small.

use super::*;

/// Levels of 32 and 16 parts and an empty one after them.
pub(super) fn ends_empty() -> Model {
    let levels = [level(32, RED), level(16, RED), level(8, RED)];
    let mut model = model(&levels, &[0.5, 0.25]);
    model.nodes[2].mesh = None;
    model
}

// REQ-RND-155, criteria 1 and 6
#[test]
fn req_rnd_155_an_empty_last_level_takes_no_shadow_of_the_sun_away() {
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(at_once(1.0))
    };
    let Some(mut renderer) = scene(ends_empty(), &[Vec3::ZERO], &config) else {
        return;
    };
    show_at(&mut renderer, 0.51);
    let seen = frame(&mut renderer);
    assert_eq!(seen.camera.triangles, triangles(32));
    // A map shows the coarsest level that has a mesh, however small the thing is on it.
    let maps = seen.sun_maps.iter().map(|map| map.triangles);
    let maps: Vec<u64> = maps.filter(|triangles| *triangles > 0).collect();
    assert!(!maps.is_empty(), "no shadow: {:?}", seen.sun_maps);
    assert!(maps.iter().all(|map| *map == triangles(16)), "{maps:?}");
}

// REQ-RND-155, criterion 1
#[test]
fn req_rnd_155_the_camera_draws_nothing_of_an_empty_last_level() {
    let Some(mut renderer) = scene(ends_empty(), &[Vec3::ZERO], &config(at_once(1.0))) else {
        return;
    };
    let drawn = [0.51, 0.3, 0.1].map(|size| {
        show_at(&mut renderer, size);
        frame(&mut renderer).camera.triangles
    });
    assert_eq!(drawn, [triangles(32), triangles(16), 0]);
}
