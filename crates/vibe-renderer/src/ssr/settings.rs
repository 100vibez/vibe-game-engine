//! SSR configuration settings.

use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_SSR_MAX_DISTANCE, DEFAULT_SSR_MAX_STEPS, DEFAULT_SSR_REFINEMENT_STEPS,
    DEFAULT_SSR_THICKNESS,
};

/// Configuration settings for Screen-Space Reflections.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SsrSettings {
    /// Enable SSR rendering.
    pub enabled: bool,

    /// Maximum ray distance in world units.
    /// Rays beyond this distance will fall back to IBL.
    pub max_distance: f32,

    /// Thickness threshold for hit detection.
    /// Smaller values are more accurate but may cause holes.
    pub thickness: f32,

    /// Maximum number of ray march steps.
    /// More steps = better quality but slower.
    pub max_steps: u32,

    /// Number of binary search refinement steps after initial hit.
    /// Improves hit precision at minimal cost.
    pub refinement_steps: u32,

    /// Render at half resolution for better performance.
    /// Results are upscaled during resolve.
    pub half_resolution: bool,

    /// Enable temporal jittering for TAA integration.
    /// Distributes ray origins over multiple frames for smoother results.
    pub jitter_enabled: bool,

    /// Roughness threshold above which SSR is disabled.
    /// Very rough surfaces don't benefit from SSR.
    pub roughness_threshold: f32,

    /// Fade distance at screen edges.
    /// Prevents artifacts from rays going off-screen.
    pub edge_fade_distance: f32,

    /// Intensity multiplier for SSR contribution.
    pub intensity: f32,

    /// Debug visualization mode for SSR resolve.
    /// 0 = off, 1 = mask, 2 = hit_uv, 3 = hit_depth
    pub debug_mode: u32,
}

impl Default for SsrSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_distance: DEFAULT_SSR_MAX_DISTANCE,
            thickness: DEFAULT_SSR_THICKNESS,
            max_steps: DEFAULT_SSR_MAX_STEPS,
            refinement_steps: DEFAULT_SSR_REFINEMENT_STEPS,
            half_resolution: true,
            jitter_enabled: true,
            roughness_threshold: 0.5,
            edge_fade_distance: 0.1,
            intensity: 1.0,
            debug_mode: 0,
        }
    }
}

impl SsrSettings {
    /// Creates disabled SSR settings.
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Creates low-quality SSR settings for better performance.
    pub fn low() -> Self {
        Self {
            max_steps: 32,
            refinement_steps: 4,
            half_resolution: true,
            roughness_threshold: 0.3,
            ..Default::default()
        }
    }

    /// Creates medium-quality SSR settings (default).
    pub fn medium() -> Self {
        Self::default()
    }

    /// Creates high-quality SSR settings.
    pub fn high() -> Self {
        Self {
            max_steps: 96,
            refinement_steps: 12,
            half_resolution: false,
            roughness_threshold: 0.6,
            thickness: 0.5,
            ..Default::default()
        }
    }

    /// Creates ultra-quality SSR settings.
    pub fn ultra() -> Self {
        Self {
            max_steps: 128,
            refinement_steps: 16,
            half_resolution: false,
            roughness_threshold: 0.7,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_settings_default() {
        let settings = SsrSettings::default();
        assert!(settings.enabled);
        assert_eq!(settings.max_steps, DEFAULT_SSR_MAX_STEPS);
        assert!(settings.half_resolution);
        assert!(settings.jitter_enabled);
    }

    #[test]
    fn test_ssr_settings_disabled() {
        let settings = SsrSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    fn test_ssr_quality_presets() {
        let low = SsrSettings::low();
        let medium = SsrSettings::medium();
        let high = SsrSettings::high();
        let ultra = SsrSettings::ultra();

        // Steps should increase with quality
        assert!(low.max_steps < medium.max_steps);
        assert!(medium.max_steps < high.max_steps);
        assert!(high.max_steps <= ultra.max_steps);

        // Low/medium use half-res, high/ultra use full-res
        assert!(low.half_resolution);
        assert!(medium.half_resolution);
        assert!(!high.half_resolution);
        assert!(!ultra.half_resolution);
    }
}
