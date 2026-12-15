//! A character in 2D falls, lands, follows the ground and jumps (REQ-PHYS-030, criterion 4).

use glam::Vec2;
use vibe_core::ecs::Entity;
use vibe_core::App;

use super::super::steps;
use super::{
    block, character_with, floor, jump, on_ramp, place, ramp, state, track, walk, HALF_HEIGHT,
    RADIUS, STANDING,
};
use crate::{CharacterController, CharacterMotion};

/// A floor and a character whose centre is `height` over where it stands.
fn over_the_floor(height: f32, controller: CharacterController) -> (App, Entity, Entity) {
    let mut app = super::super::app();
    let floor = floor(&mut app);
    let at = Vec2::new(0.0, STANDING + height);
    let character = character_with(&mut app, at, controller);
    (app, character, floor)
}

#[test]
fn req_phys_030_a_character_falls_with_gravity_and_lands_on_the_ground() {
    let (mut app, character, floor) = over_the_floor(2.0, CharacterController::default());

    let path = track(&mut app, character, 30);

    let fallen = STANDING + 2.0 - path[29].y;
    let expected = 0.5 * 9.81 * 0.25;
    assert!((fallen - expected).abs() < 0.01 * expected, "{fallen}");
    let falling = state(&app, character);
    assert!(!falling.grounded, "{falling:?}");
    assert!((falling.vertical_speed + 9.81 * 0.5).abs() < 0.01);

    let path = track(&mut app, character, 90);

    for at in &path {
        assert!(at.y >= STANDING - 0.01, "{at}");
    }
    assert!((path[89].y - STANDING).abs() < 0.01, "{}", path[89]);
    let landed = state(&app, character);
    assert!(landed.grounded && !landed.sliding, "{landed:?}");
    assert_eq!(landed.vertical_speed, 0.0);
    assert_eq!(landed.ground, Some(floor));
    assert_eq!(landed.velocity, Vec2::ZERO);
}

/// The highest that a standing character gets after a jump, over where it stood.
fn top_of_a_jump(controller: CharacterController) -> (f32, App, Entity) {
    let (mut app, character, _) = over_the_floor(0.0, controller);
    steps(&mut app, 10);
    jump(&mut app, character);

    let path = track(&mut app, character, 120);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max);
    (top - STANDING, app, character)
}

#[test]
fn req_phys_030_a_jump_reaches_the_jump_height_and_lands() {
    for height in [0.5, 1.0, 1.5] {
        let controller = CharacterController {
            jump_height: height,
            ..CharacterController::default()
        };
        let (top, app, character) = top_of_a_jump(controller);
        assert!((top - height).abs() < 0.01 * height, "{height}: {top}");
        let motion = app.world().get::<CharacterMotion>(character).copied();
        assert_eq!(motion.map(|motion| motion.jump), Some(false));
        assert!((place(&app, character).y - STANDING).abs() < 0.01);
        assert!(state(&app, character).grounded);
    }
}

#[test]
fn req_phys_030_a_ceiling_stops_a_jump() {
    let (mut app, character, _) = over_the_floor(0.0, CharacterController::default());
    // The ceiling is 0.5 m over the head of the character.
    let head = STANDING + HALF_HEIGHT + RADIUS;
    block(
        &mut app,
        Vec2::new(0.0, head + 0.5 + 0.5),
        Vec2::new(5.0, 0.5),
    );
    steps(&mut app, 10);
    jump(&mut app, character);

    let path = track(&mut app, character, 60);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max) - STANDING;
    assert!(top <= 0.5 && top > 0.45, "{top}");
    assert!((path[59].y - STANDING).abs() < 0.01, "{}", path[59]);
}

#[test]
fn req_phys_030_a_character_follows_the_ground_down_within_the_snap_distance() {
    // Down a ramp of 30 degrees at 8 m/s the ground drops by 7.7 cm in a step.
    for (snap, stays) in [(0.3, true), (0.0, false)] {
        let controller = CharacterController {
            snap_to_ground: snap,
            ..CharacterController::default()
        };
        let mut app = super::super::app();
        floor(&mut app);
        ramp(&mut app, 30.0);
        let character = character_with(&mut app, on_ramp(30.0, 6.0), controller);
        steps(&mut app, 10);
        walk(&mut app, character, Vec2::new(-8.0, 0.0));

        let mut grounded = Vec::new();
        for _ in 0..20 {
            steps(&mut app, 1);
            grounded.push(state(&app, character).grounded);
        }

        assert_eq!(grounded.iter().all(|&on| on), stays, "{snap}: {grounded:?}");
    }
}

#[test]
fn req_phys_030_a_character_walks_off_a_ledge_and_falls() {
    let mut app = super::super::app();
    floor(&mut app);
    // A platform 2 m high whose edge is at x = 1.
    block(&mut app, Vec2::new(-4.0, 1.0), Vec2::new(5.0, 1.0));
    let at = Vec2::new(0.0, STANDING + 2.0);
    let character = character_with(&mut app, at, CharacterController::default());
    steps(&mut app, 10);
    walk(&mut app, character, Vec2::new(2.0, 0.0));

    let mut lowest_in_the_air = f32::MAX;
    for _ in 0..90 {
        steps(&mut app, 1);
        if !state(&app, character).grounded {
            lowest_in_the_air = lowest_in_the_air.min(place(&app, character).y);
        }
    }

    assert!(lowest_in_the_air < STANDING + 1.0, "{lowest_in_the_air}");
    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    assert!(state(&app, character).grounded);
}
