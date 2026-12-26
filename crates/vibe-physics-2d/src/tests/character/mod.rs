//! The character controller in 2D (REQ-PHYS-030): the shared code of the controller, with
//! the 2D components, against the criteria of REQ-PHYS-020 to REQ-PHYS-023. The test
//! character is the capsule of the 3D tests, 1.8 m tall with a radius of 0.3 m.

mod fall;
mod measured;
mod still;
mod walk;

use glam::{Quat, Vec2};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::steps;
use crate::{CharacterController, CharacterMotion, CharacterState, Collider, RigidBodyType};

/// The radius of the capsule of the test character.
pub(super) const RADIUS: f32 = 0.3;
/// Half the length of the straight part of the capsule: the character is 1.8 m tall.
pub(super) const HALF_HEIGHT: f32 = 0.6;
/// The height of the centre of a character that stands on ground at height zero.
pub(super) const STANDING: f32 = HALF_HEIGHT + RADIUS + 0.02;

/// A static floor whose top is at height zero.
pub(super) fn floor(app: &mut App) -> Entity {
    block(app, Vec2::new(0.0, -0.5), Vec2::new(50.0, 0.5))
}

/// A static box with its centre and half-extents.
pub(super) fn block(app: &mut App, centre: Vec2, half: Vec2) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(centre.extend(0.0)),
        RigidBodyType::Static,
        Collider::cuboid(half.x, half.y),
    ))
}

/// A static ramp, 10 m long, that rises towards +X by `degrees`. Its top starts at height
/// zero at x = 1.
pub(super) fn ramp(app: &mut App, degrees: f32) -> Entity {
    let angle = degrees.to_radians();
    let thickness = 0.1;
    let centre = Vec2::new(
        1.0 + 5.0 * angle.cos() + thickness * angle.sin(),
        5.0 * angle.sin() - thickness * angle.cos(),
    );
    let transform =
        Transform::from_position(centre.extend(0.0)).with_rotation(Quat::from_rotation_z(angle));
    app.world_mut().spawn((
        transform,
        RigidBodyType::Static,
        Collider::cuboid(5.0, thickness),
    ))
}

/// Where the centre of a character is that stands on a ramp of `degrees`, `along` metres up
/// it.
pub(super) fn on_ramp(degrees: f32, along: f32) -> Vec2 {
    let angle = degrees.to_radians();
    let on = Vec2::new(1.0 + along * angle.cos(), along * angle.sin());
    on + Vec2::new(-angle.sin(), angle.cos()) * (RADIUS + 0.02) + Vec2::Y * HALF_HEIGHT
}

/// A character with the default settings, its centre at `at`.
pub(super) fn character(app: &mut App, at: Vec2) -> Entity {
    character_with(app, at, CharacterController::default())
}

/// A character with the given settings, its centre at `at`.
pub(super) fn character_with(app: &mut App, at: Vec2, controller: CharacterController) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(at.extend(0.0)),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        controller,
        CharacterMotion::default(),
    ))
}

/// What the game asks of a character.
pub(super) fn motion(app: &mut App, character: Entity) -> vibe_core::ecs::Mut<'_, CharacterMotion> {
    let world = app.world_mut();
    let motion = world.get_mut::<CharacterMotion>(character);
    motion.expect("the character has a motion")
}

/// Sets the velocity with which a character walks.
pub(super) fn walk(app: &mut App, character: Entity, walk: Vec2) {
    motion(app, character).walk = walk;
}

/// Asks a character to jump.
pub(super) fn jump(app: &mut App, character: Entity) {
    motion(app, character).jump = true;
}

/// Where a character is in the plane.
pub(super) fn place(app: &App, character: Entity) -> Vec2 {
    let transform = app.world().get::<Transform>(character);
    transform
        .expect("the character has a transform")
        .position
        .truncate()
}

/// The state that the controller wrote.
pub(super) fn state(app: &App, character: Entity) -> CharacterState {
    let state = app.world().get::<CharacterState>(character);
    *state.expect("the controller wrote a state")
}

/// Runs `count` steps, and gives the place of the character after each.
pub(super) fn track(app: &mut App, character: Entity, count: u32) -> Vec<Vec2> {
    (0..count)
        .map(|_| {
            steps(app, 1);
            place(app, character)
        })
        .collect()
}

/// A floor and a character that stands on it at the origin, after it settled.
pub(super) fn standing() -> (App, Entity) {
    let mut app = super::app();
    floor(&mut app);
    let character = character(&mut app, Vec2::new(0.0, STANDING));
    steps(&mut app, 10);
    (app, character)
}
