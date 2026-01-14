//! Render settings and quality configuration.
//!
//! This module provides a comprehensive configuration system for the rendering
//! pipeline, allowing games to control quality settings, performance trade-offs,
//! and visual features.
//!
//! # Quality Presets
//!
//! The engine provides four quality presets (Low, Medium, High, Ultra) that
//! configure all settings appropriately. Games can also use Custom to mix
//! individual settings.
//!
//! # Example
//!
//! ```
//! use vibe_renderer::settings::{RenderSettings, QualityPreset};
//!
//! // Start with High preset
//! let mut settings = RenderSettings::default();
//! settings.apply_preset(QualityPreset::High);
//!
//! // Override specific settings
//! settings.resolution_scale = 1.5;
//! ```

use serde::{Deserialize, Serialize};

use crate::contact_shadows::ContactShadowSettings;
use crate::csm::CsmConfig;
use crate::ssr::SsrSettings;

/// Overall quality preset for render settings.
///
/// Selecting a preset configures all rendering subsystems to appropriate
/// quality levels. Use `Custom` when individual settings have been modified
/// from a preset's defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum QualityPreset {
    /// Minimal quality for integrated GPUs, older hardware, and web.
    Low,
    /// Balanced quality for mid-range hardware.
    #[default]
    Medium,
    /// High quality for gaming hardware.
    High,
    /// Maximum quality for high-end GPUs.
    Ultra,
    /// Individual settings differ from any preset.
    Custom,
}

/// Quality level for individual rendering features.
///
/// Maps to numeric values 0-3 for configuration files and GPU constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u8)]
pub enum QualityLevel {
    /// Minimal quality (0).
    Low = 0,
    /// Balanced quality (1).
    #[default]
    Medium = 1,
    /// High quality (2).
    High = 2,
    /// Maximum quality (3).
    Ultra = 3,
}

impl QualityLevel {
    /// Returns the numeric value of this quality level.
    #[must_use]
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Creates a quality level from a numeric value, clamping to valid range.
    #[must_use]
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Low,
            1 => Self::Medium,
            2 => Self::High,
            _ => Self::Ultra,
        }
    }
}

/// Anti-aliasing mode selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AntiAliasingMode {
    /// No anti-aliasing.
    Off,
    /// Fast approximate anti-aliasing (post-process).
    #[default]
    FXAA,
    /// Temporal anti-aliasing (uses motion vectors).
    TAA,
    /// Subpixel morphological anti-aliasing.
    SMAA,
    /// Multi-sample anti-aliasing with specified sample count.
    MSAA {
        /// Number of samples (typically 2, 4, or 8).
        samples: u8,
    },
}

/// Vertical sync mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VsyncMode {
    /// `VSync` disabled, uncapped framerate.
    Off,
    /// `VSync` enabled, caps to display refresh rate.
    #[default]
    On,
    /// Adaptive `VSync`: enabled when above target, disabled when below.
    Adaptive,
}

/// Tonemapping operator for HDR to SDR conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Tonemapping {
    /// No tonemapping (clamp only). Best for LDR content.
    #[default]
    None,
    /// Reinhard tonemapping.
    Reinhard,
    /// ACES filmic tonemapping (industry standard). Best for HDR content.
    ACES,
    /// Filmic tonemapping with shoulder and toe.
    Filmic,
    /// `AgX` tonemapping (modern alternative to ACES).
    AgX,
}

/// Ambient occlusion method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AmbientOcclusionMethod {
    /// Screen-space ambient occlusion.
    #[default]
    SSAO,
    /// Horizon-based ambient occlusion.
    HBAO,
    /// Ground-truth ambient occlusion.
    GTAO,
}

