//! Post-processing pipeline for HDR rendering.
//!
//! This module provides a complete post-processing pipeline that handles:
//! - HDR render target management
//! - Tone mapping
//! - Integration with other post-processing effects
//!
//! # Pipeline Flow
//!
//! 1. Scene geometry is rendered to the HDR render target
//! 2. Post-processing effects are applied (bloom, etc.)
//! 3. Tone mapping converts HDR to LDR
//! 4. Final output is rendered to the swapchain
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{PostProcessPipeline, PostProcessSettings, ToneMappingMode};
//!
//! // Create the pipeline
//! let mut post_process = PostProcessPipeline::new(&device, &queue, 1920, 1080, surface_format);
//!
//! // Configure settings
//! post_process.settings.tonemapping = ToneMappingMode::ACES;
//! post_process.settings.exposure = 1.0;
//!
//! // In render loop:
//! // 1. Render scene to post_process.hdr_target()
//! // 2. Call post_process.apply(&mut encoder, &swapchain_view)
//! ```

use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};
use wgpu::{Buffer, CommandEncoder, Device, Queue, Texture, TextureFormat, TextureView};

use crate::bloom::{BloomPipeline, BloomSettings};
use crate::fxaa::{FxaaPipeline, FxaaQuality, FxaaSettings};
use crate::hdr_target::{HdrRenderTarget, HDR_TEXTURE_FORMAT};
use crate::ssr::{SsrCameraUniform, SsrCompositePipeline, SsrPipeline, SsrSettings};
use crate::taa::{TaaPipeline, TaaSettings};
use crate::tonemapping::{ToneMappingMode, ToneMappingPipeline, ToneMappingUniform};

/// Post-processing settings.
///
/// These settings control the behavior of the post-processing pipeline
/// including tone mapping, exposure, bloom, and anti-aliasing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostProcessSettings {
    /// Tone mapping mode/operator.
    pub tonemapping: ToneMappingMode,
    /// Exposure multiplier (EV).
    /// Values > 1.0 brighten, < 1.0 darken.
    pub exposure: f32,
    /// Gamma correction value.
    /// Standard displays use 2.2.
    pub gamma: f32,
    /// Whether HDR rendering is enabled.
    /// When disabled, scene renders directly to swapchain.
    pub hdr_enabled: bool,
    /// Whether bloom is enabled.
    pub bloom_enabled: bool,
    /// Bloom intensity multiplier.
    pub bloom_intensity: f32,
    /// Bloom threshold - only pixels brighter than this create bloom.
    pub bloom_threshold: f32,
    /// Whether TAA (Temporal Anti-Aliasing) is enabled.
    pub taa_enabled: bool,
    /// TAA settings.
    pub taa_settings: TaaSettings,
    /// Whether FXAA anti-aliasing is enabled.
    pub fxaa_enabled: bool,
    /// FXAA quality preset.
    pub fxaa_quality: FxaaQuality,
    /// Whether SSR (Screen-Space Reflections) is enabled.
    pub ssr_enabled: bool,
    /// SSR settings.
    pub ssr_settings: SsrSettings,
}

impl Default for PostProcessSettings {
    fn default() -> Self {
        Self {
            tonemapping: ToneMappingMode::ACES,
            exposure: 1.0,
            gamma: 2.2,
            hdr_enabled: true,
            bloom_enabled: true,
            bloom_intensity: 0.3,
            bloom_threshold: 1.0,
            taa_enabled: false, // Disabled by default as it requires motion vectors
            taa_settings: TaaSettings::default(),
            fxaa_enabled: true,
            fxaa_quality: FxaaQuality::Medium,
            ssr_enabled: false, // Disabled by default as it requires depth/normal buffers
            ssr_settings: SsrSettings::default(),
        }
    }
}

impl PostProcessSettings {
    /// Creates settings optimized for realistic/cinematic rendering.
    #[must_use]
    pub fn cinematic() -> Self {
        Self {
            tonemapping: ToneMappingMode::ACES,
            exposure: 1.0,
            gamma: 2.2,
            hdr_enabled: true,
            bloom_enabled: true,
            bloom_intensity: 0.8,
            bloom_threshold: 1.0,
            taa_enabled: true,
            taa_settings: TaaSettings::quality(),
            fxaa_enabled: false, // TAA replaces FXAA
            fxaa_quality: FxaaQuality::High,
            ssr_enabled: true,
            ssr_settings: SsrSettings::quality(),
        }
    }

    /// Creates settings optimized for bright, saturated games.
    #[must_use]
    pub fn vibrant() -> Self {
        Self {
            tonemapping: ToneMappingMode::Reinhard,
            exposure: 1.2,
            gamma: 2.2,
            hdr_enabled: true,
            bloom_enabled: true,
            bloom_intensity: 1.2,
            bloom_threshold: 0.8,
            taa_enabled: false,
            taa_settings: TaaSettings::default(),
            fxaa_enabled: true,
            fxaa_quality: FxaaQuality::Medium,
            ssr_enabled: true,
            ssr_settings: SsrSettings::performance(),
        }
    }

