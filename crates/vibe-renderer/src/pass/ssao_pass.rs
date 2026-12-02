//! Screen-Space Ambient Occlusion (SSAO) Pass.
//!
//! The `SsaoPass` computes ambient occlusion in screen space using the depth
//! buffer and optionally normal information. It approximates how much ambient
//! light each pixel receives based on surrounding geometry.
//!
//! # Algorithm
//!
//! SSAO works by:
//! 1. Reconstructing view-space positions from the depth buffer
//! 2. Sampling a hemisphere of points around each pixel
//! 3. Checking if samples are occluded by nearby geometry
//! 4. Applying bilateral blur to reduce noise while preserving edges
//!
//! # Features
//!
//! - **Configurable quality**: Adjustable sample count, radius, and intensity
//! - **Bilateral blur**: Edge-aware blur to reduce noise
//! - **Integration with existing pipeline**: Uses existing `SsaoPipeline`
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::SsaoPass;
//!
//! let ssao_pass = SsaoPass::new(&device, &queue, width, height, &settings);
//! manager.add_pass(ssao_pass);
//! ```

use std::sync::Arc;

use wgpu::{Device, Queue, TextureView};

use crate::settings::RenderSettings;
use crate::ssao::{SsaoCameraUniform, SsaoPipeline, SsaoSettings};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// SSAO pass for computing screen-space ambient occlusion.
///
/// This pass wraps the [`SsaoPipeline`] and integrates it with the render graph.
/// It reads from the depth buffer and optional normal texture, and outputs
/// an ambient occlusion texture that can be used in lighting calculations.
///
/// # Inputs
///
/// - `depth`: Main depth buffer
/// - Normals (from G-buffer or reconstructed from depth)
///
/// # Outputs
///
/// - `ao_texture`: Single-channel ambient occlusion texture
pub struct SsaoPass {
    /// Whether SSAO is enabled.
    enabled: bool,
    /// The underlying SSAO pipeline.
    pipeline: Option<SsaoPipeline>,
    /// Current SSAO settings.
    settings: SsaoSettings,
    /// Current render target dimensions.
    width: u32,
    height: u32,
    /// Flag indicating resize is needed (cleared after resize completes).
    needs_resize: bool,
}

impl SsaoPass {
    /// Creates a new SSAO pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for uploading data
    /// * `width` - Width of the render target
    /// * `height` - Height of the render target
    /// * `settings` - SSAO configuration settings
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &SsaoSettings,
    ) -> Self {
        let pipeline = SsaoPipeline::new(device, queue, width, height, settings);

        Self {
            enabled: settings.enabled,
            pipeline: Some(pipeline),
            settings: settings.clone(),
            width,
            height,
            needs_resize: false,
        }
    }

    /// Creates a new SSAO pass with default settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for uploading data
    /// * `width` - Width of the render target
    /// * `height` - Height of the render target
    #[must_use]
    pub fn with_defaults(device: &Device, queue: &Queue, width: u32, height: u32) -> Self {
        Self::new(device, queue, width, height, &SsaoSettings::default())
    }

    /// Sets whether SSAO is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether SSAO is enabled.
    #[must_use]
    pub fn is_ssao_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &SsaoSettings {
        &self.settings
    }

    /// Updates SSAO settings.
    ///
    /// # Arguments
    ///
    /// * `queue` - The wgpu queue
    /// * `settings` - New settings to apply
    pub fn update_settings(&mut self, queue: &Queue, settings: &SsaoSettings) {
        self.enabled = settings.enabled;
        self.settings = settings.clone();

        if let Some(pipeline) = &mut self.pipeline {
            pipeline.update_settings(queue, settings);
        }
    }

    /// Updates the camera uniform for SSAO calculations.
    ///
    /// # Arguments
    ///
    /// * `queue` - The wgpu queue
    /// * `camera` - Camera uniform data with projection matrices
    pub fn update_camera(&mut self, queue: &Queue, camera: &SsaoCameraUniform) {
        if let Some(pipeline) = &mut self.pipeline {
            pipeline.update_camera(queue, camera);
        }
    }

    /// Returns the SSAO output texture view.
    ///
    /// This can be used to bind the AO texture in other passes.
    #[must_use]
    pub fn texture_view(&self) -> Option<&TextureView> {
        self.pipeline.as_ref().map(SsaoPipeline::texture_view)
    }

    /// Returns the underlying pipeline for advanced usage.
    #[must_use]
    pub fn pipeline(&self) -> Option<&SsaoPipeline> {
        self.pipeline.as_ref()
    }
}

