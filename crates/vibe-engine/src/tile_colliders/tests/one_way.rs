//! Tiles that are platforms solid from above only (REQ-PHYS-031, criterion 8).

use glam::Vec2;
use vibe_physics_2d::{OneWay, Velocity};

use super::{app, colliders, grid, place, segments, spawn_body, spawn_layer, steps, HALF};
use crate::tile_colliders::TileColliders;

/// A platform two tiles thick and four wide, whose top is at y = 4, with its upper left
/// corner at 0, 4.
const PLATFORM: &str = "0 0 0 0
                        0 0 0 0";

#[test]
fn req_phys_031_one_way_tiles_are_their_upper_edges_and_hold_from_above_only() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(PLATFORM), Vec2::new(0.0, 4.0));
    let mut colliders_of = app.world_mut().get_mut::<TileColliders>(layer);
    colliders_of.as_mut().expect("the layer").one_way = true;
    // Thrown up from under the platform at 20 a second, under a gravity of 30: it rises
    // 6.7, its feet to over the top of the platform.
    let from_below = spawn_body(&mut app, Vec2::new(1.0, 0.0));
    app.world_mut()
        .insert(from_below, Velocity::new(Vec2::new(0.0, 20.0), 0.0));
    let from_above = spawn_body(&mut app, Vec2::new(3.0, 6.0));
    steps(&mut app, 1);

    assert_eq!(
        segments(&mut app, layer),
        vec![(Vec2::ZERO, Vec2::new(4.0, 0.0))]
    );
    for (entity, _) in colliders(&mut app, layer) {
        assert_eq!(app.world().get::<OneWay>(entity), Some(&OneWay::default()));
    }

    steps(&mut app, 90);

    for body in [from_below, from_above] {
        let at = place(&app, body);
        assert!((at.y - 4.0 - HALF.y).abs() < 0.01, "{at}");
    }
}
