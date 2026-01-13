use bevy_ecs::prelude::*;
use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wgpu::TextureView;

/// Material component defining surface appearance using PBR (Physically Based Rendering) properties.
///
/// This material supports the metallic-roughness workflow commonly used in modern game engines.
/// All texture paths are optional and will be resolved by the asset system when textures are loaded.
///
/// # Example
///
/// ```
/// use vibe_renderer::Material;
/// use glam::{Vec3, Vec4};
///
/// // Simple colored material
/// let red = Material::color(Vec4::new(1.0, 0.0, 0.0, 1.0));
///
/// // Metallic gold
/// let gold = Material::metallic(Vec4::new(1.0, 0.84, 0.0, 1.0), 1.0, 0.3);
///
/// // Glowing material
/// let glow = Material::emissive(Vec4::ONE, Vec3::new(0.0, 1.0, 0.5), 2.0);
/// ```
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    /// Base color (RGBA). This is the albedo color for non-metallic surfaces
    /// and the specular color (F0) for metallic surfaces.
    pub base_color: Vec4,

    /// Metallic factor (0.0 = dielectric, 1.0 = metal).
    /// Dielectric materials (plastics, wood, etc.) use 0.0.
    /// Metals (gold, iron, copper) use 1.0.
    /// Values in between can simulate partially metallic surfaces.
    pub metallic: f32,

    /// Roughness factor (0.0 = smooth/mirror-like, 1.0 = rough/diffuse).
    /// Controls the microsurface detail for specular reflections.
    pub roughness: f32,

    /// Emissive color (RGB). Self-illumination that is not affected by lighting.
    /// Values can exceed 1.0 for HDR bloom effects.
    pub emissive: Vec3,

    /// Emissive intensity multiplier. Multiplied with emissive color for final emission.
    pub emissive_intensity: f32,

    /// Normal map strength (0.0 = flat, 1.0 = full effect).
    /// Controls how strongly the normal map affects surface normals.
    pub normal_scale: f32,

    /// Ambient occlusion strength (0.0 = no AO, 1.0 = full AO).
    /// Controls how strongly the AO texture darkens crevices.
    pub ao_strength: f32,

    /// Alpha cutoff for alpha testing. If Some, pixels with alpha below this
    /// value are discarded. Use for foliage, fences, etc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_cutoff: Option<f32>,

    // Texture paths (optional, resolved by asset system)
    /// Path to base color/albedo texture (RGBA).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_color_texture: Option<String>,

    /// Path to metallic-roughness texture (G = roughness, B = metallic).
    /// Follows glTF 2.0 convention.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metallic_roughness_texture: Option<String>,

    /// Path to normal map texture (RGB tangent-space normals).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal_texture: Option<String>,

    /// Path to emissive texture (RGB).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emissive_texture: Option<String>,

    /// Path to ambient occlusion texture (R channel).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ao_texture: Option<String>,

    // Backward compatibility alias
    /// Alias for `base_color` to maintain backward compatibility.
    /// Deprecated: Use `base_color` instead.
    #[serde(skip_serializing, skip_deserializing)]
    #[deprecated(since = "0.2.0", note = "Use base_color instead")]
    pub color: Vec4,
}

impl Material {
    /// Creates a new material with the specified base color.
    ///
    /// # Arguments
    ///
    /// * `base_color` - The RGBA base color
    #[must_use]
    pub fn new(base_color: Vec4) -> Self {
        Self {
            base_color,
            ..Default::default()
        }
    }

    /// Creates a simple colored material with default PBR properties.
    ///
    /// # Arguments
    ///
    /// * `color` - The RGBA base color
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_renderer::Material;
    /// use glam::Vec4;
    ///
    /// let red = Material::color(Vec4::new(1.0, 0.0, 0.0, 1.0));
    /// ```
    #[must_use]
    pub fn color(color: Vec4) -> Self {
        Self {
            base_color: color,
            ..Default::default()
        }
    }

