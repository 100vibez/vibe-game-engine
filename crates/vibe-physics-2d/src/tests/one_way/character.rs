//! Characters and colliders that are solid from one side only (REQ-PHYS-031).

use glam::Vec2;
use vibe_core::ecs::Entity;
use vibe_core::App;

use super::super::character::{
    character, character_with, floor, jump, motion, place, standing, state, track, walk, STANDING,
};
use super::super::{app, steps};
use super::{line, platform};
use crate::{CharacterController, CharacterMotion, CharacterState, PassOneWay};

/// A floor, a one-way platform whose top is at y = 2.1, and a character that stands on it.
fn on_a_platform() -> (App, Entity, Entity, Entity) {
    let mut app = app();
    let floor = floor(&mut app);
    let platform = platform(&mut app, Vec2::new(0.0, 2.0), Vec2::new(3.0, 0.1));
    let character = character(&mut app, Vec2::new(0.0, 2.1 + STANDING + 1.0));
    steps(&mut app, 60);
    (app, character, platform, floor)
}

#[test]
fn req_phys_031_a_character_lands_on_a_one_way_platform_and_stands_on_it() {
    let (app, character, platform, _) = on_a_platform();

    assert!((place(&app, character).y - 2.1 - STANDING).abs() < 0.01);
    let state = state(&app, character);
    assert!(state.grounded, "{state:?}");
    assert_eq!(state.ground, Some(platform));
}

#[test]
fn req_phys_031_a_character_jumps_through_from_below_and_lands_on_top() {
    let mut app = app();
    floor(&mut app);
    // A line at y = 1, through the body of the standing character.
    let platform = line(&mut app, 1.0);
    let controller = CharacterController {
        jump_height: 1.5,
        ..CharacterController::default()
    };
    let character = character_with(&mut app, Vec2::new(0.0, STANDING), controller);
    steps(&mut app, 10);
    jump(&mut app, character);

    let path = track(&mut app, character, 120);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max);
    assert!((top - STANDING - 1.5).abs() < 0.02, "{top}");
    assert!((path[119].y - 1.0 - STANDING).abs() < 0.01, "{}", path[119]);
    assert_eq!(state(&app, character).ground, Some(platform));
}

#[test]
fn req_phys_031_a_character_walks_through_from_the_side() {
    let (mut app, character) = standing();
    // A platform from x = 1 to 3 on the floor, higher than the steps the character climbs.
    platform(&mut app, Vec2::new(2.0, 0.3), Vec2::new(1.0, 0.3));
    walk(&mut app, character, Vec2::new(4.0, 0.0));

    let path = track(&mut app, character, 90);

    assert!((path[89].x - 6.0).abs() < 0.06, "{}", path[89]);
    for at in &path {
        assert!((at.y - STANDING).abs() < 0.01, "{at}");
    }
}

#[test]
fn req_phys_031_a_fast_character_passes_from_below_and_is_held_from_above() {
    let mut app = app();
    let platform = line(&mut app, 0.0);
    // Ten times the gravity: up at 60 m/s through the line, 18 m higher, and down onto it
    // at up to 60 m/s, a metre in a step.
    let controller = CharacterController {
        gravity_scale: 10.0,
        ..CharacterController::default()
    };
    let character = character_with(&mut app, Vec2::new(0.0, -5.0), controller);
    let throw = CharacterState {
        vertical_speed: 60.0,
        ..CharacterState::default()
    };
    app.world_mut().insert(character, throw);

    let path = track(&mut app, character, 180);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max);
    assert!(top > 10.0, "{top}");
    assert!((path[179].y - STANDING).abs() < 0.01, "{}", path[179]);
    let state = state(&app, character);
    assert!(state.grounded, "{state:?}");
    assert_eq!(state.ground, Some(platform));
}

#[test]
fn req_phys_031_a_character_drops_through_when_the_game_asks() {
    let (mut app, character, _, floor) = on_a_platform();
    motion(&mut app, character).drop = true;

    steps(&mut app, 1);

    let asked = app.world().get::<CharacterMotion>(character).copied();
    assert_eq!(asked.map(|motion| motion.drop), Some(false));
    assert!(!state(&app, character).grounded);
    steps(&mut app, 90);
    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    let state = state(&app, character);
    assert!(state.grounded, "{state:?}");
    assert_eq!(state.ground, Some(floor));
}

#[test]
fn req_phys_031_a_drop_on_ground_that_is_solid_from_every_side_does_nothing() {
    let (mut app, character) = standing();
    motion(&mut app, character).drop = true;

    steps(&mut app, 30);

    assert!((place(&app, character).y - STANDING).abs() < 1.0e-4);
    assert!(state(&app, character).grounded);
    let asked = app.world().get::<CharacterMotion>(character).copied();
    assert_eq!(asked.map(|motion| motion.drop), Some(false));
}

#[test]
fn req_phys_031_a_character_with_pass_one_way_drops_through() {
    let (mut app, character, _, floor) = on_a_platform();
    app.world_mut().insert(character, PassOneWay);

    steps(&mut app, 90);

    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    assert_eq!(state(&app, character).ground, Some(floor));
}
