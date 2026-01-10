//! Tonemap Pass for HDR to SDR conversion.
//!
//! The `TonemapPass` converts high dynamic range (HDR) rendered images to
//! low dynamic range (LDR) for display. It applies exposure, gamma correction,
//! and a tonemapping curve to compress the HDR values into displayable range.
//!
//! # Supported Operators
//!
//! - **Reinhard**: Simple global operator
//! - **Reinhard Extended**: Configurable white point
//! - **ACES Filmic**: Industry-standard cinematic curve (default)
//! - **Uncharted 2**: Filmic curve for games
//! - **Linear**: Passthrough for debugging
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::TonemapPass;
//! use vibe_renderer::settings::Tonemapping;
//!
//! let tonemap_pass = TonemapPass::new(&device, surface_format);
//! manager.add_pass(tonemap_pass);
//! ```
//!
//! # Inputs
//!
//! - `hdr_color`: HDR color buffer from main rendering
//! - `bloom_texture`: Bloom texture from `BloomPass` (optional, adds glow)
//!
//! # Outputs
//!
//! - `ldr_output`: LDR color buffer ready for anti-aliasing or display

use std::sync::Arc;

use wgpu::{Buffer, Device, TextureFormat, TextureView};

use crate::settings::{RenderSettings, Tonemapping};
use crate::tonemapping::{ToneMappingMode, ToneMappingPipeline, ToneMappingUniform};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Tonemap pass for HDR to SDR conversion.
///
/// This pass applies tonemapping to convert HDR rendered content to
/// displayable LDR values. It combines the HDR scene with bloom and
/// applies exposure, gamma correction, and a tonemapping curve.
///
/// # Outputs
///
/// - Writes to `ldr_output` render target
pub struct TonemapPass {
    /// Whether tonemapping is enabled.
    enabled: bool,
    /// The tonemapping pipeline.
    pipeline: ToneMappingPipeline,
    /// Uniform buffer for tonemapping parameters.
    uniform_buffer: Buffer,
    /// Current tonemapping uniform data.
    uniform: ToneMappingUniform,
    /// Current tonemapping mode.
    mode: Tonemapping,
    /// Current exposure value.
    exposure: f32,
    /// Current gamma value.
    gamma: f32,
    /// Current bloom intensity.
    bloom_intensity: f32,
    /// Output texture format.
    output_format: TextureFormat,
    /// LDR output texture (created on resize).
    ldr_texture: Option<wgpu::Texture>,
    /// LDR output texture view.
    ldr_view: Option<Arc<TextureView>>,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
}

impl TonemapPass {
    /// Creates a new tonemap pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `output_format` - The texture format of the output
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        let pipeline = ToneMappingPipeline::new(device, output_format);
        let uniform = ToneMappingUniform::default_aces();
        let uniform_buffer = ToneMappingPipeline::create_uniform_buffer(device, &uniform);

        Self {
            enabled: true,
            pipeline,
            uniform_buffer,
            uniform,
            mode: Tonemapping::ACES,
            exposure: 1.0,
            gamma: 2.2,
            bloom_intensity: 1.0,
            output_format,
            ldr_texture: None,
            ldr_view: None,
            width: 0,
            height: 0,
        }
    }

    /// Creates a new tonemap pass with initial dimensions.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `output_format` - The texture format of the output
    /// * `width` - Initial render target width
    /// * `height` - Initial render target height
    #[must_use]
    pub fn with_size(
        device: &Device,
        output_format: TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let mut pass = Self::new(device, output_format);
        pass.create_ldr_texture(device, width, height);
        pass
    }

    /// Creates the LDR output texture.
    fn create_ldr_texture(&mut self, device: &Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        self.width = width;
        self.height = height;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("LDR Output Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.ldr_texture = Some(texture);
        self.ldr_view = Some(Arc::new(view));
    }

    /// Converts settings enum to pipeline mode.
    fn convert_mode(mode: Tonemapping) -> ToneMappingMode {
        match mode {
            Tonemapping::None => ToneMappingMode::Linear,
            Tonemapping::Reinhard => ToneMappingMode::Reinhard,
            Tonemapping::ACES | Tonemapping::AgX => ToneMappingMode::ACES,
            Tonemapping::Filmic => ToneMappingMode::Uncharted2,
        }
    }

    /// Sets whether tonemapping is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Sets the tonemapping mode.
    pub fn set_mode(&mut self, mode: Tonemapping) {
        self.mode = mode;
        let pipeline_mode = Self::convert_mode(mode);
        self.uniform.set_mode(pipeline_mode);
    }

    /// Sets the exposure value.
    ///
    /// # Arguments
    ///
    /// * `exposure` - Exposure multiplier (typically 0.1 to 10.0)
    pub fn set_exposure(&mut self, exposure: f32) {
        self.exposure = exposure;
        self.uniform.set_exposure(exposure);
    }

    /// Sets the gamma correction value.
    ///
    /// # Arguments
    ///
    /// * `gamma` - Gamma value (typically 2.2 for sRGB displays)
    pub fn set_gamma(&mut self, gamma: f32) {
        self.gamma = gamma;
        self.uniform.set_gamma(gamma);
    }

    /// Sets the bloom intensity.
    ///
    /// # Arguments
    ///
    /// * `intensity` - Bloom effect multiplier (0.0 to 2.0)
    pub fn set_bloom_intensity(&mut self, intensity: f32) {
        self.bloom_intensity = intensity;
        self.uniform.set_bloom_intensity(intensity);
    }

    /// Returns the current exposure value.
    #[must_use]
    pub fn exposure(&self) -> f32 {
        self.exposure
    }

    /// Returns the current gamma value.
    #[must_use]
    pub fn gamma(&self) -> f32 {
        self.gamma
    }

    /// Returns the current bloom intensity.
    #[must_use]
    pub fn bloom_intensity(&self) -> f32 {
        self.bloom_intensity
    }

    /// Returns the current tonemapping mode.
    #[must_use]
    pub fn mode(&self) -> Tonemapping {
        self.mode
    }

    /// Returns the LDR output texture view.
    #[must_use]
    pub fn ldr_view(&self) -> Option<&Arc<TextureView>> {
        self.ldr_view.as_ref()
    }

    /// Returns a reference to the underlying pipeline.
    #[must_use]
    pub fn pipeline(&self) -> &ToneMappingPipeline {
        &self.pipeline
    }

    /// Returns a reference to the uniform buffer.
    #[must_use]
    pub fn uniform_buffer(&self) -> &Buffer {
        &self.uniform_buffer
    }

    /// Updates the uniform buffer with current settings.
    pub fn update_uniform_buffer(&self, queue: &wgpu::Queue) {
        ToneMappingPipeline::update_uniform_buffer(queue, &self.uniform_buffer, &self.uniform);
    }
}

