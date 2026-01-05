//! High-level entity builder for ergonomic scene creation.
//!
//! This module provides a fluent API for creating entities in a scene,
//! reducing boilerplate and making code more readable.
//!
//! # Example
//!
//! ```rust,ignore
//! use vibe_scene::{SceneDocument, SceneBuilderExt};
//!
//! let mut scene = SceneDocument::new("My Scene");
//!
//! // Spawn a camera
//! scene.spawn_camera()
//!     .position(0.0, 2.0, 4.0)
//!     .looking_at(Vec3::ZERO)
//!     .build();
//!
//! // Spawn a cube with physics
//! scene.spawn_cube()
//!     .position(0.0, 1.0, 0.0)
//!     .color(Color::RED)
//!     .build();
//! ```

use crate::{ComponentData, EntityData, SceneDocument};
use glam::{Quat, Vec3, Vec4};
use serde::Serialize;
use uuid::Uuid;
use vibe_renderer::{Camera, Material, Mesh, MeshSource, PrimitiveType, Projection};

// Note: Color type is defined in vibe-engine::math
// The builder accepts impl Into<[f32; 4]> to work with any color type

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
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type")]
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

/// Builder for creating entities with a fluent API.
///
/// Obtained through [`SceneBuilderExt`] methods on [`SceneDocument`].
pub struct EntityBuilder<'a> {
    scene: &'a mut SceneDocument,
    entity: EntityData,
}

impl<'a> EntityBuilder<'a> {
    /// Creates a new entity builder.
    pub fn new(scene: &'a mut SceneDocument, name: impl Into<String>) -> Self {
        Self {
            scene,
            entity: EntityData::new(name),
        }
    }

    // ===== Transform Methods =====

