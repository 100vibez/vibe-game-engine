//! Physics events.

use vibe_core::ecs::Entity;

/// Event fired when two colliders start touching.
#[derive(Debug, Clone)]
pub struct CollisionStarted {
    /// First entity in the collision.
    pub entity_a: Entity,
    /// Second entity in the collision.
    pub entity_b: Entity,
    /// Whether `entity_a`'s collider is a sensor.
    pub sensor_a: bool,
    /// Whether `entity_b`'s collider is a sensor.
    pub sensor_b: bool,
}
vibe_core::event!(CollisionStarted);

impl CollisionStarted {
    /// Creates a new collision started event.
    #[must_use]
    pub fn new(entity_a: Entity, entity_b: Entity) -> Self {
        Self {
            entity_a,
            entity_b,
            sensor_a: false,
            sensor_b: false,
        }
    }

    /// Returns true if either collider is a sensor.
    #[must_use]
    pub fn is_sensor_collision(&self) -> bool {
        self.sensor_a || self.sensor_b
    }

    /// Returns the other entity given one entity in the collision.
    #[must_use]
    pub fn other(&self, entity: Entity) -> Option<Entity> {
        if entity == self.entity_a {
            Some(self.entity_b)
        } else if entity == self.entity_b {
            Some(self.entity_a)
        } else {
            None
        }
    }
}

/// Event fired when two colliders stop touching.
#[derive(Debug, Clone)]
pub struct CollisionStopped {
    /// First entity in the collision.
    pub entity_a: Entity,
    /// Second entity in the collision.
    pub entity_b: Entity,
}
vibe_core::event!(CollisionStopped);

impl CollisionStopped {
    /// Creates a new collision stopped event.
    #[must_use]
    pub fn new(entity_a: Entity, entity_b: Entity) -> Self {
        Self { entity_a, entity_b }
    }

    /// Returns the other entity given one entity in the collision.
    #[must_use]
    pub fn other(&self, entity: Entity) -> Option<Entity> {
        if entity == self.entity_a {
            Some(self.entity_b)
        } else if entity == self.entity_b {
            Some(self.entity_a)
        } else {
            None
        }
    }
}

#[cfg(dim2)]
type Vector = glam::Vec2;
#[cfg(dim3)]
type Vector = glam::Vec3;

/// Event sent when two colliders meet with force (REQ-PHYS-032): in the step in which the
/// impulse between them first goes above the threshold of one of them. Only a collider with
/// `impact_events` asks for it; of two that ask, the lower threshold counts.
///
/// One pair gives at most one event in a step, for all its contacts together. It gives
/// another only after a step in which its impulse was at or below the threshold, or in which
/// it did not touch: a body that lands and then lies still gives one.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactImpact {
    /// The entity of the first collider.
    pub entity_a: Entity,
    /// The entity of the second collider.
    pub entity_b: Entity,
    /// Where the two touch, in the world, after the step: at the contact of the pair that
    /// pushed hardest.
    pub point: Vector,
    /// The normal at that contact, of length one, from `entity_a` toward `entity_b`.
    pub normal: Vector,
    /// The impulse that the two gave each other along their normals in the step, in N·s
    /// (kg·m/s), summed over all their contacts; it is never negative. It is the momentum
    /// that the contact took away, including the weight that it held in the step.
    pub impulse: f32,
    /// How fast the two surfaces came toward each other at `point` along `normal` before the
    /// step, in m/s, with the rotation of each body. Above zero when they came closer.
    pub relative_speed: f32,
}
vibe_core::event!(ContactImpact);
