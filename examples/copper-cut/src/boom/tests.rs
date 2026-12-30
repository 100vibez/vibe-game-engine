//! Tests of the rigs, the look and the boom.

use super::*;

#[test]
fn the_rig_of_the_drive_is_where_its_sheet_has_it() {
    let (rest, fast) = (NEAR.at(0.0), NEAR.at(45.0));
    assert_eq!((rest.back, rest.up, rest.view), (5.60, 2.05, 55.0));
    assert_eq!((fast.back, fast.up, fast.view), (5.60, 2.05, 60.0));
    assert!((NEAR.at(15.0).view - 57.5).abs() < 1.0e-5);
    // Where each rig is from a car whose nose is along -Z, and how far it looks down.
    let eyes = [
        (&NEAR, Vec3::new(0.0, 2.05, 5.60), 6.0),
        (&FAR, Vec3::new(0.0, 4.60, 10.50), 10.0),
        (
            &FRONT,
            Vec3::new(2.40, 1.10, -5.20),
            0.5_f32.atan2(5.727).to_degrees(),
        ),
    ];
    for (rig, place, looks_down) in eyes {
        let (eye, aim) = rig.at(0.0).boom(Vec3::NEG_Z, (0.0, 0.0), &Look::default());
        assert!(eye.distance(place) < 1.0e-5, "{eye}");
        let level = (eye - aim).with_y(0.0).length();
        let down = (eye.y - aim.y).atan2(level).to_degrees();
        assert!((down - looks_down).abs() < 0.02, "{down} of {looks_down}");
    }
}

#[test]
fn on_a_hill_the_camera_keeps_its_height_over_the_road_under_it() {
    // The road is 0.5 m lower behind the car and 0.9 m higher where the camera looks.
    let (eye, aim) = NEAR
        .at(0.0)
        .boom(Vec3::NEG_Z, (-0.5, 0.9), &Look::default());
    assert!((eye.y - 1.55).abs() < 1.0e-5);
    assert!((aim.y - (NEAR.at(0.0).aim + 0.9)).abs() < 1.0e-5);
}

#[test]
fn what_is_seen_ahead_is_kept_until_the_car_is_there() {
    for rate in [60.0_f32, 144.0] {
        let mut ahead = Ahead::default();
        assert!((ahead.see(0.4, 1.0 / rate) - 0.4).abs() < 1.0e-6);
        // A trunk is seen in one frame. It is there in 0.3 s, and then it is passed.
        let frames = |seconds: f32| (seconds * rate) as u32;
        for _ in 0..frames(SOON) {
            assert!((ahead.see(1.0, 1.0 / rate) - 0.4).abs() < 1.0e-6);
        }
        for _ in 0..frames(0.07) {
            ahead.see(1.0, 1.0 / rate);
        }
        assert!((ahead.see(1.0, 1.0 / rate) - 1.0).abs() < 1.0e-6);
    }
}

#[test]
fn a_look_goes_around_the_car_and_returns() {
    let mut look = Look::default();
    // The mouse 300 units to the right with a button held: 86 degrees to the right.
    look.step(Some((300.0, 0.0)), 0, 1.0 / 60.0);
    assert!((look.yaw - 1.5).abs() < 1.0e-5);
    // The camera is then at the left of the car and looks over it to its right.
    let (eye, aim) = NEAR.at(0.0).boom(Vec3::NEG_Z, (0.0, 0.0), &look);
    assert!(eye.x < -5.5 && aim.x > 12.0, "{eye} {aim}");
    assert!((eye.y - 2.05).abs() < 1.0e-5);
    // Let go, it is back within a degree after a second and a half.
    for _ in 0..90 {
        look.step(None, 0, 1.0 / 60.0);
    }
    assert!(look.yaw.abs() < 0.01, "{}", look.yaw);
    // A key looks to a side in a third of a second, and both keys behind.
    for _ in 0..30 {
        look.step(None, -1, 1.0 / 60.0);
    }
    assert!((look.yaw + std::f32::consts::FRAC_PI_2).abs() < 0.15);
    for _ in 0..40 {
        look.step(None, 2, 1.0 / 60.0);
    }
    assert!((look.yaw.abs() - std::f32::consts::PI).abs() < 0.1);
    // Up and down have their ends.
    look.step(Some((0.0, 1.0e4)), 0, 1.0 / 60.0);
    assert!((look.pitch - TILT.1).abs() < 1.0e-6);
}
