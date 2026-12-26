//! Smooths edges in the finished picture (FXAA), and brings it to the surface.
//!
//! Temporal anti-aliasing has a pass of its own, because it works on light and before tone
//! mapping: [`TemporalPass`](super::TemporalPass).

use wgpu::{Device, TextureFormat};

use crate::film::FilmOfPass;
use crate::fxaa::{FxaaPipeline, FxaaSettings};
use crate::pipeline_config::AntiAliasingMode;
use crate::rounding::{Dithering, LastRounding};

use super::node::{Node, NodeContext, NodeError, PassResources};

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
            AntiAliasingMode::Off | AntiAliasingMode::TAA => AAMode::Off,
            AntiAliasingMode::FXAA => AAMode::FXAA,
        }
    }
}

/// Takes the tone mapped picture, which holds light, to the display: smooths its edges, or
/// leaves them when that is off, adds the film grain, and rounds the picture to the steps of
/// the display, once, with the noise before (REQ-RND-108).
pub struct AAPass {
    /// Current AA mode.
    mode: AAMode,
    /// FXAA pipeline.
    fxaa_pipeline: FxaaPipeline,
    /// The same without smoothing, for a pass whose smoothing can be turned off.
    unsmoothed: Option<FxaaPipeline>,
    /// FXAA settings.
    fxaa_settings: FxaaSettings,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
    /// Surface format.
    surface_format: TextureFormat,
    /// The film that the pass draws with: only the grain is read.
    film: FilmOfPass,
    /// The noise before the rounding to the steps of the display.
    rounding: LastRounding,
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
    /// * `fxaa_settings` - Settings of FXAA
    #[must_use]
    pub fn new(
        device: &Device,
        width: u32,
        height: u32,
        surface_format: TextureFormat,
        mode: AntiAliasingMode,
        fxaa_settings: FxaaSettings,
    ) -> Self {
        let size = (width, height);
        let film = FilmOfPass::default();
        let fast = (AntiAliasingMode::FXAA, fxaa_settings);
        let mut pass = Self::with_film(device, size, surface_format, fast, film.clone());
        let unsmoothed = ("fs_unsmoothed", &film);
        let unsmoothed = FxaaPipeline::with_film(device, surface_format, fxaa_settings, unsmoothed);
        pass.unsmoothed = Some(unsmoothed);
        pass.set_mode(mode);
        pass
    }

    /// The same with the grain of `film`, for a mode that does not change.
    pub(crate) fn with_film(
        device: &Device,
        (width, height): (u32, u32),
        surface_format: TextureFormat,
        (mode, fxaa_settings): (AntiAliasingMode, FxaaSettings),
        film: FilmOfPass,
    ) -> Self {
        let aa_mode = AAMode::from(mode);
        let entry = match aa_mode {
            AAMode::Off => "fs_unsmoothed",
            AAMode::FXAA => "fs_main",
        };
        let fxaa_pipeline =
            FxaaPipeline::with_film(device, surface_format, fxaa_settings, (entry, &film));
        Self {
            mode: aa_mode,
            fxaa_pipeline,
            unsmoothed: None,
            fxaa_settings,
            width,
            height,
            surface_format,
            film,
            rounding: LastRounding::new(device, surface_format),
        }
    }

    /// Chooses the noise that the picture gets before it is rounded to the steps of the
    /// display. A new pass has the one that a project has by default.
    pub fn set_dithering(&mut self, noise: Dithering) {
        self.rounding.set(noise);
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
}

impl Node for AAPass {
    fn name(&self) -> &str {
        match self.mode {
            AAMode::FXAA => "fxaa",
            AAMode::Off => "aa_off",
        }
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        // The tone mapped picture. Without it, tone mapping draws to the display itself and
        // this pass has nothing to do.
        let ldr_arc = match resources.targets.ldr_output.clone() {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping AA pass: ldr_output not available (tonemap renders directly to surface)");
                return Ok(());
            }
        };
        let ldr_view: &wgpu::TextureView = &ldr_arc;

        // Get the surface output
        let surface_view = resources
            .targets
            .surface
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("surface_view".into()))?;

        // The texture holds light, on every display.
        let grain = self.film.grain_group(ctx, resources, self.height)?;
        let to_display = self.rounding.group(ctx, resources.frame_index);
        // One full-screen triangle. A pass that was made without smoothing has only that form.
        let pipeline = match (self.mode, &self.unsmoothed) {
            (AAMode::Off, Some(unsmoothed)) => unsmoothed,
            (AAMode::FXAA | AAMode::Off, _) => &self.fxaa_pipeline,
        };
        pipeline.render(
            ctx.encoder,
            ldr_view,
            surface_view,
            self.width,
            self.height,
            ctx.queue,
            ctx.bind_groups,
            (&to_display, grain.as_ref()),
        );

        Ok(())
    }
}

impl std::fmt::Debug for AAPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AAPass")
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
    }

    #[test]
    fn test_aa_mode_default() {
        assert_eq!(AAMode::default(), AAMode::FXAA);
    }
}
