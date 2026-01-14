//! Physics components for entities.

use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
#[cfg(feature = "3d")]
use glam::Vec3;

// =============================================================================
// RigidBody (shared across dimensions)
// =============================================================================

/// Rigid body type determining how an entity participates in physics.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RigidBodyType {
    /// Affected by forces and collisions.
    #[default]
    Dynamic,
    /// Never moves, infinite mass (floors, walls).
    Static,
    /// Moved by code, affects dynamic bodies but not affected by them.
    /// Position is set directly.
    KinematicPositionBased,
    /// Moved by code via velocity, affects dynamic bodies.
    KinematicVelocityBased,
}

// =============================================================================
// 2D Components
// =============================================================================

#[cfg(all(feature = "2d", not(feature = "3d")))]
mod dim2 {
    use super::*;

    /// 2D collider shapes.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub enum ColliderShape {
        /// Rectangle with half-extents.
        Box { half_extents: Vec2 },
        /// Circle with radius.
        Circle { radius: f32 },
        /// Capsule along Y axis.
        Capsule { half_height: f32, radius: f32 },
        /// Convex polygon from points.
        ConvexPolygon { points: Vec<Vec2> },
        /// Line segment.
        Segment { a: Vec2, b: Vec2 },
        /// Triangle.
        Triangle { a: Vec2, b: Vec2, c: Vec2 },
    }

    impl ColliderShape {
        /// Creates a box collider with the given half-extents.
        pub fn cuboid(half_x: f32, half_y: f32) -> Self {
            Self::Box {
                half_extents: Vec2::new(half_x, half_y),
            }
        }

        /// Creates a circle collider.
        pub fn circle(radius: f32) -> Self {
            Self::Circle { radius }
        }

        /// Creates a capsule collider.
        pub fn capsule(half_height: f32, radius: f32) -> Self {
            Self::Capsule {
                half_height,
                radius,
            }
        }
    }

    /// 2D collider component.
    #[derive(Component, Debug, Clone, Serialize, Deserialize)]
    pub struct Collider {
        /// The collision shape.
        pub shape: ColliderShape,
        /// Whether this is a sensor (trigger) that doesn't generate contact forces.
        pub sensor: bool,
        /// Friction coefficient (0.0 - 1.0).
        pub friction: f32,
        /// Restitution (bounciness) coefficient (0.0 - 1.0).
        pub restitution: f32,
        /// Density for mass computation (kg/m²).
        pub density: f32,
    }

    impl Default for Collider {
        fn default() -> Self {
            Self {
                shape: ColliderShape::Circle { radius: 0.5 },
                sensor: false,
                friction: 0.5,
                restitution: 0.0,
                density: 1.0,
            }
        }
    }

    impl Collider {
        /// Creates a new collider with the given shape.
        pub fn new(shape: ColliderShape) -> Self {
            Self {
                shape,
                ..Default::default()
            }
        }

        /// Creates a box collider.
        pub fn cuboid(half_x: f32, half_y: f32) -> Self {
            Self::new(ColliderShape::cuboid(half_x, half_y))
        }

        /// Creates a circle collider.
        pub fn circle(radius: f32) -> Self {
            Self::new(ColliderShape::circle(radius))
        }

        /// Creates a capsule collider.
        pub fn capsule(half_height: f32, radius: f32) -> Self {
            Self::new(ColliderShape::capsule(half_height, radius))
        }

        /// Sets this collider as a sensor.
        pub fn sensor(mut self) -> Self {
            self.sensor = true;
            self
        }

        /// Sets the friction coefficient.
        pub fn with_friction(mut self, friction: f32) -> Self {
            self.friction = friction;
            self
        }

        /// Sets the restitution (bounciness).
        pub fn with_restitution(mut self, restitution: f32) -> Self {
            self.restitution = restitution;
            self
        }

        /// Sets the density.
        pub fn with_density(mut self, density: f32) -> Self {
            self.density = density;
            self
        }
    }

    /// 2D velocity component.
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct Velocity {
        /// Linear velocity in units per second.
        pub linear: Vec2,
        /// Angular velocity in radians per second.
        pub angular: f32,
    }

    impl Velocity {
        /// Creates a new velocity.
        pub fn new(linear: Vec2, angular: f32) -> Self {
            Self { linear, angular }
        }

        /// Creates a velocity with only linear component.
        pub fn linear(linear: Vec2) -> Self {
            Self {
                linear,
                angular: 0.0,
            }
        }
    }

    /// 2D external force component (persistent).
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct ExternalForce {
        /// Force vector.
        pub force: Vec2,
        /// Torque (scalar in 2D).
        pub torque: f32,
    }

    impl ExternalForce {
        /// Creates a new external force.
        pub fn new(force: Vec2, torque: f32) -> Self {
            Self { force, torque }
        }
    }

    /// 2D external impulse component (one-shot, cleared after application).
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct ExternalImpulse {
        /// Impulse vector.
        pub impulse: Vec2,
        /// Torque impulse (scalar in 2D).
        pub torque_impulse: f32,
    }

    impl ExternalImpulse {
        /// Creates a new impulse.
        pub fn new(impulse: Vec2, torque_impulse: f32) -> Self {
            Self {
                impulse,
                torque_impulse,
            }
        }

        /// Creates an impulse with only linear component.
        pub fn linear(impulse: Vec2) -> Self {
            Self {
                impulse,
                torque_impulse: 0.0,
            }
        }
    }

    /// 2D axis locking.
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct LockedAxes {
        /// Lock X translation.
        pub translation_x: bool,
        /// Lock Y translation.
        pub translation_y: bool,
        /// Lock rotation.
        pub rotation: bool,
    }

    impl LockedAxes {
        /// Lock all axes.
        pub fn all() -> Self {
            Self {
                translation_x: true,
                translation_y: true,
                rotation: true,
            }
        }

        /// Lock rotation only (common for platformer characters).
        pub fn rotation_locked() -> Self {
            Self {
                rotation: true,
                ..Default::default()
            }
        }
    }
}

