//! Which textures a material has.

use super::Material;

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
    /// The normal map that is bound holds X and Y of the direction with a sign, from -1 to 1,
    /// and not from 0 to 1 (bit 5). It is a property of the texture, not of the material: who
    /// binds the texture sets it (REQ-ASSET-031, criterion 8).
    pub const NORMAL_HAS_SIGN: u32 = 1 << 5;
    /// The picture in the slot of the occlusion holds factors of the clear coat in green and of
    /// its roughness in blue (bit 6). Who binds the texture sets it, too (ADR-0223).
    pub const HAS_CLEAR_COAT: u32 = 1 << 6;
    /// The surface is thin and passes light to its far side (bit 7, REQ-RND-154). The row
    /// then holds the share that passes where it holds the emission of another surface, and
    /// the slot of the emissive texture a picture for it: see
    /// [`ModelUniformPbr::set_light_through`](crate::ModelUniformPbr::set_light_through).
    pub const IS_THIN: u32 = 1 << 7;
    /// The metallic-roughness map is read at the second texture coordinate of the vertex
    /// (bit 12, REQ-ASSET-044). Bits 8 to 11 hold the look of the material. The mesh decides
    /// it and not the material: see [`SecondCoordinates`](crate::SecondCoordinates).
    pub const SECOND_METALLIC_ROUGHNESS: u32 = 1 << 12;
    /// The normal map is read at the second texture coordinate (bit 13).
    pub const SECOND_NORMAL: u32 = 1 << 13;
    /// The emissive map is read at the second texture coordinate (bit 14).
    pub const SECOND_EMISSIVE: u32 = 1 << 14;
    /// The occlusion map is read at the second texture coordinate (bit 15).
    pub const SECOND_OCCLUSION: u32 = 1 << 15;
    /// The colour of the picture of a thin surface multiplies the share of the light that it
    /// passes (bit 16).
    pub const THROUGH_HAS_COLOUR: u32 = 1 << 16;
    /// The alpha of the picture of a thin surface multiplies the share (bit 17).
    pub const THROUGH_HAS_SHARE: u32 = 1 << 17;
    /// The surface asks to be left out of the reflections of the screen (bit 18, REQ-RND-175).
    pub const SKIP_SCREEN_REFLECTIONS: u32 = 1 << 18;
    /// A tint that is not white is in the colour of the row, which is therefore at most white after
    /// its picture is read (bit 19, REQ-RND-172).
    pub const ENDS_AT_WHITE: u32 = 1 << 19;
}

impl Material {
    /// The flags that the material sets by itself, whatever textures it has.
    pub(crate) fn own_flags(&self) -> u32 {
        if self.skip_screen_reflections {
            TextureFlags::SKIP_SCREEN_REFLECTIONS
        } else {
            TextureFlags::NONE
        }
    }
}
