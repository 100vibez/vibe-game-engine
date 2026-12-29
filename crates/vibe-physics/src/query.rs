//! Questions to the physics world: which collider a ray or a moving shape meets first, and
//! which colliders hold a point (REQ-PHYS-016 to REQ-PHYS-019).
//!
//! Every query walks the tree of boxes that the library keeps for its broad phase, so it
//! tests only the colliders whose boxes lie on its path. The step of the simulation keeps
//! the tree up to date, and while the simulation is paused `physics_step` does.

use vibe_core::ecs::Entity;

use crate::rapier::geometry::{Aabb, Collider as LibraryCollider, ColliderHandle, Ray, Shape};
use crate::rapier::math::Pose;
use crate::rapier::parry::query::ShapeCastOptions;
use crate::rapier::pipeline::{QueryFilter as LibraryFilter, QueryFilterFlags, QueryPipeline};

use crate::components::ColliderShape;
use crate::world::PhysicsWorld;

/// A point or a direction in the world.
#[cfg(dim3)]
type Vector = glam::Vec3;
/// A point or a direction in the world.
#[cfg(dim2)]
type Vector = glam::Vec2;

/// The rotation of a shape that is cast: a quaternion in 3D, an angle in radians in 2D.
#[cfg(dim3)]
type Rotation = glam::Quat;
/// The rotation of a shape that is cast: a quaternion in 3D, an angle in radians in 2D.
#[cfg(dim2)]
type Rotation = f32;

/// The test that the library calls for each collider that a query reaches.
type Admits<'a> = dyn Fn(ColliderHandle, &LibraryCollider) -> bool + 'a;

/// Which colliders a query meets and which it passes through.
///
/// The default meets every collider, sensors included, whatever its groups. It is what
/// [`PhysicsWorld::ray_cast`] uses.
///
/// ```
/// use vibe_core::ecs::Entity;
/// use vibe_physics::QueryFilter;
///
/// /// What can be the ground under the player: group 1, not the player, not a sensor.
/// fn ground(player: Entity) -> QueryFilter {
///     QueryFilter::new().with_mask(0b1).excluding(player).without_sensors()
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryFilter {
    /// When set, a collider is met only when its `CollisionGroups::memberships` has a bit
    /// in common with this mask. An entity without `CollisionGroups` is in every group.
    /// `None`: the groups are not looked at.
    pub mask: Option<u32>,
    /// Entities whose colliders the query passes through, such as the one that casts it.
    pub exclude: Vec<Entity>,
    /// Whether the query passes through sensors. `false` meets them.
    pub skip_sensors: bool,
}

impl QueryFilter {
    /// A filter that meets every collider.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Meets only the colliders in at least one of the groups of `mask`.
    #[must_use]
    pub fn with_mask(mut self, mask: u32) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Passes through the collider of `entity`.
    #[must_use]
    pub fn excluding(mut self, entity: Entity) -> Self {
        self.exclude.push(entity);
        self
    }

    /// Passes through sensors.
    #[must_use]
    pub fn without_sensors(mut self) -> Self {
        self.skip_sensors = true;
        self
    }
}

/// The first collider on a ray.
#[derive(Debug, Clone, PartialEq)]
pub struct RayHit {
    /// The entity of the collider.
    pub entity: Entity,
    /// How far from the origin of the ray the hit is, in world units.
    pub distance: f32,
    /// Where the ray hits, in the world.
    pub point: Vector,
    /// The normal of the surface where the ray hits, of length one, pointing out of the
    /// collider. Zero when the ray starts inside a solid shape.
    pub normal: Vector,
}

/// The first collider that a moving shape touches.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeHit {
    /// The entity of the collider.
    pub entity: Entity,
    /// How far the shape moves before it touches the collider, in world units: the time of
    /// impact at a speed of one. Zero when the shape touches or overlaps it at the start.
    pub distance: f32,
    /// The point of the collider that the shape touches, in the world.
    pub point: Vector,
    /// The normal of the surface of the collider at that point, of length one, pointing out
    /// of the collider.
    pub normal: Vector,
}

