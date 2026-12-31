//! How an editor shows what only casts a shadow (REQ-RND-157).

use vibe_renderer::{ModelUniformPbr, TextureFlags};

/// The colour in which an editor shows what only casts a shadow (REQ-RND-157).
const SHADOW_ONLY_COLOR: [f32; 3] = [0.1, 0.45, 1.0];

/// Makes the row of a piece that only casts a shadow the row of that one colour, which only
/// an editor shows, and gives the flags of the maps that are still read. The piece sends
/// out the colour and reflects none of its own: no map, also none of its normals, no
/// emission, no metal, no coat and no light through its material changes it. The holes of
/// the material stay, by its alpha and its base map.
pub(super) fn in_one_colour(values: &mut ModelUniformPbr, flags: u32) -> u32 {
    values.base_color[..3].fill(0.0);
    // No metal, rough, and the emission at its full strength.
    values.metallic_roughness[..3].copy_from_slice(&[0.0, 1.0, 1.0]);
    values.set_coat(0.0, 0.0);
    // Nothing shines through it.
    let [red, green, blue] = SHADOW_ONLY_COLOR;
    values.emissive_color = [red, green, blue, 0.0];
    // A thin sheet keeps the light that it passes where the colour now is (REQ-RND-154): it
    // is not a thin one while it is shown so.
    let others = TextureFlags::HAS_METALLIC_ROUGHNESS
        | TextureFlags::HAS_NORMAL
        | TextureFlags::NORMAL_HAS_SIGN
        | TextureFlags::HAS_EMISSIVE
        | TextureFlags::HAS_OCCLUSION
        | TextureFlags::HAS_CLEAR_COAT
        | TextureFlags::IS_THIN
        | TextureFlags::THROUGH_HAS_COLOUR
        | TextureFlags::THROUGH_HAS_SHARE
        | TextureFlags::SKIP_SCREEN_REFLECTIONS;
    flags & !others
}
