//! Uniform buffer structures for PBR rendering.
//!
//! Contains GPU-side uniform types for camera, model transforms, and shadow data.

use crate::material::{Material, TextureFlags, TextureMapping};
use bytemuck::{Pod, Zeroable};

/// The texture mapping of a row without a material: the coordinates of the mesh, once.
const MESH_MAPPING: [f32; 4] = [1.0, 1.0, 0.0, 0.0];

/// Camera uniform for PBR rendering.
///
/// Contains all camera matrices and position needed for view-dependent lighting
/// calculations in the PBR shader.
///
/// # Memory Layout
/// - Total size: 288 bytes (18 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// # Fields
///
/// * `view` - The view matrix (world to camera transform)
/// * `projection` - The projection matrix (camera to clip space)
/// * `view_proj` - Combined view-projection matrix
/// * `camera_position` - World-space camera position (xyz) with padding (w)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct CameraUniformPbr {
    /// View matrix (world to camera space).
    pub view: [[f32; 4]; 4],
    /// Projection matrix (camera to clip space).
    pub projection: [[f32; 4]; 4],
    /// Combined view-projection matrix.
    pub view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
    /// From the picture back to the world.
    pub inverse_view_proj: [[f32; 4]; 4],
    /// The factor of the exposure of the camera (x), which the glow of materials is stored
    /// with (ADR-0040). The rows that [`rows_left_out`](crate::rows_left_out) gives, as bits (z). Not 0 in a frame that leaves materials out of its reflections (w).
    pub exposure: [f32; 4],
}