    /// Creates a material from RGB values with full opacity.
    ///
    /// # Arguments
    ///
    /// * `r` - Red component (0.0 - 1.0)
    /// * `g` - Green component (0.0 - 1.0)
    /// * `b` - Blue component (0.0 - 1.0)
    #[must_use]
    pub fn from_rgb(r: f32, g: f32, b: f32) -> Self {
        Self {
            base_color: Vec4::new(r, g, b, 1.0),
            ..Default::default()
        }
    }

    /// Creates a metallic material with specified color and PBR parameters.
    ///
    /// # Arguments
    ///
    /// * `color` - The RGBA base color (for metals, this is the specular/reflection color)
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_renderer::Material;
    /// use glam::Vec4;
    ///
    /// // Polished gold
    /// let gold = Material::metallic(Vec4::new(1.0, 0.84, 0.0, 1.0), 1.0, 0.2);
    ///
    /// // Rough iron
    /// let iron = Material::metallic(Vec4::new(0.56, 0.57, 0.58, 1.0), 1.0, 0.7);
    /// ```
    #[must_use]
    pub fn metallic(color: Vec4, metallic: f32, roughness: f32) -> Self {
        Self {
            base_color: color,
            metallic,
            roughness,
            ..Default::default()
        }
    }

    /// Creates an emissive (glowing) material.
    ///
    /// # Arguments
    ///
    /// * `color` - The RGBA base color
    /// * `emissive_color` - The RGB emissive color (can be HDR)
    /// * `intensity` - Emissive intensity multiplier
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_renderer::Material;
    /// use glam::{Vec3, Vec4};
    ///
    /// // Neon green glow
    /// let neon = Material::emissive(Vec4::ONE, Vec3::new(0.0, 1.0, 0.3), 5.0);
    /// ```
    #[must_use]
    pub fn emissive(color: Vec4, emissive_color: Vec3, intensity: f32) -> Self {
        Self {
            base_color: color,
            emissive: emissive_color,
            emissive_intensity: intensity,
            ..Default::default()
        }
    }

    /// Creates a red material.
    #[must_use]
    pub fn red() -> Self {
        Self::from_rgb(1.0, 0.2, 0.2)
    }

    /// Creates a green material.
    #[must_use]
    pub fn green() -> Self {
        Self::from_rgb(0.2, 1.0, 0.2)
    }

    /// Creates a blue material.
    #[must_use]
    pub fn blue() -> Self {
        Self::from_rgb(0.2, 0.2, 1.0)
    }

    /// Creates a white material.
    #[must_use]
    pub fn white() -> Self {
        Self::from_rgb(1.0, 1.0, 1.0)
    }

    /// Sets a texture path for base color.
    #[must_use]
    pub fn with_base_color_texture(mut self, path: impl Into<String>) -> Self {
        self.base_color_texture = Some(path.into());
        self
    }

    /// Sets a texture path for metallic-roughness.
    #[must_use]
    pub fn with_metallic_roughness_texture(mut self, path: impl Into<String>) -> Self {
        self.metallic_roughness_texture = Some(path.into());
        self
    }

    /// Sets a texture path for normal map.
    #[must_use]
    pub fn with_normal_texture(mut self, path: impl Into<String>) -> Self {
        self.normal_texture = Some(path.into());
        self
    }

    /// Sets a texture path for emissive.
    #[must_use]
    pub fn with_emissive_texture(mut self, path: impl Into<String>) -> Self {
        self.emissive_texture = Some(path.into());
        self
    }

    /// Sets a texture path for ambient occlusion.
    #[must_use]
    pub fn with_ao_texture(mut self, path: impl Into<String>) -> Self {
        self.ao_texture = Some(path.into());
        self
    }

    /// Sets the alpha cutoff for alpha testing.
    #[must_use]
    pub fn with_alpha_cutoff(mut self, cutoff: f32) -> Self {
        self.alpha_cutoff = Some(cutoff);
        self
    }

    /// Computes the final emissive color (emissive * intensity).
    #[must_use]
    pub fn computed_emissive(&self) -> Vec3 {
        self.emissive * self.emissive_intensity
    }
}

