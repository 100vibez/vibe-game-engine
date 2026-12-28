//! Points along a line beside a road (REQ-ASSET-041).

use std::f64::consts::TAU;

use glam::DVec3;

use crate::road::{CentreLine, Keys, Road, SectionPoint};

/// A level road of 100 m along -Z that is 8 m wide.
fn straight() -> Road {
    let ends = [DVec3::ZERO, DVec3::new(0.0, 0.0, -100.0)];
    Road::level(CentreLine::through(&ends, false).expect("a line"), 8.0)
}

/// A level closed road of 12 m width around a circle of 100 m. Its right edge is outside.
fn ring() -> Road {
    let point = |index: usize| {
        let angle = TAU * index as f64 / 48.0;
        DVec3::new(100.0 * angle.cos(), 0.0, -100.0 * angle.sin())
    };
    let points: Vec<DVec3> = (0..48).map(point).collect();
    Road::level(CentreLine::through(&points, true).expect("a circle"), 12.0)
}

// REQ-ASSET-041, criterion 1
#[test]
fn req_asset_041_points_beside_a_straight_road_are_as_far_apart_as_asked() {
    let posts = straight().along_edge(&SectionPoint::right(0.85, 0.0), 2.0, 10.0);

    // From 10 m to the end, every 2 m: 46 posts, 0.85 m outside the right edge.
    assert_eq!((posts.frames.len(), posts.spacing), (46, 2.0));
    for (index, frame) in posts.frames.iter().enumerate() {
        let wanted = DVec3::new(4.85, 0.0, -10.0 - 2.0 * index as f64);
        assert!(frame.centre.distance(wanted) < 1.0e-9, "{index}: {frame:?}");
        assert!((posts.stations[index] + wanted.z).abs() < 1.0e-9);
        assert!(frame.forward.distance(DVec3::NEG_Z) < 1.0e-9);
        assert!(frame.right.distance(DVec3::X) < 1.0e-9);
        assert!(frame.up.distance(DVec3::Y) < 1.0e-9);
    }
}

// REQ-ASSET-041, criterion 2
#[test]
fn req_asset_041_points_around_a_bend_are_apart_by_their_own_line() {
    let road = ring();
    let length = road.line.length();
    let apart = |points: &[crate::road::RoadFrame]| -> Vec<f64> {
        let next = |index: usize| points[(index + 1) % points.len()].centre;
        let gap = |index: usize| points[index].centre.distance(next(index));
        (0..points.len()).map(gap).collect()
    };

    // Outside, a metre beyond the edge, the line is 107 m from the middle of the ring and
    // inside 93 m: 336 posts and 292, where the middle line of the road has room for 314.
    let outside = road.along_edge(&SectionPoint::right(1.0, 0.0), 2.0, 0.0);
    let inside = road.along_edge(&SectionPoint::left(1.0, 0.0), 2.0, 0.0);
    assert_eq!((outside.frames.len(), inside.frames.len()), (336, 292));
    assert_eq!((length / 2.0).round(), 314.0);
    // Every post is as far from the next as the last one is from the first: the spacing
    // was fitted, by less than a centimetre.
    for posts in [&outside, &inside] {
        assert!((posts.spacing - 2.0).abs() < 0.01, "{}", posts.spacing);
        for gap in apart(&posts.frames) {
            assert!((gap - posts.spacing).abs() < 0.0005, "{gap}");
        }
    }
    // Outside, 2 m of the line are 1.87 m of the road.
    let step = outside.stations[1] - outside.stations[0];
    assert!((step - 2.0 / 1.07).abs() < 0.005, "{step}");
}

// REQ-ASSET-041, criterion 3
#[test]
fn req_asset_041_points_begin_where_asked_on_a_closed_road() {
    let road = ring();
    let posts = road.along_edge(&SectionPoint::right(0.0, 0.5), 2.4, -1.2);

    // The first one is 1.2 m before the start line, half a metre over the edge.
    let length = road.line.length();
    assert!((posts.stations[0] - (length - 1.2)).abs() < 1.0e-9);
    let frame = road.frame(-1.2);
    let wanted = frame.centre + frame.right * 6.0 + frame.up * 0.5;
    assert!(posts.frames[0].centre.distance(wanted) < 1.0e-9);
    // The stations go once around and no further.
    assert!(posts
        .stations
        .iter()
        .all(|station| (0.0..length).contains(station)));
}