/// Shadow settings for the renderer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowSettings {
    /// Whether shadows are enabled.
    pub enabled: bool,
    /// Overall shadow quality level.
    pub quality: QualityLevel,
    /// Maximum distance from camera for shadow rendering.
    pub max_distance: f32,
    /// Number of cascades for cascaded shadow maps (1-4).
    pub cascade_count: u8,
    /// Shadow map resolution (e.g., 512, 1024, 2048, 4096).
    pub resolution: u32,
    /// Enable soft shadow filtering (PCF).
    pub soft_shadows: bool,
    /// Shadow bias to prevent shadow acne.
    pub bias: f32,
    /// Normal bias for shadow sampling.
    pub normal_bias: f32,
    /// Contact shadow settings for fine shadow detail.
    pub contact_shadows: ContactShadowSettings,
    /// Cascaded shadow map configuration.
    pub csm: CsmConfig,
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            quality: QualityLevel::Medium,
            max_distance: 50.0,
            cascade_count: 2,
            resolution: 1024,
            soft_shadows: true,
            bias: 0.005,
            normal_bias: 0.02,
            contact_shadows: ContactShadowSettings::default(),
            csm: CsmConfig::medium(),
        }
    }
}

/// Lighting system settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightingSettings {
    /// Overall lighting quality level.
    pub quality: QualityLevel,
    /// Maximum number of simultaneous lights.
    pub max_lights: u32,
    /// Enable Forward+ clustered lighting.
    pub clustered_forward: bool,
    /// Cluster grid dimensions (x, y, z slices).
    pub cluster_dimensions: (u8, u8, u8),
    /// Enable image-based lighting.
    pub ibl_enabled: bool,
    /// Maximum number of reflection probes.
    pub max_reflection_probes: u32,
}

impl Default for LightingSettings {
    fn default() -> Self {
        Self {
            quality: QualityLevel::Medium,
            max_lights: 64,
            clustered_forward: true,
            cluster_dimensions: (16, 9, 24),
            ibl_enabled: true,
            max_reflection_probes: 8,
        }
    }
}

/// Bloom effect settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BloomSettings {
    /// Whether bloom is enabled.
    pub enabled: bool,
    /// Bloom intensity multiplier.
    pub intensity: f32,
    /// Luminance threshold for bloom.
    pub threshold: f32,
    /// Soft knee for threshold transition.
    pub soft_knee: f32,
    /// Number of blur iterations.
    pub blur_passes: u8,
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            // Low intensity to avoid overwhelming the scene
            intensity: 0.04,
            // Higher threshold ensures only truly bright pixels bloom (HDR values > 1.0)
            threshold: 1.0,
            // Zero knee = hard threshold, no soft transition
            // This ensures pixels below threshold contribute NOTHING to bloom
            soft_knee: 0.0,
            blur_passes: 5,
        }
    }
}

/// Ambient occlusion settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AOSettings {
    /// Whether ambient occlusion is enabled.
    pub enabled: bool,
    /// AO algorithm to use.
    pub method: AmbientOcclusionMethod,
    /// Number of samples for AO calculation.
    pub samples: u8,
    /// AO effect radius in world units.
    pub radius: f32,
    /// AO intensity multiplier.
    pub intensity: f32,
    /// Power curve for AO falloff.
    pub power: f32,
}

impl Default for AOSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            method: AmbientOcclusionMethod::SSAO,
            samples: 16,
            radius: 0.5,
            intensity: 1.0,
            power: 2.0,
        }
    }
}

/// Color grading settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorGradingSettings {
    /// Whether color grading is enabled.
    pub enabled: bool,
    /// Exposure adjustment in EV.
    pub exposure: f32,
    /// Contrast adjustment (-1.0 to 1.0).
    pub contrast: f32,
    /// Saturation adjustment (-1.0 to 1.0).
    pub saturation: f32,
    /// Color temperature adjustment in Kelvin (1000-40000).
    pub temperature: f32,
    /// Tint adjustment (green-magenta, -1.0 to 1.0).
    pub tint: f32,
    /// Shadow color tint (RGB).
    pub shadows_color: [f32; 3],
    /// Midtone color tint (RGB).
    pub midtones_color: [f32; 3],
    /// Highlight color tint (RGB).
    pub highlights_color: [f32; 3],
}

