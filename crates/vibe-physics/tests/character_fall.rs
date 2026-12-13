//! A character falls with gravity, lands, follows the ground and jumps (REQ-PHYS-022).
#![cfg(feature = "3d")]

mod character;
mod common;

use character::*;
use common::*;
use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::App;
use vibe_physics::prelude::*;

/// A floor and a character whose centre is `height` over where it stands.
fn over_the_floor(height: f32, controller: CharacterController) -> (App, Entity) {
    let mut app = app();
    floor(&mut app);
    let at = Vec3::new(0.0, STANDING + height, 0.0);
    let character = character_with(&mut app, at, controller);
    (app, character)
}

/// How far a body falls from rest in `seconds` under `gravity`.
fn fall_in(seconds: f32, gravity: f32) -> f32 {
    0.5 * gravity * seconds * seconds
}

#[test]
fn req_phys_022_a_character_falls_with_the_gravity_of_the_configuration() {
    let (mut app, character) = over_the_floor(5.0, CharacterController::default());

    steps(&mut app, 30);

    let fallen = STANDING + 5.0 - place(&app, character).y;
    let expected = fall_in(0.5, 9.81);
    assert!((fallen - expected).abs() < 0.01 * expected, "{fallen}");
    let state = state(&app, character);
    assert!(!state.grounded, "{state:?}");
    assert!(
        (state.vertical_speed + 9.81 * 0.5).abs() < 0.01,
        "{state:?}"
    );
}

#[test]
fn req_phys_022_the_gravity_scale_of_the_controller_multiplies_gravity() {
    let controller = CharacterController {
        gravity_scale: 2.0,
        ..CharacterController::default()
    };
    let (mut app, character) = over_the_floor(5.0, controller);
    app.world_mut().resource_mut::<PhysicsConfig>().gravity = Vec3::new(0.0, -5.0, 0.0);

    steps(&mut app, 30);

    let fallen = STANDING + 5.0 - place(&app, character).y;
    let expected = fall_in(0.5, 10.0);
    assert!((fallen - expected).abs() < 0.01 * expected, "{fallen}");
}

#[test]
fn req_phys_022_a_falling_character_lands_and_stands_on_the_ground() {
    let (mut app, character) = over_the_floor(2.0, CharacterController::default());

    let path = track(&mut app, character, 120);

    for at in &path {
        assert!(at.y >= STANDING - 0.01, "{at}");
    }
    assert!((path[119].y - STANDING).abs() < 0.01, "{}", path[119]);
    let state = state(&app, character);
    assert!(state.grounded && !state.sliding, "{state:?}");
    assert_eq!(state.vertical_speed, 0.0);
    assert!(state.ground.is_some(), "{state:?}");
}

#[test]
fn req_phys_022_a_character_that_stands_is_grounded_on_what_it_stands_on() {
    let mut app = app();
    let ground = floor(&mut app);
    let character = character(&mut app, Vec3::new(0.0, STANDING, 0.0));

    steps(&mut app, 5);

    let state = state(&app, character);
    assert!(state.grounded, "{state:?}");
    assert_eq!(state.ground, Some(ground));
    assert_eq!(state.velocity, Vec3::ZERO);
    assert_eq!(place(&app, character), Vec3::new(0.0, STANDING, 0.0));
}

/// The highest that a standing character gets after a jump, over where it stood.
fn top_of_a_jump(controller: CharacterController) -> (f32, App, Entity) {
    let (mut app, character) = over_the_floor(0.0, controller);
    steps(&mut app, 10);
    jump(&mut app, character);

    let path = track(&mut app, character, 120);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max);
    (top - STANDING, app, character)
}

#[test]
fn req_phys_022_a_jump_reaches_the_jump_height() {
    for height in [0.5, 1.0, 1.5] {
        let controller = CharacterController {
            jump_height: height,
            ..CharacterController::default()
        };
        let (top, ..) = top_of_a_jump(controller);
        assert!((top - height).abs() < 0.01 * height, "{height}: {top}");
    }
}

