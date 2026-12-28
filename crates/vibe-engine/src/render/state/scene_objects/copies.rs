//! The frame takes the copies of assets that the threads have made (REQ-ASSET-009).

use std::time::{Duration, Instant};

use super::super::RenderState;
use super::freeing::is_kept;
use crate::asset_loading::{Named, Stores};
use crate::render::copies::{Made, TakeCopies};
use crate::render::extraction::{ExtractedSceneData, RenderableEntity};
use crate::render::model::Model;
use crate::render::textures::{of_files, MaterialTextures, Picture, TextureId};
use vibe_assets::gpu_texture::{GpuTexture, TextureContent};
use vibe_assets::{AssetId, AssetNames, PictureSettings};
use vibe_core::ecs::World;
use vibe_renderer::MeshSource;

impl RenderState {
    /// Sets the time that a frame may use to take finished copies. It takes at least one.
    pub(crate) fn take_copies_within(&mut self, budget: Duration) {
        self.copies.take = TakeCopies::Within(budget);
    }

    /// Makes every frame wait for the copies that it asks for, so that a picture never
    /// misses an asset that is loaded.
    pub(crate) fn wait_for_copies(&mut self) {
        self.copies.take = TakeCopies::All;
    }

    /// The number of copies that were asked for and that no frame has taken yet.
    pub(crate) fn pending_copies(&self) -> usize {
        self.copies.makers.pending()
    }

    /// The names of the assets that the last frame drew without, because they or their copies
    /// were not there yet. One that failed is not among them.
    pub(in crate::render::state) fn missing_copies(&self, world: &World) -> Vec<String> {
        let names = world.get_resource::<AssetNames>();
        let name = |named: Named| {
            let name = names.and_then(|names| names.name_of(named.id()));
            name.map_or_else(|| format!("{named:?}"), |name| name.as_str().to_owned())
        };
        let assets = self.copies.waits.missing(Stores::of(world)).map(name);
        let copies = self.copies.makers.pending_names().iter().cloned();
        copies.chain(assets).collect()
    }

    /// Takes finished copies, and brings the table of objects up to date with the entities
    /// and with the copies that are there.
    pub(in crate::render::state) fn bring_objects_up_to_date(
        &mut self,
        scene: &ExtractedSceneData,
        stores: Stores<'_>,
    ) {
        let entities = &scene.entities;
        self.free_copies(stores);
        if let TakeCopies::Within(budget) = self.copies.take {
            self.take_copies(Some(budget), stores);
        } else {
            self.wait_for_copies_of(entities, stores);
        }
        self.update_objects(entities, stores);
        self.leave_out_lamp_bodies(&scene.glow);
    }

    /// Asks for the copies that the entities need, and waits for them. This happens before
    /// the table is made, so that it is made once. A model asks for its textures when its
    /// meshes are there, so this can take more than one turn.
    fn wait_for_copies_of(&mut self, entities: &[RenderableEntity], stores: Stores<'_>) {
        let changed = self.objects_changed(entities, stores);
        loop {
            if changed {
                self.ask_for_all_copies(entities, stores);
            }
            if self.copies.makers.pending() == 0 {
                return;
            }
            self.take_copies(None, stores);
        }
    }

    fn ask_for_all_copies(&mut self, entities: &[RenderableEntity], stores: Stores<'_>) {
        for entity in entities {
            self.ask_for_copies(entity, stores);
        }
    }

    /// Asks the threads for the copies that an entity needs and that are not there.
    fn ask_for_copies(&mut self, entity: &RenderableEntity, stores: Stores<'_>) {
        let model = match (entity.mesh.as_ref(), entity.model) {
            (MeshSource::Asset(file), Some(id)) => Some((id, file)),
            _ => None,
        };
        match (&entity.material, model) {
            (Some(material), model) => {
                if let Some((id, file)) = model {
                    self.model(id, file, stores);
                }
                let textures = of_files(entity.textures);
                self.make_textures(material, &textures, stores);
            }
            (None, Some((id, file))) => {
                self.model_parts(id, file, stores);
            }
            (None, None) => {}
        }
    }

    /// Notes a picture that could not be made into textures. For a picture in a file of its
    /// own the loading code sets the asset to failed and writes the line to the log. A
    /// picture inside the file of a model is reported here: its asset is the model, which
    /// is loaded.
    fn note_undecoded(&mut self, id: TextureId, name: String, taken: Result<(), String>) {
        let Err(reason) = taken else {
            return;
        };
        match id {
            // The colour of a material that cuts holes is made from the file alone.
            TextureId::File(asset) | TextureId::Cutout(Picture::File(asset), _) => {
                self.copies.undecoded.push((asset, name, reason));
            }
            TextureId::InModel(..)
            | TextureId::Spread(..)
            | TextureId::Glass(..)
            | TextureId::Coat(..)
            | TextureId::Cutout(..) => {
                log::warn!("Failed to load texture '{name}': {reason}");
            }
        }
    }