impl Default for ColorGradingSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            exposure: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            temperature: 6500.0,
            tint: 0.0,
            shadows_color: [1.0, 1.0, 1.0],
            midtones_color: [1.0, 1.0, 1.0],
            highlights_color: [1.0, 1.0, 1.0],
        }
    }
}

/// Post-processing pipeline settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostProcessSettings {
    /// Whether post-processing is enabled.
    pub enabled: bool,
    /// Use HDR rendering (RGBA16F framebuffers).
    pub hdr: bool,
    /// Bloom effect settings.
    pub bloom: BloomSettings,
    /// Ambient occlusion settings.
    pub ambient_occlusion: AOSettings,
    /// Tonemapping operator.
    pub tonemapping: Tonemapping,
    /// Color grading settings.
    pub color_grading: ColorGradingSettings,
    /// Vignette intensity (0.0 = off, 1.0 = maximum).
    pub vignette_intensity: f32,
    /// Chromatic aberration intensity (0.0 = off).
    pub chromatic_aberration: f32,
    /// Film grain intensity (0.0 = off).
    pub film_grain: f32,
}

impl Default for PostProcessSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            hdr: true,
            bloom: BloomSettings::default(),
            ambient_occlusion: AOSettings::default(),
            tonemapping: Tonemapping::None,
            color_grading: ColorGradingSettings::default(),
            vignette_intensity: 0.0,
            chromatic_aberration: 0.0,
            film_grain: 0.0,
        }
    }
}

/// Texture quality settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureSettings {
    /// Overall texture quality level.
    pub quality: QualityLevel,
    /// Mipmap LOD bias (-2.0 to 2.0, negative = sharper).
    pub mip_bias: f32,
    /// Maximum anisotropic filtering level (1, 2, 4, 8, 16).
    pub anisotropic_filtering: u8,
    /// Maximum texture resolution (0 = unlimited).
    pub max_resolution: u32,
    /// Enable texture streaming for large textures.
    pub streaming_enabled: bool,
}

impl Default for TextureSettings {
    fn default() -> Self {
        Self {
            quality: QualityLevel::Medium,
            mip_bias: 0.0,
            anisotropic_filtering: 4,
            max_resolution: 0,
            streaming_enabled: true,
        }
    }
}

/// Visual effects settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectSettings {
    /// Overall effects quality level.
    pub quality: QualityLevel,
    /// Maximum particle count multiplier (0.0 to 1.0).
    pub particle_density: f32,
    /// Decal quality level.
    pub decal_quality: QualityLevel,
    /// Enable volumetric effects (fog, god rays).
    pub volumetrics_enabled: bool,
    /// Screen-space reflections configuration.
    pub ssr: SsrSettings,
    /// Motion blur enabled.
    pub motion_blur_enabled: bool,
    /// Motion blur sample count.
    pub motion_blur_samples: u8,
    /// Depth of field enabled.
    pub dof_enabled: bool,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            quality: QualityLevel::Medium,
            particle_density: 1.0,
            decal_quality: QualityLevel::Medium,
            volumetrics_enabled: false,
            ssr: SsrSettings::disabled(),
            motion_blur_enabled: false,
            motion_blur_samples: 8,
            dof_enabled: false,
        }
    }
}

/// Debug visualization modes for development.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DebugVisualization {
    /// No debug visualization.
    #[default]
    None,
    /// Visualize world-space normals.
    Normals,
    /// Visualize UV coordinates.
    UVs,
    /// Visualize albedo only.
    Albedo,
    /// Visualize metallic values.
    Metallic,
    /// Visualize roughness values.
    Roughness,
    /// Visualize ambient occlusion.
    AmbientOcclusion,
    /// Visualize depth buffer.
    Depth,
    /// Visualize HiZ pyramid mip 0 (override via `debug_hiz_mip`).
    HiZ,
    /// Visualize shadow cascades.
    ShadowCascades,
    /// Visualize shadow atlas depth.
    ShadowAtlas,
    /// Visualize light clusters (Forward+).
    LightClusters,
    /// Visualize light count per cluster.
    LightHeatmap,
    /// Visualize overdraw.
    Overdraw,
    /// Wireframe overlay.
    Wireframe,
}

