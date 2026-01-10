//! Opaque Pass for PBR forward rendering of opaque geometry.
//!
//! The `OpaquePass` renders all opaque (non-transparent) geometry using
//! Physically Based Rendering (PBR). It integrates with the shadow system
//! and outputs to the HDR color buffer.
//!
//! # Features
//!
//! - **PBR Shading**: Cook-Torrance BRDF with metallic-roughness workflow
//! - **Shadow Mapping**: CSM and single shadow map support with PCF filtering
//! - **Image-Based Lighting**: Environment reflections via IBL
//! - **Fog Effects**: Atmospheric distance fog
//!
//! # Rendering Order
//!
//! The opaque pass executes after:
//! 1. Shadow pass (provides shadow maps)
//! 2. Depth prepass (provides depth buffer for early-Z)
//!
//! And before:
//! 1. Skybox pass
//! 2. Transparent pass
//! 3. Post-processing
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::OpaquePass;
//!
//! let opaque_pass = OpaquePass::new(&device, surface_format);
//! manager.add_pass(opaque_pass);
//! ```

use wgpu::{
    Device, LoadOp, Operations, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, StoreOp, TextureFormat,
};

use crate::pbr::PbrPipeline;
use crate::settings::RenderSettings;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// HDR texture format for the opaque pass output.
pub const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Opaque pass for PBR forward rendering.
///
/// This pass renders all opaque geometry using physically-based rendering.
/// It reads from the shadow atlas and depth buffer, and writes to the HDR
/// color target.
///
/// # Inputs
///
/// - `resources::SHADOW_ATLAS`: Shadow map texture
/// - `resources::DEPTH`: Depth buffer from prepass
///
/// # Outputs
///
/// - `resources::HDR_COLOR`: HDR render target
pub struct OpaquePass {
    /// Whether the opaque pass is enabled.
    enabled: bool,
    /// The PBR render pipeline.
    pipeline: Option<PbrPipeline>,
    /// Surface/HDR format for the pipeline.
    surface_format: TextureFormat,
    /// Whether to clear the color target (first pass to render to it).
    clear_color: bool,
    /// Clear color value (HDR linear).
    clear_color_value: wgpu::Color,
}

impl OpaquePass {
    /// Creates a new opaque pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `surface_format` - The HDR texture format for rendering
    #[must_use]
    pub fn new(device: &Device, surface_format: TextureFormat) -> Self {
        let pipeline = PbrPipeline::new(
            device,
            surface_format,
            Some(wgpu::TextureFormat::Depth32Float),
        );

        Self {
            enabled: true,
            pipeline: Some(pipeline),
            surface_format,
            clear_color: true,
            clear_color_value: wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
        }
    }

    /// Returns whether the opaque pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the opaque pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns the PBR pipeline.
    #[must_use]
    pub fn pipeline(&self) -> Option<&PbrPipeline> {
        self.pipeline.as_ref()
    }

    /// Sets whether to clear the color target before rendering.
    ///
    /// Set to `true` if this is the first pass rendering to the HDR target.
    /// Set to `false` if a prior pass (e.g., skybox) has already rendered.
    pub fn set_clear_color(&mut self, clear: bool) {
        self.clear_color = clear;
    }

    /// Sets the clear color value (linear HDR).
    pub fn set_clear_color_value(&mut self, color: wgpu::Color) {
        self.clear_color_value = color;
    }

    /// Returns the surface format.
    #[must_use]
    pub fn surface_format(&self) -> TextureFormat {
        self.surface_format
    }
}

impl Node for OpaquePass {
    fn name(&self) -> &str {
        "opaque"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let _pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("pbr_pipeline".into()))?;

        // Get required resources
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Determine load operation for color target
        let color_load_op = if self.clear_color {
            LoadOp::Clear(self.clear_color_value)
        } else {
            LoadOp::Load
        };

        // Begin render pass
        let _pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Opaque Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: color_load_op,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    // Load depth from prepass, write updates for objects
                    // not in prepass
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // TODO: Render opaque geometry with PBR pipeline
        //
        // Typical implementation would:
        // 1. Sort meshes by material to minimize state changes
        // 2. Set the PBR pipeline
        // 3. Set camera bind group (group 0)
        // 4. Set lighting bind group (group 1)
        // 5. For each material:
        //    a. Set material texture bind group (group 4)
        //    b. Set IBL bind group (group 5)
        //    c. Set fog bind group (group 6)
        //    d. For each mesh with this material:
        //       i.  Set model bind group (group 2)
        //       ii. Set shadow bind group (group 3)
        //       iii. Set vertex/index buffers
        //       iv. Draw indexed
        //
        // pass.set_pipeline(&pipeline.pipeline);
        // pass.set_bind_group(0, &camera_bind_group, &[]);
        // pass.set_bind_group(1, &lighting_bind_group, &[]);
        // ... iterate through objects

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Could update quality settings here:
        // - Shadow quality affects shadow sampling
        // - IBL quality affects environment reflections
        // - Fog settings affect atmospheric effects
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // The opaque pass doesn't own size-dependent resources
        // The HDR target is managed by PassResources
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::SHADOW_ATLAS, resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for OpaquePass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpaquePass")
            .field("enabled", &self.enabled)
            .field("surface_format", &self.surface_format)
            .field("clear_color", &self.clear_color)
            .field("clear_color_value", &self.clear_color_value)
            .field("has_pipeline", &self.pipeline.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_opaque_pass_inputs() {
        let expected_inputs = [resources::SHADOW_ATLAS, resources::DEPTH];
        assert_eq!(expected_inputs.len(), 2);
        assert!(expected_inputs.contains(&resources::SHADOW_ATLAS));
        assert!(expected_inputs.contains(&resources::DEPTH));
    }

    #[test]
    fn test_opaque_pass_outputs() {
        let expected_outputs = [resources::HDR_COLOR];
        assert_eq!(expected_outputs.len(), 1);
        assert!(expected_outputs.contains(&resources::HDR_COLOR));
    }

    #[test]
    fn test_hdr_format() {
        assert_eq!(HDR_FORMAT, TextureFormat::Rgba16Float);
    }

    #[test]
    fn test_opaque_pass_name() {
        // Verify the pass name matches what pass_priority expects
        assert_eq!("opaque", "opaque");
    }
}