    /// Creates settings with no tone mapping (for debugging).
    #[must_use]
    pub fn debug() -> Self {
        Self {
            tonemapping: ToneMappingMode::Linear,
            exposure: 1.0,
            gamma: 1.0, // Linear output
            hdr_enabled: true,
            bloom_enabled: false,
            bloom_intensity: 0.0,
            bloom_threshold: 1.0,
            taa_enabled: false,
            taa_settings: TaaSettings::disabled(),
            fxaa_enabled: false,
            fxaa_quality: FxaaQuality::Low,
            ssr_enabled: false,
            ssr_settings: SsrSettings::disabled(),
        }
    }

    /// Sets the tone mapping mode.
    #[must_use]
    pub fn with_tonemapping(mut self, mode: ToneMappingMode) -> Self {
        self.tonemapping = mode;
        self
    }

    /// Sets the exposure value.
    #[must_use]
    pub fn with_exposure(mut self, exposure: f32) -> Self {
        self.exposure = exposure;
        self
    }

    /// Sets the gamma value.
    #[must_use]
    pub fn with_gamma(mut self, gamma: f32) -> Self {
        self.gamma = gamma;
        self
    }

    /// Enables or disables HDR rendering.
    #[must_use]
    pub fn with_hdr(mut self, enabled: bool) -> Self {
        self.hdr_enabled = enabled;
        self
    }

    /// Enables or disables bloom.
    #[must_use]
    pub fn with_bloom(mut self, enabled: bool) -> Self {
        self.bloom_enabled = enabled;
        self
    }

    /// Sets the bloom intensity.
    #[must_use]
    pub fn with_bloom_intensity(mut self, intensity: f32) -> Self {
        self.bloom_intensity = intensity;
        self
    }

    /// Sets the bloom threshold.
    #[must_use]
    pub fn with_bloom_threshold(mut self, threshold: f32) -> Self {
        self.bloom_threshold = threshold;
        self
    }

    /// Enables or disables TAA (Temporal Anti-Aliasing).
    #[must_use]
    pub fn with_taa(mut self, enabled: bool) -> Self {
        self.taa_enabled = enabled;
        self.taa_settings.enabled = enabled;
        self
    }

    /// Sets the TAA settings.
    #[must_use]
    pub fn with_taa_settings(mut self, settings: TaaSettings) -> Self {
        self.taa_settings = settings;
        self.taa_enabled = settings.enabled;
        self
    }

    /// Enables or disables FXAA anti-aliasing.
    #[must_use]
    pub fn with_fxaa(mut self, enabled: bool) -> Self {
        self.fxaa_enabled = enabled;
        self
    }

    /// Sets the FXAA quality preset.
    #[must_use]
    pub fn with_fxaa_quality(mut self, quality: FxaaQuality) -> Self {
        self.fxaa_quality = quality;
        self
    }

    /// Enables or disables SSR (Screen-Space Reflections).
    #[must_use]
    pub fn with_ssr(mut self, enabled: bool) -> Self {
        self.ssr_enabled = enabled;
        self.ssr_settings.enabled = enabled;
        self
    }

    /// Sets the SSR settings.
    #[must_use]
    pub fn with_ssr_settings(mut self, settings: SsrSettings) -> Self {
        self.ssr_settings = settings;
        self.ssr_enabled = settings.enabled;
        self
    }

    /// Converts settings to a tone mapping uniform.
    #[must_use]
    pub fn to_uniform(&self) -> ToneMappingUniform {
        let bloom_intensity = if self.bloom_enabled {
            self.bloom_intensity
        } else {
            0.0
        };
        ToneMappingUniform::new(self.tonemapping)
            .with_exposure(self.exposure)
            .with_gamma(self.gamma)
            .with_bloom_intensity(bloom_intensity)
    }
}

