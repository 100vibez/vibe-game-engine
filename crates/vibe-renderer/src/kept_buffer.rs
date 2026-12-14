//! A buffer whose contents change in length from frame to frame.

use crate::work::prelude::*;

/// The size of a new buffer in bytes, if its contents need no more: room for 256 glyphs, or
/// 240 sprites.
const SMALLEST_BUFFER: u64 = 16 * 1024;

/// A buffer of a feature. It is made with its first contents, made larger when they need it,
/// and written only when they change.
pub(crate) struct KeptBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    /// `None` before the first contents.
    pub(crate) buffer: Option<wgpu::Buffer>,
    written: Vec<u8>,
}

impl KeptBuffer {
    pub(crate) fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            buffer: None,
            written: Vec::new(),
        }
    }

    pub(crate) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) {
        if data.is_empty() || self.written == data {
            return;
        }
        let size = data.len() as u64;
        let buffer = match self.buffer.take() {
            Some(buffer) if buffer.size() >= size => buffer,
            _ => device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: size.next_power_of_two().max(SMALLEST_BUFFER),
                usage: self.usage,
                mapped_at_creation: false,
            }),
        };
        queue.upload_buffer(&buffer, 0, data);
        self.buffer = Some(buffer);
        self.written.clear();
        self.written.extend_from_slice(data);
    }
}