    /// Sets the position of the entity.
    #[must_use]
    pub fn position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.entity.transform.position = Vec3::new(x, y, z);
        self
    }

    /// Sets the position from a Vec3.
    #[must_use]
    pub fn position_vec(mut self, position: Vec3) -> Self {
        self.entity.transform.position = position;
        self
    }

    /// Sets the rotation of the entity.
    #[must_use]
    pub fn rotation(mut self, rotation: Quat) -> Self {
        self.entity.transform.rotation = rotation;
        self
    }

    /// Sets the rotation from Euler angles (in radians).
    #[must_use]
    pub fn rotation_euler(mut self, x: f32, y: f32, z: f32) -> Self {
        self.entity.transform.rotation = Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
        self
    }

    /// Sets the rotation from Euler angles (in degrees).
    #[must_use]
    pub fn rotation_degrees(mut self, x: f32, y: f32, z: f32) -> Self {
        self.entity.transform.rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            x.to_radians(),
            y.to_radians(),
            z.to_radians(),
        );
        self
    }

    /// Sets the scale of the entity.
    #[must_use]
    pub fn scale(mut self, x: f32, y: f32, z: f32) -> Self {
        self.entity.transform.scale = Vec3::new(x, y, z);
        self
    }

    /// Sets uniform scale on all axes.
    #[must_use]
    pub fn uniform_scale(mut self, scale: f32) -> Self {
        self.entity.transform.scale = Vec3::splat(scale);
        self
    }

    /// Sets the transform to look at a target position.
    #[must_use]
    pub fn looking_at(mut self, target: Vec3) -> Self {
        let forward = (target - self.entity.transform.position).normalize_or_zero();
        if forward.length_squared() > 0.0001 {
            // Calculate rotation to look at target (assuming -Z is forward)
            let up = Vec3::Y;
            let right = forward.cross(up).normalize_or_zero();
            let adjusted_up = right.cross(forward).normalize_or_zero();

            if right.length_squared() > 0.0001 && adjusted_up.length_squared() > 0.0001 {
                self.entity.transform.rotation =
                    Quat::from_rotation_arc(Vec3::NEG_Z, forward.normalize());
            }
        }
        self
    }

    // ===== Mesh Methods =====

    /// Sets the mesh to a cube primitive.
    #[must_use]
    pub fn mesh_cube(self) -> Self {
        self.with_mesh(MeshSource::Primitive(PrimitiveType::Cube))
    }

    /// Sets the mesh to a sphere primitive.
    #[must_use]
    pub fn mesh_sphere(self) -> Self {
        self.with_mesh(MeshSource::Primitive(PrimitiveType::Sphere {
            subdivisions: 16,
        }))
    }

    /// Sets the mesh to a plane primitive.
    #[must_use]
    pub fn mesh_plane(self) -> Self {
        self.with_mesh(MeshSource::Primitive(PrimitiveType::Plane))
    }

    /// Sets the mesh to a cylinder primitive.
    #[must_use]
    pub fn mesh_cylinder(self, radius: f32, height: f32) -> Self {
        self.with_mesh(MeshSource::Primitive(PrimitiveType::Cylinder {
            radius,
            height,
        }))
    }

    /// Sets the mesh to a capsule primitive.
    #[must_use]
    pub fn mesh_capsule(self, radius: f32, height: f32) -> Self {
        self.with_mesh(MeshSource::Primitive(PrimitiveType::Capsule {
            radius,
            height,
        }))
    }

    /// Sets the mesh from an asset path.
    #[must_use]
    pub fn mesh_asset(self, path: impl Into<String>) -> Self {
        self.with_mesh(MeshSource::Asset(path.into()))
    }

    fn with_mesh(mut self, source: MeshSource) -> Self {
        let mesh = Mesh {
            source,
            gpu_mesh_id: None,
        };
        if let Ok(data) = ComponentData::from_value(&mesh) {
            self.entity.components.insert("Mesh".to_string(), data);
        }
        self
    }

    // ===== Material Methods =====

    /// Sets the material color.
    ///
    /// Accepts any type that can be converted to `[f32; 4]`, including:
    /// - `vibe_engine::math::Color`
    /// - `[f32; 4]` arrays
    /// - `(f32, f32, f32, f32)` tuples
    #[must_use]
    pub fn color(mut self, color: impl Into<[f32; 4]>) -> Self {
        let arr = color.into();
        let material = Material {
            base_color: Vec4::new(arr[0], arr[1], arr[2], arr[3]),
            ..Default::default()
        };
        if let Ok(data) = ComponentData::from_value(&material) {
            self.entity.components.insert("Material".to_string(), data);
        }
        self
    }

    /// Sets the material color from RGB values.
    #[must_use]
    pub fn color_rgb(self, r: f32, g: f32, b: f32) -> Self {
        self.color([r, g, b, 1.0])
    }

    /// Sets a full material.
    #[must_use]
    pub fn material(mut self, material: &Material) -> Self {
        if let Ok(data) = ComponentData::from_value(material) {
            self.entity.components.insert("Material".to_string(), data);
        }
        self
    }

    // ===== Camera Methods =====

    /// Adds a perspective camera component.
    #[must_use]
    pub fn camera_perspective(mut self, fov_degrees: f32) -> Self {
        let camera = Camera {
            projection: Projection::Perspective {
                fov: fov_degrees.to_radians(),
                aspect: 16.0 / 9.0,
                near: 0.1,
                far: 1000.0,
            },
            ..Default::default()
        };
        if let Ok(data) = ComponentData::from_value(&camera) {
            self.entity.components.insert("Camera".to_string(), data);
        }
        self
    }

    /// Adds an orthographic camera component.
    #[must_use]
    pub fn camera_orthographic(mut self, size: f32) -> Self {
        let half = size / 2.0;
        let camera = Camera {
            projection: Projection::Orthographic {
                left: -half,
                right: half,
                bottom: -half,
                top: half,
                near: 0.1,
                far: 1000.0,
            },
            ..Default::default()
        };
        if let Ok(data) = ComponentData::from_value(&camera) {
            self.entity.components.insert("Camera".to_string(), data);
        }
        self
    }

    /// Adds a custom camera component.
    #[must_use]
    pub fn camera(mut self, camera: &Camera) -> Self {
        if let Ok(data) = ComponentData::from_value(camera) {
            self.entity.components.insert("Camera".to_string(), data);
        }
        self
    }

    // ===== Physics Methods =====

    /// Adds a rigid body component.
    #[must_use]
    pub fn rigid_body(mut self, body_type: RigidBodyType) -> Self {
        if let Ok(data) = ComponentData::from_value(&body_type) {
            self.entity.components.insert("RigidBody".to_string(), data);
        }
        self
    }

    /// Shorthand for adding a dynamic rigid body.
    #[must_use]
    pub fn with_physics(self, body_type: RigidBodyType) -> Self {
        self.rigid_body(body_type)
    }

    /// Adds a box collider.
    #[must_use]
    pub fn collider_box(mut self, half_x: f32, half_y: f32, half_z: f32) -> Self {
        let shape = ColliderShape::Box {
            half_x,
            half_y,
            half_z,
        };
        if let Ok(data) = ComponentData::from_value(&shape) {
            self.entity.components.insert("Collider".to_string(), data);
        }
        self
    }

    /// Adds a sphere collider.
    #[must_use]
    pub fn collider_sphere(mut self, radius: f32) -> Self {
        let shape = ColliderShape::Sphere { radius };
        if let Ok(data) = ComponentData::from_value(&shape) {
            self.entity.components.insert("Collider".to_string(), data);
        }
        self
    }

    /// Adds a capsule collider.
    #[must_use]
    pub fn collider_capsule(mut self, radius: f32, half_height: f32) -> Self {
        let shape = ColliderShape::Capsule {
            radius,
            half_height,
        };
        if let Ok(data) = ComponentData::from_value(&shape) {
            self.entity.components.insert("Collider".to_string(), data);
        }
        self
    }

    /// Adds a cylinder collider.
    #[must_use]
    pub fn collider_cylinder(mut self, radius: f32, half_height: f32) -> Self {
        let shape = ColliderShape::Cylinder {
            radius,
            half_height,
        };
        if let Ok(data) = ComponentData::from_value(&shape) {
            self.entity.components.insert("Collider".to_string(), data);
        }
        self
    }

    // ===== Hierarchy Methods =====

    /// Sets the parent entity.
    #[must_use]
    pub fn parent(mut self, parent_id: Uuid) -> Self {
        self.entity.parent = Some(parent_id);
        self
    }

    // ===== Tag Methods =====

    /// Adds a tag to the entity.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.entity.tags.push(tag.into());
        self
    }

    /// Adds multiple tags to the entity.
    #[must_use]
    pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.entity.tags.extend(tags.into_iter().map(Into::into));
        self
    }

    // ===== Custom Component Methods =====

    /// Adds a custom component by name and serializable value.
    #[must_use]
    pub fn component<T: Serialize>(mut self, name: impl Into<String>, value: &T) -> Self {
        if let Ok(data) = ComponentData::from_value(value) {
            self.entity.components.insert(name.into(), data);
        }
        self
    }

    /// Adds a component from raw `ComponentData`.
    #[must_use]
    pub fn component_data(mut self, name: impl Into<String>, data: ComponentData) -> Self {
        self.entity.components.insert(name.into(), data);
        self
    }

    // ===== Build Methods =====

    /// Finishes building the entity and adds it to the scene.
    /// Returns the entity's UUID.
    #[must_use]
    pub fn build(self) -> Uuid {
        let id = self.entity.id;
        self.scene.add_entity(self.entity);
        id
    }

    /// Returns the entity data without adding it to the scene.
    #[must_use]
    pub fn into_entity(self) -> EntityData {
        self.entity
    }
}