/// Main render settings configuration.
///
/// This struct contains all configurable rendering options. Use `apply_preset`
/// to set all values to a consistent quality level, or modify individual
/// settings for custom configurations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderSettings {
    /// Overall quality preset. Set to `Custom` when individual settings are modified.
    pub preset: QualityPreset,

    /// Shadow rendering settings.
    pub shadows: ShadowSettings,

    /// Lighting system settings.
    pub lighting: LightingSettings,

    /// Post-processing pipeline settings.
    pub post_processing: PostProcessSettings,

    /// Anti-aliasing mode.
    pub anti_aliasing: AntiAliasingMode,

    /// Texture quality settings.
    pub textures: TextureSettings,

    /// Visual effects settings.
    pub effects: EffectSettings,

    /// Internal resolution scale (0.25 to 2.0).
    /// Values below 1.0 render at lower resolution and upscale.
    /// Values above 1.0 supersample for higher quality.
    pub resolution_scale: f32,

    /// Target framerate for adaptive quality. `None` means unlimited.
    pub target_framerate: Option<u32>,

    /// Vertical sync mode.
    pub vsync: VsyncMode,

    /// Debug visualization mode. `None` for normal rendering.
    pub debug_mode: Option<DebugVisualization>,
    /// HiZ debug mip level to display when `debug_mode` is `HiZ`.
    pub debug_hiz_mip: u32,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            preset: QualityPreset::Medium,
            shadows: ShadowSettings::default(),
            lighting: LightingSettings::default(),
            post_processing: PostProcessSettings::default(),
            anti_aliasing: AntiAliasingMode::FXAA,
            textures: TextureSettings::default(),
            effects: EffectSettings::default(),
            resolution_scale: 1.0,
            target_framerate: None,
            vsync: VsyncMode::On,
            debug_mode: None,
            debug_hiz_mip: 0,
        }
    }
}

impl RenderSettings {
    /// Creates render settings with the specified quality preset applied.
    #[must_use]
    pub fn with_preset(preset: QualityPreset) -> Self {
        let mut settings = Self::default();
        settings.apply_preset(preset);
        settings
    }

    /// Applies a quality preset, setting all values to appropriate levels.
    ///
    /// This overwrites all settings to match the preset's defaults.
    /// After calling this, `preset` will be set to the applied preset.
    pub fn apply_preset(&mut self, preset: QualityPreset) {
        self.preset = preset;

        match preset {
            QualityPreset::Low => self.apply_low_preset(),
            QualityPreset::Medium => self.apply_medium_preset(),
            QualityPreset::High => self.apply_high_preset(),
            QualityPreset::Ultra => self.apply_ultra_preset(),
            QualityPreset::Custom => {
                // Custom preset doesn't change settings
            }
        }
    }

    /// Returns the effective quality preset based on current settings.
    ///
    /// If settings have been modified from a preset, returns `Custom`.
    #[must_use]
    pub fn effective_preset(&self) -> QualityPreset {
        // Check if current settings match any preset
        let low = Self::with_preset(QualityPreset::Low);
        let medium = Self::with_preset(QualityPreset::Medium);
        let high = Self::with_preset(QualityPreset::High);
        let ultra = Self::with_preset(QualityPreset::Ultra);

        if self.matches_preset(&low) {
            QualityPreset::Low
        } else if self.matches_preset(&medium) {
            QualityPreset::Medium
        } else if self.matches_preset(&high) {
            QualityPreset::High
        } else if self.matches_preset(&ultra) {
            QualityPreset::Ultra
        } else {
            QualityPreset::Custom
        }
    }

    /// Checks if these settings match another settings instance (ignoring preset field).
    fn matches_preset(&self, other: &Self) -> bool {
        self.shadows == other.shadows
            && self.lighting == other.lighting
            && self.post_processing == other.post_processing
            && self.anti_aliasing == other.anti_aliasing
            && self.textures == other.textures
            && self.effects == other.effects
            && (self.resolution_scale - other.resolution_scale).abs() < f32::EPSILON
            && self.target_framerate == other.target_framerate
            && self.vsync == other.vsync
    }

