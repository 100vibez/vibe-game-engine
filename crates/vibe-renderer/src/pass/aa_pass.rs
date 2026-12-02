//! Anti-Aliasing Pass supporting TAA and FXAA.
//!
//! The `AAPass` provides anti-aliasing as the final post-processing step
//! before presenting to the screen. It supports two modes:
//!
//! - **TAA (Temporal Anti-Aliasing)**: High-quality AA using motion vectors
//!   and temporal accumulation. Best for static or slow-moving content.
//! - **FXAA (Fast Approximate Anti-Aliasing)**: Fast single-pass AA using
//!   edge detection. Best for performance-critical applications.
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::AAPass;
//! use vibe_renderer::settings::AntiAliasingMode;
//!
//! let aa_pass = AAPass::new(&device, &queue, 1920, 1080, surface_format, AntiAliasingMode::TAA);
//! manager.add_pass(aa_pass);
//! ```
//!
//! # Inputs
//!
//! - `ldr_output`: LDR color buffer from tonemapping
//! - `motion_vectors`: Motion vectors (TAA only)
//!
//! # Outputs
//!
//! - Writes to surface (final output)

use std::sync::Mutex;

use wgpu::{Device, Queue, TextureFormat};

use crate::blit::BlitPipeline;
use crate::fxaa::{FxaaPipeline, FxaaSettings};
use crate::settings::{AntiAliasingMode, RenderSettings};
use crate::taa::{TaaPipeline, TaaSettings};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Anti-aliasing mode selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AAMode {
    /// No anti-aliasing.
    Off,
    /// Fast Approximate Anti-Aliasing.
    #[default]
    FXAA,
    /// Temporal Anti-Aliasing.
    TAA,
}

impl From<AntiAliasingMode> for AAMode {
    fn from(mode: AntiAliasingMode) -> Self {
        match mode {
            AntiAliasingMode::Off | AntiAliasingMode::MSAA { .. } => AAMode::Off,
            AntiAliasingMode::FXAA | AntiAliasingMode::SMAA => AAMode::FXAA,
            AntiAliasingMode::TAA => AAMode::TAA,
        }
    }
}

/// Anti-aliasing pass supporting TAA and FXAA.
///
/// This pass applies anti-aliasing as the final step before presenting
/// to the screen. It automatically manages the appropriate pipeline
/// based on the selected mode.
///
/// # Mode Selection
///
/// - **TAA**: Best quality, requires motion vectors, may have ghosting
/// - **FXAA**: Fast and simple, slight blur on edges
/// - **Off**: No anti-aliasing, sharpest but most aliased
///
/// # Outputs
///
/// - Writes directly to the surface/swapchain
pub struct AAPass {
    /// Whether AA is enabled.
    enabled: bool,
    /// Current AA mode.
    mode: AAMode,
    /// FXAA pipeline.
    fxaa_pipeline: FxaaPipeline,
    /// TAA pipeline.
    taa_pipeline: Mutex<TaaPipeline>,
    /// Blit pipeline for presenting TAA output.
    blit_pipeline: BlitPipeline,
    /// FXAA settings.
    fxaa_settings: FxaaSettings,
    /// TAA settings.
    taa_settings: TaaSettings,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
    /// Surface format.
    surface_format: TextureFormat,
}

