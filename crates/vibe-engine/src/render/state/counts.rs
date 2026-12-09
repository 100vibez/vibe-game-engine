//! What the renderer did in the last frame.

use vibe_renderer::work::FrameCounts;

use super::RenderState;

impl RenderState {
    /// Returns how much work the last frame that was drawn gave the GPU.
    ///
    /// The counts include what changing the size or the configuration created before it.
    pub fn frame_counts(&self) -> FrameCounts {
        self.context.work.last_frame()
    }
}
