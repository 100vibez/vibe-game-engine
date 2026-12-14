//! What the passes of one frame are drawn with.

use crate::csm::CsmConfig;
use crate::pipeline_config::{AntiAliasingMode, RenderConfig};
use crate::slots::Surface;

/// What the passes of one frame are drawn with.
#[derive(Debug, Clone, Default)]
pub struct FrameSettings {
    /// The configuration of the renderer.
    pub config: RenderConfig,
    /// How edges are smoothed in this frame. A game can switch between the ways that the
    /// configuration has built.
    pub anti_aliasing: AntiAliasingMode,
    /// The shadow cascades of the sun in this frame: those of the configuration, no farther
    /// than the light asks for.
    pub cascades: CsmConfig,
}

impl FrameSettings {
    /// Whether solid objects are in the picture. Without a surface they are not, though the
    /// table of objects has them.
    pub(super) fn draws_solid(&self) -> bool {
        self.config.surface != Surface::None
    }
}
