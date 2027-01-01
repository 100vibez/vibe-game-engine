//! Wide edges where one map of the sun ends and the next one takes over (REQ-RND-173).

use vibe_engine::renderer::DebugVisualization;

use super::*;

/// How far the finest map of High reaches, for a light with its usual shadow distance.
const FIRST_REACH: f32 = 3.718_234;

/// Seen from above the middle of the maps towards the border of the finest.
fn at_the_border(config: RenderConfig) -> Option<Floor> {
    let target = Vec3::new(0.958 * FIRST_REACH, 0.0, 0.0);
    Floor::seen_from(Vec3::new(0.0, 2.52, 0.001), target, config)
}

// The finest map does not hold a thing beyond its border, and the next one does.
#[test]
fn req_rnd_173_an_edge_beyond_the_border_of_a_map_is_as_wide_as_any() {
    let floor = require_gpu!(at_the_border(high()));
    // It covers all from the border on.
    let slab = Slab {
        height: 79.98,
        thickness: 0.01,
        angle: std::f32::consts::PI,
        edge: -FIRST_REACH,
        width: 10.0,
    };
    let shares = floor.under("sun_edge_border", &[slab]);
    let row = |(place, _): &(Vec3, f32)| place.z.abs() < 0.01 && place.x > 3.2 && place.x < 4.2;
    let (mut worst, mut count) = ((0.0_f32, Vec3::ZERO), 0);
    for (place, part) in shares.all().filter(row) {
        let error = (part - slab.leaves_open(place)).abs();
        count += 1;
        if error > worst.0 {
            worst = (error, place);
        }
    }
    println!("the largest error of {count} places is {worst:?}");
    assert!(count > 40, "only {count} places");
    assert!(worst.0 < 0.05, "the largest error is {worst:?}");
}

// A map that reaches less far than an edge is wide still gives shade up to its end.
#[test]
fn req_rnd_173_the_last_map_shades_to_its_end() {
    let mut cascades = QualityTier::High.csm_config();
    cascades.shadow_distance = 0.4;
    let eye = Vec3::new(0.0, 0.15, 0.001);
    let floor = Floor::seen_from(eye, Vec3::X * 0.2, config(cascades));
    let floor = require_gpu!(floor);
    let slab = Slab {
        width: 2.0,
        ..Slab::at(0.3, 1.0)
    };
    let part = floor.under("sun_edge_short", &[slab]).at(Vec3::X * 0.35);
    println!("under the slab, 0.35 m away: {part:.4} of the sun");
    assert!(part < 0.02, "{part} of the sun under the slab");
}

// The view of the maps changes its colour where the light changes the map.
#[test]
fn req_rnd_173_the_view_of_the_maps_shows_where_a_map_ends() {
    let is_first = |edge_taps: u32, part: f32| {
        let mut cascades = QualityTier::High.csm_config();
        cascades.edge_taps = edge_taps;
        let mut config = config(cascades);
        config.debug.mode = Some(DebugVisualization::ShadowCascades);
        let mut scene = TestScene::new(Vec3::new(0.0, 2.52, 0.001), Vec3::X * FIRST_REACH * 0.9);
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true));
        let floor = Vec3::new(40.0, 0.1, 40.0);
        scene.cube(Vec3::Y * -0.05, floor, matte(0.5, 0.5, 0.5));
        let shot = scene.shoot(&format!("sun_edge_maps_{edge_taps}"), &config, 1)?;
        let colour = shot.color(Vec3::X * (part * FIRST_REACH));
        Some(colour.x > colour.y + 0.2 && colour.x > colour.z + 0.2)
    };
    let wide = require_gpu!(is_first(24, 0.80));
    assert!(wide, "the finest map ends too early");
    assert_eq!(is_first(24, 0.92), Some(false), "with wide edges");
    assert_eq!(is_first(0, 0.92), Some(true), "with the square");
}
