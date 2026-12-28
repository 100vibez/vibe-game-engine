//! The road is the survey: its points are where the tables have them.

use glam::DVec3;

use super::{first_drive, recovery, rows, to_survey, to_world, FIRST_DRIVE, RUNOFF, STATIONS};

#[test]
fn the_tables_are_read_whole() {
    let rows = rows(STATIONS);
    assert_eq!(rows.len(), 4801);
    assert_eq!(
        (rows[0].station, rows[0].half, rows[4800].station),
        (0.0, 3.3, 2400.0)
    );
    let runoff = self::rows(RUNOFF);
    assert_eq!(
        (runoff.len(), runoff[0].station, runoff[799].station),
        (800, 420.5, 820.0)
    );
}

#[test]
fn the_road_goes_through_the_points_of_the_survey() {
    let road = first_drive();
    // The first drive and its straight: 820 m.
    assert!(
        (road.line.length() - 820.0).abs() < 0.05,
        "{}",
        road.line.length()
    );
    // The end of the first drive, as the table has it, to a few millimetres: the stations
    // of the road are along its own line.
    let end = DVec3::new(-67.8995, 29.2298, 378.147);
    let found = to_survey(road.frame(FIRST_DRIVE).centre);
    assert!(found.distance(end) < 0.02, "{found}");
    // 6.6 m wide at the start and 7 m at 420 m.
    assert!((road.width_at(0.0) - 6.6).abs() < 1.0e-9);
    assert!((road.width_at(FIRST_DRIVE) - 7.0).abs() < 1.0e-3);
}

#[test]
fn the_road_leaves_along_plus_z_and_its_first_bend_goes_left() {
    let road = first_drive();
    let start = road.frame(0.0);
    assert!(start.forward.z > 0.99, "{}", start.forward);
    // The survey has +X at the right; the world of this game has it at the left.
    assert!(start.right.x < -0.99, "{}", start.right);
    assert_eq!(
        to_world(DVec3::new(1.0, 2.0, 3.0)),
        DVec3::new(-1.0, 2.0, 3.0)
    );
    // At 100 m the survey is 19.8 m to the left of where it began.
    let left = to_survey(road.frame(101.45).centre).x;
    assert!((left + 19.8).abs() < 0.3, "{left}");
    // The bank at 101 m is 5 degrees and lifts the right edge: the outside of a left bend.
    let banked = road.frame(101.45);
    assert!(
        banked.right.y > 0.08 && banked.right.y < 0.09,
        "{}",
        banked.right.y
    );
}

#[test]
fn a_car_is_put_back_in_the_right_lane_with_its_nose_along_the_road() {
    let road = first_drive();
    for station in [2.5, 100.0, 304.0, 420.0] {
        let pose = recovery(station);
        let place = road.place_of(pose.position.as_dvec3(), None);
        assert!(
            (place.station - station).abs() < 0.6,
            "{} for {station}",
            place.station
        );
        assert!(
            (place.right - 1.65).abs() < 0.02,
            "{} m to the right",
            place.right
        );
        assert!(
            (0.0..0.15).contains(&place.height),
            "{} m over the road",
            place.height
        );
        let along = pose
            .forward()
            .as_dvec3()
            .dot(road.frame(place.station).forward);
        assert!(along > 0.999, "{along}");
        assert!(pose.up().y > 0.98);
    }
}
