//! A character pushes dynamic bodies (REQ-PHYS-023), and sensors notice it (REQ-PHYS-020).
#![cfg(feature = "3d")]

mod character;
mod common;

use character::*;
use common::*;
use glam::Vec3;
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{resource, App, Phase, Transform};
use vibe_physics::prelude::*;

/// A character that stands at the origin and a dynamic box of 1 m, 1.5 m in front of it.
fn before_a_box(controller: CharacterController, density: f32) -> (App, Entity, Entity) {
    let mut app = app();
    floor(&mut app);
    let character = character_with(&mut app, Vec3::new(0.0, STANDING, 0.0), controller);
    let crate_ = app.world_mut().spawn((
        Transform::from_xyz(1.5, 0.5, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5).with_density(density),
    ));
    steps(&mut app, 30);
    (app, character, crate_)
}

/// How far the box went while the character walked 2 m/s towards it for two seconds.
fn pushed(controller: CharacterController, density: f32) -> (f32, App, Entity) {
    let (mut app, character, crate_) = before_a_box(controller, density);
    let start = body_position(&app, crate_);
    walk(&mut app, character, Vec3::new(2.0, 0.0, 0.0));
    steps(&mut app, 120);
    let moved = body_position(&app, crate_) - start;
    (moved.x, app, character)
}

#[test]
fn req_phys_023_a_character_pushes_a_dynamic_box_in_front_of_it() {
    let (moved, app, character) = pushed(CharacterController::default(), 1.0);

    // It reaches the box after 0.68 m, and walks 3.32 m more. The box keeps in front of it
    // for at least 90 % of that.
    assert!(moved > 0.9 * 3.32, "{moved}");
    assert!(
        place(&app, character).x < 1.5 + moved - 0.5,
        "the box stays in front"
    );
}

#[test]
fn req_phys_023_a_heavier_box_is_pushed_less_far() {
    let (light, ..) = pushed(CharacterController::default(), 1.0);
    let (heavy, ..) = pushed(CharacterController::default(), 1000.0);

    assert!(heavy < 0.6 * light, "{light} {heavy}");
}

#[test]
fn req_phys_023_a_character_without_mass_pushes_nothing() {
    let controller = CharacterController {
        mass: 0.0,
        ..CharacterController::default()
    };
    let (moved, app, character) = pushed(controller, 1.0);

    assert!(moved.abs() < 0.01, "{moved}");
    let stop = 1.0 - RADIUS - 0.02;
    assert!((place(&app, character).x - stop).abs() < 0.01);
}

/// The pairs that started touching, as the game hears them.
#[derive(Default)]
struct Heard(Vec<CollisionStarted>);
resource!(Heard);

fn hear(mut started: EventReader<CollisionStarted>, mut heard: ResMut<Heard>) {
    heard.0.extend(started.read().cloned());
}

#[test]
fn req_phys_020_a_character_walks_through_a_sensor_and_the_sensor_notices_it() {
    let (mut app, character) = standing();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    // A sensor without a body, as a plate on the floor or the exit of a level.
    let sensor = app.world_mut().spawn((
        Transform::from_xyz(2.0, 1.0, 0.0),
        Collider::cuboid(0.5, 1.0, 2.0).sensor(),
    ));
    walk(&mut app, character, Vec3::new(2.0, 0.0, 0.0));

    steps(&mut app, 120);

    assert!(place(&app, character).x > 3.5, "it is not stopped");
    let heard = &app.world().resource::<Heard>().0;
    let pair = |event: &CollisionStarted| {
        let entities = [event.entity_a, event.entity_b];
        entities.contains(&character) && entities.contains(&sensor)
    };
    assert_eq!(
        heard.iter().filter(|event| pair(event)).count(),
        1,
        "{heard:?}"
    );
}
