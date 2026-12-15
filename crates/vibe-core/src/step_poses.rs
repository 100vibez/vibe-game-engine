//! The last two poses of what a fixed step moved, for a picture between two steps
//! (REQ-PHYS-003, ADR-0022).

use glam::{Quat, Vec3};

use crate::components::Transform;
use crate::ecs::{Entity, World};
use crate::systems::EntityMap;

/// A position and a rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Where it is.
    pub position: Vec3,
    /// How it is turned. Of length one.
    pub rotation: Quat,
}

impl Pose {
    /// The position and the rotation of a transform, without the scale.
    #[must_use]
    pub fn of(transform: &Transform) -> Self {
        Self {
            position: transform.position,
            rotation: transform.rotation,
        }
    }

    /// The pose that is `part` of the way from this one to `next`: this one at zero, `next`
    /// at one. The rotation takes the short way. Between two equal poses it is that pose, with
    /// no rounding.
    #[must_use]
    pub fn mix(self, next: Self, part: f32) -> Self {
        if part >= 1.0 || self == next {
            return next;
        }
        let part = part.max(0.0);
        Self {
            // Written so that an axis on which nothing moves keeps its value exactly.
            position: self.position + (next.position - self.position) * part,
            rotation: self.rotation.slerp(next.rotation, part),
        }
    }
}

/// What the last fixed step did with one entity.
#[derive(Debug, Clone)]
struct Step {
    /// The poses in the world before and after the step.
    before: Pose,
    after: Pose,
    /// What the step wrote into the `Transform`, which is under the parent.
    written: Pose,
    /// What the `Transform` had when the phase `FixedStep` was over.
    at_end: Pose,
    /// Whether the `Transform` had another pose than `at_end` when the phase began again.
    moved_between_steps: bool,
}

/// The poses before and after the last fixed step, of the entities that a simulation moves.
///
/// `Transform` is the pose after the last step. A frame is drawn some time after that step,
/// so the renderer draws a mix of the two poses, [`FixedTime::interpolation`] of the way from
/// the first to the second. A body then moves by the same distance in each frame, whatever
/// the rate of the display. What is drawn is up to one step behind the simulation.
///
/// The simulation fills it in each step. `PhysicsPlugin` does, of 3D or of 2D, and puts the
/// resource into the world: an app without physics has none. A system that follows a body with a camera reads
/// with [`StepPoses::drawn`] where the body is drawn:
///
/// ```
/// use vibe_core::ecs::*;
/// use vibe_core::{FixedTime, Pose, StepPoses, Transform};
///
/// struct Player;
/// component!(Player);
/// struct Follower;
/// component!(Follower);
///
/// fn follow(
///     poses: Res<StepPoses>,
///     fixed: Res<FixedTime>,
///     players: Query<(Entity, &Transform), With<Player>>,
///     mut cameras: Query<&mut Transform, (With<Follower>, Without<Player>)>,
/// ) {
///     let Some((player, transform)) = players.single() else {
///         return;
///     };
///     let drawn = poses.drawn(player, transform, fixed.interpolation());
///     let place = drawn.unwrap_or(Pose::of(transform)).position;
///     for mut camera in &mut cameras {
///         camera.position = place + glam::Vec3::new(0.0, 2.0, 6.0);
///     }
/// }
/// ```
///
/// [`FixedTime::interpolation`]: crate::FixedTime::interpolation
#[derive(Debug, Default)]
pub struct StepPoses {
    steps: EntityMap<Step>,
}
crate::resource!(StepPoses);

impl StepPoses {
    /// Forgets an entity. In each step, before it records, a simulation forgets the entities
    /// that it recorded in the step before, and only those: an app can have two simulations,
    /// such as physics in 3D and physics in 2D.
    pub fn forget(&mut self, entity: Entity) {
        self.steps.remove(&entity);
    }

    /// Keeps the poses of an entity in the world `before` and `after` the step that runs, and
    /// the `transform` that the step wrote.
    ///
    /// An entity that did not move needs no record, unless something over it can move.
    pub fn record(&mut self, entity: Entity, before: Pose, after: Pose, transform: &Transform) {
        let written = Pose::of(transform);
        let step = Step {
            before,
            after,
            written,
            at_end: written,
            moved_between_steps: false,
        };
        self.steps.insert(entity, step);
    }

    /// Where an entity is drawn when the frame is `part` of the way into the next step, as a
    /// pose in the world. `transform` is its `Transform` now.
    ///
    /// `None` when the entity is drawn where its world transform is: no simulation moves it,
    /// it has not moved, or its `Transform` was changed after the fixed steps of the frame.
    /// Such a change puts the entity at its new place, and nothing is drawn on the way.
    #[must_use]
    pub fn drawn(&self, entity: Entity, transform: &Transform, part: f32) -> Option<Pose> {
        let step = self.steps.get(&entity)?;
        let now = Pose::of(transform);
        if now != step.at_end || (step.before == step.after && now == step.written) {
            return None;
        }
        Some(step.before.mix(step.after, part))
    }

