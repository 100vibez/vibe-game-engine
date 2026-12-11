//! The vertex and index buffers that hold the meshes of one frame.
//!
//! Adapted from `SlicedBuffer` and `Renderer::update_buffers` of egui-wgpu 0.38.0
//! (<https://github.com/emilk/egui>), Copyright (c) 2018-2021 Emil Ernerfeldt
//! <emil.ernerfeldt@gmail.com>, used under the MIT licence; its text is in `mod.rs`.

use std::ops::Range;

/// Room for this many vertices or indices when the painter is created.
const START_ITEMS: u64 = 1024 * 3;

/// One GPU buffer and the byte range of each mesh in it, in the order of the meshes.
pub(super) struct SlicedBuffer {
    buffer: wgpu::Buffer,
    slices: Vec<Range<u64>>,
    label: &'static str,
    usage: wgpu::BufferUsages,
}

impl SlicedBuffer {
    /// An empty buffer for vertices.
    pub fn vertices(device: &wgpu::Device) -> Self {
        let size = START_ITEMS * size_of::<egui::epaint::Vertex>() as u64;
        Self::new(device, "egui vertices", wgpu::BufferUsages::VERTEX, size)
    }

    /// An empty buffer for 32-bit indices.
    pub fn indices(device: &wgpu::Device) -> Self {
        let size = START_ITEMS * size_of::<u32>() as u64;
        Self::new(device, "egui indices", wgpu::BufferUsages::INDEX, size)
    }

    fn new(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        size: u64,
    ) -> Self {
        Self {
            buffer: create(device, label, usage, size),
            slices: Vec::new(),
            label,
            usage,
        }
    }

    /// Replaces the content with `parts`, one part for each mesh, and records where each
    /// part is. The buffer grows when the parts do not fit.
    pub fn write<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        parts: impl Iterator<Item = &'a [u8]>,
    ) {
        self.slices.clear();
        let mut bytes = Vec::new();
        for part in parts {
            let start = bytes.len() as u64;
            bytes.extend_from_slice(part);
            self.slices.push(start..bytes.len() as u64);
        }
        if bytes.is_empty() {
            return;
        }
        let required = bytes.len() as u64;
        if required > self.buffer.size() {
            let size = grown_capacity(self.buffer.size(), required);
            self.buffer = create(device, self.label, self.usage, size);
        }
        queue.write_buffer(&self.buffer, 0, &bytes);
    }

    /// The part of the buffer that holds the mesh with the byte range `range`.
    pub fn slice(&self, range: &Range<u64>) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(range.clone())
    }

    /// The byte range of each mesh, in the order in which they were written.
    pub fn slices(&self) -> &[Range<u64>] {
        &self.slices
    }
}

/// The size of a buffer that has `capacity` bytes and needs `required`: twice as large, or
/// more if that is not enough.
pub(super) fn grown_capacity(capacity: u64, required: u64) -> u64 {
    if required <= capacity {
        capacity
    } else {
        (capacity * 2).max(required)
    }
}

fn create(
    device: &wgpu::Device,
    label: &'static str,
    usage: wgpu::BufferUsages,
    size: u64,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::grown_capacity;

    #[test]
    fn a_buffer_that_is_large_enough_keeps_its_size() {
        assert_eq!(grown_capacity(4096, 4096), 4096);
        assert_eq!(grown_capacity(4096, 10), 4096);
    }

    #[test]
    fn a_buffer_that_is_too_small_doubles() {
        assert_eq!(grown_capacity(4096, 5000), 8192);
    }

    #[test]
    fn a_buffer_grows_to_what_is_needed_when_doubling_is_not_enough() {
        assert_eq!(grown_capacity(4096, 20_000), 20_000);
    }
}
