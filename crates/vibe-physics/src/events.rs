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

/// Event containing contact force information.
#[derive(Debug, Clone)]
pub struct ContactForceEvent {
    /// First entity in the contact.
    pub entity_a: Entity,
    /// Second entity in the contact.
    pub entity_b: Entity,
    /// Total force magnitude at the contact.
    pub total_force_magnitude: f32,
}
vibe_core::event!(ContactForceEvent);

impl ContactForceEvent {
    /// Creates a new contact force event.
    #[must_use]
    pub fn new(entity_a: Entity, entity_b: Entity, total_force_magnitude: f32) -> Self {
        Self {
            entity_a,
            entity_b,
            total_force_magnitude,
        }
    }
}