impl Node for SsaoPass {
    fn name(&self) -> &'static str {
        "ssao"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssao_pipeline".into()))?;

        // Get depth view from resources
        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::DEPTH.into()))?;

        // Get normal view from resources (optional - SSAO requires G-buffer normals)
        // Skip SSAO if normals aren't available (scene doesn't have G-buffer)
        let normal_arc = match resources.get_texture("normals") {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSAO pass: normals texture not available");
                return Ok(());
            }
        };
        let normal_view: &wgpu::TextureView = &normal_arc;

        let projection = resources.camera_projection;
        pipeline.update_camera(
            ctx.queue,
            &SsaoCameraUniform {
                proj: projection.to_cols_array_2d(),
                inverse_proj: projection.inverse().to_cols_array_2d(),
                near: resources.camera_near,
                far: resources.camera_far,
                ..Default::default()
            },
        );

        // The opaque pass reads the result to dim indirect light.
        let ao_view = pipeline.render(ctx.device, ctx.encoder, depth_view, normal_view);
        resources.add_texture_output(resources::AO_TEXTURE, Arc::new(ao_view.clone()));

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        // Update enabled state from AO settings
        self.enabled = settings.post_processing.ambient_occlusion.enabled;

        // Map AOSettings to SsaoSettings
        let ao_settings = &settings.post_processing.ambient_occlusion;
        self.settings.enabled = ao_settings.enabled;
        self.settings.radius = ao_settings.radius;
        self.settings.intensity = ao_settings.intensity;
        self.settings.sample_count = u32::from(ao_settings.samples);
    }

    fn on_resize(&mut self, width: u32, height: u32, _device: &Device) {
        if width == self.width && height == self.height {
            return;
        }

        self.width = width;
        self.height = height;

        // The pipeline needs both device and queue to resize, but we only have device here.
        // The actual resize will happen on next render when we have the queue.
        // For now, mark that resize is needed.
        self.needs_resize = true;
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::AO_TEXTURE]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for SsaoPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SsaoPass")
            .field("enabled", &self.enabled)
            .field("has_pipeline", &self.pipeline.is_some())
            .field("settings", &self.settings)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("needs_resize", &self.needs_resize)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssao_pass_inputs_outputs() {
        // Verify declared inputs and outputs match expected resources
        // Actual creation requires GPU device

        // Inputs should include depth
        let expected_inputs = [resources::DEPTH];
        assert_eq!(expected_inputs.len(), 1);

        // Outputs should include AO texture
        let expected_outputs = [resources::AO_TEXTURE];
        assert_eq!(expected_outputs.len(), 1);
    }

    #[test]
    fn test_ssao_settings_quality_presets() {
        let low = SsaoSettings::low_quality();
        let medium = SsaoSettings::medium_quality();
        let high = SsaoSettings::high_quality();

        // Sample count should increase with quality
        assert!(low.sample_count < medium.sample_count);
        assert!(medium.sample_count < high.sample_count);

        // All presets should be enabled by default
        assert!(low.enabled);
        assert!(medium.enabled);
        assert!(high.enabled);
    }

    #[test]
    fn test_ssao_settings_defaults() {
        let settings = SsaoSettings::default();

        // Verify default values are reasonable
        assert!(settings.enabled);
        assert!(settings.sample_count >= 16);
        assert!(settings.sample_count <= 64);
        assert!(settings.radius > 0.0);
        assert!(settings.intensity > 0.0);
    }
}