impl AAPass {
    /// Creates a new anti-aliasing pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue (for TAA initialization)
    /// * `width` - Render target width
    /// * `height` - Render target height
    /// * `surface_format` - The surface/swapchain texture format
    /// * `mode` - Initial anti-aliasing mode
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        surface_format: TextureFormat,
        mode: AntiAliasingMode,
    ) -> Self {
        let aa_mode = AAMode::from(mode);
        let fxaa_settings = FxaaSettings::default();
        let taa_settings = TaaSettings::default();

        let fxaa_pipeline = FxaaPipeline::new(device, surface_format, fxaa_settings);
        let taa_pipeline = TaaPipeline::new(device, queue, width, height, &taa_settings);
        let mut blit_pipeline = BlitPipeline::new(device, surface_format);
        blit_pipeline.set_apply_tonemap(false);

        Self {
            enabled: !matches!(aa_mode, AAMode::Off),
            mode: aa_mode,
            fxaa_pipeline,
            taa_pipeline: Mutex::new(taa_pipeline),
            blit_pipeline,
            fxaa_settings,
            taa_settings,
            width,
            height,
            surface_format,
        }
    }

    /// Sets the anti-aliasing mode.
    pub fn set_mode(&mut self, mode: AntiAliasingMode) {
        self.mode = AAMode::from(mode);
        self.enabled = !matches!(self.mode, AAMode::Off);
    }

    /// Returns the current AA mode.
    #[must_use]
    pub fn mode(&self) -> AAMode {
        self.mode
    }

    /// Returns whether AA is enabled.
    #[must_use]
    pub fn is_aa_enabled(&self) -> bool {
        self.enabled && !matches!(self.mode, AAMode::Off)
    }

    /// Updates FXAA settings.
    pub fn update_fxaa_settings(&mut self, settings: FxaaSettings) {
        self.fxaa_settings = settings;
        self.fxaa_pipeline.update_settings(settings);
    }

    /// Updates TAA settings.
    pub fn update_taa_settings(&mut self, settings: TaaSettings) {
        self.taa_settings = settings;
        if let Ok(mut pipeline) = self.taa_pipeline.lock() {
            pipeline.update_settings(settings);
        }
    }

    /// Returns the current FXAA settings.
    #[must_use]
    pub fn fxaa_settings(&self) -> &FxaaSettings {
        &self.fxaa_settings
    }

    /// Returns the current TAA settings.
    #[must_use]
    pub fn taa_settings(&self) -> &TaaSettings {
        &self.taa_settings
    }

    /// Returns a reference to the FXAA pipeline.
    #[must_use]
    pub fn fxaa_pipeline(&self) -> &FxaaPipeline {
        &self.fxaa_pipeline
    }

    /// Returns a reference to the TAA pipeline.
    #[must_use]
    pub fn taa_pipeline(&self) -> std::sync::MutexGuard<'_, TaaPipeline> {
        self.taa_pipeline
            .lock()
            .expect("taa pipeline mutex poisoned")
    }

    /// Returns a mutable reference to the TAA pipeline.
    ///
    /// This is needed for TAA-specific operations like getting jitter offsets.
    #[must_use]
    pub fn taa_pipeline_mut(&self) -> std::sync::MutexGuard<'_, TaaPipeline> {
        self.taa_pipeline
            .lock()
            .expect("taa pipeline mutex poisoned")
    }

    /// Returns the current TAA jitter offset.
    ///
    /// This should be applied to the camera projection matrix before rendering.
    #[must_use]
    pub fn get_taa_jitter(&self) -> [f32; 2] {
        if matches!(self.mode, AAMode::TAA) {
            self.taa_pipeline
                .lock()
                .expect("taa pipeline mutex poisoned")
                .get_current_jitter()
        } else {
            [0.0, 0.0]
        }
    }

    /// Returns whether TAA is active.
    #[must_use]
    pub fn is_taa_active(&self) -> bool {
        matches!(self.mode, AAMode::TAA) && self.enabled
    }

    /// Returns whether FXAA is active.
    #[must_use]
    pub fn is_fxaa_active(&self) -> bool {
        matches!(self.mode, AAMode::FXAA) && self.enabled
    }
}

impl Node for AAPass {
    fn name(&self) -> &str {
        match self.mode {
            AAMode::TAA => "taa",
            AAMode::FXAA => "fxaa",
            AAMode::Off => "aa_off",
        }
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        // Get the LDR input (produced by tonemap pass when AA is enabled)
        // If ldr_output isn't available, tonemap is rendering directly to surface
        // so we skip AA processing
        let ldr_arc = match resources.get_texture(resources::LDR_OUTPUT) {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping AA pass: ldr_output not available (tonemap renders directly to surface)");
                return Ok(());
            }
        };
        let ldr_view: &wgpu::TextureView = &ldr_arc;

