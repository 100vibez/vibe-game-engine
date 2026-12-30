//! The renderer frees its copies of assets whose data left the store, has the copies of
//! assets with other data made again (REQ-ASSET-010, REQ-ASSET-030), and drops those of
//! assets that were read again because their files changed (REQ-ASSET-029).

use std::collections::HashMap;

use vibe_assets::AssetId;

use super::super::RenderState;
use crate::asset_loading::{Named, Outdated, Stores};
use crate::render::model::Model;
use crate::render::textures::{MaterialTextures, Picture, TextureId};

/// The copies of models that are kept: those that are drawn, and those that wait for their
/// textures.
type KeptModels<'a> = (&'a HashMap<AssetId, Model>, &'a HashMap<AssetId, Model>);

/// Whether the copies of models that hold pictures of a texture are kept. A texture
/// without such a picture belongs to none.
fn is_of_kept_copy((shown, next): KeptModels<'_>, id: TextureId) -> bool {
    let is_kept = |picture| match picture {
        Picture::File(_) => true,
        Picture::InModel(model, copy, _) => {
            let is_it = |kept: &Model| kept.id() == (model, copy);
            shown.get(&model).is_some_and(is_it) || next.get(&model).is_some_and(is_it)
        }
    };
    id.pictures().into_iter().flatten().all(is_kept)
}

/// Whether a texture can be shown: the file of each of its pictures has data, and a
/// picture inside a model belongs to a copy that is kept.
pub(super) fn is_kept(stores: Stores<'_>, models: KeptModels<'_>, id: TextureId) -> bool {
    let has_data = |picture| match picture {
        Picture::File(image) => stores.is_loaded(Named::Image(image)),
        Picture::InModel(..) => true,
    };
    is_of_kept_copy(models, id) && id.pictures().into_iter().flatten().all(has_data)
}

/// Whether a picture file of a texture holds other data than while the stores answered
/// `seen`. A picture inside a model never does: other data of the model gives another copy.
fn has_changed(stores: Stores<'_>, id: TextureId, seen: Outdated) -> bool {
    let has_changed = |picture| match picture {
        Picture::File(image) => stores.is_outdated(Named::Image(image), seen),
        Picture::InModel(..) => false,
    };
    id.pictures().into_iter().flatten().any(has_changed)
}

/// Whether the table of objects asks for a texture itself when it binds it: the texture of
/// a picture file, or of two (`RenderState::make_textures`).
fn is_of_files(id: TextureId) -> bool {
    use Picture::File;
    matches!(id, TextureId::File(_) | TextureId::Spread(File(_), File(_)))
}

impl RenderState {
    /// Looks at the copies whose assets changed in their stores: the meshes of a model, the
    /// textures of a picture and the bind groups that show them. Who changed the store does
    /// not matter (REQ-ASSET-030). The sky and the text look at their own copies in the
    /// same way (`SceneSky::update`, `FrameText`).
    ///
    /// The copy of an asset that has no data any more is freed at once. The copy of an asset
    /// that has other data now stays, and is drawn until the copy of the new data is there:
    /// no frame is drawn without the asset, and no frame waits (REQ-ASSET-009). The table of
    /// objects is made again, which asks for the copies of the new data.
    ///
    /// It looks at the copies only when a store noted a change since the last call
    /// ([`Stores::outdated`]), so a second call in a frame costs a comparison.
    pub(in crate::render::state) fn free_copies(&mut self, stores: Stores<'_>) {
        self.drop_reloaded(stores);
        let now = stores.outdated();
        let seen = std::mem::replace(&mut self.copies.seen, now);
        if (now.models, now.images) == (seen.models, seen.images) {
            return;
        }
        let models = self.note_models(stores, seen);
        let textures = self.note_textures(stores, seen);
        if models || textures {
            self.copies.waits.copy_dropped();
        }
    }

