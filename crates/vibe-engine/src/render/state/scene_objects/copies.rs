//! The frame takes the copies of assets that the threads have made (REQ-ASSET-009).

use std::time::{Duration, Instant};

use super::super::RenderState;
use crate::asset_loading::Stores;
use crate::render::copies::{Made, TakeCopies};
use crate::render::extraction::RenderableEntity;
use crate::render::model::Model;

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

    /// Takes finished copies, and brings the table of objects up to date with the entities
    /// and with the copies that are there.
    pub(in crate::render::state) fn bring_objects_up_to_date(
        &mut self,
        entities: &[RenderableEntity],
        stores: Stores<'_>,
    ) {
        match self.copies.take {
            TakeCopies::Within(budget) => {
                self.take_copies(Some(budget));
                self.update_objects(entities, stores);
            }
            TakeCopies::All => {
                self.update_objects(entities, stores);
                // A model asks for its textures when its meshes are there, so this can
                // take more than one turn.
                while self.copies.makers.pending() > 0 {
                    self.take_copies(None);
                    self.update_objects(entities, stores);
                }
            }
        }
    }

    /// Takes finished copies until `budget` is used, and at least one. Without a budget it
    /// waits for all that were asked for.
    fn take_copies(&mut self, budget: Option<Duration>) {
        let start = Instant::now();
        let with_textures = self.textures.is_making_any();
        let mut taken = false;
        while let Some(made) = self.copies.makers.take(budget.is_none()) {
            self.take_copy(made);
            taken = true;
            if budget.is_some_and(|budget| start.elapsed() >= budget) {
                break;
            }
        }
        if taken && with_textures {
            self.textures.add_time(start.elapsed());
        }
    }

    /// Sends a finished copy to the GPU, or keeps it.
    fn take_copy(&mut self, made: Made) {
        match made {
            Made::Textures {
                id,
                name,
                contents,
                textures,
            } => self.textures.take((id, &name), &contents, textures),
            Made::Model { id, file, copies } => {
                self.copies.models.remove(&id);
                self.models.insert(id, Model::new(id, file, copies));
            }
        }
        self.copies.waits.copy_arrived();
        // Uploads wait in memory until something is submitted.
        self.context.queue.submit([]);
    }
}
