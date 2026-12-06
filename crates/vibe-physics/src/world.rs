//! Physics world resource wrapping Rapier.

use std::collections::HashMap;
use vibe_core::ecs::Entity;

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
#[cfg(feature = "3d")]
use glam::Vec3;

#[cfg(all(feature = "2d", not(feature = "3d")))]
use rapier2d::prelude::*;
#[cfg(feature = "3d")]
use rapier3d::prelude::*;

#[cfg(all(feature = "2d", not(feature = "3d")))]
use crate::convert::convert2d::*;
#[cfg(feature = "3d")]
use crate::convert::convert3d::{vec3_to_na, vec3_to_point};

/// The physics world resource containing all Rapier state.
pub struct PhysicsWorld {
    // Rapier simulation components
    pub(crate) bodies: RigidBodySet,
    pub(crate) colliders: ColliderSet,
    pub(crate) impulse_joints: ImpulseJointSet,
    pub(crate) multibody_joints: MultibodyJointSet,

    // Pipeline components
    pub(crate) physics_pipeline: PhysicsPipeline,
    pub(crate) island_manager: IslandManager,
    pub(crate) broad_phase: DefaultBroadPhase,
    pub(crate) narrow_phase: NarrowPhase,
    pub(crate) ccd_solver: CCDSolver,
    pub(crate) integration_parameters: IntegrationParameters,

    // Entity <-> Handle mappings
    pub(crate) entity_to_body: HashMap<Entity, RigidBodyHandle>,
    pub(crate) entity_to_collider: HashMap<Entity, ColliderHandle>,
    pub(crate) body_to_entity: HashMap<RigidBodyHandle, Entity>,
    pub(crate) collider_to_entity: HashMap<ColliderHandle, Entity>,
}
vibe_core::resource!(PhysicsWorld);

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsWorld {
    /// Creates a new empty physics world.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            physics_pipeline: PhysicsPipeline::new(),
            island_manager: IslandManager::new(),
            broad_phase: DefaultBroadPhase::new(),
            narrow_phase: NarrowPhase::new(),
            ccd_solver: CCDSolver::new(),
            integration_parameters: IntegrationParameters::default(),
            entity_to_body: HashMap::new(),
            entity_to_collider: HashMap::new(),
            body_to_entity: HashMap::new(),
            collider_to_entity: HashMap::new(),
        }
    }

    /// Returns the rigid body handle for an entity, if it exists.
    #[must_use]
    pub fn body_handle(&self, entity: Entity) -> Option<RigidBodyHandle> {
        self.entity_to_body.get(&entity).copied()
    }

    /// Returns the collider handle for an entity, if it exists.
    #[must_use]
    pub fn collider_handle(&self, entity: Entity) -> Option<ColliderHandle> {
        self.entity_to_collider.get(&entity).copied()
    }

    /// Returns the entity for a rigid body handle, if it exists.
    #[must_use]
    pub fn body_entity(&self, handle: RigidBodyHandle) -> Option<Entity> {
        self.body_to_entity.get(&handle).copied()
    }

    /// Returns the entity for a collider handle, if it exists.
    #[must_use]
    pub fn collider_entity(&self, handle: ColliderHandle) -> Option<Entity> {
        self.collider_to_entity.get(&handle).copied()
    }

    /// Returns a reference to the rigid body set.
    #[must_use]
    pub fn bodies(&self) -> &RigidBodySet {
        &self.bodies
    }

    /// Returns a mutable reference to the rigid body set.
    pub fn bodies_mut(&mut self) -> &mut RigidBodySet {
        &mut self.bodies
    }

    /// Returns a reference to the collider set.
    #[must_use]
    pub fn colliders(&self) -> &ColliderSet {
        &self.colliders
    }

    /// Returns a mutable reference to the collider set.
    pub fn colliders_mut(&mut self) -> &mut ColliderSet {
        &mut self.colliders
    }

    /// Casts a ray and returns the first hit.
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    pub fn ray_cast(
        &self,
        origin: Vec2,
        direction: Vec2,
        max_distance: f32,
        solid: bool,
    ) -> Option<RayHit> {
        let ray = Ray::new(vec2_to_point(origin), vec2_to_na(direction));

        // Create a temporary query pipeline
        let query_pipeline = QueryPipeline::new(&self.bodies, &self.colliders);

        query_pipeline
            .cast_ray(&ray, max_distance, solid, QueryFilter::default())
            .and_then(|(handle, toi)| {
                let entity = self.collider_to_entity.get(&handle)?;
                let point = origin + direction * toi;
                Some(RayHit {
                    entity: *entity,
                    distance: toi,
                    point,
                    normal: Vec2::ZERO,
                })
            })
    }

    /// Casts a ray and returns the first hit.
    #[cfg(feature = "3d")]
    #[must_use]
    pub fn ray_cast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        solid: bool,
    ) -> Option<RayHit> {
        let ray = Ray::new(vec3_to_point(origin), vec3_to_na(direction));

        // Use parry3d's ray casting directly on colliders
        let mut closest_hit: Option<(ColliderHandle, f32)> = None;

        for (handle, collider) in self.colliders.iter() {
            if let Some(toi) =
                collider
                    .shape()
                    .cast_ray(collider.position(), &ray, max_distance, solid)
            {
                if closest_hit.is_none_or(|(_, closest)| toi < closest) {
                    closest_hit = Some((handle, toi));
                }
            }
        }

        closest_hit.and_then(|(handle, toi)| {
            let entity = self.collider_to_entity.get(&handle)?;
            let point = origin + direction * toi;
            Some(RayHit {
                entity: *entity,
                distance: toi,
                point,
                normal: Vec3::ZERO,
            })
        })
    }

    /// Finds all entities at a given point.
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    pub fn point_intersections(&self, point: Vec2) -> Vec<Entity> {
        let point = vec2_to_point(point);
        let mut entities = Vec::new();

        // Check each collider for point containment
        for (handle, collider) in self.colliders.iter() {
            if collider.shape().contains_point(collider.position(), &point) {
                if let Some(entity) = self.collider_to_entity.get(&handle) {
                    entities.push(*entity);
                }
            }
        }

        entities
    }

    /// Finds all entities at a given point.
    #[cfg(feature = "3d")]
    #[must_use]
    pub fn point_intersections(&self, point: Vec3) -> Vec<Entity> {
        let point = vec3_to_point(point);
        let mut entities = Vec::new();

        // Check each collider for point containment
        for (handle, collider) in self.colliders.iter() {
            if collider.shape().contains_point(collider.position(), &point) {
                if let Some(entity) = self.collider_to_entity.get(&handle) {
                    entities.push(*entity);
                }
            }
        }

        entities
    }
}

/// Result of a ray cast query.
#[cfg(all(feature = "2d", not(feature = "3d")))]
#[derive(Debug, Clone)]
pub struct RayHit {
    /// The entity that was hit.
    pub entity: Entity,
    /// Distance from ray origin to hit point.
    pub distance: f32,
    /// World-space hit point.
    pub point: Vec2,
    /// Surface normal at hit point.
    pub normal: Vec2,
}

/// Result of a ray cast query.
#[cfg(feature = "3d")]
#[derive(Debug, Clone)]
pub struct RayHit {
    /// The entity that was hit.
    pub entity: Entity,
    /// Distance from ray origin to hit point.
    pub distance: f32,
    /// World-space hit point.
    pub point: Vec3,
    /// Surface normal at hit point.
    pub normal: Vec3,
}
