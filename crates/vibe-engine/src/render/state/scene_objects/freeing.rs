//! The renderer frees its copies of assets that were removed (REQ-ASSET-010), and of those
//! that were read again because their files changed (REQ-ASSET-029).

use vibe_assets::AssetId;

use super::super::RenderState;
use crate::asset_loading::{Named, Stores};
use crate::render::textures::{Picture, TextureId};

/// Whether the assets of the pictures of a texture are loaded: the file of each picture, or
/// the model that holds it.
pub(super) fn is_kept(stores: Stores<'_>, id: TextureId) -> bool {
    let is_loaded = |picture| match picture {
        Picture::File(image) => stores.is_loaded(Named::Image(image)),
        Picture::InModel(model, _) => stores.is_loaded(Named::Model(model)),
    };
    id.pictures().into_iter().flatten().all(is_loaded)
}

impl RenderState {
    /// Frees the copies of the assets that are no longer loaded: the meshes of a model, the
    /// textures of a picture, and the bind groups that show them.
    ///
    /// It looks at the copies only in a frame in which an asset was removed. No entity
    /// names a removed asset, so no object of the table draws with what is freed here.
    pub(super) fn free_copies(&mut self, stores: Stores<'_>) {
        self.drop_reloaded(stores);
        if stores.removals() == self.copies.removals {
            return;
        }
        self.copies.removals = stores.removals();
        self.models
            .retain(|id, _| stores.is_loaded(Named::Model(*id)));
        self.textures.keep_only(|id| is_kept(stores, id));
        let all_kept = |textures: &[Option<TextureId>; 5]| {
            let mut shown = textures.iter().flatten();
            shown.all(|id| is_kept(stores, *id))
        };
        self.material_bind_group_cache
            .retain(|textures, _| all_kept(textures));
        self.sprites
            .forget_pictures(|id| stores.is_loaded(Named::Image(id)));
        self.copies
            .bind_groups
            .retain(|textures, _| all_kept(textures));
    }
}

impl RenderState {
    /// Drops the copies of the assets that were read again: the meshes of a model, the
    /// textures of a picture, the bind groups that show them and the maps of a sky picture.
    /// The table of objects is made again, from the copies that the new assets give.
    fn drop_reloaded(&mut self, stores: Stores<'_>) {
        if stores.reloads() == self.copies.reloads {
            return;
        }
        let reloaded = stores.reloaded_since(self.copies.reloads);
        self.copies.reloads = stores.reloads();
        let is_fresh = |id: TextureId| !shows_any(id, &reloaded);
        self.models.retain(|id, _| !reloaded.contains(id));
        self.textures.keep_only(is_fresh);
        let all_fresh =
            |textures: &[Option<TextureId>; 5]| textures.iter().flatten().all(|id| is_fresh(*id));
        self.material_bind_group_cache
            .retain(|textures, _| all_fresh(textures));
        self.copies
            .bind_groups
            .retain(|textures, _| all_fresh(textures));
        self.sprites.forget_pictures(|id| !reloaded.contains(&id));
        self.sky.forget_picture_of(&reloaded);
        self.known.entities.clear();
    }
}

/// Whether a texture shows one of `assets`: a picture file, or a model that holds it.
fn shows_any(id: TextureId, assets: &[AssetId]) -> bool {
    let shows = |picture| match picture {
        Picture::File(image) => assets.contains(&image),
        Picture::InModel(model, _) => assets.contains(&model),
    };
    id.pictures().into_iter().flatten().any(shows)
}

#[cfg(test)]
mod tests;
