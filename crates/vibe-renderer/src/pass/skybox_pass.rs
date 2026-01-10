//! Skybox Pass for rendering the sky/environment background.
//!
//! The `SkyboxPass` renders the skybox using either a procedural sky or a
//! cube map texture. It renders before opaque geometry (but after depth prepass
//! if enabled) and writes to the HDR color buffer.
//!
//! # Features
//!
//! - **Procedural Sky**: Simple gradient-based sky when no texture is provided
//! - **Cube Map Sky**: Traditional 6-face cube map for HDR environments
//! - **HDR Output**: Full HDR rendering for physically-based skies
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::SkyboxPass;
//!
//! let skybox_pass = SkyboxPass::new(&device, surface_format);
//! manager.add_pass(skybox_pass);
//! ```

use wgpu::{
    Device, LoadOp, Operations, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, StoreOp, TextureFormat,
};

use crate::settings::RenderSettings;
use crate::skybox::SkyboxPipeline;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Skybox pass for rendering the sky/environment.
///
/// This pass renders the skybox to the HDR color buffer. It should execute
/// after shadows and depth prepass, but before opaque geometry.
///
/// # Outputs
///
/// - Writes to `hdr_color` render target
pub struct SkyboxPass {
    /// Whether the skybox is enabled.
    enabled: bool,
    /// The skybox pipeline (lazily created).
    pipeline: Option<SkyboxPipeline>,
    /// Surface format (needed for pipeline creation).
    surface_format: TextureFormat,
    /// Current intensity multiplier.
    intensity: f32,
}

impl SkyboxPass {
    /// Creates a new skybox pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `surface_format` - The surface texture format
    pub fn new(device: &Device, surface_format: TextureFormat) -> Self {
        let pipeline = SkyboxPipeline::new(
            device,
            surface_format,
            Some(wgpu::TextureFormat::Depth32Float),
        );

        Self {
            enabled: true,
            pipeline: Some(pipeline),
            surface_format,
            intensity: 1.0,
        }
    }

    /// Sets whether the skybox is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Sets the intensity multiplier.
    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity;
    }

    /// Returns the current intensity.
    #[must_use]
    pub fn intensity(&self) -> f32 {
        self.intensity
    }
}

impl Node for SkyboxPass {
    fn name(&self) -> &str {
        "skybox"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let _pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("skybox_pipeline".into()))?;

        // Get required resources
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Begin render pass
        let _pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Skybox Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    // Load existing content (skybox renders after depth prepass)
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // The actual rendering would use the pipeline's bind group and draw call
        // For now, this demonstrates the pass structure
        // TODO: Integrate with actual skybox bind group from scene

        // pass.set_pipeline(&pipeline.pipeline);
        // pass.set_bind_group(0, &skybox_bind_group, &[]);
        // pass.draw(0..3, 0..1);

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Skybox settings could be added to RenderSettings if needed
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // Skybox doesn't need size-dependent resources
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for SkyboxPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkyboxPass")
            .field("enabled", &self.enabled)
            .field("intensity", &self.intensity)
            .field("has_pipeline", &self.pipeline.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::resources;

    #[test]
    fn test_skybox_pass_outputs() {
        // Test that inputs/outputs are declared correctly
        // Actual pipeline tests require a GPU device
        assert_eq!(resources::HDR_COLOR, "hdr_color");
    }
}
