//! A push at a point of a body, and how fast a point of a body moves (REQ-PHYS-040).

use glam::Vec3;
use vibe_core::ecs::Entity;

use crate::world::PhysicsWorld;

impl PhysicsWorld {
    /// Where the centre of mass of the body of an entity is, in the world. `None` for an
    /// entity without a body.
    #[must_use]
    pub fn centre_of_mass(&self, entity: Entity) -> Option<Vec3> {
        let body = self.bodies.get(self.body_handle(entity)?)?;
        Some(body.center_of_mass())
    }

    /// How fast a point that moves with the body of an entity moves, in the world, in m/s:
    /// the speed of the body plus what its turning adds at that point. `None` for an entity
    /// without a body.
    #[must_use]
    pub fn velocity_at_point(&self, entity: Entity, point: Vec3) -> Option<Vec3> {
        let body = self.bodies.get(self.body_handle(entity)?)?;
        Some(body.velocity_at_point(point))
    }

    /// Pushes the body of an entity once, at a point in the world, with an impulse in N·s.
    /// A push that does not go through the centre of mass also turns the body. The body
    /// wakes. `false` when the entity has no dynamic body, which nothing can push.
    ///
    /// A system that calls it in the fixed step, before the systems of the physics, changes
    /// the speed that the next step starts with.
    pub fn apply_impulse_at_point(&mut self, entity: Entity, impulse: Vec3, point: Vec3) -> bool {
        let Some(body) = self.body_mut(entity) else {
            return false;
        };
        if !body.is_dynamic() {
            return false;
        }
        body.apply_impulse_at_point(impulse, point, true);
        true
    }
}
