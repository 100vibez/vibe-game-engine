//! The renderer frees its copies of assets whose data left the store or is no longer what
//! the copy was made from (REQ-ASSET-010, REQ-ASSET-030), and of those that were read again
//! because their files changed (REQ-ASSET-029).

use vibe_assets::AssetId;

use super::super::RenderState;
use crate::asset_loading::{Named, Outdated, Stores};
use crate::render::textures::{Picture, TextureId};

/// Whether the assets of the pictures of a texture are loaded: the file of each picture, or
/// the model that holds it.
pub(super) fn is_kept(stores: Stores<'_>, id: TextureId) -> bool {
    is_fresh(stores, id, stores.outdated())
}

/// Whether a texture shows what its pictures are now, if it was made from what they were
/// while the stores answered `seen`: the file of each picture, or the model that holds it.
fn is_fresh(stores: Stores<'_>, id: TextureId, seen: Outdated) -> bool {
    let is_fresh = |picture| match picture {
        Picture::File(image) => !stores.is_outdated(Named::Image(image), seen),
        Picture::InModel(model, _) => !stores.is_outdated(Named::Model(model), seen),
    };
    id.pictures().into_iter().flatten().all(is_fresh)
}

impl RenderState {
    /// Frees the copies that are out of date: the meshes of a model, the textures of a
    /// picture, the bind groups that show them, the maps of a sky picture and the glyphs of
    /// a font. A copy is out of date when its asset has no data any more, or other data than
    /// the copy was made from; who changed the store does not matter (REQ-ASSET-030).
    ///
    /// It looks at the copies only in a frame before which a store noted such a change
    /// ([`Stores::outdated`]), and then only at those made from that store. An entity may
    /// still name the asset, so the table of objects is made again when a copy went: from
    /// the copy that the asset gives now, or without the asset.
    pub(super) fn free_copies(&mut self, stores: Stores<'_>) {
        self.drop_reloaded(stores);
        let now = stores.outdated();
        let seen = std::mem::replace(&mut self.copies.seen, now);
        if now.skies != seen.skies {
            self.sky
                .forget_picture_if(|id| stores.is_outdated(Named::Sky(id), seen));
        }
        if (now.models, now.images) == (seen.models, seen.images) {
            return;
        }
        // Every texture that the table draws with is in a bind group of a material.
        let kept = |state: &Self| {
            let groups = state.material_bind_group_cache.len() + state.copies.bind_groups.len();
            (state.models.len(), groups)
        };
        let before = kept(self);
        let is_fresh = |id: TextureId| is_fresh(stores, id, seen);
        self.models
            .retain(|id, _| !stores.is_outdated(Named::Model(*id), seen));
        self.textures.keep_only(is_fresh);
        let all_fresh =
            |textures: &[Option<TextureId>; 5]| textures.iter().flatten().all(|id| is_fresh(*id));
        self.material_bind_group_cache
            .retain(|textures, _| all_fresh(textures));
        self.copies
            .bind_groups
            .retain(|textures, _| all_fresh(textures));
        self.sprites
            .forget_pictures(|id| !stores.is_outdated(Named::Image(id), seen));
        // What a thread is making from the data of before is not taken when it is done.
        let old_models = self.copies.models.iter().copied();
        let old_models = old_models.filter(|id| stores.is_outdated(Named::Model(*id), seen));
        self.copies.old_models.extend(old_models);
        let old_textures = self.textures.making().filter(|(id, _)| !is_fresh(*id));
        self.copies.old_textures.extend(old_textures);
        if kept(self) != before {
            self.copies.waits.copy_dropped();
        }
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