/// Extension trait for ergonomic entity creation on [`SceneDocument`].
pub trait SceneBuilderExt {
    /// Creates a new entity builder with the given name.
    fn spawn(&mut self, name: impl Into<String>) -> EntityBuilder<'_>;

    /// Creates a new cube entity.
    fn spawn_cube(&mut self) -> EntityBuilder<'_>;

    /// Creates a new sphere entity.
    fn spawn_sphere(&mut self) -> EntityBuilder<'_>;

    /// Creates a new plane entity.
    fn spawn_plane(&mut self) -> EntityBuilder<'_>;

    /// Creates a new camera entity with default perspective projection.
    fn spawn_camera(&mut self) -> EntityBuilder<'_>;

    /// Creates a new empty entity (no mesh or material).
    fn spawn_empty(&mut self, name: impl Into<String>) -> EntityBuilder<'_>;
}

// Default colors as [r, g, b, a] arrays
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const GRAY: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

impl SceneBuilderExt for SceneDocument {
    fn spawn(&mut self, name: impl Into<String>) -> EntityBuilder<'_> {
        EntityBuilder::new(self, name)
    }

    fn spawn_cube(&mut self) -> EntityBuilder<'_> {
        EntityBuilder::new(self, "Cube").mesh_cube().color(WHITE)
    }

    fn spawn_sphere(&mut self) -> EntityBuilder<'_> {
        EntityBuilder::new(self, "Sphere")
            .mesh_sphere()
            .color(WHITE)
    }

    fn spawn_plane(&mut self) -> EntityBuilder<'_> {
        EntityBuilder::new(self, "Plane").mesh_plane().color(GRAY)
    }

    fn spawn_camera(&mut self) -> EntityBuilder<'_> {
        EntityBuilder::new(self, "Camera").camera_perspective(60.0)
    }

    fn spawn_empty(&mut self, name: impl Into<String>) -> EntityBuilder<'_> {
        EntityBuilder::new(self, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_cube() {
        let mut scene = SceneDocument::new("Test");
        let id = scene.spawn_cube().position(1.0, 2.0, 3.0).build();

        let entity = scene.get_entity(id).unwrap();
        assert_eq!(entity.name, "Cube");
        assert_eq!(entity.transform.position, Vec3::new(1.0, 2.0, 3.0));
        assert!(entity.has_component("Mesh"));
        assert!(entity.has_component("Material"));
    }

    #[test]
    fn test_spawn_camera() {
        let mut scene = SceneDocument::new("Test");
        let id = scene
            .spawn_camera()
            .position(0.0, 5.0, 10.0)
            .looking_at(Vec3::ZERO)
            .build();

        let entity = scene.get_entity(id).unwrap();
        assert_eq!(entity.name, "Camera");
        assert!(entity.has_component("Camera"));
    }

    #[test]
    fn test_spawn_with_physics() {
        let mut scene = SceneDocument::new("Test");
        let id = scene
            .spawn_cube()
            .position(0.0, 5.0, 0.0)
            .rigid_body(RigidBodyType::Dynamic)
            .collider_box(0.5, 0.5, 0.5)
            .build();

        let entity = scene.get_entity(id).unwrap();
        assert!(entity.has_component("RigidBody"));
        assert!(entity.has_component("Collider"));
    }

    #[test]
    fn test_spawn_with_tags() {
        let mut scene = SceneDocument::new("Test");
        let id = scene.spawn_cube().tag("player").tag("controllable").build();

        let entity = scene.get_entity(id).unwrap();
        assert!(entity.has_tag("player"));
        assert!(entity.has_tag("controllable"));
    }

    #[test]
    fn test_spawn_with_parent() {
        let mut scene = SceneDocument::new("Test");
        let parent_id = scene.spawn_empty("Parent").build();
        let child_id = scene
            .spawn_cube()
            .parent(parent_id)
            .position(0.0, 1.0, 0.0)
            .build();

        let child = scene.get_entity(child_id).unwrap();
        assert_eq!(child.parent, Some(parent_id));
    }

    #[test]
    fn test_custom_component() {
        #[derive(Serialize)]
        struct Health {
            current: u32,
            max: u32,
        }

        let mut scene = SceneDocument::new("Test");
        let id = scene
            .spawn_cube()
            .component(
                "Health",
                &Health {
                    current: 100,
                    max: 100,
                },
            )
            .build();

        let entity = scene.get_entity(id).unwrap();
        assert!(entity.has_component("Health"));
    }
}