/// Complete post-processing pipeline.
///
/// Manages HDR rendering targets and post-processing effects including
/// tone mapping. This is the main interface for HDR rendering.
///
/// # Architecture
///
/// The pipeline manages:
/// - `HdrRenderTarget`: The off-screen HDR framebuffer
/// - `ToneMappingPipeline`: Converts HDR to LDR
/// - Uniform buffers for GPU parameters
///
/// # Example
///
/// ```ignore
/// // Setup
/// let mut pipeline = PostProcessPipeline::new(&device, &queue, width, height, format);
///
/// // Each frame:
/// {
///     // 1. Get HDR target for scene rendering
///     let hdr_target = pipeline.hdr_target();
///
///     // 2. Render scene to HDR target
///     let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
///         color_attachments: &[Some(hdr_target.color_attachment(Some(wgpu::Color::BLACK)))],
///         depth_stencil_attachment: Some(hdr_target.depth_attachment(true)),
///         ..Default::default()
///     });
///     // ... render scene ...
/// }
///
/// // 3. Apply post-processing
/// pipeline.apply(&mut encoder, &swapchain_view);
/// ```
#[derive(Resource)]
pub struct PostProcessPipeline {
    /// The HDR render target.
    hdr_target: HdrRenderTarget,
    /// TAA (Temporal Anti-Aliasing) pipeline.
    taa_pipeline: TaaPipeline,
    /// Bloom post-processing pipeline.
    bloom_pipeline: BloomPipeline,
    /// Tone mapping pipeline.
    tonemapping_pipeline: ToneMappingPipeline,
    /// Tone mapping uniform buffer.
    tonemapping_buffer: Buffer,
    /// FXAA anti-aliasing pipeline.
    fxaa_pipeline: FxaaPipeline,
    /// SSR (Screen-Space Reflections) pipeline.
    ssr_pipeline: SsrPipeline,
    /// SSR composite pipeline (blends SSR into HDR).
    ssr_composite_pipeline: SsrCompositePipeline,
    /// Intermediate HDR texture for SSR composite output.
    /// This receives the HDR scene with SSR blended in, then feeds into TAA.
    ssr_composite_texture: Texture,
    /// View for the SSR composite output texture.
    ssr_composite_view: TextureView,
    /// Intermediate LDR texture for FXAA input (tonemapping output).
    ldr_texture: Texture,
    /// View for the intermediate LDR texture.
    ldr_texture_view: TextureView,
    /// Current settings.
    pub settings: PostProcessSettings,
    /// The output surface format.
    output_format: TextureFormat,
    /// Whether the uniform needs to be updated.
    dirty: bool,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
}

