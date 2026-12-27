//! The scene of the rays on the GPU, and which of its objects throw no shadow of a lamp.

use std::collections::HashSet;
use std::sync::Arc;

use vibe_core::ecs::Entity;
use wgpu::util::BufferInitDescriptor;
use wgpu::{BindingResource, Buffer, BufferUsages, Device, Queue};

use crate::gi::{Bvh, GlowTree};
use crate::work::{CountedDevice, CountedQueue};

/// The buffers of a scene of the rays.
pub(super) struct TracedScene {
    boxes: Buffer,
    triangles: Buffer,
    skipped: Buffer,
    glows: Buffer,
    glow: GlowTree,
}

impl TracedScene {
    /// `None` for a scene without surfaces.
    pub fn new(device: &Device, bvh: &Bvh, glow: GlowTree) -> Option<Self> {
        if bvh.triangles.is_empty() {
            return None;
        }
        let create = |label, contents| create(device, label, contents);
        Some(Self {
            boxes: create("Trace Boxes", bytemuck::cast_slice(&bvh.nodes)),
            triangles: create("Trace Triangles", bytemuck::cast_slice(&bvh.triangles)),
            skipped: create("Trace Skipped", bytemuck::cast_slice(&skip_table(&[], &[]))),
            glows: create("Trace Glows", bytemuck::cast_slice(glow.rows())),
            glow,
        })
    }

    /// Replaces the table of [`skip_table`].
    pub fn set_skipped(&mut self, device: &Device, table: &[u32]) {
        self.skipped = create(device, "Trace Skipped", bytemuck::cast_slice(table));
    }

    /// Leaves out the glow of the objects for which `dark` says so. Returns whether others glow
    /// than before.
    pub fn leave_out_glow(&mut self, queue: &Queue, dark: impl Fn(u32) -> bool) -> bool {
        let changed = self.glow.leave_out(dark);
        if changed {
            queue.upload_buffer(&self.glows, 0, bytemuck::cast_slice(self.glow.rows()));
        }
        changed
    }

    #[allow(dead_code)]
    pub fn boxes(&self) -> BindingResource<'_> {
        self.boxes.as_entire_binding()
    }

    pub fn triangles(&self) -> BindingResource<'_> {
        self.triangles.as_entire_binding()
    }

    pub fn glows(&self) -> BindingResource<'_> {
        self.glows.as_entire_binding()
    }

    pub fn skipped(&self) -> BindingResource<'_> {
        self.skipped.as_entire_binding()
    }
}

fn create(device: &Device, label: &str, contents: &[u8]) -> Buffer {
    device.make_buffer_init(&BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
    })
}

/// Which objects of the scene of the rays a lamp shines through, one bit each: first the
/// number of words of a set, then the words of each set. `owners` are the entities of the
/// objects, in the order of their numbers in the triangles.
///
/// A set has as many bits as the scene has objects, so there is no limit to the number of
/// lamps with marks, or of objects.
pub(crate) fn skip_table(sets: &[Arc<HashSet<Entity>>], owners: &[Entity]) -> Vec<u32> {
    let words = owners.len().div_ceil(32);
    let mut table = vec![0; 1 + sets.len() * words];
    table[0] = words as u32;
    for (set, bits) in sets.iter().zip(table[1..].chunks_mut(words.max(1))) {
        for (index, owner) in owners.iter().enumerate() {
            if set.contains(owner) {
                bits[index / 32] |= 1 << (index % 32);
            }
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::ecs::World;

    #[test]
    fn a_table_has_one_bit_for_each_object_of_each_set() {
        let mut world = World::new();
        let owners: Vec<_> = (0..40).map(|_| world.spawn(())).collect();
        let sets = [[0, 31], [32, 39]].map(|marked| {
            let entities = marked.map(|index: usize| owners[index]);
            Arc::new(HashSet::from(entities))
        });
        let table = skip_table(&sets, &owners);
        assert_eq!(table, [2, 1 | 1 << 31, 0, 0, 1 | 1 << 7]);
    }

    #[test]
    fn an_empty_scene_and_a_scene_without_marks_have_no_sets() {
        assert_eq!(skip_table(&[], &[]), [0]);
        assert_eq!(skip_table(&[Arc::default()], &[]), [0]);
    }
}
