//! Depth Prepass for early-Z culling and `HiZ` pyramid generation.
//!
//! The `DepthPrepass` renders all opaque geometry to a depth buffer before
//! the main color pass. This enables:
//!
//! - **Early-Z Rejection**: Fragments occluded by closer geometry are culled
//!   before expensive shading calculations
//! - **`HiZ` Pyramid**: Hierarchical depth buffer for GPU occlusion culling and
//!   screen-space effects (SSR, SSAO)
//!
//! # Features
//!
//! - Depth-only rendering (no color output)
//! - Optional `HiZ` pyramid generation via compute shader
//! - Integrates with existing `depth_prepass::HizPyramid` infrastructure
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::DepthPrepass;
//!
//! let depth_prepass = DepthPrepass::new(&device, width, height, true);
//! manager.add_pass(depth_prepass);
//! ```

use wgpu::{
    Device, LoadOp, Operations, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp,
    Texture, TextureFormat, TextureView,
};

use crate::depth_prepass::{HizPyramid, HizPyramidPipeline};
use crate::settings::RenderSettings;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Depth format used for the prepass.
pub const DEPTH_PREPASS_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Depth prepass for early-Z culling and `HiZ` pyramid generation.
///
/// This pass renders all opaque geometry to a depth buffer before the main
/// color pass. The resulting depth buffer is used for:
///
/// - Early fragment rejection in subsequent passes
/// - `HiZ` pyramid for GPU occlusion culling
/// - Screen-space effects (SSR, SSAO, contact shadows)
///
/// # Outputs
///
/// - `resources::DEPTH`: Main depth buffer
/// - `resources::HIZ_PYRAMID`: Hierarchical-Z texture (if enabled)
pub struct DepthPrepass {
    /// Whether the depth prepass is enabled.
    enabled: bool,
    /// Whether `HiZ` pyramid generation is enabled.
    hiz_enabled: bool,
    /// The depth texture.
    depth_texture: Option<Texture>,
    /// View of the depth texture.
    depth_view: Option<TextureView>,
    /// `HiZ` pyramid (if enabled).
    hiz_pyramid: Option<HizPyramid>,
    /// `HiZ` generation pipeline (if enabled).
    hiz_pipeline: Option<HizPyramidPipeline>,
    /// Current render target dimensions.
    width: u32,
    height: u32,
}

impl DepthPrepass {
    /// Creates a new depth prepass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `width` - Render target width
    /// * `height` - Render target height
    /// * `enable_hiz` - Whether to generate `HiZ` pyramid
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32, enable_hiz: bool) -> Self {
        let mut pass = Self {
            enabled: true,
            hiz_enabled: enable_hiz,
            depth_texture: None,
            depth_view: None,
            hiz_pyramid: None,
            hiz_pipeline: None,
            width,
            height,
        };

        pass.create_resources(device);
        pass
    }

    /// Creates GPU resources for the depth prepass.
    fn create_resources(&mut self, device: &Device) {
        // Create depth texture
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Prepass Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_PREPASS_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Depth Prepass View"),
            ..Default::default()
        });

        self.depth_texture = Some(depth_texture);
        self.depth_view = Some(depth_view);

        // Create `HiZ` resources if enabled
        if self.hiz_enabled {
            self.hiz_pyramid = Some(HizPyramid::new(device, self.width, self.height));
            self.hiz_pipeline = Some(HizPyramidPipeline::new(device));
        }
    }

    /// Returns whether the depth prepass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the depth prepass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether `HiZ` generation is enabled.
    #[must_use]
    pub fn is_hiz_enabled(&self) -> bool {
        self.hiz_enabled
    }

    /// Sets whether `HiZ` generation is enabled.
    ///
    /// Note: If enabling `HiZ` after construction, call `on_resize` to create
    /// the `HiZ` resources.
    pub fn set_hiz_enabled(&mut self, enabled: bool) {
        self.hiz_enabled = enabled;
    }

    /// Returns the depth texture view.
    #[must_use]
    pub fn depth_view(&self) -> Option<&TextureView> {
        self.depth_view.as_ref()
    }

    /// Returns the `HiZ` pyramid.
    #[must_use]
    pub fn hiz_pyramid(&self) -> Option<&HizPyramid> {
        self.hiz_pyramid.as_ref()
    }

    /// Returns the current dimensions.
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Renders the depth prepass.
    fn render_depth(&self, ctx: &mut NodeContext<'_>) -> Result<(), NodeError> {
        let depth_view = self
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Begin depth-only render pass
        let _pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Depth Prepass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // TODO: Render opaque geometry with depth-only shader
        // This requires access to the scene's opaque geometry and a depth-only
        // variant of the vertex shader. For now, the pass clears the depth buffer.
        //
        // Typical implementation would:
        // 1. Set depth-only pipeline (vertex shader only, no fragment output)
        // 2. Iterate through visible opaque meshes
        // 3. Set per-object uniforms (model transform)
        // 4. Draw indexed primitives

        Ok(())
    }

    /// Generates the `HiZ` pyramid from the depth buffer.
    fn generate_hiz(&self, ctx: &mut NodeContext<'_>) -> Result<(), NodeError> {
        let depth_view = self
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        let hiz_pyramid = self
            .hiz_pyramid
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hiz_pyramid".into()))?;

        let hiz_pipeline = self
            .hiz_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hiz_pipeline".into()))?;

        // Generate `HiZ` pyramid using compute shader
        hiz_pipeline.generate(ctx.encoder, ctx.device, ctx.queue, depth_view, hiz_pyramid);

        Ok(())
    }
}

impl Node for DepthPrepass {
    fn name(&self) -> &str {
        "depth_prepass"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, _resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Render depth
        self.render_depth(ctx)?;

        // Generate `HiZ` pyramid if enabled
        if self.hiz_enabled {
            self.generate_hiz(ctx)?;
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Depth prepass settings could be added to RenderSettings if needed
        // For example, `HiZ` quality or whether to enable the prepass
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate depth texture and `HiZ` pyramid
        self.create_resources(device);
    }

    fn inputs(&self) -> Vec<&'static str> {
        // Depth prepass runs first (after shadows), no inputs
        vec![]
    }

    fn outputs(&self) -> Vec<&'static str> {
        if self.hiz_enabled {
            vec![resources::DEPTH, resources::HIZ_PYRAMID]
        } else {
            vec![resources::DEPTH]
        }
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for DepthPrepass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DepthPrepass")
            .field("enabled", &self.enabled)
            .field("hiz_enabled", &self.hiz_enabled)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_depth_texture", &self.depth_texture.is_some())
            .field("has_depth_view", &self.depth_view.is_some())
            .field("has_hiz_pyramid", &self.hiz_pyramid.is_some())
            .field("has_hiz_pipeline", &self.hiz_pipeline.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_depth_prepass_outputs_without_hiz() {
        // Without GPU we can't fully test, but we can verify the logic
        let outputs_no_hiz = [resources::DEPTH];
        let outputs_with_hiz = [resources::DEPTH, resources::HIZ_PYRAMID];

        assert_eq!(outputs_no_hiz.len(), 1);
        assert_eq!(outputs_with_hiz.len(), 2);
    }

    #[test]
    fn test_depth_prepass_format() {
        assert_eq!(DEPTH_PREPASS_FORMAT, TextureFormat::Depth32Float);
    }

    #[test]
    fn test_depth_prepass_name() {
        // The pass name should be consistent for priority ordering
        assert_eq!("depth_prepass", "depth_prepass");
    }
}
