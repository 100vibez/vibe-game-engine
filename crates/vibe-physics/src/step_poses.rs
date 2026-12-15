//! The poses of the bodies before and after a step, for a picture between two steps
//! (REQ-PHYS-003, ADR-0022).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use crate::rapier::dynamics::{RigidBodyHandle, RigidBodyType as LibraryBodyType};
use vibe_core::components::{Parent, Transform};
use vibe_core::ecs::{Entity, Query, Res, ResMut};
use vibe_core::{Pose, StepPoses};

use crate::components::RigidBodyType;
use crate::systems::pose_of;
use crate::world::PhysicsWorld;

/// A body that the step can move.
pub(crate) struct BeforeStep {
    entity: Entity,
    body: RigidBodyHandle,
    /// Where the body was before the step. `None` for a body that was drawn already at the
    /// place to which the step takes it.
    pose: Option<Pose>,
}

/// Keeps where each body is, after the changes by the game were applied and before the step.
///
/// So a body that the game put somewhere else starts there, and is not drawn on the way. A
/// body that is kinematic by position is still at its old place now: the step moves it. When
/// the game changed its `Transform` after the steps of the frame before, it was drawn at the
/// new place since then, so it does not go back.
pub(crate) fn keep_poses_before_step(mut world: ResMut<PhysicsWorld>, poses: Res<StepPoses>) {
    let mut before = std::mem::take(&mut world.before_step);
    before.clear();
    for (&handle, &entity) in &world.body_to_entity {
        let Some(body) = world.bodies.get(handle) else {
            continue;
        };
        let kind = body.body_type();
        if kind == LibraryBodyType::Fixed {
            continue;
        }
        let drawn_there =
            kind == LibraryBodyType::KinematicPositionBased && poses.moved_between_steps(entity);
        before.push(BeforeStep {
            entity,
            body: handle,
            pose: (!drawn_there).then(|| pose(pose_of(body))),
        });
    }
    world.before_step = before;
}

/// Records the poses before and after the step of each body that moved, for the renderer.
/// It runs after the new poses were written into the `Transform`s.
///
/// Two kinds of body are recorded at rest too. One with a parent, because it does not go with
/// its parent. One that is kinematic by position, because its `Transform` can be ahead of it.
///
/// It forgets only what it recorded in the step before, so that the records of another
/// simulation in the app, such as physics in the other number of dimensions, stay.
pub(crate) fn record_step_poses(
    mut world: ResMut<PhysicsWorld>,
    mut poses: ResMut<StepPoses>,
    entities: Query<(&Transform, Option<&Parent>, Option<&RigidBodyType>)>,
) {
    let world = &mut *world;
    for entity in world.recorded.drain(..) {
        poses.forget(entity);
    }
    for BeforeStep { entity, body, pose } in &world.before_step {
        let Some(body) = world.bodies.get(*body) else {
            continue;
        };
        let Some((transform, parent, Some(_))) = entities.get(*entity) else {
            continue;
        };
        let after = self::pose(pose_of(body));
        let before = pose.unwrap_or(after);
        let by_position = body.body_type() == LibraryBodyType::KinematicPositionBased;
        if before == after && parent.is_none() && !by_position {
            continue;
        }
        let in_depth = |pose| with_depth(pose, transform);
        poses.record(*entity, in_depth(before), in_depth(after), transform);
        world.recorded.push(*entity);
    }
}

fn pose((position, rotation): (glam::Vec3, glam::Quat)) -> Pose {
    Pose { position, rotation }
}

#[cfg(dim3)]
fn with_depth(pose: Pose, _: &Transform) -> Pose {
    pose
}

/// The simulation has two dimensions, so the depth is that of the entity.
#[cfg(dim2)]
fn with_depth(mut pose: Pose, transform: &Transform) -> Pose {
    pose.position.z = transform.position.z;
    pose
}