        // Get the surface output
        let surface_view = resources
            .surface_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("surface_view".into()))?;

        match self.mode {
            AAMode::FXAA => {
                // FXAA is a simple post-process
                self.fxaa_pipeline.render(
                    ctx.encoder,
                    ldr_view,
                    surface_view,
                    self.width,
                    self.height,
                    ctx.queue,
                    ctx.device,
                );
            }
            AAMode::TAA => {
                let depth_view = resources.get_texture(resources::DEPTH);
                let normal_view = resources.get_texture(resources::NORMALS);
                let motion_view = resources.get_texture(resources::MOTION_VECTORS);

                let mut taa_pipeline = self
                    .taa_pipeline
                    .lock()
                    .expect("taa pipeline mutex poisoned");
                if taa_pipeline.width() != self.width || taa_pipeline.height() != self.height {
                    taa_pipeline.resize(ctx.device, ctx.queue, self.width, self.height);
                }

                let resolved_view = taa_pipeline.render(
                    ctx.device,
                    ctx.encoder,
                    ctx.queue,
                    ldr_view,
                    depth_view.as_deref(),
                    normal_view.as_deref(),
                    motion_view.as_deref(),
                );

                self.blit_pipeline.blit(
                    ctx.encoder,
                    ctx.queue,
                    ctx.device,
                    resolved_view,
                    surface_view,
                );
            }
            AAMode::Off => {
                // Turned off at runtime: tone mapping still wrote to the
                // intermediate texture, so copy it to the surface.
                self.blit_pipeline
                    .blit(ctx.encoder, ctx.queue, ctx.device, ldr_view, surface_view);
            }
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        self.set_mode(settings.anti_aliasing);
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;

            // Recreate FXAA pipeline with new format (if needed)
            self.fxaa_pipeline = FxaaPipeline::new(device, self.surface_format, self.fxaa_settings);

            // TAA resize needs queue, so we can't do it here
            // The integration layer should handle TAA resize
        }
    }

    fn inputs(&self) -> Vec<&'static str> {
        match self.mode {
            AAMode::TAA => vec![resources::LDR_OUTPUT, resources::MOTION_VECTORS],
            AAMode::FXAA => vec![resources::LDR_OUTPUT],
            AAMode::Off => vec![],
        }
    }

    fn outputs(&self) -> Vec<&'static str> {
        // AA writes directly to surface (final output)
        vec![]
    }

    fn is_enabled(&self) -> bool {
        self.enabled && !matches!(self.mode, AAMode::Off)
    }
}

impl std::fmt::Debug for AAPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AAPass")
            .field("enabled", &self.enabled)
            .field("mode", &self.mode)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("surface_format", &self.surface_format)
            .field("fxaa_quality", &self.fxaa_settings.quality)
            .field("taa_enabled", &self.taa_settings.enabled)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aa_mode_conversion() {
        assert_eq!(AAMode::from(AntiAliasingMode::Off), AAMode::Off);
        assert_eq!(AAMode::from(AntiAliasingMode::FXAA), AAMode::FXAA);
        assert_eq!(AAMode::from(AntiAliasingMode::TAA), AAMode::TAA);
        assert_eq!(AAMode::from(AntiAliasingMode::SMAA), AAMode::FXAA);
        assert_eq!(
            AAMode::from(AntiAliasingMode::MSAA { samples: 4 }),
            AAMode::Off
        );
    }

    #[test]
    fn test_aa_mode_default() {
        assert_eq!(AAMode::default(), AAMode::FXAA);
    }

    #[test]
    fn test_aa_pass_inputs() {
        // Verify resource names
        assert_eq!(
            resources::LDR_OUTPUT,
            "ldr_output",
            "Input should be LDR output"
        );
        assert_eq!(
            resources::MOTION_VECTORS,
            "motion_vectors",
            "TAA input should include motion vectors"
        );
    }
}
