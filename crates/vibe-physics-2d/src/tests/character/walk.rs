//! A character in 2D walks, stops at walls, climbs steps and slopes up to its limits, and
//! pushes boxes (REQ-PHYS-030, criteria 1 to 3 and 5).

use glam::Vec2;
use vibe_core::Transform;

use super::super::steps;
use super::{
    block, character, floor, on_ramp, place, ramp, standing, state, track, walk, RADIUS, STANDING,
};
use crate::{Collider, ColliderShape, RigidBodyType};

#[test]
fn req_phys_030_a_character_walks_on_flat_ground_at_the_wanted_velocity() {
    let (mut app, character) = standing();
    let start = place(&app, character);
    walk(&mut app, character, Vec2::new(4.0, 0.0));

    let path = track(&mut app, character, 60);

    let moved = path[59] - start;
    assert!((moved.x - 4.0).abs() < 0.04, "{moved}");
    for at in &path {
        assert!((at.y - STANDING).abs() < 0.01, "{at}");
    }
    let state = state(&app, character);
    assert!(state.grounded);
    assert!(
        state.velocity.abs_diff_eq(Vec2::new(4.0, 0.0), 0.01),
        "{state:?}"
    );
}

#[test]
fn req_phys_030_the_vertical_part_of_the_wanted_velocity_is_not_used() {
    let (mut app, character) = standing();
    walk(&mut app, character, Vec2::new(0.0, 5.0));

    let path = track(&mut app, character, 30);

    for at in &path {
        assert!(at.abs_diff_eq(Vec2::new(0.0, STANDING), 0.01), "{at}");
    }
}

#[test]
fn req_phys_030_a_wall_stops_a_character_at_its_skin() {
    let (mut app, character) = standing();
    // A wall whose face towards the origin is at x = 2.
    block(&mut app, Vec2::new(2.5, 2.0), Vec2::new(0.5, 2.0));
    walk(&mut app, character, Vec2::new(4.0, 0.0));

    let path = track(&mut app, character, 120);

    let stop = 2.0 - RADIUS - 0.02;
    for at in &path {
        assert!(at.x <= stop + 1.0e-3, "{at}");
    }
    let last = path[119];
    assert!((last.x - stop).abs() < 0.01, "{last}");
    assert!((last.y - STANDING).abs() < 0.01, "{last}");
}

/// Where a character that walks 2 m/s for two seconds towards a step of this height, 1 m
/// away, ends up, from where it stood.
fn after_a_step_of(height: f32) -> Vec2 {
    let (mut app, character) = standing();
    let half = Vec2::new(2.5, height / 2.0);
    block(&mut app, Vec2::new(1.0 + 2.5, height / 2.0), half);
    walk(&mut app, character, Vec2::new(2.0, 0.0));
    steps(&mut app, 120);
    place(&app, character) - Vec2::new(0.0, STANDING)
}

#[test]
fn req_phys_030_a_character_climbs_a_step_lower_than_its_limit() {
    for height in [0.1, 0.2, 0.28] {
        let end = after_a_step_of(height);
        assert!((end.y - height).abs() < 0.01, "{height}: {end}");
        assert!(end.x > 3.5, "{height}: {end}");
    }
}

#[test]
fn req_phys_030_a_character_does_not_climb_a_step_higher_than_its_limit() {
    for height in [0.32, 0.5] {
        let end = after_a_step_of(height);
        assert!(end.y.abs() < 0.01, "{height}: {end}");
        assert!(end.x < 1.0 - RADIUS, "{height}: {end}");
    }
}

#[test]
fn req_phys_030_a_character_walks_up_and_down_stairs() {
    // Ten steps 0.18 m high and 0.28 m deep, then a landing.
    let (mut app, character) = standing();
    for step in 0..10 {
        let height = 0.18 * (step + 1) as f32;
        let x = 1.0 + 0.28 * step as f32 + 2.5;
        block(
            &mut app,
            Vec2::new(x, height / 2.0),
            Vec2::new(2.5, height / 2.0),
        );
    }
    walk(&mut app, character, Vec2::new(1.5, 0.0));

    let up = track(&mut app, character, 180);

    let top = up[179];
    assert!((top.y - STANDING - 1.8).abs() < 0.01, "{top}");
    walk(&mut app, character, Vec2::new(-1.5, 0.0));
    let mut grounded = Vec::new();
    for _ in 0..180 {
        steps(&mut app, 1);
        grounded.push(state(&app, character).grounded);
    }
    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    assert!(grounded.iter().all(|&on| on), "{grounded:?}");
}

/// How high a character that walks 3 m/s up a ramp for three seconds gets.
fn rise_on_a_ramp_of(degrees: f32) -> f32 {
    let (mut app, character) = standing();
    ramp(&mut app, degrees);
    walk(&mut app, character, Vec2::new(3.0, 0.0));
    steps(&mut app, 180);
    place(&app, character).y - STANDING
}

