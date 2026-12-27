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
//!
//! let tonemap_pass = TonemapPass::new(&device, &queue, surface_format);
//! ```
//!
//! # Inputs
//!
//! - `hdr_color`: HDR color buffer from main rendering
//! - `bloom_texture`: Bloom texture from `BloomPass` (optional, adds glow)
//!
//! # Outputs
//!
//! - Writes directly to the surface view for final display

mod local;

use std::sync::Arc;

use wgpu::{Buffer, Device, Queue, TextureFormat, TextureView};

use self::local::LocalToneMapping;
use crate::film::FilmOfPass;
use crate::grading::SceneGrade;
use crate::local_exposure::LocalExposureSettings;
use crate::pipeline_config::Tonemapping;
use crate::rounding::{Dithering, Rounding};
use crate::tonemapping::{ToneMappingMode, ToneMappingPipeline, ToneMappingUniform};

use super::exposure_pass::create_exposure_buffer;
use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedQueue};

/// Tonemap pass for HDR to SDR conversion.
///
/// This pass applies tonemapping to convert HDR rendered content to
/// displayable LDR values. It combines the HDR scene with bloom and
/// applies exposure, gamma correction, and a tonemapping curve.
///
/// # Outputs
///
/// - Writes directly to the surface view for final display
pub struct TonemapPass {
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
    /// The part of the light that bloom spreads.
    bloom_intensity: f32,
    /// Output texture format.
    output_format: TextureFormat,
    /// Leaves the light as it is, for when there is no automatic exposure.
    no_exposure: Buffer,
    /// Fallback black texture view.
    fallback_bloom_view: Option<Arc<TextureView>>,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
    /// The pipeline with local exposure, and its settings, when the frame has it.
    local: Option<(LocalToneMapping, LocalExposureSettings)>,
    /// The film that the pass draws with.
    film: FilmOfPass,
    /// The sharpness of the project, or `None` where nothing may sharpen (REQ-RND-135).
    sharpness: Option<f32>,
    /// The noise before the rounding to the steps of the target (REQ-RND-108).
    rounding: Rounding,
}