#[allow(deprecated)]
impl Default for Material {
    fn default() -> Self {
        let base_color = Vec4::new(1.0, 1.0, 1.0, 1.0);
        Self {
            base_color,
            metallic: 0.0,
            roughness: 0.5,
            emissive: Vec3::ZERO,
            emissive_intensity: 1.0,
            normal_scale: 1.0,
            ao_strength: 1.0,
            alpha_cutoff: None,
            base_color_texture: None,
            metallic_roughness_texture: None,
            normal_texture: None,
            emissive_texture: None,
            ao_texture: None,
            color: base_color,
        }
    }
}

/// Model uniform for GPU (model matrix + PBR material properties).
///
/// This struct is designed to be uploaded to a GPU uniform buffer.
/// All fields are aligned for GPU compatibility.
///
/// Note: The struct layout must match the WGSL `ModelUniform` struct exactly.
/// The `normal_matrix` is the inverse transpose of the model matrix, used to
/// correctly transform normals and tangents to world space.
///
/// Layout:
/// - model: mat4x4 (64 bytes)
/// - `normal_matrix`: mat4x4 (64 bytes)
/// - `base_color`: vec4 (16 bytes)
/// - `metallic_roughness`: vec4 - x=metallic, y=roughness, `z=emissive_strength`, `w=normal_scale` (16 bytes)
/// - `emissive_color`: vec4 - xyz=emissive color, w=padding (16 bytes)
/// - `texture_params`: vec4 - `x=texture_flags` (as f32 bit pattern), `y=ao_strength`, z,w=padding (16 bytes)
///
/// Total: 192 bytes
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelUniform {
    /// Model transformation matrix (4x4).
    pub model: [[f32; 4]; 4],

    /// Normal matrix (inverse transpose of model matrix) for transforming normals/tangents.
    pub normal_matrix: [[f32; 4]; 4],

    /// Base color (RGBA).
    pub base_color: [f32; 4],

    /// Packed `metallic/roughness/emissive_strength/normal_scale`.
    /// x = metallic, y = roughness, z = `emissive_strength`, w = `normal_scale`
    pub metallic_roughness: [f32; 4],

    /// Emissive color (RGB) with padding in w.
    pub emissive_color: [f32; 4],

    /// Texture parameters.
    /// x = `texture_flags` (stored as f32 bit pattern, cast from u32)
    /// y = `ao_strength`
    /// z, w = padding
    pub texture_params: [f32; 4],
}

impl ModelUniform {
    /// Creates a new model uniform with identity matrix and default material properties.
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
        }
    }

    /// Creates a model uniform from a material.
    ///
    /// # Arguments
    ///
    /// * `material` - The material to extract properties from
    #[must_use]
    pub fn from_material(material: &Material) -> Self {
        // Calculate texture flags based on which textures are present
        let mut texture_flags: u32 = 0;
        if material.base_color_texture.is_some() {
            texture_flags |= TextureFlags::HAS_BASE_COLOR;
        }
        if material.metallic_roughness_texture.is_some() {
            texture_flags |= TextureFlags::HAS_METALLIC_ROUGHNESS;
        }
        if material.normal_texture.is_some() {
            texture_flags |= TextureFlags::HAS_NORMAL;
        }
        if material.emissive_texture.is_some() {
            texture_flags |= TextureFlags::HAS_EMISSIVE;
        }
        if material.ao_texture.is_some() {
            texture_flags |= TextureFlags::HAS_OCCLUSION;
        }

        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
            base_color: material.base_color.to_array(),
            metallic_roughness: [
                material.metallic,
                material.roughness,
                material.emissive_intensity,
                material.normal_scale,
            ],
            emissive_color: [
                material.emissive.x,
                material.emissive.y,
                material.emissive.z,
                0.0,
            ],
            texture_params: [
                f32::from_bits(texture_flags),
                material.ao_strength,
                0.0,
                0.0,
            ],
        }
    }

    /// Sets the model matrix and computes the normal matrix (inverse transpose).
    #[must_use]
    pub fn with_model(mut self, model: glam::Mat4) -> Self {
        self.model = model.to_cols_array_2d();
        // Compute normal matrix as inverse transpose of model matrix
        // For uniform scale, this is equivalent to the upper-left 3x3 of model matrix
        // but for non-uniform scale, we need the proper inverse transpose
        let normal_mat = model.inverse().transpose();
        self.normal_matrix = normal_mat.to_cols_array_2d();
        self
    }

    /// Sets the texture flags.
    #[must_use]
    pub fn with_texture_flags(mut self, flags: u32) -> Self {
        self.texture_params[0] = f32::from_bits(flags);
        self
    }

    /// Gets the texture flags.
    #[must_use]
    pub fn texture_flags(&self) -> u32 {
        self.texture_params[0].to_bits()
    }

    /// Sets whether normal mapping is enabled by updating the texture flags.
    #[must_use]
    pub fn with_normal_map(mut self, enabled: bool) -> Self {
        let mut flags = self.texture_flags();
        if enabled {
            flags |= TextureFlags::HAS_NORMAL;
        } else {
            flags &= !TextureFlags::HAS_NORMAL;
        }
        self.texture_params[0] = f32::from_bits(flags);
        self
    }
}