    fn apply_low_preset(&mut self) {
        // Shadows: minimal
        self.shadows = ShadowSettings {
            enabled: true,
            quality: QualityLevel::Low,
            max_distance: 30.0,
            cascade_count: 1,
            resolution: 512,
            soft_shadows: false,
            bias: 0.005,
            normal_bias: 0.02,
            contact_shadows: ContactShadowSettings::from_quality(QualityLevel::Low),
            csm: CsmConfig::low(),
        };

        // Lighting: minimal
        self.lighting = LightingSettings {
            quality: QualityLevel::Low,
            max_lights: 16,
            clustered_forward: false,
            cluster_dimensions: (8, 4, 12),
            ibl_enabled: false,
            max_reflection_probes: 0,
        };

        // Post-processing: minimal
        self.post_processing = PostProcessSettings {
            enabled: true,
            hdr: false,
            bloom: BloomSettings {
                enabled: false,
                ..Default::default()
            },
            ambient_occlusion: AOSettings {
                enabled: false,
                ..Default::default()
            },
            tonemapping: Tonemapping::Reinhard,
            color_grading: ColorGradingSettings {
                enabled: false,
                ..Default::default()
            },
            vignette_intensity: 0.0,
            chromatic_aberration: 0.0,
            film_grain: 0.0,
        };

        // Anti-aliasing: off or FXAA
        self.anti_aliasing = AntiAliasingMode::Off;

        // Textures: low quality
        self.textures = TextureSettings {
            quality: QualityLevel::Low,
            mip_bias: 1.0,
            anisotropic_filtering: 1,
            max_resolution: 1024,
            streaming_enabled: true,
        };

        // Effects: minimal
        self.effects = EffectSettings {
            quality: QualityLevel::Low,
            particle_density: 0.5,
            decal_quality: QualityLevel::Low,
            volumetrics_enabled: false,
            ssr: SsrSettings::disabled(),
            motion_blur_enabled: false,
            motion_blur_samples: 4,
            dof_enabled: false,
        };

        self.resolution_scale = 1.0;
        self.target_framerate = Some(60);
        self.vsync = VsyncMode::On;
    }

    fn apply_medium_preset(&mut self) {
        // Shadows: balanced
        self.shadows = ShadowSettings {
            enabled: true,
            quality: QualityLevel::Medium,
            max_distance: 50.0,
            cascade_count: 2,
            resolution: 1024,
            soft_shadows: true,
            bias: 0.005,
            normal_bias: 0.02,
            contact_shadows: ContactShadowSettings::from_quality(QualityLevel::Medium),
            csm: CsmConfig::medium(),
        };

        // Lighting: balanced
        self.lighting = LightingSettings {
            quality: QualityLevel::Medium,
            max_lights: 64,
            clustered_forward: true,
            cluster_dimensions: (16, 9, 24),
            ibl_enabled: true,
            max_reflection_probes: 4,
        };

        // Post-processing: balanced
        self.post_processing = PostProcessSettings {
            enabled: true,
            hdr: true,
            bloom: BloomSettings {
                enabled: true,
                intensity: 0.04,
                threshold: 1.0,
                soft_knee: 0.0, // Hard threshold to avoid bloom on non-HDR content
                blur_passes: 4,
            },
            ambient_occlusion: AOSettings {
                enabled: true,
                method: AmbientOcclusionMethod::SSAO,
                samples: 8,
                radius: 0.5,
                intensity: 1.0,
                power: 2.0,
            },
            tonemapping: Tonemapping::None,
            color_grading: ColorGradingSettings::default(),
            vignette_intensity: 0.0,
            chromatic_aberration: 0.0,
            film_grain: 0.0,
        };

        // Anti-aliasing: FXAA
        self.anti_aliasing = AntiAliasingMode::FXAA;

        // Textures: medium quality
        self.textures = TextureSettings {
            quality: QualityLevel::Medium,
            mip_bias: 0.0,
            anisotropic_filtering: 4,
            max_resolution: 2048,
            streaming_enabled: true,
        };

        // Effects: balanced
        self.effects = EffectSettings {
            quality: QualityLevel::Medium,
            particle_density: 0.75,
            decal_quality: QualityLevel::Medium,
            volumetrics_enabled: false,
            ssr: SsrSettings::disabled(),
            motion_blur_enabled: false,
            motion_blur_samples: 8,
            dof_enabled: false,
        };

        self.resolution_scale = 1.0;
        self.target_framerate = Some(60);
        self.vsync = VsyncMode::On;
    }

