//! Which textures a material has.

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
