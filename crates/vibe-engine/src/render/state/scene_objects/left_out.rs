//! The entities that the table of objects has no place for (REQ-RND-037).

use vibe_core::ecs::Entity;
use vibe_renderer::local_shadows::MAX_LOCAL_SHADOW_LAYERS;
use vibe_renderer::objects::listed_room;
use vibe_renderer::{ModelUniformPbr, GLOW_LISTS, MAX_CASCADES};

use super::super::RenderState;
use super::new_table::NewTable;
use crate::render::extraction::RenderableEntity;

/// The most lists that a frame makes of the table: those of the camera and of what moves, two
/// of the sun for each cascade, all local maps, one side of a probe, the surface of a water
/// and those of the glow.
pub(in crate::render::state) const MOST_LISTS: usize =
    3 + 2 * MAX_CASCADES + MAX_LOCAL_SHADOW_LAYERS + 1 + GLOW_LISTS;

/// What the table has room for.
pub(super) struct Room {
    /// Rows, one for each material of each entity and for each place: all of them are bound
    /// as one buffer.
    rows: usize,
    /// Rows that one view names. Each list of a frame may name them all, and the numbers of
    /// all lists are bound as one buffer.
    listed: u64,
}

impl Room {
    /// Whether a new table fits.
    pub(super) fn holds(&self, new: &NewTable) -> bool {
        new.rows.len() <= self.rows && new.listed() <= self.listed
    }
}

impl RenderState {
    /// Lets one view name at most this number of rows. `None` leaves it to the GPU.
    #[cfg(test)]
    pub(super) fn set_listed_room(&mut self, room: Option<u64>) {
        self.known.listed_room = room;
        self.known.entities.clear();
    }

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

    /// What the table can have at most.
    pub(super) fn room(&self) -> Room {
        let limits = self.context.device.limits();
        let bytes = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        let rows = bytes / std::mem::size_of::<ModelUniformPbr>() as u64;
        let of_gpu = usize::try_from(rows).unwrap_or(usize::MAX);
        let listed = listed_room(&self.context.device) / MOST_LISTS as u64;
        Room {
            rows: self.known.room.map_or(of_gpu, |room| room.min(of_gpu)),
            listed: self
                .known
                .listed_room
                .map_or(listed, |room| room.min(listed)),
        }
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
