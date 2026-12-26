//! Resources and submission acknowledgement for a graph recording.
use super::{BufferHandle, GraphExecuteError, TextureHandle};
use std::sync::atomic::{AtomicU8, Ordering};
use std::{collections::HashMap, sync::Arc};
use wgpu::{Buffer, CommandEncoder, Queue, TextureView};

/// Outcome of submitting one recording. Each recording gets a fresh token.
///
/// The graph settles the token when it has given the recording to the queue. A pass that
/// gives a part of the recording to the queue before that does it with
/// [`GraphSubmission::hand_over`], so that a refused part makes the whole recording refused
/// (REQ-RND-107).
#[derive(Debug, Default)]
pub struct GraphSubmission(AtomicU8);

const PENDING: u8 = 0;
const TAKEN: u8 = 1;
const NOT_KNOWN: u8 = 2;
const REFUSED: u8 = 3;

impl GraphSubmission {
    /// Whether the graph has not settled the recording yet: it is being recorded, or it was
    /// never given to the queue.
    #[must_use]
    pub fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) == PENDING
    }

    /// Whether the queue took the whole recording. Only then can a later frame rely on what
    /// the recording did on the GPU.
    #[must_use]
    pub fn accepted(&self) -> bool {
        self.0.load(Ordering::Acquire) == TAKEN
    }

    /// Whether the queue refused the recording, or a part of it that a pass handed over.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.0.load(Ordering::Acquire) == REFUSED
    }

    /// Settles the recording with what the queue answered for its last part: `None` where
    /// that cannot be known. A recording is settled once, and a part that was refused
    /// before keeps it refused.
    pub(crate) fn finish(&self, taken: Option<bool>) {
        let end = match taken {
            Some(true) => TAKEN,
            Some(false) => REFUSED,
            None => NOT_KNOWN,
        };
        // An error here means that the recording has its answer, and that stays.
        let _ = self
            .0
            .compare_exchange(PENDING, end, Ordering::AcqRel, Ordering::Acquire);
    }

    /// Gives the queue what `encoder` recorded so far, and puts a new encoder in its place
    /// for the rest of the recording. If the queue refuses the part, the recording is
    /// refused from now on, whatever the queue answers for the parts after it.
    pub fn hand_over(
        &self,
        device: &wgpu::Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        label: &str,
    ) {
        let label = Some(label);
        let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
        let recorded = std::mem::replace(encoder, next);
        if taken(queue.submit([recorded.finish()])) == Some(false) {
            self.0.store(REFUSED, Ordering::Release);
        }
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
    /// Submits a recording, and settles it.
    pub(super) fn submit(
        &self,
        queue: &Queue,
        encoder: CommandEncoder,
    ) -> Result<(), GraphExecuteError> {
        self.settle(taken(queue.submit([encoder.finish()])))
    }

    /// Notes on the token of the recording whether the queue took it, and makes a refusal
    /// the error of the graph (REQ-RND-107). Where it cannot be known, the token is not
    /// confirmed and there is no error.
    pub(super) fn settle(&self, taken: Option<bool>) -> Result<(), GraphExecuteError> {
        // A pass may have handed over a part of the recording that the queue refused.
        let part_refused = self.submitted.is_some_and(|token| {
            token.finish(taken);
            token.refused()
        });
        if part_refused || taken == Some(false) {
            return Err(GraphExecuteError::SubmissionRefused);
        }
        Ok(())
    }
}

/// Whether the queue took commands, from what `Queue::submit` returned: `None` when that
/// cannot be known. The library gives an index only for commands that reached the GPU. In a
/// browser it gives none for any submission, and a refused one goes to the error scopes of
/// the device.
pub(crate) fn taken<T>(index: Option<T>) -> Option<bool> {
    match index {
        Some(_) => Some(true),
        None if cfg!(target_arch = "wasm32") => None,
        None => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-107, criterion 1
    #[test]
    fn req_rnd_107_a_refused_part_keeps_the_recording_refused() {
        let (textures, buffers) = (HashMap::new(), HashMap::new());
        for last in [Some(true), None, Some(false)] {
            let token = GraphSubmission::default();
            assert!(token.pending() && !token.accepted() && !token.refused());
            // What `hand_over` notes when the queue refuses a part.
            token.finish(Some(false));
            let mut imports = GraphImports::new(&textures, &buffers);
            imports.submitted = Some(&token);
            let answer = imports.settle(last);
            assert!(
                matches!(answer, Err(GraphExecuteError::SubmissionRefused)),
                "the last part answered {last:?}: {answer:?}"
            );
            assert!(token.refused() && !token.accepted() && !token.pending());
        }
    }

    // REQ-RND-107, criterion 1
    #[test]
    fn req_rnd_107_the_token_says_what_the_queue_answered() {
        let (textures, buffers) = (HashMap::new(), HashMap::new());
        let ends = [(Some(true), true, false), (None, false, false)];
        for (last, accepted, refused) in ends.into_iter().chain([(Some(false), false, true)]) {
            let token = GraphSubmission::default();
            let mut imports = GraphImports::new(&textures, &buffers);
            imports.submitted = Some(&token);
            assert_eq!(imports.settle(last).is_ok(), !refused, "{last:?}");
            assert_eq!((token.accepted(), token.refused()), (accepted, refused));
            assert!(!token.pending(), "{last:?}");
        }
    }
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
        let refused = imports.submit(&queue, encoder);
        assert!(matches!(refused, Err(GraphExecuteError::SubmissionRefused)));
        assert!(!token.pending());
        assert!(!token.accepted());
    }
}
