//! GPU-side object data structures.
//!
//! This module defines the per-object data that is stored in GPU storage buffers
//! for efficient GPU-driven rendering.

use super::{MaterialId, MeshId};
use bytemuck::{Pod, Zeroable};

/// Per-object transformation data for GPU rendering.
///
/// This structure contains the transformation matrices needed for rendering
/// an object. It is designed for efficient GPU storage buffer access.
///
/// # Memory Layout (128 bytes)
///
/// ```text
/// Offset  Size  Field
/// ------  ----  -----
/// 0       64    model (mat4x4)
/// 64      64    normal_matrix (mat4x4)
/// ```
///
/// The normal matrix is the inverse transpose of the upper-left 3x3 of the
/// model matrix. It is used to correctly transform normals under non-uniform
/// scaling. We store a full mat4x4 for alignment purposes.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::scene::ObjectData;
/// use glam::Mat4;
///
/// // Create object data from a model matrix
/// let model = Mat4::from_scale_rotation_translation(
///     glam::Vec3::ONE,
///     glam::Quat::IDENTITY,
///     glam::Vec3::new(0.0, 1.0, 0.0),
/// );
/// let object_data = ObjectData::from_model(model);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ObjectData {
    /// Model transformation matrix (local to world space).
    pub model: [[f32; 4]; 4],

    /// Normal matrix (inverse transpose of model matrix).
    ///
    /// Used to correctly transform normals and tangents to world space.
    /// For uniform scaling, this is equivalent to the model matrix.
    pub normal_matrix: [[f32; 4]; 4],
}

impl ObjectData {
    /// Creates object data with identity matrices.
    #[inline]
    #[must_use]
    pub fn identity() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
        }
    }

    /// Creates object data from a model matrix.
    ///
    /// Automatically computes the normal matrix as the inverse transpose.
    ///
    /// # Arguments
    ///
    /// * `model` - The model transformation matrix
    #[inline]
    #[must_use]
    pub fn from_model(model: glam::Mat4) -> Self {
        let normal_matrix = model.inverse().transpose();
        Self {
            model: model.to_cols_array_2d(),
            normal_matrix: normal_matrix.to_cols_array_2d(),
        }
    }

    /// Creates object data from separate components.
    ///
    /// # Arguments
    ///
    /// * `translation` - Position in world space
    /// * `rotation` - Orientation as a quaternion
    /// * `scale` - Non-uniform scale factors
    #[inline]
    #[must_use]
    pub fn from_components(
        translation: glam::Vec3,
        rotation: glam::Quat,
        scale: glam::Vec3,
    ) -> Self {
        let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, translation);
        Self::from_model(model)
    }

    /// Updates the model matrix and recomputes the normal matrix.
    ///
    /// # Arguments
    ///
    /// * `model` - The new model transformation matrix
    #[inline]
    pub fn set_model(&mut self, model: glam::Mat4) {
        self.model = model.to_cols_array_2d();
        self.normal_matrix = model.inverse().transpose().to_cols_array_2d();
    }

    /// Returns the model matrix as a `glam::Mat4`.
    #[inline]
    #[must_use]
    pub fn get_model(&self) -> glam::Mat4 {
        glam::Mat4::from_cols_array_2d(&self.model)
    }

    /// Returns the normal matrix as a `glam::Mat4`.
    #[inline]
    #[must_use]
    pub fn get_normal_matrix(&self) -> glam::Mat4 {
        glam::Mat4::from_cols_array_2d(&self.normal_matrix)
    }
}

impl Default for ObjectData {
    fn default() -> Self {
        Self::identity()
    }
}

/// Per-object metadata for GPU scene management.
///
/// This structure contains auxiliary information about each object that is
/// needed for culling, sorting, and draw call generation.
///
/// # Memory Layout (48 bytes)
///
/// ```text
/// Offset  Size  Field
/// ------  ----  -----
/// 0       16    bounding_sphere (vec4: xyz = center, w = radius)
/// 16      4     mesh_id
/// 20      4     material_id
/// 24      4     flags
/// 28      4     layer_mask
/// 32      16    padding (for 16-byte alignment)
/// ```
///
/// # Flags
///
/// The `flags` field is a bitmask with the following bits:
/// - Bit 0: Visible (object should be rendered)
/// - Bit 1: Cast shadows
/// - Bit 2: Receive shadows
/// - Bit 3-31: Reserved for future use
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::scene::{ObjectMetadata, MeshId, MaterialId};
///
/// let metadata = ObjectMetadata::new(
///     MeshId::new(0),
///     MaterialId::new(0),
///     [0.0, 0.0, 0.0, 1.0], // Unit sphere at origin
/// );
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ObjectMetadata {
    /// Bounding sphere in world space.
    ///
    /// - xyz: Center position
    /// - w: Radius
    pub bounding_sphere: [f32; 4],

    /// Index into the mesh allocation table.
    pub mesh_id: u32,

    /// Index into the material buffer.
    pub material_id: u32,

    /// Object flags (visibility, shadow casting, etc.).
    pub flags: u32,

    /// Layer mask for filtering objects during rendering.
    pub layer_mask: u32,

    /// Padding to ensure 16-byte alignment.
    pub _padding: [f32; 4],
}

