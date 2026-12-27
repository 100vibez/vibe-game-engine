//! A centre line through points, its stations, its frames, and the place of a point on a
//! road (REQ-ASSET-037).

use std::f64::consts::TAU;

use glam::DVec3;

use super::*;

/// A closed line through `count` points of a level circle of `radius` around the origin.
/// It starts at +X and goes on to -Z: to the left, seen from above.
fn circle(radius: f64, count: usize) -> CentreLine {
    let point = |index: usize| {
        let angle = TAU * index as f64 / count as f64;
        DVec3::new(radius * angle.cos(), 0.0, -radius * angle.sin())
    };
    let points: Vec<DVec3> = (0..count).map(point).collect();
    CentreLine::through(&points, true).expect("a circle")
}

/// An open line that climbs to the north-east in a bend.
fn climb() -> CentreLine {
    let points = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 2.0, -40.0),
        DVec3::new(15.0, 5.0, -80.0),
        DVec3::new(50.0, 7.0, -110.0),
        DVec3::new(95.0, 7.0, -120.0),
    ];
    CentreLine::through(&points, false).expect("a line")
}

fn near(have: DVec3, wanted: DVec3, by: f64) -> bool {
    (have - wanted).abs().max_element() <= by
}

#[test]
fn req_asset_037_a_straight_line_has_its_length_as_stations() {
    let points = [
        DVec3::ZERO,
        DVec3::new(0.0, 0.0, -30.0),
        DVec3::new(0.0, 0.0, -100.0),
    ];
    let line = CentreLine::through(&points, false).expect("a line");

    assert!((line.length() - 100.0).abs() < 1.0e-9, "{}", line.length());
    assert!((line.station_of_point(1) - 30.0).abs() < 1.0e-9);
    for station in [0.0, 12.5, 30.0, 77.7, 100.0] {
        let (place, forward) = line.at(station);
        assert!(
            near(place, DVec3::new(0.0, 0.0, -station), 1.0e-9),
            "{place}"
        );
        assert!(near(forward, DVec3::NEG_Z, 1.0e-12));
    }
    // An open line stays at its ends.
    assert_eq!(line.at(-5.0), line.at(0.0));
    assert_eq!(line.at(250.0), line.at(100.0));
}

#[test]
fn req_asset_037_the_line_goes_through_its_points_at_their_stations() {
    let line = climb();
    let points = [DVec3::new(0.0, 2.0, -40.0), DVec3::new(50.0, 7.0, -110.0)];
    for (index, point) in [(1, points[0]), (3, points[1])] {
        let (place, _) = line.at(line.station_of_point(index));
        assert!(near(place, point, 1.0e-9), "{place}");
    }
}

#[test]
fn req_asset_037_a_station_is_the_length_along_the_line() {
    let line = climb();
    // Summed here in pieces of a millimetre.
    let mut length = 0.0;
    let mut before = line.at(0.0).0;
    let mut station = 0.0;
    while station < 120.0 {
        station += 0.001;
        let here = line.at(station).0;
        length += here.distance(before);
        before = here;
    }
    assert!(
        (length - station).abs() < 1.0e-6,
        "{length} m at station {station}"
    );
}

#[test]
fn req_asset_037_the_direction_does_not_jump_at_a_point() {
    let line = climb();
    for index in 1..4 {
        let station = line.station_of_point(index);
        let (before, after) = (line.at(station - 1.0e-6).1, line.at(station + 1.0e-6).1);
        assert!(
            near(before, after, 1.0e-6),
            "{before} and {after} at point {index}"
        );
    }
}

#[test]
fn req_asset_037_a_closed_line_goes_around() {
    let line = circle(100.0, 48);
    let length = line.length();
    // 48 points make the circle to a part in ten thousand.
    assert!((length - TAU * 100.0).abs() < 0.05, "{length} m");
    assert!(line.is_closed());
    assert!((line.station_of_point(48) - length).abs() < 1.0e-12);

    let (start, forward) = line.at(0.0);
    assert!(near(start, DVec3::new(100.0, 0.0, 0.0), 1.0e-12));
    assert!(near(forward, DVec3::NEG_Z, 1.0e-12));
    for station in [0.0, 17.0, 333.0] {
        let (place, forward) = line.at(station);
        let (again, forward_again) = line.at(station + length);
        assert!(near(place, again, 1.0e-9) && near(forward, forward_again, 1.0e-9));
        let (back, _) = line.at(station - length);
        assert!(near(place, back, 1.0e-9));
        assert!((place.length() - 100.0).abs() < 0.01, "{place}");
    }
    // The direction does not jump at the start.
    let (before, after) = (line.at(-1.0e-6).1, line.at(1.0e-6).1);
    assert!(near(before, after, 1.0e-6));
}

#[test]
fn req_asset_037_a_closed_line_may_repeat_its_first_point() {
    let points = [DVec3::ZERO, DVec3::X * 50.0, DVec3::new(50.0, 0.0, -50.0)];
    let mut repeated = points.to_vec();
    repeated.push(points[0]);
    let line = CentreLine::through(&points, true).expect("a triangle");
    assert_eq!(CentreLine::through(&repeated, true), Ok(line));
}