// =============================================================================
// 3D Components
// =============================================================================

#[cfg(feature = "3d")]
mod dim3 {
    use super::{Component, Deserialize, Serialize, Vec3};

    /// 3D collider shapes.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub enum ColliderShape {
        /// Box with half-extents.
        Box { half_extents: Vec3 },
        /// Sphere with radius.
        Sphere { radius: f32 },
        /// Capsule along Y axis.
        Capsule { half_height: f32, radius: f32 },
        /// Cylinder along Y axis.
        Cylinder { half_height: f32, radius: f32 },
        /// Cone along Y axis.
        Cone { half_height: f32, radius: f32 },
        /// Convex hull from points.
        ConvexHull { points: Vec<Vec3> },
        /// Triangle mesh (for static geometry only).
        TriMesh {
            vertices: Vec<Vec3>,
            indices: Vec<[u32; 3]>,
        },
    }

    impl ColliderShape {
        /// Creates a box collider with the given half-extents.
        #[must_use]
        pub fn cuboid(half_x: f32, half_y: f32, half_z: f32) -> Self {
            Self::Box {
                half_extents: Vec3::new(half_x, half_y, half_z),
            }
        }

        /// Creates a sphere collider.
        #[must_use]
        pub fn sphere(radius: f32) -> Self {
            Self::Sphere { radius }
        }

        /// Creates a capsule collider.
        #[must_use]
        pub fn capsule(half_height: f32, radius: f32) -> Self {
            Self::Capsule {
                half_height,
                radius,
            }
        }

        /// Creates a cylinder collider.
        #[must_use]
        pub fn cylinder(half_height: f32, radius: f32) -> Self {
            Self::Cylinder {
                half_height,
                radius,
            }
        }
    }

    /// 3D collider component.
    #[derive(Component, Debug, Clone, Serialize, Deserialize)]
    pub struct Collider {
        /// The collision shape.
        pub shape: ColliderShape,
        /// Whether this is a sensor (trigger) that doesn't generate contact forces.
        pub sensor: bool,
        /// Friction coefficient (0.0 - 1.0).
        pub friction: f32,
        /// Restitution (bounciness) coefficient (0.0 - 1.0).
        pub restitution: f32,
        /// Density for mass computation (kg/m³).
        pub density: f32,
    }

    impl Default for Collider {
        fn default() -> Self {
            Self {
                shape: ColliderShape::Sphere { radius: 0.5 },
                sensor: false,
                friction: 0.5,
                restitution: 0.0,
                density: 1.0,
            }
        }
    }

    impl Collider {
        /// Creates a new collider with the given shape.
        #[must_use]
        pub fn new(shape: ColliderShape) -> Self {
            Self {
                shape,
                ..Default::default()
            }
        }

        /// Creates a box collider.
        #[must_use]
        pub fn cuboid(half_x: f32, half_y: f32, half_z: f32) -> Self {
            Self::new(ColliderShape::cuboid(half_x, half_y, half_z))
        }

        /// Creates a sphere collider.
        #[must_use]
        pub fn sphere(radius: f32) -> Self {
            Self::new(ColliderShape::sphere(radius))
        }

        /// Creates a capsule collider.
        #[must_use]
        pub fn capsule(half_height: f32, radius: f32) -> Self {
            Self::new(ColliderShape::capsule(half_height, radius))
        }

        /// Creates a cylinder collider.
        #[must_use]
        pub fn cylinder(half_height: f32, radius: f32) -> Self {
            Self::new(ColliderShape::cylinder(half_height, radius))
        }

        /// Sets this collider as a sensor.
        #[must_use]
        pub fn sensor(mut self) -> Self {
            self.sensor = true;
            self
        }

        /// Sets the friction coefficient.
        #[must_use]
        pub fn with_friction(mut self, friction: f32) -> Self {
            self.friction = friction;
            self
        }

        /// Sets the restitution (bounciness).
        #[must_use]
        pub fn with_restitution(mut self, restitution: f32) -> Self {
            self.restitution = restitution;
            self
        }

        /// Sets the density.
        #[must_use]
        pub fn with_density(mut self, density: f32) -> Self {
            self.density = density;
            self
        }
    }

    /// 3D velocity component.
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct Velocity {
        /// Linear velocity in units per second.
        pub linear: Vec3,
        /// Angular velocity in radians per second (axis-angle representation).
        pub angular: Vec3,
    }

    impl Velocity {
        /// Creates a new velocity.
        #[must_use]
        pub fn new(linear: Vec3, angular: Vec3) -> Self {
            Self { linear, angular }
        }

        /// Creates a velocity with only linear component.
        #[must_use]
        pub fn linear(linear: Vec3) -> Self {
            Self {
                linear,
                angular: Vec3::ZERO,
            }
        }
    }

    /// 3D external force component (persistent).
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct ExternalForce {
        /// Force vector.
        pub force: Vec3,
        /// Torque vector.
        pub torque: Vec3,
    }

    impl ExternalForce {
        /// Creates a new external force.
        #[must_use]
        pub fn new(force: Vec3, torque: Vec3) -> Self {
            Self { force, torque }
        }
    }

    /// 3D external impulse component (one-shot, cleared after application).
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    pub struct ExternalImpulse {
        /// Impulse vector.
        pub impulse: Vec3,
        /// Torque impulse vector.
        pub torque_impulse: Vec3,
    }

    impl ExternalImpulse {
        /// Creates a new impulse.
        #[must_use]
        pub fn new(impulse: Vec3, torque_impulse: Vec3) -> Self {
            Self {
                impulse,
                torque_impulse,
            }
        }

        /// Creates an impulse with only linear component.
        #[must_use]
        pub fn linear(impulse: Vec3) -> Self {
            Self {
                impulse,
                torque_impulse: Vec3::ZERO,
            }
        }
    }

    /// 3D axis locking.
    #[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
    #[allow(clippy::struct_excessive_bools)]
    pub struct LockedAxes {
        /// Lock X translation.
        pub translation_x: bool,
        /// Lock Y translation.
        pub translation_y: bool,
        /// Lock Z translation.
        pub translation_z: bool,
        /// Lock X rotation.
        pub rotation_x: bool,
        /// Lock Y rotation.
        pub rotation_y: bool,
        /// Lock Z rotation.
        pub rotation_z: bool,
    }

    impl LockedAxes {
        /// Lock all axes.
        #[must_use]
        pub fn all() -> Self {
            Self {
                translation_x: true,
                translation_y: true,
                translation_z: true,
                rotation_x: true,
                rotation_y: true,
                rotation_z: true,
            }
        }

        /// Lock all rotation axes.
        #[must_use]
        pub fn rotation_locked() -> Self {
            Self {
                rotation_x: true,
                rotation_y: true,
                rotation_z: true,
                ..Default::default()
            }
        }
    }
}