impl PhysicsWorld {
    /// The first collider on a ray, whatever its groups, sensors included.
    ///
    /// The same as [`Self::ray_cast_filtered`] with the default [`QueryFilter`].
    #[must_use]
    pub fn ray_cast(
        &self,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        solid: bool,
    ) -> Option<RayHit> {
        self.ray_cast_filtered(
            origin,
            direction,
            max_distance,
            solid,
            &QueryFilter::default(),
        )
    }

    /// The first collider on a ray that the filter lets the ray meet.
    ///
    /// The ray starts at `origin` and goes `max_distance` world units along `direction`,
    /// whose length does not matter. With `solid` set, a ray that starts inside a shape hits
    /// it at distance 0; without, it hits the surface of that shape on its way out. `None`
    /// when nothing is hit, or when `direction` is zero or not finite.
    #[must_use]
    pub fn ray_cast_filtered(
        &self,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        solid: bool,
        filter: &QueryFilter,
    ) -> Option<RayHit> {
        let excluded = self.excluded(filter);
        let admits =
            |handle, collider: &LibraryCollider| self.admits(filter, &excluded, handle, collider);
        let filter = library_filter(filter, &admits);
        self.first_on_ray(origin, direction, max_distance, solid, filter)
    }

    /// The first collider that a shape touches when it moves in a straight line.
    ///
    /// The shape starts at `position`, turned by `rotation`, and moves `max_distance` world
    /// units along `direction`, whose length does not matter. A collider that the shape
    /// touches or overlaps at the start is hit at distance 0. `None` when nothing is hit,
    /// when `direction` is zero or not finite, or when the library cannot build the shape
    /// (REQ-PHYS-012). A convex hull or a mesh is built again for each call.
    #[must_use]
    pub fn shape_cast(
        &self,
        shape: &ColliderShape,
        position: Vector,
        rotation: Rotation,
        direction: Vector,
        max_distance: f32,
        filter: &QueryFilter,
    ) -> Option<ShapeHit> {
        let built = crate::shape::build(shape, glam::Vec3::ONE)?;
        let excluded = self.excluded(filter);
        let admits =
            |handle, collider: &LibraryCollider| self.admits(filter, &excluded, handle, collider);
        let start = pose(position, rotation);
        let filter = library_filter(filter, &admits);
        self.first_touched(&*built, &start, direction, max_distance, filter)
    }

    /// Every entity whose collider contains the point, whatever its groups, sensors
    /// included.
    #[must_use]
    pub fn point_intersections(&self, point: Vector) -> Vec<Entity> {
        let pipeline = self.pipeline(LibraryFilter::default());
        pipeline
            .intersect_point(point)
            .filter_map(|(handle, _)| self.collider_entity(handle))
            .collect()
    }

    /// Puts the box of every collider into the tree that queries walk. The step does this
    /// for what it moves and for what changed before it; while the simulation is paused,
    /// nothing else does. It costs a box for each collider.
    pub(crate) fn refresh_query_tree(&mut self) {
        for (handle, collider) in self.colliders.iter() {
            if let Some(bounds) = self.query_bounds(collider) {
                self.broad_phase
                    .set_aabb(&self.integration_parameters, handle, bounds);
            }
        }
    }

    /// Make a returning collider immediately visible without scanning unrelated bodies.
    pub(crate) fn refresh_query_collider(&mut self, handle: ColliderHandle) {
        if let Some(bounds) = self.query_bounds(&self.colliders[handle]) {
            self.broad_phase
                .set_aabb(&self.integration_parameters, handle, bounds);
        }
    }

    fn query_bounds(&self, collider: &LibraryCollider) -> Option<Aabb> {
        if !collider.is_enabled() {
            return None;
        }
        let bounds = collider.compute_broad_phase_aabb(&self.integration_parameters, &self.bodies);
        // A box that is not finite would break the tree.
        (bounds.mins.is_finite() && bounds.maxs.is_finite()).then_some(bounds)
    }

    /// The first collider on a ray that `filter` admits. The tests of the cost call it
    /// with a filter that counts.
    pub(crate) fn first_on_ray(
        &self,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        solid: bool,
        filter: LibraryFilter<'_>,
    ) -> Option<RayHit> {
        let direction = direction.try_normalize()?;
        let ray = Ray::new(origin, direction);
        let pipeline = self.pipeline(filter);
        let (handle, hit) = pipeline.cast_ray_and_get_normal(&ray, max_distance, solid)?;
        Some(RayHit {
            entity: self.collider_entity(handle)?,
            distance: hit.time_of_impact,
            point: ray.point_at(hit.time_of_impact),
            normal: hit.normal,
        })
    }

