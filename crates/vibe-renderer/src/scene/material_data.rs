//! GPU-side material data structures.
//!
//! This module defines the per-material data that is stored in GPU storage buffers
//! for efficient GPU-driven rendering with PBR materials.

use bytemuck::{Pod, Zeroable};

/// GPU-side material data for PBR rendering.
///
/// This structure contains all material properties needed for physically-based
/// rendering, packed efficiently for GPU storage buffer access.
///
/// # Memory Layout (64 bytes)
///
/// ```text
/// Offset  Size  Field
/// ------  ----  -----
/// 0       16    base_color (vec4: RGBA)
/// 16      16    metallic_roughness (vec4: x=metallic, y=roughness, z=emissive_strength, w=normal_scale)
/// 32      16    emissive (vec4: xyz=RGB, w=ao_strength)
/// 48      16    texture_info (vec4: x=texture_flags as f32 bits, y=alpha_cutoff, z,w=reserved)
/// ```
///
/// # Texture Flags
///
/// The `texture_flags` are stored as the bit pattern of a u32 cast to f32:
/// - Bit 0: Has base color texture
/// - Bit 1: Has metallic-roughness texture
/// - Bit 2: Has normal map texture
/// - Bit 3: Has emissive texture
/// - Bit 4: Has ambient occlusion texture
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::scene::MaterialData;
/// use glam::{Vec3, Vec4};
///
/// // Create a red metallic material
/// let material = MaterialData::new(
///     Vec4::new(1.0, 0.0, 0.0, 1.0), // Red
///     1.0,  // Fully metallic
///     0.3,  // Smooth
/// );
///
/// // Create with emissive
/// let glowing = MaterialData::new(Vec4::ONE, 0.0, 0.5)
///     .with_emissive(Vec3::new(0.0, 1.0, 0.5), 2.0);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct MaterialData {
    /// Base color (RGBA).
    ///
    /// For dielectric materials, this is the albedo color.
    /// For metallic materials, this is the specular reflection color (F0).
    pub base_color: [f32; 4],

    /// Packed `metallic/roughness/emissive_strength/normal_scale`.
    ///
    /// - x: Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// - y: Roughness factor (0.0 = smooth/mirror, 1.0 = rough/diffuse)
    /// - z: Emissive intensity multiplier
    /// - w: Normal map strength (0.0 = flat, 1.0 = full effect)
    pub metallic_roughness: [f32; 4],

    /// Emissive color and AO strength.
    ///
    /// - xyz: Emissive color (RGB, can be HDR)
    /// - w: Ambient occlusion strength (0.0 = no AO, 1.0 = full AO)
    pub emissive: [f32; 4],

    /// Texture information and flags.
    ///
    /// - x: Texture flags (stored as f32 bit pattern of u32)
    /// - y: Alpha cutoff for alpha testing (0.0 = disabled)
    /// - z: Reserved for future use
    /// - w: Reserved for future use
    pub texture_info: [f32; 4],
}

impl MaterialData {
    /// No textures present.
    pub const FLAG_NONE: u32 = 0;

    /// Has base color / albedo texture.
    pub const FLAG_HAS_BASE_COLOR: u32 = 1 << 0;

    /// Has metallic-roughness texture.
    pub const FLAG_HAS_METALLIC_ROUGHNESS: u32 = 1 << 1;

    /// Has normal map texture.
    pub const FLAG_HAS_NORMAL: u32 = 1 << 2;

    /// Has emissive texture.
    pub const FLAG_HAS_EMISSIVE: u32 = 1 << 3;

    /// Has ambient occlusion texture.
    pub const FLAG_HAS_OCCLUSION: u32 = 1 << 4;