impl PostProcessPipeline {
    /// Creates a new post-processing pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `width` - Initial width in pixels
    /// * `height` - Initial height in pixels
    /// * `output_format` - The swapchain texture format
    ///
    /// # Returns
    ///
    /// A new post-processing pipeline ready for use.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pipeline = PostProcessPipeline::new(
    ///     &device,
    ///     &queue,
    ///     1920,
    ///     1080,
    ///     wgpu::TextureFormat::Bgra8UnormSrgb,
    /// );
    /// ```
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        output_format: TextureFormat,
    ) -> Self {
        let settings = PostProcessSettings::default();

        // Create HDR target
        let hdr_target = HdrRenderTarget::new(device, width, height);

        // Create TAA pipeline
        let taa_pipeline = TaaPipeline::new(device, queue, width, height, &settings.taa_settings);

        // Create bloom pipeline with settings from post-process settings
        let bloom_settings = BloomSettings {
            threshold: settings.bloom_threshold,
            intensity: settings.bloom_intensity,
            knee: 0.1,
            mip_levels: 5,
        };
        let bloom_pipeline = BloomPipeline::new(device, width, height, &bloom_settings);

        // Create tone mapping pipeline
        let tonemapping_pipeline = ToneMappingPipeline::new(device, output_format);

        // Create uniform buffer
        let uniform = settings.to_uniform();
        let tonemapping_buffer = ToneMappingPipeline::create_uniform_buffer(device, &uniform);

        // Create FXAA pipeline
        let fxaa_settings = FxaaSettings::with_quality(settings.fxaa_quality);
        let fxaa_pipeline = FxaaPipeline::new(device, output_format, fxaa_settings);

        // Create SSR pipeline
        let ssr_pipeline = SsrPipeline::new(device, queue, width, height, &settings.ssr_settings);

        // Create SSR composite pipeline
        let ssr_composite_pipeline = SsrCompositePipeline::new(
            device,
            HDR_TEXTURE_FORMAT,
            width,
            height,
            settings.ssr_settings.intensity,
        );

        // Create SSR composite output texture (same format as HDR target)
        let (ssr_composite_texture, ssr_composite_view) =
            create_ssr_composite_texture(device, width, height);

        // Create intermediate LDR texture for FXAA input
        let (ldr_texture, ldr_texture_view) =
            create_ldr_texture(device, width, height, output_format);

        Self {
            hdr_target,
            taa_pipeline,
            bloom_pipeline,
            tonemapping_pipeline,
            tonemapping_buffer,
            fxaa_pipeline,
            ssr_pipeline,
            ssr_composite_pipeline,
            ssr_composite_texture,
            ssr_composite_view,
            ldr_texture,
            ldr_texture_view,
            settings,
            output_format,
            dirty: false,
            width,
            height,
        }
    }

    /// Creates a new post-processing pipeline with custom settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `width` - Initial width in pixels
    /// * `height` - Initial height in pixels
    /// * `output_format` - The swapchain texture format
    /// * `settings` - Custom post-processing settings
    #[must_use]
    pub fn with_settings(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        output_format: TextureFormat,
        settings: PostProcessSettings,
    ) -> Self {
        let mut pipeline = Self::new(device, queue, width, height, output_format);
        pipeline.settings = settings;
        pipeline.dirty = true;
        pipeline
    }

    /// Returns a reference to the HDR render target.
    ///
    /// Use this to get the color and depth attachments for scene rendering.
    #[must_use]
    pub fn hdr_target(&self) -> &HdrRenderTarget {
        &self.hdr_target
    }

    /// Returns a mutable reference to the HDR render target.
    #[must_use]
    pub fn hdr_target_mut(&mut self) -> &mut HdrRenderTarget {
        &mut self.hdr_target
    }

    /// Returns the current size of the render target.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Resizes the post-processing pipeline.
    ///
    /// Call this when the window is resized.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for initializing TAA textures)
    /// * `width` - New width in pixels
    /// * `height` - New height in pixels
    pub fn resize(&mut self, device: &Device, queue: &Queue, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Resize HDR target
        self.hdr_target.resize(device, width, height);

        // Resize TAA pipeline
        self.taa_pipeline.resize(device, queue, width, height);

        // Resize bloom pipeline
        self.bloom_pipeline.resize(device, width, height);

        // Resize SSR pipeline
        self.ssr_pipeline.resize(device, width, height);

        // Resize SSR composite pipeline and texture
        self.ssr_composite_pipeline.resize(width, height);
        let (ssr_composite_texture, ssr_composite_view) =
            create_ssr_composite_texture(device, width, height);
        self.ssr_composite_texture = ssr_composite_texture;
        self.ssr_composite_view = ssr_composite_view;

        // Resize LDR texture for FXAA
        let (ldr_texture, ldr_texture_view) =
            create_ldr_texture(device, width, height, self.output_format);
        self.ldr_texture = ldr_texture;
        self.ldr_texture_view = ldr_texture_view;
    }

    /// Updates settings and marks the uniform as dirty.
    ///
    /// # Arguments
    ///
    /// * `settings` - New post-processing settings
    pub fn set_settings(&mut self, settings: PostProcessSettings) {
        self.settings = settings;
        self.dirty = true;
    }

    /// Sets the tone mapping mode.
    pub fn set_tonemapping(&mut self, mode: ToneMappingMode) {
        self.settings.tonemapping = mode;
        self.dirty = true;
    }

    /// Sets the exposure value.
    pub fn set_exposure(&mut self, exposure: f32) {
        self.settings.exposure = exposure;
        self.dirty = true;
    }

    /// Sets the gamma value.
    pub fn set_gamma(&mut self, gamma: f32) {
        self.settings.gamma = gamma;
        self.dirty = true;
    }

    /// Updates the GPU uniform buffer if settings have changed.
    ///
    /// Call this before rendering if you've changed settings.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    pub fn update(&mut self, queue: &Queue) {
        if self.dirty {
            let uniform = self.settings.to_uniform();
            ToneMappingPipeline::update_uniform_buffer(queue, &self.tonemapping_buffer, &uniform);
            self.dirty = false;
        }
    }

    /// Applies post-processing effects and renders to the output.
    ///
    /// This should be called after scene rendering is complete.
    /// The pipeline flow is: HDR -> TAA -> Bloom -> Tonemapping -> FXAA -> Output
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `encoder` - The command encoder
    /// * `output_view` - The output texture view (typically swapchain)
    ///
    /// # Example
    ///
    /// ```ignore
    /// // After scene rendering
    /// pipeline.apply(&device, &queue, &mut encoder, &swapchain_view);
    /// ```
    pub fn apply(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output_view: &TextureView,
    ) {
        self.apply_with_motion_vectors(device, queue, encoder, output_view, None);
    }

    /// Applies post-processing effects with explicit motion vectors for TAA.
    ///
    /// This method allows providing external motion vectors for TAA.
    /// The pipeline flow is: HDR -> TAA -> Bloom -> Tonemapping -> FXAA -> Output
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `encoder` - The command encoder
    /// * `output_view` - The output texture view (typically swapchain)
    /// * `motion_vectors` - Optional motion vectors texture view for TAA
    ///
    /// # Example
    ///
    /// ```ignore
    /// // After scene rendering with motion vectors
    /// pipeline.apply_with_motion_vectors(
    ///     &device, &queue, &mut encoder, &swapchain_view, Some(&motion_view)
    /// );
    /// ```
    pub fn apply_with_motion_vectors(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output_view: &TextureView,
        motion_vectors: Option<&TextureView>,
    ) {
        // Determine the HDR source for bloom (may be TAA output or raw HDR)
        let hdr_source: &TextureView;

        // Apply TAA if enabled
        if self.settings.taa_enabled {
            // TAA operates in HDR space before bloom
            // Note: depth and normal can be provided for AAA-style disocclusion detection
            hdr_source = self.taa_pipeline.render(
                device,
                encoder,
                queue,
                &self.hdr_target.view,
                None, // current_depth (optional for AAA-style TAA)
                None, // current_normal (optional for AAA-style TAA)
                motion_vectors,
            );
        } else {
            hdr_source = &self.hdr_target.view;
        }

        // Run bloom pass on HDR content (TAA output if enabled)
        let bloom_view = self
            .bloom_pipeline
            .render(device, encoder, queue, hdr_source);

        // Create bind group with HDR + bloom textures
        let tonemapping_bind_group = self.tonemapping_pipeline.create_bind_group(
            device,
            hdr_source,
            bloom_view,
            &self.tonemapping_buffer,
        );

        if self.settings.fxaa_enabled {
            // FXAA enabled: render tonemapping to intermediate LDR, then FXAA to output
            self.tonemapping_pipeline.render(
                encoder,
                &tonemapping_bind_group,
                &self.ldr_texture_view,
            );

            // Apply FXAA from intermediate LDR to final output
            self.fxaa_pipeline.render(
                encoder,
                &self.ldr_texture_view,
                output_view,
                self.width,
                self.height,
                queue,
                device,
            );
        } else {
            // FXAA disabled: render tonemapping directly to output
            self.tonemapping_pipeline
                .render(encoder, &tonemapping_bind_group, output_view);
        }
    }

    /// Applies post-processing with SSR enabled.
    ///
    /// This method runs the full pipeline with screen-space reflections.
    /// The pipeline flow is: HDR -> SSR Compute -> SSR Composite -> TAA -> Bloom -> Tonemapping -> FXAA -> Output
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `encoder` - The command encoder
    /// * `output_view` - The output texture view (typically swapchain)
    /// * `depth_view` - Depth buffer texture view (for SSR ray marching)
    /// * `normal_view` - World-space normal texture view (for SSR reflection direction)
    /// * `camera` - Camera uniform data for SSR
    /// * `motion_vectors` - Optional motion vectors texture view for TAA
    ///
    /// # Example
    ///
    /// ```ignore
    /// // After scene rendering with GBuffer outputs
    /// let camera_uniform = SsrCameraUniform::new(view_mat, proj_mat, cam_pos, near, far);
    /// pipeline.apply_with_ssr(
    ///     &device, &queue, &mut encoder, &swapchain_view,
    ///     &depth_view, &normal_view, &camera_uniform,
    ///     Some(&motion_view)
    /// );
    /// ```
    pub fn apply_with_ssr(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output_view: &TextureView,
        depth_view: &TextureView,
        normal_view: &TextureView,
        camera: &SsrCameraUniform,
        motion_vectors: Option<&TextureView>,
    ) {
        // Determine the HDR source for the pipeline
        let hdr_source: &TextureView;

        // Run SSR if enabled
        if self.settings.ssr_enabled {
            // SSR Compute: trace rays and produce reflection texture
            let ssr_view = self.ssr_pipeline.render(
                device,
                encoder,
                queue,
                &self.hdr_target.view,
                depth_view,
                normal_view,
                camera,
            );

            // SSR Composite: blend SSR into HDR scene
            self.ssr_composite_pipeline.render(
                encoder,
                queue,
                &self.hdr_target.view,
                ssr_view,
                &self.ssr_composite_view,
                device,
            );

            // Use SSR-composited result for downstream processing
            hdr_source = &self.ssr_composite_view;
        } else {
            // No SSR - use raw HDR target
            hdr_source = &self.hdr_target.view;
        }

        // Apply TAA if enabled
        let taa_source: &TextureView;
        if self.settings.taa_enabled {
            // TAA operates in HDR space after SSR
            taa_source = self.taa_pipeline.render(
                device,
                encoder,
                queue,
                hdr_source,
                None, // current_depth (optional for AAA-style TAA)
                None, // current_normal (optional for AAA-style TAA)
                motion_vectors,
            );
        } else {
            taa_source = hdr_source;
        }

        // Run bloom pass on HDR content (after SSR and TAA)
        let bloom_view = self
            .bloom_pipeline
            .render(device, encoder, queue, taa_source);

        // Create bind group with HDR + bloom textures
        let tonemapping_bind_group = self.tonemapping_pipeline.create_bind_group(
            device,
            taa_source,
            bloom_view,
            &self.tonemapping_buffer,
        );

        if self.settings.fxaa_enabled {
            // FXAA enabled: render tonemapping to intermediate LDR, then FXAA to output
            self.tonemapping_pipeline.render(
                encoder,
                &tonemapping_bind_group,
                &self.ldr_texture_view,
            );

            // Apply FXAA from intermediate LDR to final output
            self.fxaa_pipeline.render(
                encoder,
                &self.ldr_texture_view,
                output_view,
                self.width,
                self.height,
                queue,
                device,
            );
        } else {
            // FXAA disabled: render tonemapping directly to output
            self.tonemapping_pipeline
                .render(encoder, &tonemapping_bind_group, output_view);
        }
    }

    /// Applies post-processing with explicit update.
    ///
    /// This is a convenience method that updates uniforms and applies
    /// post-processing in one call.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for uniform updates)
    /// * `encoder` - The command encoder
    /// * `output_view` - The output texture view
    pub fn apply_with_update(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output_view: &TextureView,
    ) {
        self.update(queue);
        self.apply(device, queue, encoder, output_view);
    }

    /// Returns whether HDR rendering is enabled.
    #[must_use]
    pub fn is_hdr_enabled(&self) -> bool {
        self.settings.hdr_enabled
    }

    /// Returns the output texture format.
    #[must_use]
    pub fn output_format(&self) -> TextureFormat {
        self.output_format
    }

    /// Recreates the pipeline for a new output format.
    ///
    /// Call this if the swapchain format changes.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `output_format` - The new swapchain texture format
    pub fn recreate_for_format(&mut self, device: &Device, output_format: TextureFormat) {
        if self.output_format == output_format {
            return;
        }

        self.output_format = output_format;
        self.tonemapping_pipeline = ToneMappingPipeline::new(device, output_format);
    }

    /// Sets the bloom enabled state.
    pub fn set_bloom_enabled(&mut self, enabled: bool) {
        self.settings.bloom_enabled = enabled;
        self.dirty = true;
    }

    /// Sets the bloom intensity.
    pub fn set_bloom_intensity(&mut self, intensity: f32) {
        self.settings.bloom_intensity = intensity;
        self.dirty = true;
    }

    /// Sets the bloom threshold.
    pub fn set_bloom_threshold(&mut self, threshold: f32) {
        self.settings.bloom_threshold = threshold;
        // Note: This requires rebuilding the bloom pipeline to take effect
        // For simplicity, we update settings but the threshold change won't
        // apply until pipeline is recreated
    }

    /// Sets FXAA enabled state.
    pub fn set_fxaa_enabled(&mut self, enabled: bool) {
        self.settings.fxaa_enabled = enabled;
    }

    /// Sets FXAA quality preset.
    pub fn set_fxaa_quality(&mut self, quality: FxaaQuality) {
        self.settings.fxaa_quality = quality;
        self.fxaa_pipeline
            .update_settings(FxaaSettings::with_quality(quality));
    }

    /// Sets TAA enabled state.
    pub fn set_taa_enabled(&mut self, enabled: bool) {
        self.settings.taa_enabled = enabled;
        self.settings.taa_settings.enabled = enabled;
        self.taa_pipeline
            .update_settings(self.settings.taa_settings);
    }

    /// Sets TAA settings.
    pub fn set_taa_settings(&mut self, settings: TaaSettings) {
        self.settings.taa_settings = settings;
        self.settings.taa_enabled = settings.enabled;
        self.taa_pipeline.update_settings(settings);
    }

    /// Returns the current jitter offset for TAA.
    ///
    /// Call this at the start of each frame before rendering the scene.
    /// Apply this offset to the camera projection matrix for sub-pixel jittering.
    ///
    /// # Returns
    ///
    /// A 2D jitter offset in pixels (range [-0.5, 0.5]).
    #[must_use]
    pub fn get_taa_jitter(&self) -> [f32; 2] {
        if self.settings.taa_enabled {
            self.taa_pipeline.get_current_jitter()
        } else {
            [0.0, 0.0]
        }
    }

    /// Returns a reference to the TAA pipeline.
    ///
    /// Use this to access TAA-specific functionality like motion vector texture.
    #[must_use]
    pub fn taa_pipeline(&self) -> &TaaPipeline {
        &self.taa_pipeline
    }

    /// Returns a mutable reference to the TAA pipeline.
    #[must_use]
    pub fn taa_pipeline_mut(&mut self) -> &mut TaaPipeline {
        &mut self.taa_pipeline
    }

    /// Returns whether TAA is enabled.
    #[must_use]
    pub fn is_taa_enabled(&self) -> bool {
        self.settings.taa_enabled
    }

    /// Returns whether FXAA is enabled.
    #[must_use]
    pub fn is_fxaa_enabled(&self) -> bool {
        self.settings.fxaa_enabled
    }

    // =========================================================================
    // SSR (Screen-Space Reflections) Methods
    // =========================================================================

    /// Sets SSR enabled state.
    pub fn set_ssr_enabled(&mut self, enabled: bool) {
        self.settings.ssr_enabled = enabled;
        self.settings.ssr_settings.enabled = enabled;
        self.ssr_pipeline
            .update_settings(&self.settings.ssr_settings);
    }

    /// Sets SSR settings.
    pub fn set_ssr_settings(&mut self, settings: SsrSettings) {
        self.settings.ssr_settings = settings;
        self.settings.ssr_enabled = settings.enabled;
        self.ssr_pipeline.update_settings(&settings);
        self.ssr_composite_pipeline
            .set_intensity(settings.intensity);
    }

    /// Returns a reference to the SSR pipeline.
    ///
    /// Use this to access SSR-specific functionality like rendering reflections.
    #[must_use]
    pub fn ssr_pipeline(&self) -> &SsrPipeline {
        &self.ssr_pipeline
    }

    /// Returns a mutable reference to the SSR pipeline.
    #[must_use]
    pub fn ssr_pipeline_mut(&mut self) -> &mut SsrPipeline {
        &mut self.ssr_pipeline
    }

    /// Returns whether SSR is enabled.
    #[must_use]
    pub fn is_ssr_enabled(&self) -> bool {
        self.settings.ssr_enabled
    }

    /// Returns the SSR output texture view (ray-traced reflections).
    ///
    /// The output format is `Rgba16Float` where:
    /// - rgb = reflected color
    /// - a = confidence (0 = no reflection, 1 = perfect hit)
    ///
    /// This is the raw SSR output before compositing with the scene.
    #[must_use]
    pub fn ssr_output_view(&self) -> &TextureView {
        self.ssr_pipeline.output_view()
    }

    /// Returns the SSR composite output texture view.
    ///
    /// This is the HDR scene with SSR blended in, ready for TAA/bloom/tonemapping.
    /// Only valid after calling `apply_with_ssr`.
    #[must_use]
    pub fn ssr_composite_view(&self) -> &TextureView {
        &self.ssr_composite_view
    }

    /// Applies post-processing with SSR using the internal HDR target's depth and normal buffers.
    ///
    /// This is a convenience method that avoids borrow conflicts when using the internal
    /// `HdrRenderTarget`'s `depth_view` and `normal_view` for SSR ray marching.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `encoder` - The command encoder
    /// * `output_view` - The output texture view (typically swapchain)
    /// * `camera` - Camera uniform data for SSR
    /// * `motion_vectors` - Optional motion vectors texture view for TAA
    pub fn apply_with_ssr_from_hdr_target(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output_view: &TextureView,
        camera: &SsrCameraUniform,
        motion_vectors: Option<&TextureView>,
    ) {
        // Determine the HDR source for the pipeline
        let hdr_source: &TextureView;

        // Run SSR if enabled, using internal HDR target buffers
        if self.settings.ssr_enabled {
            // Get internal views
            let hdr_view = &self.hdr_target.view;
            let depth_view = &self.hdr_target.depth_view;
            let normal_view = &self.hdr_target.normal_view;

            // SSR Compute: trace rays and produce reflection texture
            let ssr_view = self.ssr_pipeline.render(
                device,
                encoder,
                queue,
                hdr_view,
                depth_view,
                normal_view,
                camera,
            );

            // SSR Composite: blend SSR into HDR scene
            self.ssr_composite_pipeline.render(
                encoder,
                queue,
                hdr_view,
                ssr_view,
                &self.ssr_composite_view,
                device,
            );

            // Use SSR-composited result for downstream processing
            hdr_source = &self.ssr_composite_view;
        } else {
            // No SSR - use raw HDR target
            hdr_source = &self.hdr_target.view;
        }

        // Apply TAA if enabled
        let taa_source: &TextureView;
        if self.settings.taa_enabled {
            // TAA operates in HDR space after SSR
            taa_source = self.taa_pipeline.render(
                device,
                encoder,
                queue,
                hdr_source,
                None, // current_depth (optional for AAA-style TAA)
                None, // current_normal (optional for AAA-style TAA)
                motion_vectors,
            );
        } else {
            taa_source = hdr_source;
        }

        // Run bloom pass on HDR content (after SSR and TAA)
        let bloom_view = self
            .bloom_pipeline
            .render(device, encoder, queue, taa_source);

        // Create bind group with HDR + bloom textures
        let tonemapping_bind_group = self.tonemapping_pipeline.create_bind_group(
            device,
            taa_source,
            bloom_view,
            &self.tonemapping_buffer,
        );

        if self.settings.fxaa_enabled {
            // FXAA enabled: render tonemapping to intermediate LDR, then FXAA to output
            self.tonemapping_pipeline.render(
                encoder,
                &tonemapping_bind_group,
                &self.ldr_texture_view,
            );

            // Apply FXAA from intermediate LDR to final output
            self.fxaa_pipeline.render(
                encoder,
                &self.ldr_texture_view,
                output_view,
                self.width,
                self.height,
                queue,
                device,
            );
        } else {
            // FXAA disabled: render tonemapping directly to output
            self.tonemapping_pipeline
                .render(encoder, &tonemapping_bind_group, output_view);
        }
    }

    /// Returns a reference to the SSR composite pipeline.
    #[must_use]
    pub fn ssr_composite_pipeline(&self) -> &SsrCompositePipeline {
        &self.ssr_composite_pipeline
    }

    /// Returns a mutable reference to the SSR composite pipeline.
    #[must_use]
    pub fn ssr_composite_pipeline_mut(&mut self) -> &mut SsrCompositePipeline {
        &mut self.ssr_composite_pipeline
    }
}

