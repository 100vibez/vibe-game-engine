//! Runtime pipeline configuration for the render graph.
//!
//! This module defines the public configuration used to build and rebuild
//! the render graph at runtime. Configuration changes are validated and can
//! trigger graph recompilation.

use thiserror::Error;

use crate::bloom::BloomSettings;
use crate::contact_shadows::ContactShadowSettings;
use crate::csm::CsmConfig;
use crate::fxaa::FxaaSettings;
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

/// How solid objects are lit. Transparent ones are always lit when they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PipelineTemplate {
    /// Objects are lit when they are drawn.
    ForwardPlus,
    /// Objects draw their materials first, and all of them are lit at once afterwards. It
    /// is much faster with detailed models, and needs a little more memory.
    #[default]
    Deferred,
    /// The same as `ForwardPlus`.
    Hybrid,
}

/// Feature toggles for the render pipeline.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeatureToggles {
    pub shadows: bool,
    /// Short screen-space shadows where objects touch. Needs `shadows`.
    pub contact_shadows: bool,
    pub ssao: bool,
    /// Light from the sky as far as it reaches a place, and light that bounces. Without it,
    /// the sky lights everything, indoors as well.
    pub indirect_light: bool,
    pub ssr: bool,
    pub bloom: bool,
    /// Adapts the exposure to the brightness of the picture. See
    /// [`OutputSettings::auto_exposure`].
    pub auto_exposure: bool,
    /// Temporal anti-aliasing: mixes each frame with the ones before it.
    pub taa: bool,
    /// Smooths edges in the finished picture. With `taa` as well, the game starts with temporal
    /// anti-aliasing and can switch between the two while it runs.
    pub fxaa: bool,
    pub gpu_culling: bool,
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

/// The settings of all shadows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings {
    /// The cascades of the sun.
    pub cascades: CsmConfig,
    /// Size of each shadow map of a point or spot light.
    pub lamp_resolution: u32,
    /// Short shadows on the screen, where objects touch. `enabled` is set by
    /// `features.contact_shadows`.
    pub contact: ContactShadowSettings,
}

impl ShadowSettings {
    /// The settings of a quality tier.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        Self {
            cascades: tier.csm_config(),
            lamp_resolution: tier.local_shadow_resolution(),
            contact: ContactShadowSettings::default(),
        }
    }
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self::of(QualityTier::High)
    }
}

/// Output settings for the renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputSettings {
    pub scale: f32,
    pub hdr: bool,
    pub target_format: wgpu::TextureFormat,
    pub depth_format: wgpu::TextureFormat,
    /// Curve used to convert HDR colours for the display.
    pub tonemapping: Tonemapping,
    /// Exposure in stops. Each step doubles the brightness. With `auto_exposure`, it is added
    /// to the one that was found.
    pub exposure: f32,
    /// Limits and speed of the automatic exposure.
    pub auto_exposure: AutoExposure,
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
            hdr: true,
            target_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            depth_format: wgpu::TextureFormat::Depth32Float,
            tonemapping: Tonemapping::ACES,
            exposure: 0.0,
            auto_exposure: AutoExposure::default(),
        }
    }
}

/// Temporal rendering configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct TemporalSettings {
    pub enabled: bool,
    pub history_length: u32,
}

impl Default for TemporalSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            history_length: 2,
        }
    }
}

/// Render pipeline configuration used to build a render graph.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPipelineConfig {
    pub template: PipelineTemplate,
    /// Which features are on. A feature that is off costs nothing, whatever its settings say.
    pub features: FeatureToggles,
    /// Settings of the shadows. A quality tier gives a ready set: `ShadowSettings::of`.
    pub shadows: ShadowSettings,
    /// Settings of ambient occlusion. `QualityTier::ssao_settings` gives a ready set.
    /// `enabled` is set by `features.ssao`.
    pub ssao: SsaoSettings,
    /// Settings of reflections on the screen. `QualityTier::ssr_settings` gives a ready set.
    /// `enabled` is set by `features.ssr`, `jitter_enabled` by `features.taa` and
    /// `debug_mode` by `debug.ssr_debug_mode`.
    pub ssr: SsrSettings,
    /// Settings of bloom.
    pub bloom: BloomSettings,
    /// Settings of the fast smoothing of edges (FXAA).
    pub fxaa: FxaaSettings,
    pub output: OutputSettings,
    pub temporal: TemporalSettings,
    pub debug: DebugSettings,
}

impl Default for RenderPipelineConfig {
    fn default() -> Self {
        Self {
            template: PipelineTemplate::default(),
            features: FeatureToggles::default(),
            shadows: ShadowSettings::default(),
            ssao: QualityTier::Medium.ssao_settings(),
            ssr: QualityTier::Medium.ssr_settings(),
            bloom: BloomSettings::default(),
            fxaa: FxaaSettings::default(),
            output: OutputSettings::default(),
            temporal: TemporalSettings::default(),
            debug: DebugSettings::default(),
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
    #[error("history_length must be >= 2 when temporal is enabled")]
    InvalidHistoryLength,
}

impl RenderPipelineConfig {
    /// Returns the settings of reflections on the screen that follow from this configuration.
    #[must_use]
    pub fn ssr_settings(&self) -> SsrSettings {
        let mut settings = self.ssr;
        settings.enabled = self.features.ssr;
        settings.debug_mode = self.debug.ssr_debug_mode;
        settings.jitter_enabled = self.features.taa;
        settings
    }

    /// Validates the configuration for internal consistency.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.output.scale <= 0.0 {
            return Err(ConfigError::InvalidOutputScale);
        }

        if self.temporal.enabled && self.temporal.history_length < 2 {
            return Err(ConfigError::InvalidHistoryLength);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_zero_scale() {
        let mut config = RenderPipelineConfig::default();
        config.output.scale = 0.0;

        assert_eq!(config.validate(), Err(ConfigError::InvalidOutputScale));
    }

    #[test]
    fn validate_rejects_short_history() {
        let mut config = RenderPipelineConfig::default();
        config.temporal.enabled = true;
        config.temporal.history_length = 1;

        assert_eq!(config.validate(), Err(ConfigError::InvalidHistoryLength));
    }

    #[test]
    fn validate_accepts_default() {
        let config = RenderPipelineConfig::default();
        assert_eq!(config.validate(), Ok(()));
    }
}
