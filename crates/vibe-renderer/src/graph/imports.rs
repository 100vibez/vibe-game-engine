//! Resources and submission acknowledgement for a graph recording.
use super::{BufferHandle, TextureHandle};
use std::sync::atomic::{AtomicU8, Ordering};
use std::{collections::HashMap, sync::Arc};
use wgpu::{Buffer, CommandEncoder, Queue, TextureView};

/// Outcome of submitting one recording. Each recording gets a fresh token.
#[derive(Debug, Default)]
pub struct GraphSubmission(AtomicU8);

impl GraphSubmission {
    pub(crate) fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) == 0
    }
    pub(crate) fn accepted(&self) -> bool {
        self.0.load(Ordering::Acquire) == 1
    }
    pub(crate) fn finish(&self, accepted: bool) {
        self.0
            .store(if accepted { 1 } else { 2 }, Ordering::Release);
    }
}

/// Imported resources supplied at execution time.
#[derive(Debug)]
pub struct GraphImports<'a> {
    /// Optional acknowledgement for resources retained from this exact recording.
    pub submitted: Option<&'a GraphSubmission>,
    /// Texture views supplied by the caller.
    pub textures: &'a HashMap<TextureHandle, Arc<TextureView>>,
    /// Buffers supplied by the caller.
    pub buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
}

impl<'a> GraphImports<'a> {
    #[must_use]
    pub fn new(
        textures: &'a HashMap<TextureHandle, Arc<TextureView>>,
        buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
    ) -> Self {
        Self {
            textures,
            buffers,
            submitted: None,
        }
    }
}

impl GraphImports<'_> {
    pub(super) fn submit(&self, queue: &Queue, encoder: CommandEncoder) {
        let accepted = queue.submit([encoder.finish()]).is_some();
        if let Some(flag) = self.submitted {
            flag.finish(accepted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn req_rnd_092_destroyed_device_does_not_confirm_a_recording() {
        let Some(context) = crate::pass::test_context() else {
            return;
        };
        let (device, queue) = (context.device, context.queue);
        let token = GraphSubmission::default();
        let textures = HashMap::new();
        let buffers = HashMap::new();
        let mut imports = GraphImports::new(&textures, &buffers);
        imports.submitted = Some(&token);
        let encoder = device.create_command_encoder(&Default::default());
        device.destroy();
        imports.submit(&queue, encoder);
        assert!(!token.pending());
        assert!(!token.accepted());
    }
}
