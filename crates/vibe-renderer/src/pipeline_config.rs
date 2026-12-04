//! Runtime pipeline configuration for the render graph.
//!
//! This module defines the public configuration used to build and rebuild
//! the render graph at runtime. Configuration changes are validated and can
//! trigger graph recompilation.

use thiserror::Error;

use crate::csm::CsmConfig;
use crate::settings::{DebugVisualization, Tonemapping};
use crate::ssao::SsaoSettings;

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
    pub taa: bool,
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

/// Per-feature quality settings.
#[derive(Debug, Clone, PartialEq)]
pub struct QualitySettings {
    pub shadows: QualityTier,
    pub ssao: QualityTier,
    pub ssr: QualityTier,
    pub post_process: QualityTier,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self {
            shadows: QualityTier::High,
            ssao: QualityTier::Medium,
            ssr: QualityTier::Medium,
            post_process: QualityTier::High,
        }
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
    /// Exposure in stops. Each step doubles the brightness.
    pub exposure: f32,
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
    pub features: FeatureToggles,
    pub quality: QualitySettings,
    pub output: OutputSettings,
    pub temporal: TemporalSettings,
    pub debug: DebugSettings,
}

impl Default for RenderPipelineConfig {
    fn default() -> Self {
        Self {
            template: PipelineTemplate::default(),
            features: FeatureToggles::default(),
            quality: QualitySettings::default(),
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
    /// is black. Read once, when the renderer is created.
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
    #[error("taa and fxaa are mutually exclusive")]
    ConflictingAntiAliasing,
}

impl RenderPipelineConfig {
    /// Returns a normalized configuration that enforces internal invariants.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        if self.features.taa {
            self.features.fxaa = false;
        }
        self
    }

    /// Validates the configuration for internal consistency.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.output.scale <= 0.0 {
            return Err(ConfigError::InvalidOutputScale);
        }

        if self.temporal.enabled && self.temporal.history_length < 2 {
            return Err(ConfigError::InvalidHistoryLength);
        }

        if self.features.taa && self.features.fxaa {
            return Err(ConfigError::ConflictingAntiAliasing);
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
    fn validate_rejects_conflicting_aa() {
        let mut config = RenderPipelineConfig::default();
        config.features.taa = true;
        config.features.fxaa = true;

        assert_eq!(config.validate(), Err(ConfigError::ConflictingAntiAliasing));
    }

    #[test]
    fn validate_accepts_default() {
        let config = RenderPipelineConfig::default();
        assert_eq!(config.validate(), Ok(()));
    }
}
