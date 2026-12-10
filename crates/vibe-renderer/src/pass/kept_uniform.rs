//! A uniform buffer that a pass makes once and writes when its contents change.

use std::sync::Arc;

use wgpu::{Buffer, BufferUsages, Device, Queue};

use crate::work::{CountedDevice, CountedQueue};

/// A uniform buffer of a fixed size, kept from frame to frame.
///
/// A write that is the same as the last one is not sent. A frame writes each buffer at most
/// once: the GPU sees only the last write of a submission, so draws that need other contents
/// in the same frame need buffers of their own.
pub(crate) struct KeptUniform {
    buffer: Arc<Buffer>,
    /// What was written last. Empty before the first write.
    written: Vec<u8>,
}

impl KeptUniform {
    /// Creates the buffer for contents of `size` bytes.
    pub(crate) fn new(device: &Device, label: &str, size: usize) -> Self {
        let buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer: Arc::new(buffer),
            written: Vec::new(),
        }
    }

    /// Sends `data` to the buffer, unless the buffer holds it already.
    pub(crate) fn write(&mut self, queue: &Queue, data: &[u8]) {
        debug_assert_eq!(
            data.len() as u64,
            self.buffer.size(),
            "size of the contents"
        );
        if self.written != data {
            queue.upload_buffer(&self.buffer, 0, data);
            self.written.clear();
            self.written.extend_from_slice(data);
        }
    }

    /// The buffer, for bind groups and for the passes after this one.
    pub(crate) fn buffer(&self) -> &Arc<Buffer> {
        &self.buffer
    }
}