impl CameraUniformPbr {
    /// Creates a new camera uniform with identity matrices and origin position.
    #[must_use]
    pub fn new() -> Self {
        Self {
            view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 1.0],
            inverse_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            exposure: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a camera uniform from matrices and position.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix
    /// * `position` - The camera's world-space position
    #[must_use]
    pub fn from_matrices(view: glam::Mat4, projection: glam::Mat4, position: glam::Vec3) -> Self {
        let view_proj = projection * view;
        Self {
            view: view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            camera_position: [position.x, position.y, position.z, 1.0],
            inverse_view_proj: view_proj.inverse().to_cols_array_2d(),
            exposure: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// Updates the camera matrices and position.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix
    /// * `position` - The camera's world-space position
    pub fn update(&mut self, view: glam::Mat4, projection: glam::Mat4, position: glam::Vec3) {
        let view_proj = projection * view;
        self.view = view.to_cols_array_2d();
        self.projection = projection.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
        self.inverse_view_proj = view_proj.inverse().to_cols_array_2d();
    }
}

impl Default for CameraUniformPbr {
    fn default() -> Self {
        Self::new()
    }
}

/// Model uniform for PBR rendering.
///
/// Contains the model transformation matrix, normal matrix, and PBR material
/// properties for a single renderable object.
///
/// # Memory Layout
/// - Total size: 272 bytes (17 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// The normal matrix is the inverse transpose of the model matrix, used to
/// correctly transform surface normals under non-uniform scaling.
///
/// # Texture Flags
///
/// The `texture_flags` field indicates which textures are present:
/// - Bit 0: has base color texture
/// - Bit 1: has metallic-roughness texture
/// - Bit 2: has normal map texture
/// - Bit 3: has emissive texture
/// - Bit 4: has occlusion texture
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ModelUniformPbr {
    /// Model transformation matrix (local to world space).
    pub model: [[f32; 4]; 4],
    /// Normal matrix (inverse transpose of model matrix for correct normal transforms).
    pub normal_matrix: [[f32; 4]; 4],
    /// Base color (RGBA). Albedo for dielectrics, F0 for metals.
    pub base_color: [f32; 4],
    /// Metallic factor (x), roughness factor (y), emissive strength (z), `normal_scale` (w).
    pub metallic_roughness: [f32; 4],
    /// Emission (xyz, or `set_light_through`), transmission (w), negative with a map (ADR-0154).
    pub emissive_color: [f32; 4],
    /// Texture flags (x), `ao_strength` (y), alpha cutoff or 0 (z), curvature (w).
    /// Flags are stored as a number, since GPUs may flush small bit patterns to zero.
    /// Flags: bit 0 = `base_color`, bit 1 = `metallic_roughness`, bit 2 = normal,
    ///        bit 3 = emissive, bit 4 = occlusion
    pub texture_params: [f32; 4],
    /// Model matrix of the frame before, for the motion on the screen.
    pub previous_model: [[f32; 4]; 4],
    /// How the textures are placed (REQ-RND-046): how many times they repeat across (x) and
    /// down (y), z is Mesh (0), Box (1) or Ground (2), w is in `coat.rs` and `level_change.rs`.
    pub texture_mapping: [f32; 4],
}

impl ModelUniformPbr {
    /// Creates a new model uniform with identity transform and default material.
    #[must_use]
    pub fn new() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            // metallic, roughness, emissive_strength, normal_scale
            metallic_roughness: [0.0, 0.5, 1.0, 1.0],
            emissive_color: [0.0, 0.0, 0.0, 0.0],
            // texture_flags, ao_strength, padding, padding
            texture_params: [0.0, 1.0, 0.0, 0.0],
            previous_model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            texture_mapping: MESH_MAPPING,
        }
    }

    /// Creates a model uniform from transform and material properties.
    ///
    /// # Arguments
    ///
    /// * `model` - The model transformation matrix
    /// * `base_color` - Base color (RGBA)
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    /// * `emissive_color` - Emissive color (RGB)
    /// * `emissive_strength` - Emissive intensity multiplier
    #[must_use]
    pub fn from_components(
        model: glam::Mat4,
        base_color: glam::Vec4,
        metallic: f32,
        roughness: f32,
        emissive_color: glam::Vec3,
        emissive_strength: f32,
    ) -> Self {
        // Calculate normal matrix (inverse transpose of model matrix)
        let normal_matrix = model.inverse().transpose();

        Self {
            model: model.to_cols_array_2d(),
            normal_matrix: normal_matrix.to_cols_array_2d(),
            base_color: base_color.to_array(),
            metallic_roughness: [metallic, roughness, emissive_strength, 1.0],
            emissive_color: [emissive_color.x, emissive_color.y, emissive_color.z, 0.0],
            texture_params: [0.0, 1.0, 0.0, 0.0],
            previous_model: model.to_cols_array_2d(),
            texture_mapping: MESH_MAPPING,
        }
    }

    /// Creates a model uniform from a transform and a material.
    #[must_use]
    pub fn from_material(model: glam::Mat4, material: &Material) -> Self {
        let mut uniform = Self::from_components(
            model,
            material.base_color,
            material.metallic,
            material.roughness,
            material.emissive,
            material.emissive_intensity,
        );
        let textures = [
            (&material.base_color_texture, TextureFlags::HAS_BASE_COLOR),
            (
                &material.metallic_roughness_texture,
                TextureFlags::HAS_METALLIC_ROUGHNESS,
            ),
            (&material.normal_texture, TextureFlags::HAS_NORMAL),
            (&material.emissive_texture, TextureFlags::HAS_EMISSIVE),
            (&material.ao_texture, TextureFlags::HAS_OCCLUSION),
        ];
        uniform.set_texture_flags(
            textures
                .iter()
                .filter(|(texture, _)| texture.is_some())
                .fold(material.own_flags(), |flags, (_, flag)| flags | flag),
        );
        uniform.set_normal_scale(material.normal_scale);
        uniform.set_ao_strength(material.ao_strength);
        uniform.texture_params[2] = material.alpha_cutoff.unwrap_or(0.0);
        uniform.texture_params[3] = material.curvature_strength();
        let mode = match material.texture_mapping {
            TextureMapping::Mesh => 0.0,
            TextureMapping::Box => 1.0,
            TextureMapping::Ground => 2.0,
        };
        let [across, down] = material.uv_scale.to_array();
        uniform.texture_mapping = [across, down, mode, 0.0];
        uniform.set_coat(material.clearcoat, material.clearcoat_roughness);
        uniform
    }

    /// Updates the model transform, recalculating the normal matrix.
    ///
    /// # Arguments
    ///
    /// * `model` - The new model transformation matrix
    pub fn set_transform(&mut self, model: glam::Mat4) {
        self.model = model.to_cols_array_2d();
        self.normal_matrix = model.inverse().transpose().to_cols_array_2d();
    }

    /// Moves the object. Where it was before is kept for the motion on the screen.
    pub fn move_to(&mut self, model: glam::Mat4) {
        self.previous_model = self.model;
        self.set_transform(model);
    }

    /// Sets the base color.
    ///
    /// # Arguments
    ///
    /// * `color` - Base color (RGBA)
    pub fn set_base_color(&mut self, color: glam::Vec4) {
        self.base_color = color.to_array();
    }

    /// Sets the metallic and roughness factors.
    ///
    /// # Arguments
    ///
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    pub fn set_metallic_roughness(&mut self, metallic: f32, roughness: f32) {
        self.metallic_roughness[0] = metallic;
        self.metallic_roughness[1] = roughness;
    }

    /// Sets the emissive color and strength.
    ///
    /// # Arguments
    ///
    /// * `color` - Emissive color (RGB)
    /// * `strength` - Emissive intensity multiplier
    pub fn set_emissive(&mut self, color: glam::Vec3, strength: f32) {
        self.emissive_color = [color.x, color.y, color.z, 0.0];
        self.metallic_roughness[2] = strength;
    }

    /// Sets the normal scale factor.
    ///
    /// # Arguments
    ///
    /// * `scale` - Normal map strength (0.0 = flat, 1.0 = full effect)
    pub fn set_normal_scale(&mut self, scale: f32) {
        self.metallic_roughness[3] = scale;
    }

    /// Sets the texture flags indicating which textures are present.
    ///
    /// # Arguments
    ///
    /// * `flags` - Bit flags (see `TextureFlags` in material.rs)
    pub fn set_texture_flags(&mut self, flags: u32) {
        self.texture_params[0] = flags as f32;
    }

    /// Sets the row of the look of the material, 0 to 15, above the flags (ADR-0218).
    pub fn set_look(&mut self, row: u32) {
        let flags = self.texture_params[0] as u32 & !(15 << 8);
        self.texture_params[0] = (flags | (row.min(15) << 8)) as f32;
    }

    /// Sets the ambient occlusion strength.
    ///
    /// # Arguments
    ///
    /// * `strength` - AO strength (0.0 = no AO, 1.0 = full AO)
    pub fn set_ao_strength(&mut self, strength: f32) {
        self.texture_params[1] = strength;
    }
}

impl Default for ModelUniformPbr {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::proj::directx;
    use glam::camera::rh::view::look_at_mat4;