    /// Frees the copies of the models without data, and notes the models with other data.
    /// Returns whether the table has to be made again.
    fn note_models(&mut self, stores: Stores<'_>, seen: Outdated) -> bool {
        let has_data = |id: &AssetId| stores.is_loaded(Named::Model(*id));
        let copies = &mut self.copies;
        let kept = self.models.len() + copies.next_models.len();
        self.models.retain(|id, _| has_data(id));
        copies.next_models.retain(|id, _| has_data(id));
        let freed = kept != self.models.len() + copies.next_models.len();
        // What a thread is making of data that left its store is not taken when it is done.
        let making = copies.models.iter().copied();
        copies.old_models.extend(making.filter(|id| !has_data(id)));
        copies.stale_models.retain(|id| has_data(id));
        let known = self.models.keys().chain(copies.next_models.keys());
        let known = known.chain(&copies.models).copied();
        let is_stale = |id: &AssetId| has_data(id) && stores.is_outdated(Named::Model(*id), seen);
        let stale: Vec<AssetId> = known.filter(is_stale).collect();
        let noted = |any, id| copies.stale_models.insert(id) | any;
        stale.into_iter().fold(freed, noted)
    }

    /// Frees the textures whose pictures have no data, and notes those whose pictures have
    /// other data. Returns whether the table has to be made again.
    fn note_textures(&mut self, stores: Stores<'_>, seen: Outdated) -> bool {
        // Every texture that the table draws with is in a bind group of a material.
        let groups =
            |state: &Self| state.material_bind_group_cache.len() + state.copies.bind_groups.len();
        let before = groups(self);
        let models = (&self.models, &self.copies.next_models);
        let is_kept = |id: TextureId| is_kept(stores, models, id);
        let has_changed = |id: TextureId| is_kept(id) && has_changed(stores, id, seen);
        self.textures.keep_only(is_kept);
        let renewed = self.textures.renew(has_changed);
        // A bind group whose texture is made again goes too. The table makes it again with
        // the texture of before, which asks for the new one.
        let stays = |textures: &MaterialTextures| {
            let mut all = textures.iter().flatten();
            all.all(|id| is_kept(*id) && !has_changed(*id))
        };
        self.material_bind_group_cache
            .retain(|textures, _| stays(textures));
        self.copies
            .bind_groups
            .retain(|textures, _| stays(textures));
        self.sprites
            .forget_pictures(|id| stores.is_loaded(Named::Image(id)));
        let making = self.textures.making().filter(|(id, _)| !is_kept(*id));
        self.copies.old_textures.extend(making);
        // The table asks for the textures of picture files itself. A model asks for the
        // others, as the one of its glass or of a layer of ground, so it is made again as a
        // whole.
        let of_model = |id: TextureId| !is_of_files(id) && has_changed(id);
        let with_such = |(_, model): &(&AssetId, &Model)| {
            model.textures().any(of_model) || model.textures_of_ground().any(has_changed)
        };
        let remade: Vec<AssetId> = self
            .models
            .iter()
            .filter(with_such)
            .map(|(id, _)| *id)
            .collect();
        let stale = &mut self.copies.stale_models;
        let remade = remade
            .into_iter()
            .fold(false, |any, id| stale.insert(id) | any);
        renewed || remade || groups(self) != before
    }

    /// Frees the textures of the pictures inside copies of models that are no longer kept,
    /// and the bind groups that show them.
    pub(super) fn free_textures_of_old_copies(&mut self) {
        let models = (&self.models, &self.copies.next_models);
        let is_kept = |id: TextureId| is_of_kept_copy(models, id);
        self.textures.keep_only(is_kept);
        let stays = |textures: &MaterialTextures| textures.iter().flatten().all(|id| is_kept(*id));
        self.material_bind_group_cache
            .retain(|textures, _| stays(textures));
        self.copies
            .bind_groups
            .retain(|textures, _| stays(textures));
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
        let next = &mut self.copies.next_models;
        next.retain(|id, _| !reloaded.contains(id));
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
        Picture::InModel(model, ..) => assets.contains(&model),
    };
    id.pictures().into_iter().flatten().any(shows)
}

#[cfg(test)]
mod tests;
