//! Runtime pipeline configuration for the render graph.
//!
//! This module defines the public configuration used to build and rebuild
//! the render graph at runtime. Configuration changes are validated and can
//! trigger graph recompilation.

use thiserror::Error;

use crate::csm::CsmConfig;
use crate::game_feature::Added;
use crate::slots::{
    Bloom, ContactShadows, Exposure, IndirectLight, LampShadows, Occlusion, Reflections, Smoothing,
    SunShadows, Surface, Transparent,
};
use crate::ssao::SsaoSettings;
use crate::ssr::SsrSettings;

/// The curve that turns the light of the picture into colours for the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Tonemapping {
    /// No curve: light above 1 is cut off.
    #[default]
    None,
    /// Reinhard.
    Reinhard,
    /// ACES, as films use it.
    ACES,
    /// Filmic, with a shoulder and a toe.
    Filmic,
    /// `AgX`, which keeps bright colours from turning to another hue.
    AgX,
}

/// How edges are smoothed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AntiAliasingMode {
    /// Not at all.
    Off,
    /// In the finished picture.
    #[default]
    FXAA,
    /// By mixing each frame with the ones before it.
    TAA,
}

/// A picture that shows a part of the renderer's work in place of the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DebugVisualization {
    /// The distance of each pixel.
    Depth,
    /// One level of the depth pyramid.
    HiZ,
    /// Which shadow cascade covers each pixel.
    ShadowCascades,
    /// The shadow maps of the sun.
    ShadowAtlas,
    /// How often each pixel is drawn.
    Overdraw,
}

/// Quality tiers for major features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTier {
    Low,
    Medium,
    High,
    Ultra,
}

impl QualityTier {
    /// Returns the cascaded shadow map settings for this tier.
    #[must_use]
    pub fn csm_config(self) -> CsmConfig {
        match self {
            Self::Low => CsmConfig::low(),
            Self::Medium => CsmConfig::medium(),
            Self::High => CsmConfig::high(),
            Self::Ultra => CsmConfig::ultra(),
        }
    }
}

impl QualityTier {
    /// Returns the size of each point and spot light shadow map for this tier.
    #[must_use]
    pub fn local_shadow_resolution(self) -> u32 {
        match self {
            Self::Low => 512,
            Self::Medium | Self::High => 1024,
            Self::Ultra => 2048,
        }
    }

    /// Returns the settings of reflections on the screen for this tier.
    #[must_use]
    pub fn ssr_settings(self) -> SsrSettings {
        match self {
            Self::Low => SsrSettings::low(),
            Self::Medium => SsrSettings::medium(),
            Self::High => SsrSettings::high(),
            Self::Ultra => SsrSettings::ultra(),
        }
    }

    /// Returns the ambient occlusion settings for this tier.
    #[must_use]
    pub fn ssao_settings(self) -> SsaoSettings {
        match self {
            Self::Low => SsaoSettings::low_quality(),
            Self::Medium => SsaoSettings::medium_quality(),
            Self::High | Self::Ultra => SsaoSettings::high_quality(),
        }
    }
}

impl Default for QualityTier {
    fn default() -> Self {
        Self::High
    }
}

/// Output settings for the renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputSettings {
    pub scale: f32,
    pub depth_format: wgpu::TextureFormat,
    /// Exposure in stops. Each step doubles the brightness. With [`Exposure::Adapting`], it is
    /// added to the one that was found.
    pub exposure: f32,
}

/// How the exposure follows the brightness of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoExposure {
    /// Smallest exposure in stops, for bright pictures.
    pub lowest: f32,
    /// Largest exposure in stops, for dark pictures. Dark places stay dark if it is small.
    pub highest: f32,
    /// How fast the eye gets used to more light. At 1, two thirds of the way take a second,
    /// and at 2 half as long.
    pub speed_to_bright: f32,
    /// How fast the eye gets used to the dark.
    pub speed_to_dark: f32,
}

impl Default for AutoExposure {
    fn default() -> Self {
        Self {
            lowest: -8.0,
            highest: 4.0,
            speed_to_bright: 3.0,
            speed_to_dark: 1.0,
        }
    }
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            depth_format: wgpu::TextureFormat::Depth32Float,
            exposure: 0.0,
        }
    }
}