// REQ-ASSET-041, criterion 4
#[test]
fn req_asset_041_a_point_faces_along_its_own_line_where_the_road_gets_wider() {
    let mut road = straight();
    road.width = Keys::new(vec![(0.0, 8.0), (100.0, 12.0)]).expect("keys");
    let posts = road.along_edge(&SectionPoint::right(0.0, 0.0), 2.0, 0.0);

    // The right edge goes 2 m out in 100 m, and the posts follow it, 2 m apart along it.
    let along = DVec3::new(2.0, 0.0, -100.0).normalize();
    for (index, frame) in posts.frames.iter().enumerate() {
        let wanted = DVec3::new(4.0, 0.0, 0.0) + along * (2.0 * index as f64);
        assert!(frame.centre.distance(wanted) < 1.0e-6, "{index}: {frame:?}");
        assert!(frame.forward.distance(along) < 1.0e-6);
        assert!(frame.right.dot(frame.forward).abs() < 1.0e-12);
        assert!(frame.up.distance(DVec3::Y) < 1.0e-9);
    }
    assert_eq!(posts.frames.len(), 51);
}

// REQ-ASSET-041, criterion 5
#[test]
fn req_asset_041_a_frame_can_stand_upright_and_gives_its_turn() {
    // A road that climbs 1 in 5 and leans by 30 degrees.
    let ends = [DVec3::ZERO, DVec3::new(0.0, 20.0, -100.0)];
    let mut road = Road::level(CentreLine::through(&ends, false).expect("a line"), 8.0);
    road.bank = Keys::constant(30.0);
    let frame = road.frame(50.0);
    assert!(frame.up.y < 0.86);

    // Upright: at the same place, with up as the up of the world and forward level.
    let upright = frame.upright();
    assert_eq!(upright.centre, frame.centre);
    assert!(upright.up.distance(DVec3::Y) < 1.0e-12);
    assert!(upright.forward.distance(DVec3::NEG_Z) < 1.0e-12);
    assert!(upright.right.distance(DVec3::X) < 1.0e-12);

    // The turn brings the axes of the engine onto the frame.
    let turn = frame.turn();
    assert!((turn * DVec3::X).distance(frame.right) < 1.0e-12);
    assert!((turn * DVec3::Y).distance(frame.up) < 1.0e-12);
    assert!((turn * DVec3::NEG_Z).distance(frame.forward) < 1.0e-12);
}

// REQ-ASSET-041, criterion 12
#[test]
fn req_asset_041_points_between_two_stations_stand_at_both_and_are_the_same_way_apart() {
    let beside = SectionPoint::right(0.85, 0.0);
    // An open road: from 10 m to 30 m and 2 m apart are ten bays, with a post at each end.
    let posts = straight().along_edge_between(&beside, 2.0, 10.0, 30.0);
    assert_eq!(posts.frames.len(), 11);
    assert!((posts.spacing - 2.0).abs() < 1.0e-9);
    assert!(
        (posts.stations[0] - 10.0).abs() < 1.0e-9 && (posts.stations[10] - 30.0).abs() < 1.0e-9
    );
    // 21 m are not a whole number of bays of 2 m: ten of 2.1 m.
    let posts = straight().along_edge_between(&beside, 2.0, 10.0, 31.0);
    assert_eq!(posts.frames.len(), 11);
    assert!((posts.spacing - 2.1).abs() < 1.0e-9 && (posts.stations[10] - 31.0).abs() < 1.0e-9);

    // A closed road, from 1.2 m after its start around to 1.2 m before it: no post on the
    // start, and a bay of its own is left over it.
    let road = ring();
    let length = road.line.length();
    let posts = road.along_edge_between(&beside, 2.0, 1.2, -1.2);
    let (first, last) = (posts.stations[0], posts.stations[posts.stations.len() - 1]);
    assert!((first - 1.2).abs() < 1.0e-9 && (last - (length - 1.2)).abs() < 1.0e-9);
    assert!((posts.spacing - 2.0).abs() < 0.01);
    for pair in posts.frames.windows(2) {
        let apart = pair[0].centre.distance(pair[1].centre);
        // A chord of the ring is shorter than its arc by less than a hundredth of a mm.
        assert!((apart - posts.spacing).abs() < 5.0e-4, "{apart}");
    }
    // The bay over the start is the other stretch, asked for the other way round.
    let over = road.along_edge_between(&beside, 5.0, -1.2, 1.2);
    assert_eq!(over.frames.len(), 2);
    assert!(
        over.frames[0]
            .centre
            .distance(posts.frames[posts.frames.len() - 1].centre)
            < 1.0e-9
    );
    assert!(over.frames[1].centre.distance(posts.frames[0].centre) < 1.0e-9);
}

#[test]
fn nothing_is_asked_for_without_a_spacing() {
    let posts = straight().along_edge(&SectionPoint::right(0.0, 0.0), 0.0, 0.0);
    assert!(posts.frames.is_empty() && posts.stations.is_empty());
}
