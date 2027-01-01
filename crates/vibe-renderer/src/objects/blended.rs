//! The order in which blended things are drawn (REQ-RND-040).

use std::cmp::Ordering;

use glam::{Mat4, Vec3};
use vibe_core::ecs::Entity;
use wgpu::Queue;

use super::{Batch, DrawList, DrawObject, ObjectTable, Viewer};

/// A part of a direction below this is rounding. A camera that is turned by 90° has such
/// parts where it should have 0, and things at the same depth would then differ a little.
const ROUNDING: f32 = 1e-6;

/// The order of blended things for one camera: those that are farther along the direction in
/// which it looks come first, whatever its projection.
#[derive(Clone, Copy, Debug)]
pub struct BlendOrder {
    /// The direction in which the camera looks.
    forward: Vec3,
}

impl BlendOrder {
    /// The order for a camera with this view matrix.
    #[must_use]
    pub fn of(view: &Mat4) -> Self {
        // A camera looks along -Z of its own space.
        let forward = -view.row(2).truncate();
        let exact = |part: f32| if part.abs() < ROUNDING { 0.0 } else { part };
        Self {
            forward: forward.map(exact),
        }
    }

    /// How far a place in the world is along the direction of the camera.
    ///
    /// It is measured from the origin of the world and not from the camera. The difference
    /// between two places is the same, and no rounding changes it while the camera moves.
    #[must_use]
    pub fn depth(&self, place: Vec3) -> f32 {
        // Adding 0 turns -0 into 0, which `total_cmp` would tell apart.
        self.forward.dot(place) + 0.0
    }

    /// Compares two things by their depth and their entity: the farther one is drawn first,
    /// and of two at the same depth the one whose entity is first in the order of [`Entity`].
    #[must_use]
    pub fn compare(a: (f32, Entity), b: (f32, Entity)) -> Ordering {
        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
    }
}

impl ObjectTable {
    /// Lists the transparent surfaces that a view sees, from far to near by the depth of
    /// their centres. Each is drawn on its own, because their order matters. Parts of one
    /// entity at the same depth keep the order that they have in the table.
    pub(crate) fn list_back_to_front(
        &self,
        queue: &Queue,
        order: BlendOrder,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let seen = self.walk(Viewer::Camera, &[]);
        let seen = seen.filter(|(_, object)| sees(object));
        let mut seen: Vec<(u32, (f32, Entity))> = seen
            .map(|(index, object)| {
                (
                    index as u32,
                    (order.depth(object.bounds.center), object.entity),
                )
            })
            .collect();
        // The sort is stable.
        seen.sort_by(|(_, a), (_, b)| BlendOrder::compare(*a, *b));
        let rows: Vec<u32> = seen
            .iter()
            .map(|(index, _)| self.objects[*index as usize].row)
            .collect();
        let first = self.write_visible(queue, &rows);
        let batches = (first..).zip(seen).map(|(place, (object, _))| Batch {
            object,
            instances: place..place + 1,
        });
        DrawList {
            batches: batches.collect(),
        }
    }
}

#[cfg(test)]
mod tests;