/// The configuration of the renderer: one setting for each slot of the frame, and the output.
///
/// Each slot holds one of the engine's versions of its job, with the settings of that version.
/// [`RenderConfig::default`] is the frame that a game gets without saying anything.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderConfig {
    /// The shadows of the sun.
    pub sun_shadows: SunShadows,
    /// The shadows of point and spot lights.
    pub lamp_shadows: LampShadows,
    /// Light that arrives from around a place.
    pub indirect_light: IndirectLight,
    /// How solid objects are lit.
    pub surface: Surface,
    /// Ambient occlusion.
    pub occlusion: Occlusion,
    /// Short shadows where objects touch.
    pub contact_shadows: ContactShadows,
    /// Reflections in smooth surfaces.
    pub reflections: Reflections,
    /// Objects that show what is behind them.
    pub transparent: Transparent,
    /// How edges are smoothed.
    pub smoothing: Smoothing,
    /// How bright the picture is made.
    pub exposure: Exposure,
    /// A glow around bright parts.
    pub bloom: Bloom,
    /// The curve that turns the light of the picture into colours for the display.
    pub tonemapping: Tonemapping,
    pub output: OutputSettings,
    pub debug: DebugSettings,
    /// The features of the game, each at its point of the frame.
    pub added: Vec<Added>,
}

impl Default for RenderConfig {
    /// The default frame: solid objects lit afterwards, transparent objects, and ACES. Every
    /// other slot is "none", "sky only" or "fixed".
    fn default() -> Self {
        Self {
            sun_shadows: SunShadows::None,
            lamp_shadows: LampShadows::None,
            indirect_light: IndirectLight::SkyOnly,
            surface: Surface::Deferred,
            occlusion: Occlusion::None,
            contact_shadows: ContactShadows::None,
            reflections: Reflections::SkyOnly,
            transparent: Transparent::SortedBlended,
            smoothing: Smoothing::None,
            exposure: Exposure::Fixed,
            bloom: Bloom::None,
            tonemapping: Tonemapping::ACES,
            output: OutputSettings::default(),
            debug: DebugSettings::default(),
            added: Vec::new(),
        }
    }
}

/// Debugging configuration for pipeline build.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugSettings {
    pub mode: Option<DebugVisualization>,
    pub hiz_mip: u32,
    pub ssr_debug_mode: u32,
    /// Replaces the sky by one that is equally bright in all directions, for
    /// checking the light model. 0 gives no light from the sky. The background
    /// is black.
    pub uniform_sky: Option<f32>,
}

impl Default for DebugSettings {
    fn default() -> Self {
        Self {
            mode: None,
            hiz_mip: 0,
            ssr_debug_mode: 0,
            uniform_sky: None,
        }
    }
}

/// Validation errors for pipeline configuration.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConfigError {
    #[error("output scale must be > 0")]
    InvalidOutputScale,
}

impl RenderConfig {
    /// The settings of reflections on the screen, if they are chosen, with what follows from
    /// the rest of the configuration.
    #[must_use]
    pub fn ssr_settings(&self) -> Option<SsrSettings> {
        let Reflections::ScreenSpace(mut settings) = self.reflections else {
            return None;
        };
        settings.debug_mode = self.debug.ssr_debug_mode;
        settings.jitter_enabled = self.smoothing == Smoothing::Temporal;
        Some(settings)
    }

    /// How edges are smoothed, as the passes name it.
    #[must_use]
    pub fn anti_aliasing(&self) -> AntiAliasingMode {
        match self.smoothing {
            Smoothing::Temporal => AntiAliasingMode::TAA,
            Smoothing::Fast(_) => AntiAliasingMode::FXAA,
            Smoothing::None => AntiAliasingMode::Off,
        }
    }

    /// Validates the configuration for internal consistency.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.output.scale <= 0.0 {
            return Err(ConfigError::InvalidOutputScale);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_zero_scale() {
        let mut config = RenderConfig::default();
        config.output.scale = 0.0;

        assert_eq!(config.validate(), Err(ConfigError::InvalidOutputScale));
    }

    #[test]
    fn validate_accepts_default() {
        let config = RenderConfig::default();
        assert_eq!(config.validate(), Ok(()));
    }
}