    #[test]
    fn test_camera_uniform_pbr_default() {
        let uniform = CameraUniformPbr::default();
        assert_eq!(uniform.view, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.projection, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.view_proj, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_camera_uniform_pbr_from_matrices() {
        let view = look_at_mat4(
            glam::Vec3::new(0.0, 5.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection = directx::perspective(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let position = glam::Vec3::new(0.0, 5.0, 10.0);

        let uniform = CameraUniformPbr::from_matrices(view, projection, position);
        assert_eq!(uniform.view, view.to_cols_array_2d());
        assert_eq!(uniform.projection, projection.to_cols_array_2d());
        assert_eq!(uniform.view_proj, (projection * view).to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 5.0, 10.0, 1.0]);
    }

    #[test]
    fn test_camera_uniform_pbr_update() {
        let mut uniform = CameraUniformPbr::new();
        let view = look_at_mat4(
            glam::Vec3::new(1.0, 2.0, 3.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection = directx::perspective(1.0, 1.0, 0.1, 100.0);
        let position = glam::Vec3::new(1.0, 2.0, 3.0);

        uniform.update(view, projection, position);
        assert_eq!(uniform.camera_position, [1.0, 2.0, 3.0, 1.0]);
    }

    #[test]
    fn test_model_uniform_pbr_default() {
        let uniform = ModelUniformPbr::default();
        assert_eq!(uniform.model, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(
            uniform.normal_matrix,
            glam::Mat4::IDENTITY.to_cols_array_2d()
        );
        assert_eq!(uniform.base_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(uniform.metallic_roughness[0], 0.0); // metallic
        assert_eq!(uniform.metallic_roughness[1], 0.5); // roughness
        assert_eq!(uniform.metallic_roughness[2], 1.0); // emissive_strength
    }

    #[test]
    fn test_model_uniform_pbr_from_components() {
        let model = glam::Mat4::from_scale(glam::Vec3::new(2.0, 2.0, 2.0));
        let base_color = glam::Vec4::new(1.0, 0.0, 0.0, 1.0);
        let metallic = 0.8;
        let roughness = 0.3;
        let emissive_color = glam::Vec3::new(0.0, 1.0, 0.0);
        let emissive_strength = 2.0;

        let uniform = ModelUniformPbr::from_components(
            model,
            base_color,
            metallic,
            roughness,
            emissive_color,
            emissive_strength,
        );

        assert_eq!(uniform.model, model.to_cols_array_2d());
        assert_eq!(uniform.base_color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(uniform.metallic_roughness[0], 0.8);
        assert_eq!(uniform.metallic_roughness[1], 0.3);
        assert_eq!(uniform.metallic_roughness[2], 2.0);
        assert_eq!(uniform.emissive_color, [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn test_model_uniform_pbr_set_transform() {
        let mut uniform = ModelUniformPbr::new();
        let model = glam::Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0));

        uniform.set_transform(model);
        assert_eq!(uniform.model, model.to_cols_array_2d());

        // Normal matrix should be inverse transpose
        let expected_normal = model.inverse().transpose();
        assert_eq!(uniform.normal_matrix, expected_normal.to_cols_array_2d());
    }

    #[test]
    fn test_model_uniform_pbr_set_base_color() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_base_color(glam::Vec4::new(0.5, 0.5, 0.5, 1.0));
        assert_eq!(uniform.base_color, [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn test_model_uniform_pbr_set_metallic_roughness() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_metallic_roughness(1.0, 0.2);
        assert_eq!(uniform.metallic_roughness[0], 1.0);
        assert_eq!(uniform.metallic_roughness[1], 0.2);
    }

    #[test]
    fn test_model_uniform_pbr_set_emissive() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_emissive(glam::Vec3::new(1.0, 0.5, 0.0), 3.0);
        assert_eq!(uniform.emissive_color, [1.0, 0.5, 0.0, 0.0]);
        assert_eq!(uniform.metallic_roughness[2], 3.0);
    }

    #[test]
    fn test_camera_uniform_pbr_size() {
        // 3 mat4x4 (3 * 64 = 192) + 1 vec4 (16) = 208 bytes
        assert_eq!(std::mem::size_of::<CameraUniformPbr>(), 288);
    }

    #[test]
    fn test_model_uniform_pbr_size() {
        // 3 mat4x4 (3 * 64 = 192) + 5 vec4 (5 * 16 = 80) = 272 bytes
        assert_eq!(std::mem::size_of::<ModelUniformPbr>(), 272);
    }

    // REQ-RND-046: the row carries the mapping and the scale of the coordinates.
    #[test]
    fn req_rnd_046_the_row_has_the_texture_mapping_of_the_material() {
        let model = glam::Mat4::IDENTITY;
        let plain = ModelUniformPbr::from_material(model, &Material::default());
        assert_eq!(plain.texture_mapping, [1.0, 1.0, 0.0, 0.0]);
        let boxed = Material {
            texture_mapping: TextureMapping::Box,
            uv_scale: glam::Vec2::new(0.4, 0.5),
            ..Material::default()
        };
        let row = ModelUniformPbr::from_material(model, &boxed);
        assert_eq!(row.texture_mapping, [0.4, 0.5, 1.0, 0.0]);
    }

    #[test]
    fn test_model_uniform_pbr_texture_flags() {
        let mut uniform = ModelUniformPbr::new();

        // Default should have no texture flags
        assert_eq!(uniform.texture_params[0], 0.0);

        // Set texture flags
        uniform.set_texture_flags(0b111); // base_color, metallic_roughness, normal
        assert_eq!(uniform.texture_params[0], 7.0);
    }

    #[test]
    fn test_model_uniform_pbr_ao_strength() {
        let mut uniform = ModelUniformPbr::new();

        // Default should be 1.0
        assert_eq!(uniform.texture_params[1], 1.0);

        // Set AO strength
        uniform.set_ao_strength(0.5);
        assert_eq!(uniform.texture_params[1], 0.5);
    }
}
