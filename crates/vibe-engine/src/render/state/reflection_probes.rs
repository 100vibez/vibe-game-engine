//! The reflection probes, which a pass of the render graph draws (ADR-0095).

use std::sync::Arc;

use vibe_renderer::ProbeScene;

use super::super::extraction::ExtractedSceneData;
use super::RenderState;

impl RenderState {
    /// The probes of this frame. With the first one, the frame is put together again with the
    /// pass that draws them and the surface shader that reads them.
    pub(super) fn reflection_probes(&mut self, data: &ExtractedSceneData) -> ProbeScene {
        if !data.reflection_probes.is_empty() && self.features.draw_reflection_probes() {
            self.rebuild_pipeline();
        }
        ProbeScene {
            places: Arc::from(data.reflection_probes.as_slice()),
            exposure: data.exposure,
        }
    }
}
