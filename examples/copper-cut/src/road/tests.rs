//! The road is the survey: its points are where the tables have them.

use glam::DVec3;

use super::{
    parts, recovery, rows, to_survey, to_world, walls, Course, FIRST_DRIVE, RUNOFF, STATIONS,
};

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
    let course = Course::first_drive();
    let road = &course.road;
    // The first drive and its straight are 820 m of the survey. The curve of the engine
    // through its points is a little longer.
    let length = road.line.length();
    assert!((820.0..821.0).contains(&length), "{length}");
    assert!((course.surveyed(length) - 820.0).abs() < 1.0e-6);
    // The end of the first drive is where the table has it.
    let end = DVec3::new(-67.8995, 29.2298, 378.147);
    let found = to_survey(road.frame(course.at(FIRST_DRIVE)).centre);
    assert!(found.distance(end) < 1.0e-3, "{found}");
    assert!((course.surveyed(course.at(304.0)) - 304.0).abs() < 1.0e-9);
    // 6.6 m wide at the start and 7 m at 420 m.
    assert!((road.width_at(0.0) - 6.6).abs() < 1.0e-9);
    assert!((road.width_at(course.at(FIRST_DRIVE)) - 7.0).abs() < 1.0e-3);
}

#[test]
fn the_two_parts_meet_at_420_m() {
    let [first, after] = parts();
    let end = first.frame(first.line.length());
    let start = after.frame(0.0);
    assert!(end.centre.distance(start.centre) < 1.0e-9);
    let along = end.forward.dot(start.forward);
    assert!(along > 0.999, "{along}");
}

#[test]
fn the_wall_of_the_survey_stands_at_the_right_of_the_road_from_278_m_to_312_m() {
    let course = Course::first_drive();
    let outward = |point: DVec3| {
        let place = course.road.place_of(point, None);
        course.road.frame(place.station).right * place.right.signum()
    };
    let (positions, indices) = walls(&outward);
    // 69 rows of four points, and three faces of two triangles between two rows.
    assert_eq!((positions.len(), indices.len()), (69 * 4, 68 * 18));
    for (row, points) in positions.as_chunks::<4>().0.iter().enumerate() {
        let foot = glam::Vec3::from(points[1]).as_dvec3();
        let place = course.road.place_of(foot, None);
        let surveyed = course.surveyed(place.station);
        let wanted = 278.0 + 0.5 * row as f64;
        assert!((surveyed - wanted).abs() < 0.2, "{surveyed}");
        // Its inner face is beyond the right edge of the asphalt, and its back further.
        let half = course.road.width_at(place.station) / 2.0;
        let beyond = place.right - half;
        assert!(beyond > 0.5 && beyond < 1.2, "{beyond}");
        let back = glam::Vec3::from(points[2]).as_dvec3();
        let back = course.road.place_of(back, None);
        assert!((back.right - place.right - 0.4).abs() < 0.02);
    }
}

#[test]
fn the_road_leaves_along_plus_z_and_its_first_bend_goes_left() {
    let road = Course::first_drive().road;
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
    let course = Course::first_drive();
    let road = &course.road;
    for station in [2.5, 100.0, 304.0, 420.0] {
        let pose = recovery(station);
        let place = road.place_of(pose.position.as_dvec3(), None);
        let surveyed = course.surveyed(place.station);
        assert!((surveyed - station).abs() < 0.3, "{surveyed} for {station}");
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
