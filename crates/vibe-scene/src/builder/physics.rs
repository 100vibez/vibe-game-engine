//! The physics values of the entity builder, in the shape that a scene stores them.

use serde::Serialize;
use serde_json::json;

/// Rigid body type for physics.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum RigidBodyType {
    /// Dynamic body affected by forces and collisions.
    Dynamic,
    /// Static body that doesn't move.
    Static,
    /// Kinematic body controlled by user, not physics.
    KinematicPositionBased,
    /// Kinematic body with velocity control.
    KinematicVelocityBased,
}

/// Collider shape for physics.
///
/// It is written to a scene in the shape that the collider of the physics crate reads: a
/// box, for example, as `{ "Box": { "half_extents": [x, y, z] } }`.
#[derive(Clone, Debug)]
pub enum ColliderShape {
    /// Box collider with half-extents.
    Box {
        half_x: f32,
        half_y: f32,
        half_z: f32,
    },
    /// Sphere collider.
    Sphere { radius: f32 },
    /// Capsule collider along Y axis.
    Capsule { radius: f32, half_height: f32 },
    /// Cylinder collider along Y axis.
    Cylinder { radius: f32, half_height: f32 },
}

impl ColliderShape {
    /// The shape as the data of a scene.
    pub(super) fn to_scene(&self) -> serde_json::Value {
        match *self {
            Self::Box {
                half_x,
                half_y,
                half_z,
            } => json!({ "Box": { "half_extents": [half_x, half_y, half_z] } }),
            Self::Sphere { radius } => json!({ "Sphere": { "radius": radius } }),
            Self::Capsule {
                radius,
                half_height,
            } => json!({ "Capsule": { "half_height": half_height, "radius": radius } }),
            Self::Cylinder {
                radius,
                half_height,
            } => json!({ "Cylinder": { "half_height": half_height, "radius": radius } }),
        }
    }
}

impl Serialize for ColliderShape {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_scene().serialize(serializer)
    }
}
