//! The 3D collider component and the placement of its shape.

use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use super::collider_shape::ColliderShape;

/// 3D collider component.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Collider {
    /// The collision shape.
    pub shape: ColliderShape,
    /// Position of the shape relative to the entity pivot, in metres before entity scale.
    #[serde(default, deserialize_with = "finite_vector")]
    pub local_position: Vec3,
    /// Euler XYZ angles of the shape relative to the entity, in degrees.
    #[serde(default, deserialize_with = "finite_vector")]
    pub local_rotation_degrees: Vec3,
    /// Whether this is a sensor (trigger) that doesn't generate contact forces.
    pub sensor: bool,
    /// Friction coefficient (0.0 - 1.0).
    pub friction: f32,
    /// Restitution (bounciness) coefficient (0.0 - 1.0).
    pub restitution: f32,
    /// Density for mass computation (kg/m³).
    pub density: f32,
    /// Whether a contact of this collider that starts with force sends a `ContactImpact`.
    pub impact_events: bool,
    /// The impulse along the normal, in N·s, above which a contact starts with force.
    pub impact_threshold: f32,
}

impl Default for Collider {
    fn default() -> Self {
        Self {
            shape: ColliderShape::Sphere { radius: 0.5 },
            local_position: Vec3::ZERO,
            local_rotation_degrees: Vec3::ZERO,
            sensor: false,
            friction: 0.5,
            restitution: 0.0,
            density: 1.0,
            impact_events: false,
            impact_threshold: 0.5,
        }
    }
}

fn finite_vector<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Vec3, D::Error> {
    let v = Vec3::deserialize(reader)?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(serde::de::Error::custom(
            "the collider pose needs three finite numbers",
        ))
    }
}

impl Collider {
    /// Sets the collider's local displacement and XYZ angles in degrees.
    #[must_use]
    pub fn with_local_pose(mut self, position: Vec3, rotation_degrees: Vec3) -> Self {
        self.local_position = position;
        self.local_rotation_degrees = rotation_degrees;
        self
    }

    /// The relative orientation of the collider.
    #[must_use]
    pub fn local_rotation(&self) -> Quat {
        let angles = self.local_rotation_degrees * (std::f32::consts::PI / 180.);
        Quat::from_euler(EulerRot::XYZ, angles.x, angles.y, angles.z)
    }

    /// Maps unscaled shape coordinates to the world using the physics placement rule.
    /// Shape dimensions use absolute scale, and displacement uses signed scale.
    #[must_use]
    pub fn shape_matrix(&self, entity_world: Mat4) -> Mat4 {
        let (scale, rotation, position) = entity_world.to_scale_rotation_translation();
        Mat4::from_scale_rotation_translation(
            scale.abs(),
            rotation * self.local_rotation(),
            position + rotation * (scale * self.local_position),
        )
    }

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