/// Creates an intermediate LDR texture for FXAA input.
fn create_ldr_texture(
    device: &Device,
    width: u32,
    height: u32,
    format: TextureFormat,
) -> (Texture, TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Post-Process LDR Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    (texture, view)
}

/// Creates an intermediate HDR texture for SSR composite output.
fn create_ssr_composite_texture(
    device: &Device,
    width: u32,
    height: u32,
) -> (Texture, TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Composite Output Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    (texture, view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_post_process_settings_default() {
        let settings = PostProcessSettings::default();
        assert!(matches!(settings.tonemapping, ToneMappingMode::ACES));
        assert_eq!(settings.exposure, 1.0);
        assert_eq!(settings.gamma, 2.2);
        assert!(settings.hdr_enabled);
        assert!(settings.bloom_enabled);
        assert_eq!(settings.bloom_intensity, 0.3);
        assert_eq!(settings.bloom_threshold, 1.0);
        assert!(!settings.taa_enabled); // Disabled by default
        assert!(settings.fxaa_enabled);
        assert_eq!(settings.fxaa_quality, FxaaQuality::Medium);
    }

    #[test]
    fn test_post_process_settings_presets() {
        let cinematic = PostProcessSettings::cinematic();
        assert!(matches!(cinematic.tonemapping, ToneMappingMode::ACES));
        assert!(cinematic.taa_enabled); // TAA enabled for cinematic
        assert!(!cinematic.fxaa_enabled); // FXAA disabled when TAA is enabled
        assert_eq!(cinematic.fxaa_quality, FxaaQuality::High);

        let vibrant = PostProcessSettings::vibrant();
        assert!(matches!(vibrant.tonemapping, ToneMappingMode::Reinhard));
        assert_eq!(vibrant.exposure, 1.2);
        assert!(!vibrant.taa_enabled);
        assert!(vibrant.fxaa_enabled);

        let debug = PostProcessSettings::debug();
        assert!(matches!(debug.tonemapping, ToneMappingMode::Linear));
        assert_eq!(debug.gamma, 1.0);
        assert!(!debug.taa_enabled);
        assert!(!debug.fxaa_enabled);
    }

    #[test]
    fn test_post_process_settings_builders() {
        let settings = PostProcessSettings::default()
            .with_tonemapping(ToneMappingMode::Uncharted2)
            .with_exposure(2.0)
            .with_gamma(2.4)
            .with_hdr(false)
            .with_bloom(true)
            .with_bloom_intensity(1.5)
            .with_bloom_threshold(0.8)
            .with_fxaa(false)
            .with_fxaa_quality(FxaaQuality::Ultra);

        assert!(matches!(settings.tonemapping, ToneMappingMode::Uncharted2));
        assert_eq!(settings.exposure, 2.0);
        assert_eq!(settings.gamma, 2.4);
        assert!(!settings.hdr_enabled);
        assert!(settings.bloom_enabled);
        assert_eq!(settings.bloom_intensity, 1.5);
        assert_eq!(settings.bloom_threshold, 0.8);
        assert!(!settings.fxaa_enabled);
        assert_eq!(settings.fxaa_quality, FxaaQuality::Ultra);
    }

    #[test]
    fn test_post_process_settings_to_uniform() {
        let settings = PostProcessSettings::default()
            .with_exposure(1.5)
            .with_gamma(2.4)
            .with_bloom_intensity(0.8);

        let uniform = settings.to_uniform();
        assert_eq!(uniform.mode, ToneMappingMode::ACES.shader_mode());
        assert_eq!(uniform.exposure, 1.5);
        assert_eq!(uniform.gamma, 2.4);
        assert_eq!(uniform.bloom_intensity, 0.8);
    }

    #[test]
    fn test_post_process_settings_bloom_disabled() {
        let settings = PostProcessSettings::default()
            .with_bloom(false)
            .with_bloom_intensity(2.0);

        let uniform = settings.to_uniform();
        // When bloom is disabled, bloom_intensity should be 0
        assert_eq!(uniform.bloom_intensity, 0.0);
    }
}
