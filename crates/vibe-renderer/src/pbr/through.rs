//! The light that a thin surface passes to its far side, in the row of an object
//! (REQ-RND-154, ADR-0225).

use super::uniforms::ModelUniformPbr;
use crate::material::TextureFlags;

/// The flags that say what the picture of a thin surface holds.
const PICTURE: u32 = TextureFlags::THROUGH_HAS_COLOUR | TextureFlags::THROUGH_HAS_SHARE;

impl ModelUniformPbr {
    /// Makes the surface a thin one that passes light to its far side, as a leaf or a sheet
    /// of paper does: `share` of the light that arrives there, by colour, leaves on the near
    /// side, spread evenly. A share of zero makes no change.
    ///
    /// The row has no room of its own for the share, and neither has a pixel of the deferred
    /// surface data. It takes the place of the emission: a thin surface sends out no light of
    /// its own, and a clear pane (`emissive_color.w`) stays a pane.
    ///
    /// `picture` says what the texture in the slot of the emission holds for the share:
    /// [`TextureFlags::THROUGH_HAS_COLOUR`] for a colour, [`TextureFlags::THROUGH_HAS_SHARE`]
    /// for a factor in its alpha, both, or 0 for a material without such a picture.
    pub fn set_light_through(&mut self, share: glam::Vec3, picture: u32) {
        let share = share.clamp(glam::Vec3::ZERO, glam::Vec3::ONE);
        if share == glam::Vec3::ZERO || self.emissive_color[3] != 0.0 {
            return;
        }
        self.emissive_color[..3].copy_from_slice(&share.to_array());
        // Nothing takes the share for a glow: every reader of the emission multiplies it
        // with this strength.
        self.metallic_roughness[2] = 0.0;
        let flags = self.texture_params[0] as u32 & !(TextureFlags::HAS_EMISSIVE | PICTURE);
        self.set_texture_flags(flags | TextureFlags::IS_THIN | (picture & PICTURE));
    }

    /// Multiplies what the surface reflects, for the tint of an entity (REQ-RND-172). What it
    /// passes to its far side is given to [`Self::set_light_through`] with the tint.
    pub fn tint(&mut self, factor: glam::Vec3) {
        for (channel, factor) in self.base_color.iter_mut().zip(factor.to_array()) {
            *channel *= factor;
        }
    }

    /// Whether the surface is a thin one that passes light to its far side.
    #[must_use]
    pub fn is_thin(&self) -> bool {
        self.texture_params[0] as u32 & TextureFlags::IS_THIN != 0
    }

    /// The share of the light that the surface passes to its far side, zero for one that is
    /// not thin.
    #[must_use]
    pub fn light_through(&self) -> glam::Vec3 {
        if !self.is_thin() {
            return glam::Vec3::ZERO;
        }
        glam::Vec3::from_slice(&self.emissive_color[..3])
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn glowing() -> ModelUniformPbr {
        let mut row = ModelUniformPbr::default();
        row.set_emissive(Vec3::new(1.0, 0.5, 0.0), 3.0);
        row.set_texture_flags(TextureFlags::HAS_EMISSIVE | TextureFlags::HAS_NORMAL);
        row.set_look(5);
        row
    }

    // REQ-RND-154, criterion 3
    #[test]
    fn req_rnd_154_the_share_takes_the_place_of_the_emission_in_the_row() {
        let mut row = glowing();
        row.set_light_through(Vec3::new(0.1, 0.4, 2.0), TextureFlags::THROUGH_HAS_COLOUR);

        assert_eq!(row.light_through(), Vec3::new(0.1, 0.4, 1.0));
        assert_eq!(row.metallic_roughness[2], 0.0, "no strength of emission");
        let flags = row.texture_params[0] as u32;
        assert_eq!(flags & TextureFlags::HAS_EMISSIVE, 0);
        assert_ne!(flags & TextureFlags::IS_THIN, 0);
        assert_ne!(flags & TextureFlags::THROUGH_HAS_COLOUR, 0);
        assert_eq!(flags & TextureFlags::THROUGH_HAS_SHARE, 0);
        assert_ne!(flags & TextureFlags::HAS_NORMAL, 0, "the other flags stay");
        assert_eq!((flags >> 8) & 15, 5, "and the look");
        // A float holds the flags exactly.
        assert_eq!(row.texture_params[0], flags as f32);
    }

    // REQ-RND-154, criterion 3
    #[test]
    fn req_rnd_154_no_share_and_a_pane_leave_the_row_as_it_is() {
        let mut row = glowing();
        row.set_light_through(Vec3::ZERO, TextureFlags::THROUGH_HAS_COLOUR);
        assert_eq!(bytemuck::bytes_of(&row), bytemuck::bytes_of(&glowing()));
        assert_eq!(row.light_through(), Vec3::ZERO);

        let mut pane = glowing();
        pane.emissive_color[3] = 0.8;
        let before = pane;
        pane.set_light_through(Vec3::splat(0.5), 0);
        assert_eq!(bytemuck::bytes_of(&pane), bytemuck::bytes_of(&before));
    }
}
