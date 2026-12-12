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

/// The physics world resource containing all Rapier state.
pub struct PhysicsWorld {
    // Rapier simulation components
    pub(crate) bodies: RigidBodySet,
    pub(crate) colliders: ColliderSet,
    pub(crate) impulse_joints: ImpulseJointSet,
    pub(crate) multibody_joints: MultibodyJointSet,
    pub(crate) soft_bodies: SoftBodySet,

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

    // What physics saw or wrote last of the components that the simulation also writes,
    // for each entity with a body or a collider (REQ-PHYS-004).
    pub(crate) seen: HashMap<Entity, crate::changes::Seen>,
    pub(crate) seen_velocities: HashMap<Entity, crate::components::Velocity>,

    // The bodies that the step can move, and where they were before it (REQ-PHYS-003).
    pub(crate) before_step: Vec<crate::step_poses::BeforeStep>,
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
            soft_bodies: SoftBodySet::default(),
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
            seen: HashMap::new(),
            seen_velocities: HashMap::new(),
            before_step: Vec::new(),
        }
    }

    /// Adds a body for an entity. The collider that the entity has already is attached to
    /// it, at the pose of the body.
    pub(crate) fn add_body(&mut self, entity: Entity, body: RigidBody) {
        let handle = self.bodies.insert(body);
        self.entity_to_body.insert(entity, handle);
        self.body_to_entity.insert(handle, entity);
        if let Some(collider) = self.entity_to_collider.get(&entity).copied() {
            self.colliders
                .set_parent(collider, Some(handle), &mut self.bodies);
        }
    }

    /// Adds a collider for an entity, attached to the body of the entity when it has one.
    /// Without a body the collider stays at the pose it was built with.
    pub(crate) fn add_collider(&mut self, entity: Entity, collider: Collider) {
        let handle = match self.entity_to_body.get(&entity).copied() {
            Some(body) => {
                // The library reads the pose of a collider that gets a parent as its pose
                // under the parent. The collider of an entity is where its body is.
                let mut collider = collider;
                collider.set_position(Pose::IDENTITY);
                self.colliders
                    .insert_with_parent(collider, body, &mut self.bodies)
            }
            None => self.colliders.insert(collider),
        };
        self.entity_to_collider.insert(entity, handle);
        self.collider_to_entity.insert(handle, entity);
    }

    /// Removes the body of an entity. Its collider stays, without a body, where it was.
    /// `false` when the entity had no body.
    pub(crate) fn remove_body(&mut self, entity: Entity) -> bool {
        let Some(handle) = self.entity_to_body.remove(&entity) else {
            return false;
        };
        self.body_to_entity.remove(&handle);
        self.seen_velocities.remove(&entity);
        self.forget_if_empty(entity);
        self.bodies.remove(
            handle,
            &mut self.island_manager,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.soft_bodies,
            false,
        );
        true
    }

    /// Removes the collider of an entity. `false` when the entity had none.
    pub(crate) fn remove_collider(&mut self, entity: Entity) -> bool {
        let Some(handle) = self.entity_to_collider.remove(&entity) else {
            return false;
        };
        self.collider_to_entity.remove(&handle);
        self.forget_if_empty(entity);
        self.colliders.remove(
            handle,
            &mut self.island_manager,
            &mut self.bodies,
            &mut self.soft_bodies,
            true,
        );
        true
    }

    /// The body of an entity, to change it.
    pub(crate) fn body_mut(&mut self, entity: Entity) -> Option<&mut RigidBody> {
        let handle = self.entity_to_body.get(&entity).copied()?;
        self.bodies.get_mut(handle)
    }

    /// Sets which colliders the collider of an entity touches. Nothing for an entity
    /// without a collider.
    pub(crate) fn set_collision_groups(&mut self, entity: Entity, groups: InteractionGroups) {
        let handle = self.entity_to_collider.get(&entity).copied();
        if let Some(collider) = handle.and_then(|handle| self.colliders.get_mut(handle)) {
            collider.set_collision_groups(groups);
        }
    }

    /// Whether the entity has a body or a collider.
    pub(crate) fn knows(&self, entity: Entity) -> bool {
        self.entity_to_body.contains_key(&entity) || self.entity_to_collider.contains_key(&entity)
    }

    fn forget_if_empty(&mut self, entity: Entity) {
        if !self.knows(entity) {
            self.seen.remove(&entity);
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
    #[must_use]
    pub fn ray_cast(
        &self,
        origin: Vec2,
        direction: Vec2,
        max_distance: f32,
        solid: bool,
    ) -> Option<RayHit> {
        let ray = Ray::new(origin, direction);

        // The same search as the 3D version: every collider, the nearest hit.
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
        let ray = Ray::new(origin, direction);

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
        let mut entities = Vec::new();

        // Check each collider for point containment
        for (handle, collider) in self.colliders.iter() {
            if collider.shape().contains_point(collider.position(), point) {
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
        let mut entities = Vec::new();

        // Check each collider for point containment
        for (handle, collider) in self.colliders.iter() {
            if collider.shape().contains_point(collider.position(), point) {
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