impl Default for ModelUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// Bit flags indicating which textures are present in a material.
///
/// These flags are used in the shader to determine which texture samples
/// should be used vs. falling back to material uniform values.
///
/// # Example
///
/// ```
/// use vibe_renderer::material::TextureFlags;
///
/// let flags = TextureFlags::HAS_BASE_COLOR | TextureFlags::HAS_NORMAL;
/// assert!(flags & TextureFlags::HAS_BASE_COLOR != 0);
/// assert!(flags & TextureFlags::HAS_NORMAL != 0);
/// assert!(flags & TextureFlags::HAS_METALLIC_ROUGHNESS == 0);
/// ```
pub struct TextureFlags;

impl TextureFlags {
    /// No textures present.
    pub const NONE: u32 = 0;
    /// Base color / albedo texture is present (bit 0).
    pub const HAS_BASE_COLOR: u32 = 1 << 0;
    /// Metallic-roughness texture is present (bit 1).
    pub const HAS_METALLIC_ROUGHNESS: u32 = 1 << 1;
    /// Normal map texture is present (bit 2).
    pub const HAS_NORMAL: u32 = 1 << 2;
    /// Emissive texture is present (bit 3).
    pub const HAS_EMISSIVE: u32 = 1 << 3;
    /// Ambient occlusion texture is present (bit 4).
    pub const HAS_OCCLUSION: u32 = 1 << 4;
}

/// GPU-side texture references for a material.
///
/// This struct holds the actual GPU texture views that can be bound to
/// the shader for texture sampling. Textures are wrapped in `Arc` to allow
/// sharing between multiple materials.
///
/// When a texture is `None`, the shader should use the corresponding
/// material uniform value instead (e.g., `base_color` from `ModelUniformPbr`).
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::material::MaterialTextures;
///
/// // Create with some textures
/// let textures = MaterialTextures {
///     base_color: Some(Arc::new(base_color_view)),
///     metallic_roughness: None,  // Will use uniform values
///     normal: Some(Arc::new(normal_view)),
///     emissive: None,
///     occlusion: None,
/// };
///
/// // Get flags for shader
/// let flags = textures.texture_flags();
/// ```
#[derive(Clone, Default)]
pub struct MaterialTextures {
    /// Base color / albedo texture (RGBA, sRGB).
    pub base_color: Option<Arc<TextureView>>,

    /// Metallic-roughness texture (G = roughness, B = metallic, per glTF convention).
    pub metallic_roughness: Option<Arc<TextureView>>,

    /// Normal map texture (RGB tangent-space normals, linear).
    pub normal: Option<Arc<TextureView>>,

    /// Emissive texture (RGB, sRGB).
    pub emissive: Option<Arc<TextureView>>,

    /// Ambient occlusion texture (R channel, linear).
    pub occlusion: Option<Arc<TextureView>>,
}