    fn apply_high_preset(&mut self) {
        // Shadows: high quality
        self.shadows = ShadowSettings {
            enabled: true,
            quality: QualityLevel::High,
            max_distance: 100.0,
            cascade_count: 3,
            resolution: 2048,
            soft_shadows: true,
            bias: 0.005,
            normal_bias: 0.02,
            contact_shadows: ContactShadowSettings::from_quality(QualityLevel::High),
            csm: CsmConfig::high(),
        };

        // Lighting: high quality
        self.lighting = LightingSettings {
            quality: QualityLevel::High,
            max_lights: 128,
            clustered_forward: true,
            cluster_dimensions: (16, 9, 24),
            ibl_enabled: true,
            max_reflection_probes: 8,
        };

        // Post-processing: high quality
        self.post_processing = PostProcessSettings {
            enabled: true,
            hdr: true,
            bloom: BloomSettings {
                enabled: true,
                intensity: 0.04,
                threshold: 1.0,
                soft_knee: 0.0, // Hard threshold to avoid bloom on non-HDR content
                blur_passes: 5,
            },
            ambient_occlusion: AOSettings {
                enabled: true,
                method: AmbientOcclusionMethod::SSAO,
                samples: 16,
                radius: 0.5,
                intensity: 1.0,
                power: 2.0,
            },
            tonemapping: Tonemapping::None,
            color_grading: ColorGradingSettings::default(),
            vignette_intensity: 0.0,
            chromatic_aberration: 0.0,
            film_grain: 0.0,
        };

        // Anti-aliasing: TAA
        self.anti_aliasing = AntiAliasingMode::TAA;

        // Textures: high quality
        self.textures = TextureSettings {
            quality: QualityLevel::High,
            mip_bias: 0.0,
            anisotropic_filtering: 8,
            max_resolution: 4096,
            streaming_enabled: true,
        };

        // Effects: high quality
        self.effects = EffectSettings {
            quality: QualityLevel::High,
            particle_density: 1.0,
            decal_quality: QualityLevel::High,
            volumetrics_enabled: true,
            ssr: SsrSettings::medium(),
            motion_blur_enabled: false,
            motion_blur_samples: 8,
            dof_enabled: false,
        };

        self.resolution_scale = 1.0;
        self.target_framerate = None;
        self.vsync = VsyncMode::Adaptive;
    }