impl ObjectMetadata {
    /// Object is visible and should be rendered.
    pub const FLAG_VISIBLE: u32 = 1 << 0;

    /// Object casts shadows.
    pub const FLAG_CAST_SHADOWS: u32 = 1 << 1;

    /// Object receives shadows.
    pub const FLAG_RECEIVE_SHADOWS: u32 = 1 << 2;

    /// Default layer (layer 0).
    pub const LAYER_DEFAULT: u32 = 1 << 0;

    /// All layers mask.
    pub const LAYER_ALL: u32 = 0xFFFF_FFFF;

    /// Creates new object metadata with default flags.
    ///
    /// By default, objects are visible and both cast and receive shadows.
    ///
    /// # Arguments
    ///
    /// * `mesh_id` - Reference to the mesh allocation
    /// * `material_id` - Reference to the material
    /// * `bounding_sphere` - Bounding sphere (xyz = center, w = radius)
    #[inline]
    #[must_use]
    pub fn new(mesh_id: MeshId, material_id: MaterialId, bounding_sphere: [f32; 4]) -> Self {
        Self {
            bounding_sphere,
            mesh_id: mesh_id.index(),
            material_id: material_id.index(),
            flags: Self::FLAG_VISIBLE | Self::FLAG_CAST_SHADOWS | Self::FLAG_RECEIVE_SHADOWS,
            layer_mask: Self::LAYER_DEFAULT,
            _padding: [0.0; 4],
        }
    }

    /// Creates object metadata with a unit bounding sphere at the origin.
    #[inline]
    #[must_use]
    pub fn with_unit_sphere(mesh_id: MeshId, material_id: MaterialId) -> Self {
        Self::new(mesh_id, material_id, [0.0, 0.0, 0.0, 1.0])
    }

    /// Sets the bounding sphere.
    ///
    /// # Arguments
    ///
    /// * `center` - Center position in world space
    /// * `radius` - Sphere radius
    #[inline]
    pub fn set_bounding_sphere(&mut self, center: glam::Vec3, radius: f32) {
        self.bounding_sphere = [center.x, center.y, center.z, radius];
    }

    /// Returns the bounding sphere center.
    #[inline]
    #[must_use]
    pub fn bounding_center(&self) -> glam::Vec3 {
        glam::Vec3::new(
            self.bounding_sphere[0],
            self.bounding_sphere[1],
            self.bounding_sphere[2],
        )
    }

    /// Returns the bounding sphere radius.
    #[inline]
    #[must_use]
    pub fn bounding_radius(&self) -> f32 {
        self.bounding_sphere[3]
    }

    /// Sets the visibility flag.
    #[inline]
    pub fn set_visible(&mut self, visible: bool) {
        if visible {
            self.flags |= Self::FLAG_VISIBLE;
        } else {
            self.flags &= !Self::FLAG_VISIBLE;
        }
    }

    /// Returns whether the object is visible.
    #[inline]
    #[must_use]
    pub fn is_visible(&self) -> bool {
        (self.flags & Self::FLAG_VISIBLE) != 0
    }

    /// Sets whether the object casts shadows.
    #[inline]
    pub fn set_cast_shadows(&mut self, cast: bool) {
        if cast {
            self.flags |= Self::FLAG_CAST_SHADOWS;
        } else {
            self.flags &= !Self::FLAG_CAST_SHADOWS;
        }
    }

    /// Returns whether the object casts shadows.
    #[inline]
    #[must_use]
    pub fn casts_shadows(&self) -> bool {
        (self.flags & Self::FLAG_CAST_SHADOWS) != 0
    }

    /// Sets whether the object receives shadows.
    #[inline]
    pub fn set_receive_shadows(&mut self, receive: bool) {
        if receive {
            self.flags |= Self::FLAG_RECEIVE_SHADOWS;
        } else {
            self.flags &= !Self::FLAG_RECEIVE_SHADOWS;
        }
    }

    /// Returns whether the object receives shadows.
    #[inline]
    #[must_use]
    pub fn receives_shadows(&self) -> bool {
        (self.flags & Self::FLAG_RECEIVE_SHADOWS) != 0
    }