impl MaterialTextures {
    /// Creates a new empty `MaterialTextures` with no textures bound.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the texture flags indicating which textures are present.
    ///
    /// This value should be passed to the shader via `ModelUniformPbr::texture_flags`.
    #[must_use]
    pub fn texture_flags(&self) -> u32 {
        let mut flags = TextureFlags::NONE;

        if self.base_color.is_some() {
            flags |= TextureFlags::HAS_BASE_COLOR;
        }
        if self.metallic_roughness.is_some() {
            flags |= TextureFlags::HAS_METALLIC_ROUGHNESS;
        }
        if self.normal.is_some() {
            flags |= TextureFlags::HAS_NORMAL;
        }
        if self.emissive.is_some() {
            flags |= TextureFlags::HAS_EMISSIVE;
        }
        if self.occlusion.is_some() {
            flags |= TextureFlags::HAS_OCCLUSION;
        }

        flags
    }

    /// Sets the base color texture.
    #[must_use]
    pub fn with_base_color(mut self, view: Arc<TextureView>) -> Self {
        self.base_color = Some(view);
        self
    }

    /// Sets the metallic-roughness texture.
    #[must_use]
    pub fn with_metallic_roughness(mut self, view: Arc<TextureView>) -> Self {
        self.metallic_roughness = Some(view);
        self
    }

    /// Sets the normal map texture.
    #[must_use]
    pub fn with_normal(mut self, view: Arc<TextureView>) -> Self {
        self.normal = Some(view);
        self
    }

    /// Sets the emissive texture.
    #[must_use]
    pub fn with_emissive(mut self, view: Arc<TextureView>) -> Self {
        self.emissive = Some(view);
        self
    }

    /// Sets the occlusion texture.
    #[must_use]
    pub fn with_occlusion(mut self, view: Arc<TextureView>) -> Self {
        self.occlusion = Some(view);
        self
    }
}

/// Simple model uniform for unlit rendering.
///
/// This struct is designed for the unlit shader which only needs:
/// - Model transformation matrix
/// - Base color
///
/// Layout matches unlit.wgsl `ModelUniform`:
/// - model: mat4x4 (64 bytes)
/// - color: vec4 (16 bytes)
///
/// Total: 80 bytes
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UnlitModelUniform {
    /// Model transformation matrix (4x4).
    pub model: [[f32; 4]; 4],
    /// Base color (RGBA).
    pub color: [f32; 4],
}

impl UnlitModelUniform {
    /// Creates a new unlit model uniform with identity matrix and white color.
    #[must_use]
    pub fn new() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// Creates an unlit model uniform with the given color.
    #[must_use]
    pub fn with_color(color: [f32; 4]) -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color,
        }
    }

    /// Sets the model matrix.
    #[must_use]
    pub fn with_model(mut self, model: glam::Mat4) -> Self {
        self.model = model.to_cols_array_2d();
        self
    }
}

impl Default for UnlitModelUniform {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unlit_model_uniform_size() {
        // Verify the struct size matches the expected GPU layout: 80 bytes
        // 1 * mat4x4 (64) + 1 * vec4 (16) = 80 bytes
        assert_eq!(std::mem::size_of::<UnlitModelUniform>(), 80);
    }

    #[test]
    fn test_material_default() {
        let mat = Material::default();
        assert_eq!(mat.base_color, Vec4::new(1.0, 1.0, 1.0, 1.0));
        assert_eq!(mat.metallic, 0.0);
        assert_eq!(mat.roughness, 0.5);
        assert_eq!(mat.emissive, Vec3::ZERO);
        assert_eq!(mat.emissive_intensity, 1.0);
        assert_eq!(mat.normal_scale, 1.0);
        assert_eq!(mat.ao_strength, 1.0);
        assert!(mat.alpha_cutoff.is_none());
    }

    #[test]
    fn test_material_color_constructor() {
        let color = Vec4::new(1.0, 0.0, 0.0, 1.0);
        let mat = Material::color(color);
        assert_eq!(mat.base_color, color);
    }

    #[test]
    fn test_material_metallic_constructor() {
        let mat = Material::metallic(Vec4::new(1.0, 0.84, 0.0, 1.0), 1.0, 0.3);
        assert_eq!(mat.base_color, Vec4::new(1.0, 0.84, 0.0, 1.0));
        assert_eq!(mat.metallic, 1.0);
        assert_eq!(mat.roughness, 0.3);
    }

