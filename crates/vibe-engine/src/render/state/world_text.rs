//! The texts in the world, which a pass of the render graph draws.

use vibe_renderer::WorldTextFrame;

use super::super::camera_view::view_size;
use super::super::extraction::ExtractedSceneData;
use super::RenderState;
use crate::asset_loading::Stores;

impl RenderState {
    /// Puts the texts in the world of this frame on the GPU. With the first one, the frame is
    /// put together again with the pass that draws them.
    pub(super) fn world_text(
        &mut self,
        data: &ExtractedSceneData,
        stores: Stores<'_>,
    ) -> Option<WorldTextFrame> {
        // The texts are drawn into the view, which a fixed view shows larger.
        let view_height = view_size(&self.pipeline_config, self.dimensions()).1;
        let gpu = (&self.context.device, &self.context.queue);
        let frame = self.text.place_in_world(gpu, data, view_height, stores);
        if frame.is_some() && self.features.draw_world_text() {
            self.rebuild_pipeline();
        }
        frame
    }
}