#[test]
fn req_phys_030_a_character_walks_up_a_slope_below_its_limit_and_not_above_it() {
    for degrees in [20.0, 40.0] {
        let rise = rise_on_a_ramp_of(degrees);
        assert!(rise > 2.0, "{degrees}: {rise}");
    }
    for degrees in [50.0, 60.0] {
        let rise = rise_on_a_ramp_of(degrees);
        assert!(rise < 0.15, "{degrees}: {rise}");
    }
}

#[test]
fn req_phys_030_a_character_stands_on_a_gentle_slope_and_slides_down_a_steep_one() {
    for (degrees, slides) in [(30.0, false), (60.0, true)] {
        let mut app = super::super::app();
        floor(&mut app);
        ramp(&mut app, degrees);
        let character = character(&mut app, on_ramp(degrees, 3.0));
        steps(&mut app, 10);
        let start = place(&app, character).y;
        steps(&mut app, 30);
        let fall = place(&app, character).y - start;
        let state = state(&app, character);
        if slides {
            assert!(fall < -0.5, "{degrees}: {fall}");
            assert!(!state.grounded && state.sliding, "{state:?}");
        } else {
            assert!(fall.abs() < 0.01, "{degrees}: {fall}");
            assert!(state.grounded && !state.sliding, "{state:?}");
        }
    }
}

/// Where a box of 1 × 1 with this density is after a character walked into it at 2 m/s for
/// two seconds, and where the character is.
fn pushed_box(density: f32, mass: f32) -> (Vec2, Vec2) {
    let mut app = super::super::app();
    floor(&mut app);
    let controller = crate::CharacterController {
        mass,
        ..Default::default()
    };
    let character = super::character_with(&mut app, Vec2::new(0.0, STANDING), controller);
    let pushed = app.world_mut().spawn((
        Transform::from_xyz(1.5, 0.5, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5).with_density(density),
    ));
    steps(&mut app, 10);
    walk(&mut app, character, Vec2::new(2.0, 0.0));
    steps(&mut app, 120);
    let at = app.world().get::<Transform>(pushed).expect("the box");
    (at.position.truncate(), place(&app, character))
}

#[test]
fn req_phys_030_a_character_pushes_a_box_by_its_mass() {
    // The character reaches the box after 0.68 m, and walks 3.32 m more.
    let (light, character) = pushed_box(1.0, 100.0);
    assert!(light.x - 1.5 > 0.9 * 3.32, "{light}");
    assert!(light.x > character.x, "{light} {character}");
    let (held, character) = pushed_box(1.0, 0.0);
    assert!((held.x - 1.5).abs() < 0.01, "{held}");
    assert!(
        (character.x - (1.0 - RADIUS - 0.02)).abs() < 0.01,
        "{character}"
    );
}

#[test]
fn req_phys_030_a_box_character_walks_along_a_floor_of_segments() {
    // The character of `examples/platformer`, 10 × 14 pixels of 1/16, at 6 tiles a second
    // over a floor of three pieces that meet, as an outline of tiles has.
    let mut app = super::super::app();
    let ends = [[-2.0, 4.0], [4.0, 10.0], [10.0, 30.0]];
    let segments = ends.map(|[a, b]| [Vec2::new(a, 0.0), Vec2::new(b, 0.0)]);
    let shape = ColliderShape::Segments {
        segments: segments.to_vec(),
    };
    app.world_mut()
        .spawn((Transform::IDENTITY, Collider::new(shape)));
    let half = Vec2::new(5.0 / 16.0, 7.0 / 16.0);
    let character = app.world_mut().spawn((
        Transform::from_xyz(0.0, half.y + 0.02, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::cuboid(half.x, half.y),
        crate::CharacterController::default(),
        crate::CharacterMotion::walking(Vec2::new(6.0, 0.0)),
    ));

    let path = track(&mut app, character, 180);

    let step = 6.0 / 60.0;
    for pair in path.windows(2) {
        let moved = pair[1].x - pair[0].x;
        assert!((moved - step).abs() < 1.0e-3, "{pair:?}");
        assert!((pair[1].y - half.y - 0.02).abs() < 1.0e-3, "{pair:?}");
    }
    assert!(state(&app, character).grounded);
}

#[test]
fn req_phys_030_a_stationary_rider_does_not_gain_3d_carry() {
    let mut app = super::super::app();
    let deck = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.1, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::cuboid(2.0, 0.1),
    ));
    let rider = character(&mut app, Vec2::Y * STANDING);
    steps(&mut app, 30);
    let start = place(&app, rider);
    for _ in 0..60 {
        app.world_mut()
            .get_mut::<Transform>(deck)
            .expect("deck")
            .position
            .x += 1.0 / 60.0;
        steps(&mut app, 1);
        assert_eq!(state(&app, rider).ground, Some(deck));
        assert!((place(&app, rider).x - start.x).abs() <= 1e-4);
    }
}
