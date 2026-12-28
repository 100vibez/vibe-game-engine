//! The light that a thin material of a model passes to its far side (REQ-RND-154).

use glam::Vec3;
use vibe_assets::ModelMaterial;
use vibe_renderer::TextureFlags;

/// What a thin part passes: the share of the light by colour, and what the picture in the
/// slot of the emission holds for it, as flags of the row.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::render) struct Thin {
    pub share: Vec3,
    pub picture: u32,
}

/// Whether the material passes light to its far side. One with an emission or of clear glass
/// does not: the share is kept where those are kept (ADR-0225). The reader of model files
/// gives a material only one of them; a model made in code can name more.
pub(super) fn is_thin(material: &ModelMaterial) -> bool {
    let glows = material.emissive_strength > 0.0 && material.emissive.iter().any(|v| *v > 0.0);
    material.diffuse_transmission > 0.0 && material.transmission == 0.0 && !glows
}

/// What the material passes. `has_picture` says whether its picture could be made.
pub(super) fn of(material: &ModelMaterial, has_picture: bool) -> Thin {
    if !is_thin(material) {
        return Thin::default();
    }
    let share = Vec3::from(material.diffuse_transmission_color) * material.diffuse_transmission;
    let mut picture = 0;
    if has_picture && material.diffuse_transmission_color_texture_index.is_some() {
        picture |= TextureFlags::THROUGH_HAS_COLOUR;
    }
    if has_picture && material.diffuse_transmission_texture_index.is_some() {
        picture |= TextureFlags::THROUGH_HAS_SHARE;
    }
    Thin { share, picture }
}

#[cfg(test)]
mod tests {
    use vibe_renderer::ModelUniformPbr;

    use super::*;

    fn leaf() -> ModelMaterial {
        ModelMaterial {
            diffuse_transmission: 0.5,
            diffuse_transmission_color: [0.2, 1.0, 0.4],
            diffuse_transmission_color_texture_index: Some(0),
            ..Default::default()
        }
    }

    // REQ-RND-154, criterion 3
    #[test]
    fn req_rnd_154_a_thin_part_of_a_model_has_its_share_in_the_row() {
        let thin = of(&leaf(), true);
        assert_eq!(thin.share, Vec3::new(0.1, 0.5, 0.2));
        assert_eq!(thin.picture, TextureFlags::THROUGH_HAS_COLOUR);
        let mut row = ModelUniformPbr::default();
        row.set_light_through(thin.share, thin.picture);
        assert_eq!(row.light_through(), thin.share);

        // Both textures of the file are one picture, and a picture that could not be made
        // is not read.
        let both = ModelMaterial {
            diffuse_transmission_texture_index: Some(0),
            ..leaf()
        };
        let flags = TextureFlags::THROUGH_HAS_COLOUR | TextureFlags::THROUGH_HAS_SHARE;
        assert_eq!(of(&both, true).picture, flags);
        assert_eq!(of(&both, false).picture, 0);
        assert_eq!(of(&both, false).share, thin.share);
    }

    // REQ-RND-154, criterion 2
    #[test]
    fn req_rnd_154_a_part_that_glows_or_is_glass_is_not_thin() {
        let glowing = ModelMaterial {
            emissive: [0.0, 1.0, 0.0],
            ..leaf()
        };
        let glass = ModelMaterial {
            transmission: 0.5,
            ..leaf()
        };
        for material in [glowing, glass, ModelMaterial::default()] {
            assert!(!is_thin(&material));
            assert_eq!(of(&material, true), Thin::default());
        }
        // An emission without strength is none.
        let dark = ModelMaterial {
            emissive: [1.0; 3],
            emissive_strength: 0.0,
            ..leaf()
        };
        assert!(is_thin(&dark));
    }
}
