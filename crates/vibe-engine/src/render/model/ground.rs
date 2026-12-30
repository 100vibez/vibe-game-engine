//! The layers of ground of a material of a model (REQ-RND-167).

use std::sync::Arc;

use glam::{Affine2, Mat2, Vec2};
use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{Model as ModelData, ModelMaterial};
use vibe_renderer::{GroundGroup, GroundSet, MeshGround};

use super::super::textures::{TextureId, Textures};
use super::{Model, ModelPart};
use crate::asset_loading::Stores;

/// The layers of a part of a model, bound for the pass that draws them.
#[derive(Clone)]
pub(in crate::render) struct PartGround {
    pub group: GroundGroup,
    /// Kept, so that other materials with the same layers find it.
    _set: Arc<GroundSet>,
    /// The textures that it is made from.
    pub textures: Vec<TextureId>,
}

/// The textures of the layers of a material, with what each holds.
pub(super) fn textures_of(
    material: &ModelMaterial,
) -> impl Iterator<Item = (usize, TextureContent)> + '_ {
    let layers = material.layers.iter();
    layers.flat_map(|layers| {
        let mask = std::iter::once((layers.mask, TextureContent::Numbers));
        let set = layers.set.iter().flat_map(|layer| {
            [
                (layer.colour, TextureContent::Color),
                (layer.detail, TextureContent::GroundDetail),
            ]
        });
        mask.chain(set)
    })
}

impl ModelPart {
    /// The textures of its layers.
    pub(super) fn of_ground(&self) -> impl Iterator<Item = TextureId> + '_ {
        let grounds = self.ground.iter();
        grounds.flat_map(|ground| ground.textures.iter().copied())
    }
}

impl Model {
    /// The textures of the layers of all parts. A layer has no bind group of its own: when one of
    /// its pictures changes, the model is made again.
    pub fn textures_of_ground(&self) -> impl Iterator<Item = TextureId> + '_ {
        let parts = self.parts.iter().flat_map(|parts| parts.iter());
        parts.flat_map(ModelPart::of_ground)
    }

    /// The layers of the material of each mesh.
    pub(super) fn grounds(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        textures: &mut Textures,
    ) -> Vec<Option<PartGround>> {
        let sources = self.sources.iter();
        let grounds = sources.map(|source| self.ground(stores, scene, source, textures));
        grounds.collect()
    }

    /// The layers of a material, if it has any and all of their textures are there. Without them
    /// the material is drawn with its baked maps, and the log says why.
    fn ground(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
        textures: &mut Textures,
    ) -> Option<PartGround> {
        material.layers.as_ref()?;
        match self.make_ground(stores, scene, material, textures) {
            Ok(ground) => Some(ground),
            Err(reason) => {
                let name = material.name.as_deref().unwrap_or("unnamed");
                let file = &self.file;
                log::error!("Material '{name}' of '{file}' has no layers of ground: {reason}");
                None
            }
        }
    }

    fn make_ground(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
        textures: &mut Textures,
    ) -> Result<PartGround, String> {
        let layers = material.layers.as_ref().ok_or("the file names none")?;
        let id = |texture: usize| {
            let known = scene.textures.get(texture);
            let known = known.ok_or(format!("the file has no texture {texture}"))?;
            Ok::<_, String>(self.texture_id(stores, scene, texture, known.image_index))
        };
        let of_layer = |layer: &vibe_assets::GroundLayer| {
            let metres = layer.metres.to_bits();
            Ok::<_, String>((id(layer.colour)?, id(layer.detail)?, metres))
        };
        let set = layers
            .set
            .iter()
            .map(of_layer)
            .collect::<Result<Vec<_>, _>>()?;
        let mask = id(layers.mask)?;
        let used = set
            .iter()
            .flat_map(|(colour, detail, _)| [*colour, *detail]);
        let used = used.chain([mask]).collect();
        let set = textures.ground_set(set)?;
        let second = material.coordinate_streams().second.unwrap_or_default();
        let (matrix, start) = second
            .undone()
            .ok_or("their coordinates are scaled to nothing")?;
        let mask = textures.view(mask, TextureContent::Numbers);
        let group = set.bind(
            textures.device(),
            MeshGround {
                mask: mask.ok_or("the texture of the mask could not be made")?,
                channels: layers.channels,
                // Without a baked colour there is no tone to take.
                tone: if material.base_color_texture_index.is_some() {
                    layers.tone
                } else {
                    0.0
                },
                metres: Affine2::from_mat2_translation(
                    Mat2::from_cols_array(&matrix),
                    Vec2::from(start),
                ),
            },
        );
        Ok(PartGround {
            group: Arc::new(group),
            _set: set,
            textures: used,
        })
    }
}
