//! The entities that the table of objects has no place for (REQ-RND-037).

use vibe_core::ecs::Entity;
use vibe_renderer::ModelUniformPbr;

use super::super::RenderState;
use crate::render::extraction::RenderableEntity;

impl RenderState {
    /// The entities that are not drawn, because the table has no room for them or the GPU no
    /// memory for their model.
    pub(in crate::render) fn left_out(&self) -> &[Entity] {
        &self.known.left_out
    }

    /// Lets the table have at most this number of rows, one for each material of each entity.
    /// `None` leaves it to the GPU.
    pub(in crate::render) fn set_room(&mut self, room: Option<usize>) {
        if self.known.room != room {
            self.known.room = room;
            // Nothing is known, so the table is made again.
            self.known.entities.clear();
        }
    }

    /// The most rows that the table can have: all of them are bound as one buffer.
    pub(super) fn room(&self) -> usize {
        let limits = self.context.device.limits();
        let bytes = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        let rows = bytes / std::mem::size_of::<ModelUniformPbr>() as u64;
        let of_gpu = usize::try_from(rows).unwrap_or(usize::MAX);
        self.known.room.map_or(of_gpu, |room| room.min(of_gpu))
    }

    /// Whether an entity shows a model that is loaded, but of which no mesh could be made.
    pub(super) fn has_broken_model(&self, entity: &RenderableEntity) -> bool {
        let model = entity.model.and_then(|id| self.models.get(&id));
        model.is_some_and(super::Model::is_broken)
    }

    /// Keeps the entities that are left out, and writes a line to the log when their number
    /// is another one.
    pub(super) fn note_left_out(&mut self, left_out: Vec<Entity>) {
        if !left_out.is_empty() && left_out.len() != self.known.left_out.len() {
            log::warn!(
                "{} entities are not drawn: there is no room for them on the GPU",
                left_out.len()
            );
        }
        self.known.left_out = left_out;
    }
}
