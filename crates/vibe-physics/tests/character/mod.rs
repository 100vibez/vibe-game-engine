//! What the tests of the character controller share.
#![allow(dead_code)]

use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

use crate::common::steps;

/// The radius of the capsule of the test character.
pub const RADIUS: f32 = 0.3;
/// Half the length of the straight part of the capsule: the character is 1.8 m tall.
pub const HALF_HEIGHT: f32 = 0.6;
/// The skin of the default character.
pub const SKIN: f32 = 0.02;
/// The height of the centre of a character that stands on ground at height zero.
pub const STANDING: f32 = HALF_HEIGHT + RADIUS + SKIN;

/// A static floor whose top is at height zero.
pub fn floor(app: &mut App) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ))
}

/// A static box with its centre and half-extents.
pub fn block(app: &mut App, centre: Vec3, half: Vec3) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(centre),
        RigidBodyType::Static,
        Collider::cuboid(half.x, half.y, half.z),
    ))
}

/// A static ramp, 10 m long along X and 10 m wide, that rises towards +X by `degrees`. Its
/// top starts at height zero at x = 1.
pub fn ramp(app: &mut App, degrees: f32) -> Entity {
    let angle = degrees.to_radians();
    let thickness = 0.1;
    let centre = Vec3::new(
        1.0 + 5.0 * angle.cos() + thickness * angle.sin(),
        5.0 * angle.sin() - thickness * angle.cos(),
        0.0,
    );
    let transform = Transform::from_position(centre).with_rotation(Quat::from_rotation_z(angle));
    app.world_mut().spawn((
        transform,
        RigidBodyType::Static,
        Collider::cuboid(5.0, thickness, 5.0),
    ))
}

/// Where the centre of a character is that stands on a ramp of `ramp`, `along` metres up it.
pub fn on_ramp(degrees: f32, along: f32) -> Vec3 {
    let angle = degrees.to_radians();
    let on = Vec3::new(1.0 + along * angle.cos(), along * angle.sin(), 0.0);
    on + Vec3::new(-angle.sin(), angle.cos(), 0.0) * (RADIUS + 0.02) + Vec3::Y * HALF_HEIGHT
}

/// A character with the default settings, its centre at `at`.
pub fn character(app: &mut App, at: Vec3) -> Entity {
    character_with(app, at, CharacterController::default())
}

/// A character with the given settings, its centre at `at`.
pub fn character_with(app: &mut App, at: Vec3, controller: CharacterController) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        controller,
        CharacterMotion::default(),
    ))
}

/// Sets the velocity with which a character walks.
pub fn walk(app: &mut App, character: Entity, walk: Vec3) {
    let world = app.world_mut();
    let mut motion = world
        .get_mut::<CharacterMotion>(character)
        .expect("the character has a motion");
    motion.walk = walk;
}

/// Asks a character to jump.
pub fn jump(app: &mut App, character: Entity) {
    let world = app.world_mut();
    let mut motion = world
        .get_mut::<CharacterMotion>(character)
        .expect("the character has a motion");
    motion.jump = true;
}

/// Where a character is: the position of its `Transform`.
pub fn place(app: &App, character: Entity) -> Vec3 {
    let transform = app.world().get::<Transform>(character);
    transform.expect("the character has a transform").position
}

/// The state that the controller wrote.
pub fn state(app: &App, character: Entity) -> CharacterState {
    let state = app.world().get::<CharacterState>(character);
    *state.expect("the controller wrote a state")
}

/// Runs `count` steps, and gives the place of the character after each.
pub fn track(app: &mut App, character: Entity, count: u32) -> Vec<Vec3> {
    (0..count)
        .map(|_| {
            steps(app, 1);
            place(app, character)
        })
        .collect()
}

/// A floor and a character that stands on it at the origin, after it settled.
pub fn standing() -> (App, Entity) {
    let mut app = crate::common::app();
    floor(&mut app);
    let character = character(&mut app, Vec3::new(0.0, STANDING, 0.0));
    steps(&mut app, 10);
    (app, character)
}