impl TonemapPass {
    /// Creates a new tonemap pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue (needed to initialize fallback texture)
    /// * `output_format` - The texture format of the output
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, output_format: TextureFormat) -> Self {
        Self::with_film(device, queue, output_format, FilmOfPass::default())
    }

    /// The same with the grain and the vignette of `film`.
    pub(crate) fn with_film(
        device: &Device,
        queue: &Queue,
        output_format: TextureFormat,
        film: FilmOfPass,
    ) -> Self {
        let pipeline = ToneMappingPipeline::with_film(device, output_format, film.clone());
        let mut uniform = ToneMappingUniform::default_aces();
        uniform.encode_srgb = if output_format.has_srgb_suffix() {
            0.0
        } else {
            1.0
        };
        let uniform_buffer = ToneMappingPipeline::create_uniform_buffer(device, &uniform);

        // Create fallback black texture for when bloom is not available
        let fallback_bloom_view = Self::create_fallback_bloom_texture(device, queue);

        Self {
            pipeline,
            uniform_buffer,
            uniform,
            mode: Tonemapping::None, // Use LINEAR for LDR content
            exposure: 1.0,
            gamma: 2.2,
            bloom_intensity: 1.0,
            output_format,
            no_exposure: create_exposure_buffer(device),
            fallback_bloom_view: Some(Arc::new(fallback_bloom_view)),
            width: 0,
            height: 0,
            local: None,
            film,
            sharpness: Some(0.0),
            rounding: Rounding::new(device, queue, output_format),
        }
    }

    /// The same for a frame in which a pass after this one takes the picture to the display:
    /// the picture stays light, also where the display does not encode on write.
    #[must_use]
    pub(crate) fn before_a_last_pass(mut self) -> Self {
        self.uniform.encode_srgb = 0.0;
        self
    }

    /// Creates a new tonemap pass with initial dimensions.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue (needed to initialize fallback texture)
    /// * `output_format` - The texture format of the output
    /// * `width` - Initial render target width
    /// * `height` - Initial render target height
    #[must_use]
    pub fn with_size(
        device: &Device,
        queue: &Queue,
        output_format: TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        Self::new(device, queue, output_format).sized(width, height)
    }

    /// The same for a target of this size.
    pub(crate) fn sized(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Creates a fallback 1x1 black texture for when bloom is not available.
    ///
    /// The texture is properly initialized to black (all zeros) to avoid
    /// undefined behavior when sampling uninitialized GPU memory.
    fn create_fallback_bloom_texture(device: &Device, queue: &Queue) -> TextureView {
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Fallback Bloom Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            // Need COPY_DST to write initial data
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        // Initialize to black (all zeros) - Rgba16Float is 8 bytes per pixel (4 * 2 bytes)
        let black_data: [u8; 8] = [0; 8];
        queue.upload_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &black_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8), // 1 pixel * 8 bytes
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );

        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// Converts settings enum to pipeline mode.
    fn convert_mode(mode: Tonemapping) -> ToneMappingMode {
        match mode {
            Tonemapping::None => ToneMappingMode::Linear,
            Tonemapping::Reinhard => ToneMappingMode::Reinhard,
            Tonemapping::ACES => ToneMappingMode::ACES,
            Tonemapping::AgX => ToneMappingMode::AgX,
            Tonemapping::Filmic => ToneMappingMode::Uncharted2,
        }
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

    /// Sets the part of the light that bloom spreads, from 0 to 1. The glow takes its light
    /// from the picture and adds none (ADR-0126), except what temporal smoothing took from small
    /// bright things (REQ-RND-103).
    pub fn set_bloom_intensity(&mut self, intensity: f32) {
        self.bloom_intensity = intensity.clamp(0.0, 1.0);
        self.uniform.set_bloom_intensity(self.bloom_intensity);
    }

    /// Chooses the noise that the picture gets before it is rounded to the steps of the
    /// target (REQ-RND-108). A new pass has the one that a project has by default.
    pub fn set_dithering(&mut self, noise: Dithering) {
        self.rounding.set(noise);
    }

    /// Sets how much the picture is sharpened, from 0 to 1 (REQ-RND-135). A scene can have its
    /// own. With `None`, no scene sharpens either.
    pub fn set_sharpness(&mut self, sharpness: Option<f32>) {
        let in_range = |value: f32| if value > 0.0 { value.min(1.0) } else { 0.0 };
        self.sharpness = sharpness.map(in_range);
    }

    /// The values of the shader for this frame, with the film of the scene.
    fn uniform_of_frame(&self, resources: &PassResources, no_bloom: bool) -> ToneMappingUniform {
        let mut uniform = self.uniform;
        if no_bloom {
            uniform.set_bloom_intensity(0.0);
        }
        if let Some(film) = resources.film.filter(|_| self.film.vignette) {
            uniform.vignette = film.vignette(&resources.camera_projection_unjittered);
        }
        if let Some(project) = self.sharpness {
            let film = resources.film;
            uniform.sharpness = film.map_or(project, |film| film.sharpness(project));
        }
        uniform.rounding = self.rounding.of_frame(resources.frame_index);
        uniform
    }

    /// Sets the colour grading of the scene, if it has one.
    pub fn set_grade(&mut self, grade: Option<SceneGrade>) {
        self.uniform.grade = grade.map(|grade| grade.uniform()).unwrap_or_default();
    }

    /// Draws with local exposure, from the grid that the pass of local exposure makes in
    /// each frame (ADR-0125).
    pub fn use_local_exposure(&mut self, device: &Device) {
        let pipeline = LocalToneMapping::new(device, &self.pipeline, self.output_format);
        self.local = Some((pipeline, LocalExposureSettings::default()));
    }

    /// Sets how local exposure treats bright regions, when the pass draws with it.
    pub fn set_local_exposure(&mut self, settings: LocalExposureSettings) {
        if let Some((_, kept)) = self.local.as_mut() {
            *kept = settings;
        }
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

    /// The bloom of the frame, and whether it is the stand-in.
    ///
    /// Nothing is ever written to the stand-in, so its bloom must have no strength.
    fn bloom(&self, resources: &PassResources) -> Result<(Arc<TextureView>, bool), NodeError> {
        if let Some(bloom) = resources.outputs.borrow().bloom.clone() {
            return Ok((bloom, false));
        }
        let fallback = self.fallback_bloom_view.clone();
        let missing = || NodeError::MissingResource("bloom_texture".into());
        Ok((fallback.ok_or_else(missing)?, true))
    }
}

impl Node for TonemapPass {
    fn name(&self) -> &str {
        "tonemap"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        // Get the HDR color view
        let hdr_view = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let (bloom_arc, using_fallback) = self.bloom(resources)?;
        let bloom_view: &TextureView = &bloom_arc;

        // Output directly to the surface view
        let output_view = resources
            .targets
            .surface
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("surface_view".into()))?;

        let uniform = self.uniform_of_frame(resources, using_fallback);
        ToneMappingPipeline::update_uniform_buffer(ctx.queue, &self.uniform_buffer, &uniform);

        let automatic = resources.outputs.borrow().exposure.clone();
        let exposure = automatic.as_deref().unwrap_or(&self.no_exposure);

        let bind_group = self.pipeline.bind_group(
            ctx.bind_groups,
            hdr_view,
            bloom_view,
            &self.uniform_buffer,
            exposure,
            self.rounding.tile(),
        );

        // Here the colours are light until the end of the shader.
        let grain = self.film.grain_group(ctx, resources, self.height)?;
        let Some((local, settings)) = self.local.as_ref() else {
            // Render tonemapping directly to surface
            let groups = [Some(&bind_group), None, grain.as_ref()];
            let pipeline = &self.pipeline.pipeline;
            self.pipeline
                .render_with(ctx.encoder, pipeline, groups, output_view);
            return Ok(());
        };
        let grids = resources.outputs.borrow().local_exposure.clone();
        let (grid, wide) =
            grids.ok_or_else(|| NodeError::MissingResource("local_exposure".into()))?;
        local.write(ctx.queue, *settings);
        let local_group = local.bind_group(ctx.bind_groups, &grid, &wide);
        let groups = [Some(&bind_group), Some(&local_group), grain.as_ref()];
        self.pipeline
            .render_with(ctx.encoder, local.pipeline(), groups, output_view);
        Ok(())
    }
}

impl std::fmt::Debug for TonemapPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TonemapPass")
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