    /// The picture files that could not be decoded since the last call: the handle, the
    /// name and the reason of each.
    pub(crate) fn take_undecoded(&mut self) -> Vec<(AssetId, String, String)> {
        std::mem::take(&mut self.copies.undecoded)
    }

    /// Takes finished copies until `budget` is used, and at least one. Without a budget it
    /// waits for all that were asked for.
    fn take_copies(&mut self, budget: Option<Duration>, stores: Stores<'_>) {
        let start = Instant::now();
        let with_textures = self.textures.is_making_any();
        let mut taken = false;
        while let Some(made) = self.copies.makers.take(budget.is_none()) {
            self.take_copy(made, stores);
            taken = true;
            if budget.is_some_and(|budget| start.elapsed() >= budget) {
                break;
            }
        }
        if taken && with_textures {
            self.textures.add_time(start.elapsed());
        }
    }

    /// Sends a finished copy to the GPU, or keeps it. A copy of an asset that had no data
    /// while a thread made it is dropped (REQ-ASSET-010, REQ-ASSET-030). A copy of data
    /// that the asset had before a change is taken: it is newer than the one that is drawn,
    /// and the table asks for the copy of the data of now (REQ-ASSET-030).
    fn take_copy(&mut self, made: Made, stores: Stores<'_>) {
        match made {
            Made::Textures {
                id,
                name,
                contents,
                settings,
                textures,
            } => self.take_textures((id, name), (contents, settings), textures, stores),
            Made::Model { id, file, copies } => {
                self.copies.models.remove(&id);
                let old = self.copies.old_models.remove(&id);
                if !old && stores.is_loaded(Named::Model(id)) {
                    self.copies.model_copies += 1;
                    let copy = (id, self.copies.model_copies);
                    self.take_model(Model::new(copy, file, copies));
                }
            }
        }
        self.copies.waits.copy_arrived();
        // Uploads wait in memory until something is submitted.
        self.context.queue.submit([]);
    }

    /// Sends the textures of a picture to the GPU, where they take the place of those of
    /// before. Textures of a picture that had no data while a thread made them are dropped.
    fn take_textures(
        &mut self,
        (id, name): (TextureId, String),
        (contents, settings): (Vec<TextureContent>, PictureSettings),
        textures: Result<Vec<GpuTexture>, String>,
        stores: Stores<'_>,
    ) {
        let old_textures = &mut self.copies.old_textures;
        let was_gone = contents.iter().fold(false, |old, content| {
            old | old_textures.remove(&(id, *content))
        });
        let models = (&self.models, &self.copies.next_models);
        if was_gone || !is_kept(stores, models, id) {
            self.textures.leave(id, &contents);
            return;
        }
        // What could not be made of the data of before says nothing about the data that
        // the picture has now.
        let mut asked = contents.iter();
        let is_newest = !asked.any(|content| self.textures.is_stale(id, *content));
        let taken = self
            .textures
            .take((id, &name), (&contents, settings), textures);
        if is_newest {
            self.note_undecoded(id, name, taken);
        }
        self.forget_what_showed(id);
    }

    /// A texture arrived: what was bound to the one of before is forgotten, so that the
    /// table and the sprites bind the new one.
    fn forget_what_showed(&mut self, id: TextureId) {
        let shows = |textures: &MaterialTextures| textures.contains(&Some(id));
        self.material_bind_group_cache
            .retain(|textures, _| !shows(textures));
        if let TextureId::File(picture) = id {
            self.sprites.forget_pictures(|known| known != picture);
        }
    }

    /// Keeps a copy of a model that arrived. It is drawn from now on, unless the copy of
    /// before is drawn with the materials of its file: that one stays until the textures of
    /// the new copy are there too, so that no frame draws a mix of the two, or nothing
    /// (REQ-ASSET-030).
    fn take_model(&mut self, model: Model) {
        let (id, _) = model.id();
        if self.models.get(&id).is_some_and(Model::has_parts) {
            self.copies.next_models.insert(id, model);
        } else {
            self.show_model(model);
        }
    }

    /// Draws with a copy of a model from now on, and frees what only the copy of before
    /// showed.
    fn show_model(&mut self, model: Model) {
        let (id, _) = model.id();
        self.models.insert(id, model);
        self.free_textures_of_old_copies();
    }

    /// Shows the copy of a model that waits for the textures of its file, if they are there.
    pub(super) fn advance_model(&mut self, id: AssetId, stores: Stores<'_>) {
        let Some(mut next) = self.copies.next_models.remove(&id) else {
            return;
        };
        if next.is_whole(stores, &mut self.textures, &mut self.copies) {
            self.show_model(next);
        } else {
            self.copies.next_models.insert(id, next);
        }
    }
}