    fn apply_ultra_preset(&mut self) {
        // Shadows: maximum quality
        self.shadows = ShadowSettings {
            enabled: true,
            quality: QualityLevel::Ultra,
            max_distance: 150.0,
            cascade_count: 4,
            resolution: 4096,
            soft_shadows: true,
            bias: 0.005,
            normal_bias: 0.02,
            contact_shadows: ContactShadowSettings::from_quality(QualityLevel::Ultra),
            csm: CsmConfig::ultra(),
        };

        // Lighting: maximum quality
        self.lighting = LightingSettings {
            quality: QualityLevel::Ultra,
            max_lights: 256,
            clustered_forward: true,
            cluster_dimensions: (24, 12, 32),
            ibl_enabled: true,
            max_reflection_probes: 16,
        };

        // Post-processing: maximum quality
        self.post_processing = PostProcessSettings {
            enabled: true,
            hdr: true,
            bloom: BloomSettings {
                enabled: true,
                intensity: 0.04,
                threshold: 1.0,
                soft_knee: 0.0, // Hard threshold to avoid bloom on non-HDR content
                blur_passes: 6,
            },
            ambient_occlusion: AOSettings {
                enabled: true,
                method: AmbientOcclusionMethod::GTAO,
                samples: 32,
                radius: 0.5,
                intensity: 1.0,
                power: 2.0,
            },
            tonemapping: Tonemapping::None,
            color_grading: ColorGradingSettings::default(),
            vignette_intensity: 0.0,
            chromatic_aberration: 0.0,
            film_grain: 0.0,
        };

        // Anti-aliasing: TAA or high MSAA
        self.anti_aliasing = AntiAliasingMode::TAA;

        // Textures: maximum quality
        self.textures = TextureSettings {
            quality: QualityLevel::Ultra,
            mip_bias: -0.5,
            anisotropic_filtering: 16,
            max_resolution: 0, // Unlimited
            streaming_enabled: true,
        };

        // Effects: maximum quality
        self.effects = EffectSettings {
            quality: QualityLevel::Ultra,
            particle_density: 1.0,
            decal_quality: QualityLevel::Ultra,
            volumetrics_enabled: true,
            ssr: SsrSettings::high(),
            motion_blur_enabled: true,
            motion_blur_samples: 16,
            dof_enabled: true,
        };

        self.resolution_scale = 1.0;
        self.target_framerate = None;
        self.vsync = VsyncMode::Adaptive;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quality_level_conversion() {
        assert_eq!(QualityLevel::Low.as_u8(), 0);
        assert_eq!(QualityLevel::Medium.as_u8(), 1);
        assert_eq!(QualityLevel::High.as_u8(), 2);
        assert_eq!(QualityLevel::Ultra.as_u8(), 3);

        assert_eq!(QualityLevel::from_u8(0), QualityLevel::Low);
        assert_eq!(QualityLevel::from_u8(1), QualityLevel::Medium);
        assert_eq!(QualityLevel::from_u8(2), QualityLevel::High);
        assert_eq!(QualityLevel::from_u8(3), QualityLevel::Ultra);
        assert_eq!(QualityLevel::from_u8(255), QualityLevel::Ultra); // Clamps
    }

    #[test]
    fn test_default_settings() {
        let settings = RenderSettings::default();
        assert_eq!(settings.preset, QualityPreset::Medium);
        assert!(settings.shadows.enabled);
        assert!(settings.post_processing.enabled);
        assert_eq!(settings.resolution_scale, 1.0);
    }

    #[test]
    fn test_apply_preset() {
        let mut settings = RenderSettings::default();

        settings.apply_preset(QualityPreset::Low);
        assert_eq!(settings.preset, QualityPreset::Low);
        assert_eq!(settings.shadows.resolution, 512);
        assert!(!settings.post_processing.hdr);

        settings.apply_preset(QualityPreset::Ultra);
        assert_eq!(settings.preset, QualityPreset::Ultra);
        assert_eq!(settings.shadows.resolution, 4096);
        assert!(settings.post_processing.hdr);
    }

    #[test]
    fn test_with_preset() {
        let settings = RenderSettings::with_preset(QualityPreset::High);
        assert_eq!(settings.preset, QualityPreset::High);
        assert_eq!(settings.shadows.cascade_count, 3);
    }

    #[test]
    fn test_effective_preset() {
        let settings = RenderSettings::with_preset(QualityPreset::Medium);
        assert_eq!(settings.effective_preset(), QualityPreset::Medium);

        let mut modified = RenderSettings::with_preset(QualityPreset::Medium);
        modified.shadows.resolution = 9999;
        assert_eq!(modified.effective_preset(), QualityPreset::Custom);
    }

    #[test]
    fn test_serialization() {
        let settings = RenderSettings::with_preset(QualityPreset::High);
        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: RenderSettings =
            serde_json::from_str(&json).expect("Failed to deserialize");
        assert_eq!(settings, deserialized);
    }
}