#[test]
fn req_asset_037_a_line_is_scaled_to_a_length_about_its_first_point() {
    let line = circle(100.0, 48).scaled_to(1440.0);
    assert!((line.length() - 1440.0).abs() < 1.0e-9, "{}", line.length());
    assert!(near(line.at(0.0).0, DVec3::new(100.0, 0.0, 0.0), 1.0e-12));
    // Half way around it is across a circle of 1440 m.
    let across = line.at(720.0).0.distance(line.at(0.0).0);
    assert!((across - 1440.0 / TAU * 2.0).abs() < 0.05, "{across} m");
}

#[test]
fn req_asset_037_points_that_make_no_line_are_refused() {
    let one = [DVec3::ZERO];
    assert_eq!(
        CentreLine::through(&one, false),
        Err(RoadError::TooFewPoints(1))
    );
    let two = [DVec3::ZERO, DVec3::X];
    assert_eq!(
        CentreLine::through(&two, true),
        Err(RoadError::TooFewPoints(2))
    );
    let twice = [DVec3::ZERO, DVec3::X, DVec3::X, DVec3::Z];
    assert_eq!(
        CentreLine::through(&twice, false),
        Err(RoadError::RepeatedPoint(2))
    );
    let none = [DVec3::ZERO, DVec3::new(f64::NAN, 0.0, 0.0)];
    assert_eq!(
        CentreLine::through(&none, false),
        Err(RoadError::NotANumber(1))
    );
}

#[test]
fn req_asset_037_the_frame_is_level_across_and_turned_by_the_bank() {
    let line = CentreLine::through(&[DVec3::ZERO, DVec3::new(0.0, 10.0, -100.0)], false);
    let mut road = Road::level(line.expect("a line"), 8.0);

    // Forward is -Z and up a slope of 10%: right is +X, level.
    let frame = road.frame(50.0);
    assert!(near(frame.right, DVec3::X, 1.0e-12), "{}", frame.right);
    assert!(near(frame.up, frame.right.cross(frame.forward), 1.0e-12));
    assert!(frame.up.y > 0.99 && frame.up.z > 0.09);

    // A bank of 30 degrees lifts the right edge by half of its distance from the centre.
    road.bank = Keys::constant(30.0);
    let banked = road.frame(50.0);
    assert!(
        (banked.right.dot(frame.up) - 0.5).abs() < 1.0e-12,
        "{}",
        banked.right
    );
    assert!((banked.right.dot(banked.up)).abs() < 1.0e-12);
    assert!((banked.up.dot(banked.forward)).abs() < 1.0e-12);
    assert!(near(banked.forward, frame.forward, 0.0));
}

#[test]
fn req_asset_037_bank_and_width_follow_their_keys_around_a_closed_road() {
    let line = circle(100.0, 48);
    let length = line.length();
    let road = Road {
        line,
        bank: Keys::new(vec![(100.0, 0.0), (200.0, 6.0)]).expect("keys"),
        width: Keys::new(vec![(0.0, 14.0), (length / 2.0, 11.0)]).expect("keys"),
    };
    assert!((road.bank_at(150.0) - 3.0).abs() < 1.0e-12);
    assert!((road.width_at(length * 0.75) - 12.5).abs() < 1.0e-9);
    assert!((road.width_at(-length * 0.25) - 12.5).abs() < 1.0e-9);
}

#[test]
fn req_asset_037_a_point_has_a_station_a_side_and_a_height_on_the_road() {
    let mut road = Road::level(circle(100.0, 48), 12.0);
    road.bank = Keys::constant(-5.0);
    for station in [0.0, 40.0, 311.0, 600.0] {
        let frame = road.frame(station);
        // 3 m to the right of the centre and 0.5 m over the road.
        let point = frame.centre + frame.right * 3.0 + frame.up * 0.5;
        let place = road.place_of(point, None);
        assert!(
            (place.station - station).abs() < 1.0e-6,
            "{}",
            place.station
        );
        assert!((place.right - 3.0).abs() < 1.0e-6, "{} m", place.right);
        assert!((place.height - 0.5).abs() < 1.0e-6, "{} m", place.height);
        // The same from a station that is known to be near.
        let hinted = road.place_of(point, Some((station - 2.0, 10.0)));
        assert!(
            (hinted.station - station).abs() < 1.0e-6,
            "{}",
            hinted.station
        );
    }
}

#[test]
fn req_asset_037_a_hint_keeps_the_place_on_the_deck_that_is_meant() {
    // A line that passes over itself: out along -Z, around, and back across its start
    // 6 m higher.
    let points = [
        DVec3::new(0.0, 0.0, 40.0),
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 1.0, -40.0),
        DVec3::new(40.0, 3.0, -60.0),
        DVec3::new(60.0, 5.0, -20.0),
        DVec3::new(20.0, 6.0, 0.0),
        DVec3::new(-30.0, 6.0, 0.0),
    ];
    let line = CentreLine::through(&points, false).expect("a line");
    let (low, high) = (
        line.station_of_point(1),
        line.nearest(DVec3::new(0.0, 6.0, 0.0), None),
    );
    assert!(high > low + 100.0);

    // A point 2.5 m over the lower deck is nearer to the lower one.
    let point = DVec3::new(0.0, 2.5, 0.0);
    assert!((line.nearest(point, None) - low).abs() < 0.5);
    // A vehicle that drives on the upper deck gives its last station, and stays there.
    let on_high = line.nearest(point, Some((high - 1.0, 15.0)));
    assert!(
        (on_high - high).abs() < 0.5,
        "station {on_high}, not {high}"
    );
}
