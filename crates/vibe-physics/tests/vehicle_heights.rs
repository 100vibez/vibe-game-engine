//! A wheel on ground from a grid of heights (REQ-PHYS-042, criterion 14; REQ-PHYS-046). Such
//! ground has its triangles in cells, and each of them is ground or a wall by itself, as the
//! triangles of a mesh are.

mod common;
mod kart;

use common::*;
use kart::*;
use vibe_core::Transform;
use vibe_physics::prelude::*;

/// 32 by 32 cells of 0.25 m around the origin: level up to x = 0, then one column of cells
/// that rises by 0.5 m, 63 degrees, and level again.
fn step_of_heights() -> Collider {
    let heights: Vec<f32> = (0..33 * 33)
        .map(|post| if post % 33 > 16 { 0.5 } else { 0.0 })
        .collect();
    let grid = HeightGrid {
        posts: [33, 33],
        spacing: 0.25,
        heights: &heights,
        holes: &[],
    };
    Collider::heights(&grid).expect("a grid that can be a collider")
}

#[test]
fn req_phys_042_a_wall_in_a_grid_of_heights_is_not_the_ground_of_a_wheel() {
    // The middles of the two tyres on the right are 20 mm and 0 from the foot of the wall,
    // so both tyres are deep in it, and the ground under them is level.
    let mut app = app();
    app.world_mut()
        .spawn((Transform::IDENTITY, step_of_heights()));
    steps(&mut app, 1);
    // Without its shell: that would push the kart away from the wall.
    let at = Transform::from_xyz(-0.63, 0.0, 0.6);
    let entity = app.world_mut().spawn((
        at,
        RigidBodyType::Dynamic,
        mass(),
        tune(),
        VehicleDrive::default(),
    ));
    steps(&mut app, 1);
    let wheels = &state(&app, entity).wheels;
    assert_eq!(wheels.len(), 4, "wheels of the vehicle");
    for (number, wheel) in wheels.iter().enumerate() {
        let told = format!("wheel {number}: {wheel:?}");
        assert!(wheel.ground.is_some(), "{told}");
        assert!((wheel.load - REST_LOAD).abs() < 2.0, "{told}");
        assert!(wheel.travel.abs() < 1.0e-3, "{told}");
        assert!(wheel.normal.y > 0.9999, "{told}");
    }
}
