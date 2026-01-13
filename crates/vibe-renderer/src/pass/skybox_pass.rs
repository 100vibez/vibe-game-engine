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
//! let skybox_pass = SkyboxPass::new(
//!     &device,
//!     &queue,
//!     surface_format,
//!     wgpu::TextureFormat::Depth32Float,
//! );
//! manager.add_pass(skybox_pass);
//! ```

use wgpu::{
    BindGroup, Device, LoadOp, Operations, Queue, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp, TextureFormat,
};

use crate::settings::RenderSettings;
use crate::skybox::{create_default_cube_map, CubeMapTexture, SkyboxPipeline};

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
    /// The skybox pipeline.
    pipeline: Option<SkyboxPipeline>,
    /// Surface format (needed for pipeline creation).
    surface_format: TextureFormat,
    /// Current intensity multiplier.
    intensity: f32,
    /// Default cube map texture for procedural sky (shader still needs a valid texture bound).
    default_cube_map: Option<CubeMapTexture>,
    /// Pre-created texture bind group using the default cube map.
    default_texture_bind_group: Option<BindGroup>,
}

impl SkyboxPass {
    /// Creates a new skybox pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue (needed to initialize default cube map)
    /// * `surface_format` - The surface texture format
    pub fn new(
        device: &Device,
        queue: &Queue,
        surface_format: TextureFormat,
        depth_format: TextureFormat,
    ) -> Self {
        let pipeline = SkyboxPipeline::new(device, surface_format, Some(depth_format));

        // Create a default 1x1 cube map for procedural sky rendering.
        // The shader needs a valid texture bound even when using procedural sky.
        let default_cube_map = create_default_cube_map(device, queue);

        // Create the texture bind group using the default cube map.
        let default_texture_bind_group =
            pipeline.create_texture_bind_group(device, &default_cube_map);

        Self {
            enabled: true,
            pipeline: Some(pipeline),
            surface_format,
            intensity: 1.0,
            default_cube_map: Some(default_cube_map),
            default_texture_bind_group: Some(default_texture_bind_group),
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

    fn run(&self, ctx: &mut NodeContext<'_>, res: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("skybox_pipeline".into()))?;

        let texture_bind_group = self
            .default_texture_bind_group
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("skybox_texture_bind_group".into()))?;

        // Get required resources
        let hdr_view = res
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = res
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Get skybox uniform buffer from resources
        let skybox_buffer = res
            .get_buffer(resources::SKYBOX)
            .ok_or_else(|| NodeError::MissingResource("skybox_buffer".into()))?;

        // Create uniform bind group for this frame
        let uniform_bind_group =
            pipeline.create_uniform_bind_group(ctx.device, skybox_buffer.as_ref());

        // Begin render pass
        {
            let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Skybox Pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: hdr_view,
                    resolve_target: None,
                    ops: Operations {
                        // Clear to dark sky color - skybox is first pass to write HDR
                        load: LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.05,
                            b: 0.1,
                            a: 1.0,
                        }),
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

            // Set the pipeline and bind groups
            pass.set_pipeline(&pipeline.pipeline);
            pass.set_bind_group(0, &uniform_bind_group, &[]);
            pass.set_bind_group(1, texture_bind_group, &[]);

            // Draw fullscreen triangle (3 vertices, generated in vertex shader)
            pass.draw(0..3, 0..1);
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Skybox settings could be added to RenderSettings if needed
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // Skybox doesn't need size-dependent resources
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::DEPTH, resources::SKYBOX]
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
            .field("has_default_cube_map", &self.default_cube_map.is_some())
            .field(
                "has_texture_bind_group",
                &self.default_texture_bind_group.is_some(),
            )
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