// =============================================================================
// Shared Components (dimension-agnostic)
// =============================================================================

/// Gravity scale for per-entity gravity modification.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct GravityScale(pub f32);

impl Default for GravityScale {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Velocity damping (simulates air resistance).
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct Damping {
    /// Linear velocity damping.
    pub linear: f32,
    /// Angular velocity damping.
    pub angular: f32,
}

impl Default for Damping {
    fn default() -> Self {
        Self {
            linear: 0.0,
            angular: 0.0,
        }
    }
}

impl Damping {
    /// Creates new damping values.
    #[must_use]
    pub fn new(linear: f32, angular: f32) -> Self {
        Self { linear, angular }
    }
}

/// Collision groups for filtering collisions.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct CollisionGroups {
    /// Bit mask of groups this entity belongs to.
    pub memberships: u32,
    /// Bit mask of groups this entity can collide with.
    pub filters: u32,
}

impl Default for CollisionGroups {
    fn default() -> Self {
        Self {
            memberships: 0xFFFF_FFFF,
            filters: 0xFFFF_FFFF,
        }
    }
}

impl CollisionGroups {
    /// Creates collision groups with specific membership and filter.
    #[must_use]
    pub fn new(memberships: u32, filters: u32) -> Self {
        Self {
            memberships,
            filters,
        }
    }
}

/// Continuous collision detection mode.
#[derive(Component, Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub enum Ccd {
    /// CCD disabled (default).
    #[default]
    Disabled,
    /// CCD enabled for fast-moving objects.
    Enabled,
}

/// Marker for sensor colliders (triggers).
#[derive(Component, Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Sensor;

// Re-export dimension-specific types
// When both features are enabled, prefer 3d (since it's the default)
#[cfg(all(feature = "2d", not(feature = "3d")))]
pub use dim2::*;
#[cfg(feature = "3d")]
pub use dim3::*;
