//! Tests of the camera.

use glam::Mat3;

use super::*;

#[test]
fn the_eye_waits_for_the_parts_of_the_car() {
    let mut chase = Chase::default();
    assert_eq!(chase.now(Some(true)), View::Seat);
    chase.choose(View::Low);
    chase.heading = Vec3::X;
    // The parts of the seat are still on: the eye stays there for that frame.
    assert_eq!(chase.now(Some(true)), View::Seat);
    assert_eq!(chase.heading, Vec3::X, "and no change keeps where it was");
    assert_eq!(chase.now(Some(false)), View::Low);
    assert_eq!(chase.heading, Vec3::ZERO, "a change forgets where it was");
    // Two views from outside have the same parts.
    chase.choose(View::Near);
    assert_eq!(chase.now(Some(false)), View::Near);
    // A car without models has no parts to wait for.
    chase.choose(View::Seat);
    assert_eq!(chase.now(None), View::Seat);
}

#[test]
fn a_choice_leaves_a_fixed_eye_and_names_the_view() {
    let mut chase = Chase {
        fixed: Some(CHECKS[0].eye()),
        ..Chase::default()
    };
    chase.choose(View::Far);
    assert_eq!((chase.fixed, chase.view()), (None, View::Far));
    assert!((chase.named - NAMED).abs() < 1.0e-6);
}

/// The driver of a car at a station of the survey, as the camera sees it.
fn seen(body: Pose, station: f64) -> Seen {
    Seen {
        entity: vibe_engine::ecs::World::new().spawn((Transform::default(),)),
        body,
        velocity: Vec3::ZERO,
        station: Some(station),
        seat: None,
    }
}

/// The eye of the driver, and the length of a frame.
fn driver() -> (OnBody, f32) {
    match View::Seat.mount() {
        Mount::Body(eye) => (eye, 1.0 / 60.0),
        other => panic!("the seat is on the body, not {other:?}"),
    }
}

/// A body that rides `over` metres over the road at a station, its nose along the road
/// and its floor along the surface.
fn riding(course: &Course, station: f64, over: f64) -> Pose {
    let frame = course.road.frame(station);
    let axes = Mat3::from_cols(
        frame.right.as_vec3(),
        frame.up.as_vec3(),
        -frame.forward.as_vec3(),
    );
    Pose {
        position: (frame.centre + frame.up * over).as_vec3(),
        rotation: Quat::from_mat3(&axes),
    }
}

#[test]
fn the_eye_of_the_seat_stays_at_its_point_of_the_body_on_the_climb() {
    let course = Course::first_drive();
    let (driver, frame_time) = driver();
    let mut chase = Chase::default();
    let (mut worst, mut climbed) = (0.0_f32, 0.0_f32);
    // 25 m/s at 60 frames a second, from 30 m to 400 m of the road.
    let mut before = None;
    for frame in 0..888 {
        let station = 30.0 + f64::from(frame) * 25.0 / 60.0;
        let car = riding(&course, station, 0.3);
        let point = car.position + car.rotation * SEAT.0;
        let eye = chase.on_the_body(&driver, 1.0, &seen(car, station), &course, frame_time);
        worst = worst.max((eye - point).length());
        climbed = climbed.max(before.map_or(0.0, |y: f32| (point.y - y).abs()));
        before = Some(point.y);
    }
    assert!(
        climbed * 60.0 > 1.0,
        "the road climbs: {climbed} m in a frame"
    );
    assert!(worst < 0.001, "the eye is {worst} m from its point");
}

#[test]
fn the_eye_of_the_seat_follows_a_shock_in_its_time() {
    let course = Course::first_drive();
    let (driver, frame_time) = driver();
    let mut chase = Chase::default();
    let low = riding(&course, 100.0, 0.3);
    let high = riding(&course, 100.0, 0.33);
    let under = |eye: Vec3| (high.position + high.rotation * SEAT.0 - eye).length();
    chase.on_the_body(&driver, 1.0, &seen(low, 100.0), &course, frame_time);
    // The body is 30 mm higher at once: the eye is a third of the way after a frame,
    // and there to a millimetre after 0.15 s.
    let first = under(chase.on_the_body(&driver, 1.0, &seen(high, 100.0), &course, frame_time));
    assert!(
        (0.018..0.022).contains(&first),
        "{first} m under after a frame"
    );
    let mut last = first;
    for _ in 0..8 {
        last = under(chase.on_the_body(&driver, 1.0, &seen(high, 100.0), &course, frame_time));
    }
    assert!(last < 0.001, "{last} m under after 0.15 s");
}