    /// Creates a new material with the given PBR properties.
    ///
    /// # Arguments
    ///
    /// * `base_color` - Base color (RGBA)
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    #[inline]
    #[must_use]
    pub fn new(base_color: glam::Vec4, metallic: f32, roughness: f32) -> Self {
        Self {
            base_color: base_color.to_array(),
            metallic_roughness: [metallic, roughness, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0, 1.0],
            texture_info: [0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a default white dielectric material.
    #[inline]
    #[must_use]
    pub fn default_material() -> Self {
        Self::new(glam::Vec4::ONE, 0.0, 0.5)
    }

    /// Creates a simple colored material with default PBR properties.
    ///
    /// # Arguments
    ///
    /// * `color` - Base color (RGBA)
    #[inline]
    #[must_use]
    pub fn from_color(color: glam::Vec4) -> Self {
        Self::new(color, 0.0, 0.5)
    }

    /// Creates a metallic material.
    ///
    /// # Arguments
    ///
    /// * `color` - Specular reflection color (RGBA)
    /// * `metallic` - Metallic factor
    /// * `roughness` - Roughness factor
    #[inline]
    #[must_use]
    pub fn with_metallic(color: glam::Vec4, metallic: f32, roughness: f32) -> Self {
        Self::new(color, metallic, roughness)
    }

    /// Sets the emissive color and intensity.
    ///
    /// # Arguments
    ///
    /// * `color` - Emissive color (RGB)
    /// * `intensity` - Emissive intensity multiplier
    #[inline]
    #[must_use]
    pub fn with_emissive(mut self, color: glam::Vec3, intensity: f32) -> Self {
        self.emissive[0] = color.x;
        self.emissive[1] = color.y;
        self.emissive[2] = color.z;
        self.metallic_roughness[2] = intensity;
        self
    }

    /// Sets the normal map strength.
    ///
    /// # Arguments
    ///
    /// * `scale` - Normal map strength (0.0 = flat, 1.0 = full effect)
    #[inline]
    #[must_use]
    pub fn with_normal_scale(mut self, scale: f32) -> Self {
        self.metallic_roughness[3] = scale;
        self
    }

    /// Sets the ambient occlusion strength.
    ///
    /// # Arguments
    ///
    /// * `strength` - AO strength (0.0 = no AO, 1.0 = full AO)
    #[inline]
    #[must_use]
    pub fn with_ao_strength(mut self, strength: f32) -> Self {
        self.emissive[3] = strength;
        self
    }

    /// Sets the alpha cutoff for alpha testing.
    ///
    /// # Arguments
    ///
    /// * `cutoff` - Alpha cutoff threshold (pixels with alpha below this are discarded)
    #[inline]
    #[must_use]
    pub fn with_alpha_cutoff(mut self, cutoff: f32) -> Self {
        self.texture_info[1] = cutoff;
        self
    }

    /// Sets the texture flags.
    ///
    /// # Arguments
    ///
    /// * `flags` - Bitmask of present textures (see FLAG_* constants)
    #[inline]
    #[must_use]
    pub fn with_texture_flags(mut self, flags: u32) -> Self {
        self.texture_info[0] = f32::from_bits(flags);
        self
    }

    /// Returns the metallic factor.
    #[inline]
    #[must_use]
    pub fn metallic(&self) -> f32 {
        self.metallic_roughness[0]
    }

    /// Returns the roughness factor.
    #[inline]
    #[must_use]
    pub fn roughness(&self) -> f32 {
        self.metallic_roughness[1]
    }

    /// Returns the emissive intensity.
    #[inline]
    #[must_use]
    pub fn emissive_intensity(&self) -> f32 {
        self.metallic_roughness[2]
    }

    /// Returns the normal map scale.
    #[inline]
    #[must_use]
    pub fn normal_scale(&self) -> f32 {
        self.metallic_roughness[3]
    }

    /// Returns the emissive color as a Vec3.
    #[inline]
    #[must_use]
    pub fn emissive_color(&self) -> glam::Vec3 {
        glam::Vec3::new(self.emissive[0], self.emissive[1], self.emissive[2])
    }

    /// Returns the AO strength.
    #[inline]
    #[must_use]
    pub fn ao_strength(&self) -> f32 {
        self.emissive[3]
    }

    /// Returns the texture flags.
    #[inline]
    #[must_use]
    pub fn texture_flags(&self) -> u32 {
        f32::to_bits(self.texture_info[0])
    }

    /// Returns the alpha cutoff value.
    #[inline]
    #[must_use]
    pub fn alpha_cutoff(&self) -> f32 {
        self.texture_info[1]
    }

    /// Returns whether a specific texture flag is set.
    #[inline]
    #[must_use]
    pub fn has_texture(&self, flag: u32) -> bool {
        (self.texture_flags() & flag) != 0
    }

    /// Sets the base color.
    #[inline]
    pub fn set_base_color(&mut self, color: glam::Vec4) {
        self.base_color = color.to_array();
    }

    /// Sets the metallic factor.
    #[inline]
    pub fn set_metallic(&mut self, metallic: f32) {
        self.metallic_roughness[0] = metallic;
    }

    /// Sets the roughness factor.
    #[inline]
    pub fn set_roughness(&mut self, roughness: f32) {
        self.metallic_roughness[1] = roughness;
    }

    /// Sets the emissive color and intensity.
    #[inline]
    pub fn set_emissive(&mut self, color: glam::Vec3, intensity: f32) {
        self.emissive[0] = color.x;
        self.emissive[1] = color.y;
        self.emissive[2] = color.z;
        self.metallic_roughness[2] = intensity;
    }
}

impl Default for MaterialData {
    fn default() -> Self {
        Self::default_material()
    }
}

/// Converts from the high-level Material component to GPU-side `MaterialData`.
impl From<&crate::material::Material> for MaterialData {
    fn from(material: &crate::material::Material) -> Self {
        // Calculate texture flags based on which textures are present
        let mut texture_flags: u32 = 0;
        if material.base_color_texture.is_some() {
            texture_flags |= Self::FLAG_HAS_BASE_COLOR;
        }
        if material.metallic_roughness_texture.is_some() {
            texture_flags |= Self::FLAG_HAS_METALLIC_ROUGHNESS;
        }
        if material.normal_texture.is_some() {
            texture_flags |= Self::FLAG_HAS_NORMAL;
        }
        if material.emissive_texture.is_some() {
            texture_flags |= Self::FLAG_HAS_EMISSIVE;
        }
        if material.ao_texture.is_some() {
            texture_flags |= Self::FLAG_HAS_OCCLUSION;
        }

        let alpha_cutoff = material.alpha_cutoff.unwrap_or(0.0);

        Self {
            base_color: material.base_color.to_array(),
            metallic_roughness: [
                material.metallic,
                material.roughness,
                material.emissive_intensity,
                material.normal_scale,
            ],
            emissive: [
                material.emissive.x,
                material.emissive.y,
                material.emissive.z,
                material.ao_strength,
            ],
            texture_info: [f32::from_bits(texture_flags), alpha_cutoff, 0.0, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_material_data_size() {
        // 4 * vec4 (16 bytes each) = 64 bytes
        assert_eq!(std::mem::size_of::<MaterialData>(), 64);
    }

    #[test]
    fn test_material_data_alignment() {
        // Should be 4-byte aligned (f32 alignment)
        assert_eq!(std::mem::align_of::<MaterialData>(), 4);
    }

    #[test]
    fn test_material_data_default() {
        let material = MaterialData::default();

        assert_eq!(material.base_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(material.metallic(), 0.0);
        assert_eq!(material.roughness(), 0.5);
        assert_eq!(material.emissive_intensity(), 1.0);
        assert_eq!(material.normal_scale(), 1.0);
        assert_eq!(material.ao_strength(), 1.0);
        assert_eq!(material.texture_flags(), 0);
    }

    #[test]
    fn test_material_data_new() {
        let material = MaterialData::new(glam::Vec4::new(1.0, 0.0, 0.0, 1.0), 0.8, 0.3);

        assert_eq!(material.base_color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(material.metallic(), 0.8);
        assert_eq!(material.roughness(), 0.3);
    }

    #[test]
    fn test_material_data_with_emissive() {
        let material = MaterialData::default().with_emissive(glam::Vec3::new(1.0, 0.5, 0.0), 2.0);

        assert_eq!(material.emissive_color(), glam::Vec3::new(1.0, 0.5, 0.0));
        assert_eq!(material.emissive_intensity(), 2.0);
    }

    #[test]
    fn test_material_data_texture_flags() {
        let flags = MaterialData::FLAG_HAS_BASE_COLOR | MaterialData::FLAG_HAS_NORMAL;
        let material = MaterialData::default().with_texture_flags(flags);

        assert_eq!(material.texture_flags(), flags);
        assert!(material.has_texture(MaterialData::FLAG_HAS_BASE_COLOR));
        assert!(material.has_texture(MaterialData::FLAG_HAS_NORMAL));
        assert!(!material.has_texture(MaterialData::FLAG_HAS_METALLIC_ROUGHNESS));
    }

    #[test]
    fn test_material_data_alpha_cutoff() {
        let material = MaterialData::default().with_alpha_cutoff(0.5);
        assert_eq!(material.alpha_cutoff(), 0.5);
    }

    #[test]
    fn test_material_data_setters() {
        let mut material = MaterialData::default();

        material.set_base_color(glam::Vec4::new(0.5, 0.5, 0.5, 1.0));
        assert_eq!(material.base_color, [0.5, 0.5, 0.5, 1.0]);

        material.set_metallic(0.9);
        assert_eq!(material.metallic(), 0.9);

        material.set_roughness(0.1);
        assert_eq!(material.roughness(), 0.1);

        material.set_emissive(glam::Vec3::new(0.0, 1.0, 0.0), 3.0);
        assert_eq!(material.emissive_color(), glam::Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(material.emissive_intensity(), 3.0);
    }

    #[test]
    fn test_material_data_from_material() {
        let material = crate::material::Material {
            base_color: glam::Vec4::new(1.0, 0.0, 0.0, 1.0),
            metallic: 0.8,
            roughness: 0.2,
            emissive: glam::Vec3::new(0.0, 1.0, 0.0),
            emissive_intensity: 2.0,
            normal_scale: 0.5,
            ao_strength: 0.8,
            alpha_cutoff: Some(0.5),
            base_color_texture: Some("test.png".to_string()),
            metallic_roughness_texture: None,
            normal_texture: Some("normal.png".to_string()),
            emissive_texture: None,
            ao_texture: None,
            ..Default::default()
        };

        let gpu_material = MaterialData::from(&material);

        assert_eq!(gpu_material.base_color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(gpu_material.metallic(), 0.8);
        assert_eq!(gpu_material.roughness(), 0.2);
        assert_eq!(gpu_material.emissive_intensity(), 2.0);
        assert_eq!(gpu_material.normal_scale(), 0.5);
        assert_eq!(gpu_material.ao_strength(), 0.8);
        assert_eq!(gpu_material.alpha_cutoff(), 0.5);

        // Check texture flags
        assert!(gpu_material.has_texture(MaterialData::FLAG_HAS_BASE_COLOR));
        assert!(gpu_material.has_texture(MaterialData::FLAG_HAS_NORMAL));
        assert!(!gpu_material.has_texture(MaterialData::FLAG_HAS_METALLIC_ROUGHNESS));
        assert!(!gpu_material.has_texture(MaterialData::FLAG_HAS_EMISSIVE));
        assert!(!gpu_material.has_texture(MaterialData::FLAG_HAS_OCCLUSION));
    }
}
