//! The textures of the frame that the graph makes, as views for the pass that runs.

use std::sync::Arc;

use wgpu::TextureView;

/// The views of the textures of the frame that one pass sees.
///
/// The graph fills them before each pass from the handles of `FrameTargets`. A texture that the
/// frame does not have is `None`.
#[derive(Debug, Clone, Default)]
pub struct TargetViews {
    /// Where the pass draws its result: the display, or the picture of the size of the display
    /// for a pass that works at that size.
    pub surface: Option<Arc<TextureView>>,
    /// The light of the scene. At the size of the display for the passes after scaling.
    pub hdr: Option<Arc<TextureView>>,
    /// Depth of the solid surfaces.
    pub depth: Option<Arc<TextureView>>,
    /// The pyramid of depth.
    pub hiz_pyramid: Option<Arc<TextureView>>,
    /// How far each pixel moved since the frame before.
    pub motion_vectors: Option<Arc<TextureView>>,
    /// The tone mapped picture that FXAA reads.
    pub ldr_output: Option<Arc<TextureView>>,
    /// Normals in the space of the view.
    pub normals: Option<Arc<TextureView>>,
    /// Roughness of the material.
    pub roughness: Option<Arc<TextureView>>,
}