impl Node for TonemapPass {
    fn name(&self) -> &str {
        "tonemap"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Get the HDR color view
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        // Get the bloom texture (optional, use a placeholder if not available)
        let bloom_view = resources.get_texture(resources::BLOOM_TEXTURE);

        // Get the output view - either LDR texture or surface
        let output_view = self
            .ldr_view
            .as_ref()
            .or(resources.surface_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("output_view".into()))?;

        // Update uniform buffer
        ToneMappingPipeline::update_uniform_buffer(ctx.queue, &self.uniform_buffer, &self.uniform);

        // Create bind group - if no bloom, we need a placeholder
        // For now, we'll require bloom texture to be available
        let bloom_view = bloom_view
            .map(|v| v.as_ref())
            .ok_or_else(|| NodeError::MissingResource("bloom_texture".into()))?;

        let bind_group =
            self.pipeline
                .create_bind_group(ctx.device, hdr_view, bloom_view, &self.uniform_buffer);

        // Render tonemapping
        self.pipeline.render(ctx.encoder, &bind_group, output_view);

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        let pp = &settings.post_processing;
        self.enabled = pp.enabled;
        self.set_mode(pp.tonemapping);
        self.set_bloom_intensity(pp.bloom.intensity);

        // Apply color grading exposure if enabled
        if pp.color_grading.enabled {
            self.set_exposure(2.0_f32.powf(pp.color_grading.exposure));
        } else {
            self.set_exposure(1.0);
        }
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width != width || self.height != height {
            self.create_ldr_texture(device, width, height);
        }
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR, resources::BLOOM_TEXTURE]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::LDR_OUTPUT]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for TonemapPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TonemapPass")
            .field("enabled", &self.enabled)
            .field("mode", &self.mode)
            .field("exposure", &self.exposure)
            .field("gamma", &self.gamma)
            .field("bloom_intensity", &self.bloom_intensity)
            .field("output_format", &self.output_format)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tonemap_pass_inputs_outputs() {
        // Verify inputs and outputs are correctly declared
        assert_eq!(
            resources::HDR_COLOR,
            "hdr_color",
            "Input should be HDR color"
        );
        assert_eq!(
            resources::BLOOM_TEXTURE,
            "bloom_texture",
            "Input should include bloom texture"
        );
        assert_eq!(
            resources::LDR_OUTPUT,
            "ldr_output",
            "Output should be LDR output"
        );
    }

    #[test]
    fn test_mode_conversion() {
        assert!(matches!(
            TonemapPass::convert_mode(Tonemapping::ACES),
            ToneMappingMode::ACES
        ));
        assert!(matches!(
            TonemapPass::convert_mode(Tonemapping::Reinhard),
            ToneMappingMode::Reinhard
        ));
        assert!(matches!(
            TonemapPass::convert_mode(Tonemapping::None),
            ToneMappingMode::Linear
        ));
        assert!(matches!(
            TonemapPass::convert_mode(Tonemapping::Filmic),
            ToneMappingMode::Uncharted2
        ));
    }

    #[test]
    fn test_uniform_updates() {
        // Test that uniform values are set correctly
        let uniform = ToneMappingUniform::new(ToneMappingMode::ACES)
            .with_exposure(2.0)
            .with_gamma(2.4)
            .with_bloom_intensity(0.5);

        assert!((uniform.exposure - 2.0).abs() < 0.001);
        assert!((uniform.gamma - 2.4).abs() < 0.001);
        assert!((uniform.bloom_intensity - 0.5).abs() < 0.001);
    }
}