#[test]
fn req_phys_022_after_a_jump_the_character_lands_and_the_request_is_used_up() {
    let (_, app, character) = top_of_a_jump(CharacterController::default());

    let motion = app.world().get::<CharacterMotion>(character).copied();
    assert_eq!(motion.map(|motion| motion.jump), Some(false));
    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    assert!(state(&app, character).grounded);
}

#[test]
fn req_phys_022_a_jump_asked_for_in_the_air_is_dropped() {
    let (mut app, character) = over_the_floor(3.0, CharacterController::default());
    steps(&mut app, 10);
    let speed = state(&app, character).vertical_speed;
    jump(&mut app, character);

    steps(&mut app, 1);

    let state = state(&app, character);
    assert!(state.vertical_speed < speed, "{state:?}");
    let motion = app.world().get::<CharacterMotion>(character).copied();
    assert_eq!(motion.map(|motion| motion.jump), Some(false));
}

#[test]
fn req_phys_022_a_ceiling_stops_a_jump() {
    let (mut app, character) = over_the_floor(0.0, CharacterController::default());
    // The ceiling is 0.5 m over the head of the character.
    let head = STANDING + HALF_HEIGHT + RADIUS;
    block(
        &mut app,
        Vec3::new(0.0, head + 0.5 + 0.5, 0.0),
        Vec3::new(5.0, 0.5, 5.0),
    );
    steps(&mut app, 10);
    jump(&mut app, character);

    let path = track(&mut app, character, 60);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max) - STANDING;
    assert!(top <= 0.5, "{top}");
    assert!(top > 0.45, "{top}");
    // It falls back at once, and does not stay under the ceiling.
    assert!((path[59].y - STANDING).abs() < 0.01, "{}", path[59]);
}

#[test]
fn req_phys_022_a_character_follows_the_ground_down_within_the_snap_distance() {
    // Down a ramp of 30 degrees at 8 m/s the ground drops by 7.7 cm in a step. A snap of
    // 0.3 m follows it; without a snap the character leaves the ground.
    for (snap, stays) in [(0.3, true), (0.0, false)] {
        let controller = CharacterController {
            snap_to_ground: snap,
            ..CharacterController::default()
        };
        let mut app = app();
        floor(&mut app);
        ramp(&mut app, 30.0);
        let character = character_with(&mut app, on_ramp(30.0, 6.0), controller);
        steps(&mut app, 10);
        walk(&mut app, character, Vec3::new(-8.0, 0.0, 0.0));

        let mut grounded = Vec::new();
        for _ in 0..20 {
            steps(&mut app, 1);
            grounded.push(state(&app, character).grounded);
        }

        assert_eq!(grounded.iter().all(|&on| on), stays, "{snap}: {grounded:?}");
    }
}

#[test]
fn req_phys_022_a_character_walks_off_a_ledge_and_falls() {
    let mut app = app();
    floor(&mut app);
    // A platform 2 m high whose edge is at x = 1.
    block(
        &mut app,
        Vec3::new(-4.0, 1.0, 0.0),
        Vec3::new(5.0, 1.0, 5.0),
    );
    let character = character(&mut app, Vec3::new(0.0, STANDING + 2.0, 0.0));
    steps(&mut app, 10);
    walk(&mut app, character, Vec3::new(2.0, 0.0, 0.0));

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

#[test]
fn req_phys_022_nothing_moves_while_the_simulation_is_paused() {
    let (mut app, character) = over_the_floor(3.0, CharacterController::default());
    app.world_mut().resource_mut::<PhysicsConfig>().paused = true;
    walk(&mut app, character, Vec3::new(2.0, 0.0, 0.0));

    steps(&mut app, 30);

    assert_eq!(place(&app, character), Vec3::new(0.0, STANDING + 3.0, 0.0));
}