    /// The pose in the world after the last step. `None` when the simulation does not move the
    /// entity, or when `transform` is not the one that the step wrote.
    #[must_use]
    pub fn after(&self, entity: Entity, transform: &Transform) -> Option<Pose> {
        let step = self.steps.get(&entity)?;
        (step.written == Pose::of(transform)).then_some(step.after)
    }

    /// Whether the `Transform` of an entity was changed between the fixed steps of the frame
    /// before and those of this one. The entity was then drawn at its new place already.
    #[must_use]
    pub fn moved_between_steps(&self, entity: Entity) -> bool {
        self.steps
            .get(&entity)
            .is_some_and(|step| step.moved_between_steps)
    }

    /// Whether the last step recorded the entity.
    #[must_use]
    pub fn contains(&self, entity: Entity) -> bool {
        self.steps.contains_key(&entity)
    }

    /// The entities that the last step recorded, in no order.
    pub fn entities(&self) -> impl Iterator<Item = Entity> + '_ {
        self.steps.keys().copied()
    }
}

/// Calls `work` with each recorded entity that has a `Transform`, and its pose.
fn for_each_step(world: &mut World, work: impl Fn(&mut Step, Pose)) {
    if !world.contains_resource::<StepPoses>() {
        return;
    }
    world.resource_scope(|world, mut poses: crate::ecs::Mut<StepPoses>| {
        for (entity, step) in &mut poses.steps {
            if let Some(transform) = world.get::<Transform>(*entity) {
                work(step, Pose::of(transform));
            }
        }
    });
}

/// Before the first fixed step of a frame: finds what was moved since the steps before.
pub(crate) fn note_start_of_steps(world: &mut World) {
    for_each_step(world, |step, now| {
        step.moved_between_steps = now != step.at_end;
    });
}

/// After the last fixed step of a frame: keeps the poses, so that a change from here on is
/// known as one.
pub(crate) fn note_end_of_steps(world: &mut World) {
    for_each_step(world, |step, now| step.at_end = now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn at(x: f32) -> Pose {
        Pose::of(&Transform::from_xyz(x, 0.0, 0.0))
    }

    #[test]
    fn req_phys_003_a_mix_is_part_of_the_way_and_ends_at_the_second_pose() {
        assert_eq!(at(2.0).mix(at(4.0), 0.0), at(2.0));
        assert_eq!(at(2.0).mix(at(4.0), 0.25), at(2.5));
        assert_eq!(at(2.0).mix(at(4.0), 1.0), at(4.0));
        // A step that was made shorter can give more than the whole way.
        assert_eq!(at(2.0).mix(at(4.0), 1.5), at(4.0));
    }

    #[test]
    fn req_phys_003_a_rotation_takes_the_short_way() {
        let turned = |angle: f32| Pose {
            position: Vec3::ZERO,
            rotation: Quat::from_rotation_y(angle),
        };
        // From 170 to 190 degrees, over 180. Both signs of a quaternion are one rotation.
        let (first, second) = (turned(PI * 17.0 / 18.0), turned(PI * 19.0 / 18.0));
        let negated = Pose {
            rotation: -second.rotation,
            ..second
        };
        for second in [second, negated] {
            let middle = first.mix(second, 0.5).rotation;
            let wanted = Quat::from_rotation_y(PI);
            assert!(middle.angle_between(wanted) < 1e-3, "{middle}");
            assert!((middle.length() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn req_phys_003_equal_poses_mix_to_the_same_bits() {
        let pose = Pose {
            position: Vec3::new(0.1, 0.2, 0.3),
            rotation: Quat::from_euler(glam::EulerRot::XYZ, 0.3, 1.1, -0.7),
        };
        for part in [0.0, 0.1, 0.37, 0.999] {
            assert_eq!(pose.mix(pose, part), pose);
        }
    }

    #[test]
    fn req_phys_003_a_transform_that_was_changed_after_the_steps_is_drawn_where_it_is() {
        let entity = World::new().spawn_empty();
        let written = Transform::from_xyz(4.0, 0.0, 0.0);
        let mut poses = StepPoses::default();
        poses.record(entity, at(2.0), at(4.0), &written);

        assert_eq!(poses.drawn(entity, &written, 0.5), Some(at(3.0)));
        assert_eq!(poses.after(entity, &written), Some(at(4.0)));
        let moved = Transform::from_xyz(90.0, 0.0, 0.0);
        assert_eq!(poses.drawn(entity, &moved, 0.5), None);
        assert_eq!(poses.after(entity, &moved), None);
        // Another scale is not another place.
        let larger = written.with_scale(Vec3::splat(2.0));
        assert_eq!(poses.drawn(entity, &larger, 0.5), Some(at(3.0)));

        poses.forget(entity);
        assert_eq!(poses.drawn(entity, &written, 0.5), None);
    }
}
