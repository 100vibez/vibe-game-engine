//! The frame takes the copies of assets that the threads have made (REQ-ASSET-009).

use std::time::{Duration, Instant};

use super::super::RenderState;
use super::freeing::is_kept;
use crate::asset_loading::{Named, Stores};
use crate::render::copies::{Made, TakeCopies};
use crate::render::extraction::RenderableEntity;
use crate::render::model::Model;
use crate::render::textures::{of_files, TextureId};
use vibe_assets::{AssetId, AssetNames};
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
        entities: &[RenderableEntity],
        stores: Stores<'_>,
    ) {
        self.free_copies(stores);
        if let TakeCopies::Within(budget) = self.copies.take {
            self.take_copies(Some(budget), stores);
        } else {
            self.wait_for_copies_of(entities, stores);
        }
        self.update_objects(entities, stores);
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
            TextureId::File(asset) => self.copies.undecoded.push((asset, name, reason)),
            TextureId::InModel(..) | TextureId::Spread(..) | TextureId::Glass(..) => {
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

    /// Sends a finished copy to the GPU, or keeps it. A copy of an asset that was removed
    /// while a thread made it is dropped (REQ-ASSET-010), and so is one made from data that
    /// the asset no longer has (REQ-ASSET-030): the table asks for it again.
    fn take_copy(&mut self, made: Made, stores: Stores<'_>) {
        match made {
            Made::Textures {
                id,
                name,
                contents,
                textures,
            } => {
                let old_textures = &mut self.copies.old_textures;
                let old = contents.iter().fold(false, |old, content| {
                    old | old_textures.remove(&(id, *content))
                });
                if !old && is_kept(stores, id) {
                    let taken = self.textures.take((id, &name), &contents, textures);
                    self.note_undecoded(id, name, taken);
                } else {
                    self.textures.leave(id, &contents);
                }
            }
            Made::Model { id, file, copies } => {
                self.copies.models.remove(&id);
                let old = self.copies.old_models.remove(&id);
                if !old && stores.is_loaded(Named::Model(id)) {
                    self.models.insert(id, Model::new(id, file, copies));
                }
            }
        }
        self.copies.waits.copy_arrived();
        // Uploads wait in memory until something is submitted.
        self.context.queue.submit([]);
    }
}
