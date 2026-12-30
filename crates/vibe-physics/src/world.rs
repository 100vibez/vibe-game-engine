//! Physics world resource wrapping Rapier.

use std::collections::{HashMap, HashSet};
use vibe_core::ecs::Entity;

use crate::rapier::prelude::*;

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

    // World velocities survive suspension even on bodies without a Velocity component.
    pub(crate) suspended: HashMap<Entity, crate::components::Velocity>,

    // The cooked triangles of the entities whose collider is triangles made in code, kept
    // while the entity has that collider, also while it is turned off (issue #1709).
    #[cfg(dim3)]
    pub(crate) cooked: HashMap<Entity, crate::shape::Kept>,

    // The bodies that the step can move, and where they were before it (REQ-PHYS-003).
    pub(crate) before_step: Vec<crate::step_poses::BeforeStep>,
    // The entities that the last step recorded in `vibe_core::StepPoses`.
    pub(crate) recorded: Vec<Entity>,

    // The colliders that ask for `ContactImpact`, and the pairs whose impulse was above
    // their threshold in the last step (REQ-PHYS-032).
    pub(crate) impact_colliders: HashSet<ColliderHandle>,
    pub(crate) pressed: HashSet<(ColliderHandle, ColliderHandle)>,

    // The one-way colliders with their normals, and the bodies that pass them (REQ-PHYS-031).
    #[cfg(dim2)]
    pub(crate) one_way: HashMap<ColliderHandle, glam::Vec2>,
    #[cfg(dim2)]
    pub(crate) passing: std::collections::HashSet<RigidBodyHandle>,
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
            suspended: HashMap::new(),
            #[cfg(dim3)]
            cooked: HashMap::new(),
            before_step: Vec::new(),
            recorded: Vec::new(),
            impact_colliders: HashSet::new(),
            pressed: HashSet::new(),
            #[cfg(dim2)]
            one_way: HashMap::new(),
            #[cfg(dim2)]
            passing: std::collections::HashSet::new(),
        }
    }

    /// Adds a body for an entity. The collider that the entity has already is attached to
    /// it with its relative pose.
    pub(crate) fn add_body(&mut self, entity: Entity, body: RigidBody, relative: Pose) {
        let handle = self.bodies.insert(body);
        self.entity_to_body.insert(entity, handle);
        self.body_to_entity.insert(handle, entity);
        if let Some(collider) = self.entity_to_collider.get(&entity).copied() {
            self.colliders
                .set_parent(collider, Some(handle), &mut self.bodies);
            #[cfg(dim3)]
            {
                let attached = &mut self.colliders[collider];
                attached.set_position_wrt_parent(relative);
                attached.set_position(*self.bodies[handle].position() * relative);
            }
            #[cfg(dim2)]
            let _ = relative;
        }
    }

    /// Adds a collider for an entity, attached to the body of the entity when it has one.
    /// Without a body the collider stays at the pose it was built with.
    pub(crate) fn add_collider(&mut self, entity: Entity, collider: Collider) {
        let handle = match self.entity_to_body.get(&entity).copied() {
            Some(body) => {
                // Creation supplied the pose relative to the body.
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
        self.impact_colliders.remove(&handle);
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
    /// What moves the collider of an entity, and its size, as a sound of an impact needs it
    /// (REQ-AUDIO-014). `None` for an entity without a collider.
    #[must_use]
    pub fn collider_body(&self, entity: Entity) -> Option<ColliderBody> {
        let collider = self.colliders.get(self.collider_handle(entity)?)?;
        let extents = collider.shape().compute_local_aabb().extents();
        let size = extents.max_element();
        let body = collider.parent().and_then(|handle| self.bodies.get(handle));
        let moves = body.is_some_and(|body| !body.is_fixed());
        let inverse_mass = body.filter(|body| body.is_dynamic()).map_or(0.0, |body| {
            body.mass_properties().effective_inv_mass.max_element()
        });
        Some(ColliderBody {
            moves,
            inverse_mass,
            size,
        })
    }
}

/// What moves a collider, and its size ([`PhysicsWorld::collider_body`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColliderBody {
    /// Whether its body is dynamic or kinematic. A collider without a body, or on a fixed
    /// one, does not move.
    pub moves: bool,
    /// One over the mass of its body when the body is dynamic, in 1/kg, else 0.
    pub inverse_mass: f32,
    /// The largest extent of its shape along its own axes, with the scale of its entity, in
    /// metres: 1 for a ball of radius 0.5.
    pub size: f32,
}
