//! Models whose coarse level does not lie where the finest does.

use super::*;

/// The triangles in the nearest map of the sun around the origin, of a model whose finest level is
/// around `fine` and whose coarse one around `coarse`. A shadow map draws the coarse one.
fn in_the_nearest_map(fine: Vec3, coarse: Vec3) -> Option<u64> {
    let mut two = model(&[level(32, RED), level(16, RED)], &[0.5]);
    for (node, place) in two.nodes.iter_mut().zip([fine, coarse]) {
        node.transform = Mat4::from_translation(place).to_cols_array_2d();
    }
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(at_once(1.0))
    };
    let mut renderer = scene(two, &[Vec3::ZERO], &config)?;
    Some(frame(&mut renderer).sun_maps[0].triangles)
}

// REQ-RND-018, criterion 5, and REQ-RND-155, criterion 6
#[test]
fn req_rnd_018_a_coarse_level_is_in_the_map_that_its_own_box_touches() {
    let reach = QualityTier::High.csm_config().reaches()[0];
    let (inside, outside) = (Vec3::X * (reach - 4.0), Vec3::X * (reach + 4.0));
    let Some(comes_in) = in_the_nearest_map(outside, inside) else {
        return;
    };
    assert_eq!(comes_in, triangles(16), "the coarse level reaches in");
    assert_eq!(
        in_the_nearest_map(inside, outside),
        Some(0),
        "it lies beside"
    );
}