    /// The first collider that `shape` touches on its way and that `filter` admits. The
    /// tests of the cost call it with a filter that counts.
    pub(crate) fn first_touched(
        &self,
        shape: &dyn Shape,
        start: &Pose,
        direction: Vector,
        max_distance: f32,
        filter: LibraryFilter<'_>,
    ) -> Option<ShapeHit> {
        let direction = direction.try_normalize()?;
        let options = ShapeCastOptions {
            max_time_of_impact: max_distance,
            target_distance: 0.0,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };
        let pipeline = self.pipeline(filter);
        let (handle, hit) = pipeline.cast_shape(start, direction, shape, options)?;
        Some(ShapeHit {
            entity: self.collider_entity(handle)?,
            distance: hit.time_of_impact,
            point: hit.witness1,
            normal: hit.normal1,
        })
    }

    /// The point of the colliders that `filter` admits which is nearest to `point`, no further
    /// than `reach` from it, as a hit at distance zero: its normal goes from that point to
    /// `point`. `None` when nothing is that near, and when `point` is in or on a collider:
    /// then there is no such direction. The wheels of a vehicle ask it.
    #[cfg(dim3)]
    pub(crate) fn nearest_to(
        &self,
        point: Vector,
        reach: f32,
        filter: LibraryFilter<'_>,
    ) -> Option<ShapeHit> {
        let pipeline = self.pipeline(filter);
        let (handle, nearest) = pipeline.project_point(point, reach, true)?;
        let normal = (point - nearest.point).try_normalize()?;
        (!nearest.is_inside).then_some(ShapeHit {
            entity: self.collider_entity(handle)?,
            distance: 0.0,
            point: nearest.point,
            normal,
        })
    }

    /// The queries of the library over the tree of the broad phase.
    pub(crate) fn pipeline<'a>(&'a self, filter: LibraryFilter<'a>) -> QueryPipeline<'a> {
        self.broad_phase.as_query_pipeline(
            &crate::cast::DISPATCHER,
            &self.bodies,
            &self.colliders,
            filter,
        )
    }

    /// The colliders of the entities that a filter leaves out.
    fn excluded(&self, filter: &QueryFilter) -> Vec<ColliderHandle> {
        let colliders = filter.exclude.iter();
        colliders
            .filter_map(|entity| self.collider_handle(*entity))
            .collect()
    }

    /// Whether a query meets a collider: it has an entity, the entity is not left out, and
    /// it is in a group of the mask.
    fn admits(
        &self,
        filter: &QueryFilter,
        excluded: &[ColliderHandle],
        handle: ColliderHandle,
        collider: &LibraryCollider,
    ) -> bool {
        let in_mask = filter.mask.is_none_or(|mask| {
            let memberships = collider.collision_groups().memberships.bits();
            memberships & mask != 0
        });
        in_mask && !excluded.contains(&handle) && self.collider_entity(handle).is_some()
    }
}

/// The filter of the library for a filter of the engine and its test of each collider.
fn library_filter<'a>(filter: &QueryFilter, admits: &'a Admits<'a>) -> LibraryFilter<'a> {
    let mut flags = QueryFilterFlags::empty();
    if filter.skip_sensors {
        flags |= QueryFilterFlags::EXCLUDE_SENSORS;
    }
    LibraryFilter {
        flags,
        predicate: Some(admits),
        ..LibraryFilter::default()
    }
}

/// Position and rotation of a shape that is cast, as the library wants them.
#[cfg(dim3)]
fn pose(position: Vector, rotation: Rotation) -> Pose {
    // The library wants a rotation of length one.
    Pose::from_parts(position, rotation.normalize())
}

/// Position and rotation of a shape that is cast, as the library wants them.
#[cfg(dim2)]
fn pose(position: Vector, rotation: Rotation) -> Pose {
    Pose::new(position, rotation)
}

#[cfg(all(test, dim3))]
mod cost;