    /// Sets the layer mask.
    #[inline]
    pub fn set_layer_mask(&mut self, mask: u32) {
        self.layer_mask = mask;
    }

    /// Returns the mesh ID.
    #[inline]
    #[must_use]
    pub fn mesh_id(&self) -> MeshId {
        MeshId::new(self.mesh_id)
    }

    /// Returns the material ID.
    #[inline]
    #[must_use]
    pub fn material_id(&self) -> MaterialId {
        MaterialId::new(self.material_id)
    }
}

impl Default for ObjectMetadata {
    fn default() -> Self {
        Self {
            bounding_sphere: [0.0, 0.0, 0.0, 1.0],
            mesh_id: 0,
            material_id: 0,
            flags: Self::FLAG_VISIBLE | Self::FLAG_CAST_SHADOWS | Self::FLAG_RECEIVE_SHADOWS,
            layer_mask: Self::LAYER_DEFAULT,
            _padding: [0.0; 4],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_data_size() {
        // 2 * mat4x4 (64 bytes each) = 128 bytes
        assert_eq!(std::mem::size_of::<ObjectData>(), 128);
    }

    #[test]
    fn test_object_data_alignment() {
        // Should be 16-byte aligned for GPU
        assert_eq!(std::mem::align_of::<ObjectData>(), 4);
    }

    #[test]
    fn test_object_data_identity() {
        let data = ObjectData::identity();
        assert_eq!(data.get_model(), glam::Mat4::IDENTITY);
        assert_eq!(data.get_normal_matrix(), glam::Mat4::IDENTITY);
    }

    #[test]
    fn test_object_data_from_model() {
        let model = glam::Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0));
        let data = ObjectData::from_model(model);

        assert_eq!(data.get_model(), model);
        // For pure translation, normal matrix should also be identity-ish
        let expected_normal = model.inverse().transpose();
        assert_eq!(data.get_normal_matrix(), expected_normal);
    }

    #[test]
    fn test_object_data_from_components() {
        let translation = glam::Vec3::new(1.0, 0.0, 0.0);
        let rotation = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let scale = glam::Vec3::ONE;

        let data = ObjectData::from_components(translation, rotation, scale);
        let expected = glam::Mat4::from_scale_rotation_translation(scale, rotation, translation);

        assert_eq!(data.get_model(), expected);
    }

    #[test]
    fn test_object_data_set_model() {
        let mut data = ObjectData::identity();
        let new_model = glam::Mat4::from_scale(glam::Vec3::new(2.0, 2.0, 2.0));

        data.set_model(new_model);
        assert_eq!(data.get_model(), new_model);
    }

    #[test]
    fn test_object_metadata_size() {
        // 1 vec4 (16) + 4 u32 (16) + 1 vec4 padding (16) = 48 bytes
        assert_eq!(std::mem::size_of::<ObjectMetadata>(), 48);
    }

    #[test]
    fn test_object_metadata_new() {
        let mesh_id = MeshId::new(5);
        let material_id = MaterialId::new(10);
        let bounding = [1.0, 2.0, 3.0, 4.0];

        let metadata = ObjectMetadata::new(mesh_id, material_id, bounding);

        assert_eq!(metadata.mesh_id(), mesh_id);
        assert_eq!(metadata.material_id(), material_id);
        assert_eq!(metadata.bounding_sphere, bounding);
        assert!(metadata.is_visible());
        assert!(metadata.casts_shadows());
        assert!(metadata.receives_shadows());
    }

    #[test]
    fn test_object_metadata_visibility() {
        let mut metadata = ObjectMetadata::default();
        assert!(metadata.is_visible());

        metadata.set_visible(false);
        assert!(!metadata.is_visible());

        metadata.set_visible(true);
        assert!(metadata.is_visible());
    }

    #[test]
    fn test_object_metadata_shadows() {
        let mut metadata = ObjectMetadata::default();

        metadata.set_cast_shadows(false);
        assert!(!metadata.casts_shadows());
        assert!(metadata.receives_shadows()); // Should still receive

        metadata.set_receive_shadows(false);
        assert!(!metadata.receives_shadows());
    }

    #[test]
    fn test_object_metadata_bounding_sphere() {
        let mut metadata = ObjectMetadata::default();

        metadata.set_bounding_sphere(glam::Vec3::new(1.0, 2.0, 3.0), 5.0);

        assert_eq!(metadata.bounding_center(), glam::Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(metadata.bounding_radius(), 5.0);
    }

    #[test]
    fn test_object_metadata_layer_mask() {
        let mut metadata = ObjectMetadata::default();
        assert_eq!(metadata.layer_mask, ObjectMetadata::LAYER_DEFAULT);

        metadata.set_layer_mask(0b1010);
        assert_eq!(metadata.layer_mask, 0b1010);
    }
}
