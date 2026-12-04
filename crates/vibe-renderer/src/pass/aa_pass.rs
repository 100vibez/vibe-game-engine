//! Smooths edges in the finished picture (FXAA), and brings it to the surface.
//!
//! Temporal anti-aliasing has a pass of its own, because it works on light and before tone
//! mapping: [`TemporalPass`](super::TemporalPass).

use wgpu::{Device, TextureFormat};

use crate::blit::BlitPipeline;
use crate::fxaa::{FxaaPipeline, FxaaSettings};
use crate::settings::{AntiAliasingMode, RenderSettings};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Anti-aliasing mode selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AAMode {
    /// No anti-aliasing.
    Off,
    /// Fast Approximate Anti-Aliasing.
    #[default]
    FXAA,
}

impl From<AntiAliasingMode> for AAMode {
    fn from(mode: AntiAliasingMode) -> Self {
        match mode {
            AntiAliasingMode::Off | AntiAliasingMode::MSAA { .. } | AntiAliasingMode::TAA => {
                AAMode::Off
            }
            AntiAliasingMode::FXAA | AntiAliasingMode::SMAA => AAMode::FXAA,
        }
    }
}

/// Smooths edges, or only copies the picture when that is off.
pub struct AAPass {
    /// Whether AA is enabled.
    enabled: bool,
    /// Current AA mode.
    mode: AAMode,
    /// FXAA pipeline.
    fxaa_pipeline: FxaaPipeline,
    /// For pictures that are not changed.
    blit_pipeline: BlitPipeline,
    /// FXAA settings.
    fxaa_settings: FxaaSettings,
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
    /// * `width` - Render target width
    /// * `height` - Render target height
    /// * `surface_format` - The surface/swapchain texture format
    /// * `mode` - Initial anti-aliasing mode
    #[must_use]
    pub fn new(
        device: &Device,
        width: u32,
        height: u32,
        surface_format: TextureFormat,
        mode: AntiAliasingMode,
    ) -> Self {
        let aa_mode = AAMode::from(mode);
        let fxaa_settings = FxaaSettings::default();

        let fxaa_pipeline = FxaaPipeline::new(device, surface_format, fxaa_settings);
        let mut blit_pipeline = BlitPipeline::new(device, surface_format);
        blit_pipeline.set_apply_tonemap(false);

        Self {
            enabled: true,
            mode: aa_mode,
            fxaa_pipeline,
            blit_pipeline,
            fxaa_settings,
            width,
            height,
            surface_format,
        }
    }

    /// Sets the anti-aliasing mode.
    pub fn set_mode(&mut self, mode: AntiAliasingMode) {
        self.mode = AAMode::from(mode);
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

    /// Returns the current FXAA settings.
    #[must_use]
    pub fn fxaa_settings(&self) -> &FxaaSettings {
        &self.fxaa_settings
    }

    /// Returns a reference to the FXAA pipeline.
    #[must_use]
    pub fn fxaa_pipeline(&self) -> &FxaaPipeline {
        &self.fxaa_pipeline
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
        }
    }

    fn inputs(&self) -> Vec<&'static str> {
        match self.mode {
            AAMode::FXAA => vec![resources::LDR_OUTPUT],
            AAMode::Off => vec![],
        }
    }

    fn outputs(&self) -> Vec<&'static str> {
        // AA writes directly to surface (final output)
        vec![]
    }

    fn is_enabled(&self) -> bool {
        // Without smoothing, the picture still has to be copied.
        self.enabled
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
        assert_eq!(AAMode::from(AntiAliasingMode::TAA), AAMode::Off);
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
    }
}