    #[test]
    fn test_material_emissive_constructor() {
        let mat = Material::emissive(Vec4::ONE, Vec3::new(0.0, 1.0, 0.5), 2.0);
        assert_eq!(mat.emissive, Vec3::new(0.0, 1.0, 0.5));
        assert_eq!(mat.emissive_intensity, 2.0);
        assert_eq!(mat.computed_emissive(), Vec3::new(0.0, 2.0, 1.0));
    }

    #[test]
    fn test_material_with_textures() {
        let mat = Material::default()
            .with_base_color_texture("textures/albedo.png")
            .with_normal_texture("textures/normal.png");
        assert_eq!(
            mat.base_color_texture,
            Some("textures/albedo.png".to_string())
        );
        assert_eq!(mat.normal_texture, Some("textures/normal.png".to_string()));
    }

    #[test]
    fn test_model_uniform_from_material() {
        let mat = Material::metallic(Vec4::new(1.0, 0.5, 0.0, 1.0), 0.8, 0.4);
        let uniform = ModelUniform::from_material(&mat);
        assert_eq!(uniform.base_color, [1.0, 0.5, 0.0, 1.0]);
        // metallic is in metallic_roughness.x
        assert_eq!(uniform.metallic_roughness[0], 0.8);
        // roughness is in metallic_roughness.y
        assert_eq!(uniform.metallic_roughness[1], 0.4);
        // No normal texture set, so HAS_NORMAL flag should not be set
        assert_eq!(uniform.texture_flags() & TextureFlags::HAS_NORMAL, 0);
    }

    #[test]
    fn test_model_uniform_with_normal_map() {
        let mat = Material::default().with_normal_texture("textures/normal.png");
        let uniform = ModelUniform::from_material(&mat);
        // Normal texture is set, so HAS_NORMAL flag should be set
        assert!(uniform.texture_flags() & TextureFlags::HAS_NORMAL != 0);
    }

    #[test]
    fn test_model_uniform_with_model_matrix() {
        let uniform = ModelUniform::new();
        let model_mat = glam::Mat4::from_scale(glam::Vec3::new(2.0, 2.0, 2.0));
        let updated = uniform.with_model(model_mat);
        // Verify model matrix is set
        assert_eq!(updated.model, model_mat.to_cols_array_2d());
        // Verify normal matrix is computed (inverse transpose)
        let expected_normal = model_mat.inverse().transpose();
        assert_eq!(updated.normal_matrix, expected_normal.to_cols_array_2d());
    }

    #[test]
    fn test_model_uniform_size() {
        // Verify the struct size matches the expected GPU layout: 192 bytes
        // 2 * mat4x4 (128) + 4 * vec4 (64) = 192 bytes
        assert_eq!(std::mem::size_of::<ModelUniform>(), 192);
    }

    #[test]
    fn test_material_serialization() {
        let mat = Material::metallic(Vec4::new(1.0, 0.0, 0.0, 1.0), 1.0, 0.5);
        let json = serde_json::to_string(&mat).expect("Failed to serialize");
        let deserialized: Material = serde_json::from_str(&json).expect("Failed to deserialize");
        assert_eq!(mat.base_color, deserialized.base_color);
        assert_eq!(mat.metallic, deserialized.metallic);
        assert_eq!(mat.roughness, deserialized.roughness);
    }

    #[test]
    fn test_texture_flags() {
        assert_eq!(TextureFlags::NONE, 0);
        assert_eq!(TextureFlags::HAS_BASE_COLOR, 1);
        assert_eq!(TextureFlags::HAS_METALLIC_ROUGHNESS, 2);
        assert_eq!(TextureFlags::HAS_NORMAL, 4);
        assert_eq!(TextureFlags::HAS_EMISSIVE, 8);
        assert_eq!(TextureFlags::HAS_OCCLUSION, 16);

        // Test combining flags
        let combined = TextureFlags::HAS_BASE_COLOR | TextureFlags::HAS_NORMAL;
        assert_eq!(combined, 5);
    }

    #[test]
    fn test_material_textures_flags() {
        let textures = MaterialTextures::default();
        assert_eq!(textures.texture_flags(), TextureFlags::NONE);
    }
}
