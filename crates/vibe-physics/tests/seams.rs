//! A body slides past the seams of a cooked mesh whatever other edges its triangles have,
//! and the mesh stays solid (REQ-PHYS-047, issue #1725).

mod common;
mod wall;

use vibe_physics::prelude::*;
use wall::*;

#[test]
fn req_phys_047_a_leaning_box_slides_past_a_seam_of_a_wall_that_has_a_top() {
    let cases = [
        ("the tube, the box leaning", tube(&[0, 1, 2, 3]), true),
        ("the tube, the box level", tube(&[0, 1, 2, 3]), false),
        (
            "face and back without top and bottom, leaning",
            tube(&[1, 3]),
            true,
        ),
        ("the face and the top, leaning", tube(&[2, 3]), true),
        ("the face alone, leaning", tube(&[3]), true),
    ];
    for (name, wall, leaning) in cases {
        let lost = lost(cooked(wall), leaning);
        println!("{name}: lost {lost:.3} m/s in three steps");
        assert!(lost.abs() < 0.1, "{name}: the box lost {lost} m/s");
    }
}

#[test]
fn req_phys_047_no_fold_at_the_top_of_a_face_stops_a_box_at_its_seams() {
    // The face with a strip at its top and one at its bottom, folded back by each angle:
    // the library alone lets the box pass up to 42.5 degrees and stops it from 45 on.
    for degrees in [0.0_f32, 15.0, 30.0, 42.5, 45.0, 60.0, 75.0, 90.0, 120.0] {
        let lost = lost(cooked(folded(degrees)), true);
        println!("a fold of {degrees} degrees: lost {lost:.3} m/s in three steps");
        assert!(
            lost.abs() < 0.1,
            "a fold of {degrees} degrees: lost {lost} m/s"
        );
    }
}

/// A ball of 0.1 m goes straight into the face at `speed`, its middle under the top edge by
/// 0.3 m to 1 mm, from four distances, so that the step in which it arrives differs.
fn the_face_stops_a_ball(speed: f32, continuous: bool) {
    let all = [0, 1, 2, 3];
    for from in [2.0_f32, 2.03, 2.11, 2.27] {
        for over in [-0.3_f32, -0.05, -0.01, -0.001] {
            let shot = (speed, from, over);
            let behind = through(tube(&all), Collider::sphere(0.1), shot, continuous);
            let told = format!("continuous {continuous}, {shot:?}: {behind} m behind");
            assert!(behind < 0.0, "{told}");
        }
    }
}

#[test]
fn req_phys_047_a_wall_of_cooked_triangles_stays_solid() {
    let all = [0, 1, 2, 3];
    for speed in [10.0_f32, 20.0, 30.0, 45.0, 60.0] {
        the_face_stops_a_ball(speed, false);
        the_face_stops_a_ball(speed, true);
    }
    // A box of the size of the shell of a car, its middle at the height of the top edge.
    for speed in [15.0_f32, 30.0, 45.0] {
        let shell = Collider::cuboid(1.104, 0.546, 2.180_5);
        let behind = through(tube(&all), shell, (speed, 5.0, 0.0), false);
        assert!(
            behind < -1.0,
            "the box at {speed} m/s: {behind} m behind the face"
        );
    }
}
