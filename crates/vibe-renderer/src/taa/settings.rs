//! TAA configuration settings and presets.
//!
//! This module contains the [`TaaSettings`] struct for configuring temporal
//! anti-aliasing behavior, along with quality presets and builder methods.

use serde::{Deserialize, Serialize};

// =============================================================================
// AAA-Style TAA Default Parameters
// Based on production implementations (UE, RE Engine, id Tech)
// =============================================================================

/// Default number of jitter samples (Halton sequence length).
pub const DEFAULT_JITTER_SAMPLES: u32 = 8;

/// Minimum feedback (history weight) when confidence is low.
/// Lower value = more responsive to changes, less ghosting.
pub const DEFAULT_FEEDBACK_MIN: f32 = 0.05;

/// Maximum feedback (history weight) when confidence is high.
/// Higher value = more temporal stability, slower convergence.
pub const DEFAULT_FEEDBACK_MAX: f32 = 0.95;

/// Motion sensitivity - controls how fast feedback drops with velocity.
/// Higher = reject history faster on motion (less smearing).
pub const DEFAULT_MOTION_SENSITIVITY: f32 = 0.10;

/// Reactive mask scale - multiplier for reactive mask values.
/// Higher = stronger response to reactive areas (particles, transparents).
pub const DEFAULT_REACTIVE_SCALE: f32 = 1.0;

/// Relative depth rejection threshold.
/// Pixels with depth difference > (`curr_depth` * this) are disoccluded.
pub const DEFAULT_DEPTH_REJECT_REL: f32 = 0.01;

/// Absolute depth rejection threshold (world units or linear depth).
/// Ensures small depths still have reasonable threshold.
pub const DEFAULT_DEPTH_REJECT_ABS: f32 = 0.001;

/// Minimum normal dot product for history acceptance.
/// Below this = surface changed = reduce history trust.
pub const DEFAULT_NORMAL_DOT_MIN: f32 = 0.80;

/// Luma difference scale for confidence.
/// Higher = more sensitive to brightness changes (reduces highlight trails).
pub const DEFAULT_LUMA_DIFF_SCALE: f32 = 2.0;

/// Neighborhood variance clip factor (gamma).
/// Higher = more permissive = more history preserved = potentially more ghosting.
pub const DEFAULT_CLIP_K: f32 = 1.25;

/// History moments clip factor.
/// Higher = more permissive temporal variance bounds.
pub const DEFAULT_CLIP_K_HIST: f32 = 1.75;

// Legacy constants for backward compatibility
/// Default feedback factor (legacy - use `feedback_min/max` instead).
pub const DEFAULT_FEEDBACK_FACTOR: f32 = 0.9;

/// Default variance gamma (legacy - use `clip_k` instead).
pub const DEFAULT_VARIANCE_GAMMA: f32 = 1.25;

/// TAA configuration settings.
///
/// These settings control the behavior of the temporal anti-aliasing algorithm.
/// Based on AAA-grade implementations (Unreal Engine, RE Engine, id Tech).
///
/// # Algorithm Overview
///
/// TAA works by accumulating samples over multiple frames with sub-pixel jittering.
/// The key to quality is balancing temporal stability (via history accumulation)
/// against ghosting (via disocclusion detection and adaptive feedback).
///
/// # Default Values
///
/// Default settings are tuned for a balance of quality and responsiveness:
/// - `feedback_min/max`: 0.05 / 0.95 (adaptive blending range)
/// - `motion_sensitivity`: 0.10 (moderate motion rejection)
/// - `clip_k`: 1.25 (variance clipping permissiveness)
///
/// # Quality Presets
///
/// - `TaaSettings::default()` - Balanced quality/performance
/// - `TaaSettings::quality()` - Maximum quality, higher feedback
/// - `TaaSettings::performance()` - Faster convergence, lower feedback
///
/// # Customization Tips
///
/// - **Ghosting**: Lower `feedback_max`, increase `motion_sensitivity`, lower `clip_k`
/// - **Flickering**: Increase `feedback_min`, increase `clip_k`
/// - **Edge trails**: Lower `depth_reject_rel`, lower `normal_dot_min`
/// - **Highlight smearing**: Increase `luma_diff_scale`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaaSettings {
    /// Whether TAA is enabled.
    pub enabled: bool,

    /// Number of jitter samples in the Halton sequence.
    /// Common values: 8, 16, 32. More samples = better coverage but slower convergence.
    pub jitter_samples: u32,

    // =========================================================================
    // Adaptive Feedback Control
    // =========================================================================
    /// Minimum feedback (history weight) when confidence is low.
    /// Range: 0.0-1.0. Lower = more responsive, less ghosting on changes.
    pub feedback_min: f32,

    /// Maximum feedback (history weight) when confidence is high.
    /// Range: 0.0-1.0. Higher = more stable, slower convergence.
    pub feedback_max: f32,

    /// Motion sensitivity - how fast feedback drops with velocity.
    /// Range: 0.0-1.0. Higher = reject history faster on motion (less smearing).
    pub motion_sensitivity: f32,

    /// Reactive mask scale - multiplier for reactive mask values.
    /// Range: 0.0-2.0. Higher = stronger response to particles/transparents.
    pub reactive_scale: f32,

    // =========================================================================
    // Disocclusion Detection
    // =========================================================================
    /// Relative depth rejection threshold.
    /// Pixels with depth difference > (`curr_depth` * this) are considered disoccluded.
    /// Range: 0.001-0.1. Lower = more aggressive rejection.
    pub depth_reject_rel: f32,

    /// Absolute depth rejection threshold.
    /// Ensures small depths still have reasonable threshold.
    /// Range: 0.0001-0.01. Lower = more aggressive rejection.
    pub depth_reject_abs: f32,

    /// Minimum normal dot product for history acceptance.
    /// Below this threshold, surface is considered changed.
    /// Range: 0.5-0.95. Higher = more aggressive rejection.
    pub normal_dot_min: f32,

    // =========================================================================
    // Variance Clipping
    // =========================================================================
    /// Neighborhood variance clip factor (gamma).
    /// Controls how permissive the AABB clipping is.
    /// Range: 0.5-2.0. Higher = more history preserved, potentially more ghosting.
    pub clip_k: f32,

    /// History moments clip factor.
    /// Controls temporal variance bounds from E[Y], E[Y^2].
    /// Range: 1.0-3.0. Higher = more permissive temporal bounds.
    pub clip_k_hist: f32,

    /// Luma difference scale for confidence calculation.
    /// Higher = more sensitive to brightness changes (reduces highlight trails).
    /// Range: 0.5-5.0.
    pub luma_diff_scale: f32,

    // =========================================================================
    // HDR / Exposure
    // =========================================================================
    /// Exposure ratio for history compensation (`prev_exposure` / `curr_exposure`).
    /// Set to 1.0 if not using pre-exposure pipeline.
    pub exposure_ratio: f32,
}

impl Default for TaaSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            jitter_samples: DEFAULT_JITTER_SAMPLES,
            // Adaptive feedback
            feedback_min: DEFAULT_FEEDBACK_MIN,
            feedback_max: DEFAULT_FEEDBACK_MAX,
            motion_sensitivity: DEFAULT_MOTION_SENSITIVITY,
            reactive_scale: DEFAULT_REACTIVE_SCALE,
            // Disocclusion
            depth_reject_rel: DEFAULT_DEPTH_REJECT_REL,
            depth_reject_abs: DEFAULT_DEPTH_REJECT_ABS,
            normal_dot_min: DEFAULT_NORMAL_DOT_MIN,
            // Variance clipping
            clip_k: DEFAULT_CLIP_K,
            clip_k_hist: DEFAULT_CLIP_K_HIST,
            luma_diff_scale: DEFAULT_LUMA_DIFF_SCALE,
            // HDR
            exposure_ratio: 1.0,
        }
    }
}

impl TaaSettings {
    /// Creates TAA settings with the effect disabled.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Creates TAA settings optimized for maximum quality.
    ///
    /// - Higher feedback range for more temporal stability
    /// - More permissive variance clipping
    /// - Lower motion sensitivity (allows more history)
    /// - Best for static or slow-moving scenes
    #[must_use]
    pub fn quality() -> Self {
        Self {
            enabled: true,
            jitter_samples: 16,
            feedback_min: 0.03,
            feedback_max: 0.97,
            motion_sensitivity: 0.05,
            reactive_scale: 1.0,
            depth_reject_rel: 0.01,
            depth_reject_abs: 0.001,
            normal_dot_min: 0.85,
            clip_k: 1.5,
            clip_k_hist: 2.0,
            luma_diff_scale: 1.5,
            exposure_ratio: 1.0,
        }
    }

    /// Creates TAA settings optimized for performance and responsiveness.
    ///
    /// - Lower feedback for faster convergence
    /// - Tighter variance clipping (less ghosting)
    /// - Higher motion sensitivity
    /// - Best for fast-paced games
    #[must_use]
    pub fn performance() -> Self {
        Self {
            enabled: true,
            jitter_samples: 4,
            feedback_min: 0.10,
            feedback_max: 0.85,
            motion_sensitivity: 0.20,
            reactive_scale: 1.5,
            depth_reject_rel: 0.02,
            depth_reject_abs: 0.002,
            normal_dot_min: 0.70,
            clip_k: 1.0,
            clip_k_hist: 1.5,
            luma_diff_scale: 3.0,
            exposure_ratio: 1.0,
        }
    }

    /// Creates TAA settings tuned for minimal ghosting.
    ///
    /// Aggressive rejection settings to minimize ghosting artifacts
    /// at the cost of some temporal stability.
    #[must_use]
    pub fn anti_ghosting() -> Self {
        Self {
            enabled: true,
            jitter_samples: 8,
            feedback_min: 0.10,
            feedback_max: 0.80,
            motion_sensitivity: 0.25,
            reactive_scale: 2.0,
            depth_reject_rel: 0.005,
            depth_reject_abs: 0.0005,
            normal_dot_min: 0.90,
            clip_k: 0.75,
            clip_k_hist: 1.25,
            luma_diff_scale: 4.0,
            exposure_ratio: 1.0,
        }
    }

    // =========================================================================
    // Builder Methods
    // =========================================================================

    /// Sets whether TAA is enabled.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the number of jitter samples.
    #[must_use]
    pub fn with_jitter_samples(mut self, samples: u32) -> Self {
        self.jitter_samples = samples.max(1);
        self
    }

    /// Sets the feedback range (min, max).
    #[must_use]
    pub fn with_feedback(mut self, min: f32, max: f32) -> Self {
        self.feedback_min = min.clamp(0.0, 1.0);
        self.feedback_max = max.clamp(self.feedback_min, 1.0);
        self
    }

    /// Sets the motion sensitivity.
    #[must_use]
    pub fn with_motion_sensitivity(mut self, sensitivity: f32) -> Self {
        self.motion_sensitivity = sensitivity.clamp(0.0, 1.0);
        self
    }

    /// Sets the reactive mask scale.
    #[must_use]
    pub fn with_reactive_scale(mut self, scale: f32) -> Self {
        self.reactive_scale = scale.clamp(0.0, 5.0);
        self
    }

    /// Sets depth rejection thresholds.
    #[must_use]
    pub fn with_depth_reject(mut self, relative: f32, absolute: f32) -> Self {
        self.depth_reject_rel = relative.clamp(0.0, 1.0);
        self.depth_reject_abs = absolute.clamp(0.0, 1.0);
        self
    }

    /// Sets the normal dot threshold.
    #[must_use]
    pub fn with_normal_threshold(mut self, dot_min: f32) -> Self {
        self.normal_dot_min = dot_min.clamp(0.0, 1.0);
        self
    }

    /// Sets variance clipping parameters.
    #[must_use]
    pub fn with_clipping(mut self, clip_k: f32, clip_k_hist: f32) -> Self {
        self.clip_k = clip_k.clamp(0.5, 3.0);
        self.clip_k_hist = clip_k_hist.clamp(0.5, 5.0);
        self
    }

    /// Sets the luma difference scale.
    #[must_use]
    pub fn with_luma_diff_scale(mut self, scale: f32) -> Self {
        self.luma_diff_scale = scale.clamp(0.0, 10.0);
        self
    }

    /// Sets the exposure ratio for history compensation.
    #[must_use]
    pub fn with_exposure_ratio(mut self, ratio: f32) -> Self {
        self.exposure_ratio = ratio.max(0.001);
        self
    }

    // =========================================================================
    // Legacy API (Backward Compatibility)
    // =========================================================================

    /// Sets the feedback factor (legacy API).
    ///
    /// This sets both `feedback_min` and `feedback_max` for backward compatibility.
    /// Prefer using `with_feedback(min, max)` for the full AAA behavior.
    #[must_use]
    #[deprecated(since = "0.2.0", note = "Use with_feedback(min, max) instead")]
    pub fn with_feedback_factor(mut self, factor: f32) -> Self {
        let factor = factor.clamp(0.0, 1.0);
        // Map single factor to adaptive range
        self.feedback_min = (factor - 0.1).max(0.0);
        self.feedback_max = factor;
        self
    }

    /// Sets the variance gamma (legacy API).
    ///
    /// This sets `clip_k` for backward compatibility.
    /// Prefer using `with_clipping(clip_k, clip_k_hist)` for the full AAA behavior.
    #[must_use]
    #[deprecated(
        since = "0.2.0",
        note = "Use with_clipping(clip_k, clip_k_hist) instead"
    )]
    pub fn with_variance_gamma(mut self, gamma: f32) -> Self {
        self.clip_k = gamma.clamp(0.5, 3.0);
        self
    }

    /// Returns the effective feedback factor (legacy compatibility).
    ///
    /// Returns `feedback_max` for compatibility with code expecting a single value.
    #[must_use]
    pub fn feedback_factor(&self) -> f32 {
        self.feedback_max
    }

    /// Returns the effective variance gamma (legacy compatibility).
    ///
    /// Returns `clip_k` for compatibility with code expecting a single value.
    #[must_use]
    pub fn variance_gamma(&self) -> f32 {
        self.clip_k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_taa_settings_default() {
        let settings = TaaSettings::default();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, DEFAULT_JITTER_SAMPLES);
        // Check AAA-style parameters
        assert!((settings.feedback_min - DEFAULT_FEEDBACK_MIN).abs() < 0.001);
        assert!((settings.feedback_max - DEFAULT_FEEDBACK_MAX).abs() < 0.001);
        assert!((settings.clip_k - DEFAULT_CLIP_K).abs() < 0.001);
        assert!((settings.motion_sensitivity - DEFAULT_MOTION_SENSITIVITY).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_disabled() {
        let settings = TaaSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    fn test_taa_settings_quality() {
        let settings = TaaSettings::quality();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        // Quality should have higher feedback max
        assert!(settings.feedback_max > DEFAULT_FEEDBACK_MAX);
        // Quality should have more permissive clipping
        assert!(settings.clip_k > DEFAULT_CLIP_K);
    }

    #[test]
    fn test_taa_settings_performance() {
        let settings = TaaSettings::performance();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 4);
        // Performance should have lower feedback max for faster convergence
        assert!(settings.feedback_max < DEFAULT_FEEDBACK_MAX);
        // Performance should have higher motion sensitivity
        assert!(settings.motion_sensitivity > DEFAULT_MOTION_SENSITIVITY);
    }

    #[test]
    fn test_taa_settings_anti_ghosting() {
        let settings = TaaSettings::anti_ghosting();
        assert!(settings.enabled);
        // Anti-ghosting should have tighter clipping
        assert!(settings.clip_k < DEFAULT_CLIP_K);
        // And higher motion sensitivity
        assert!(settings.motion_sensitivity > DEFAULT_MOTION_SENSITIVITY);
        // And stricter normal threshold
        assert!(settings.normal_dot_min > DEFAULT_NORMAL_DOT_MIN);
    }

    #[test]
    fn test_taa_settings_builder() {
        let settings = TaaSettings::default()
            .with_enabled(false)
            .with_jitter_samples(16)
            .with_feedback(0.03, 0.97)
            .with_clipping(1.5, 2.0)
            .with_motion_sensitivity(0.15);

        assert!(!settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        assert!((settings.feedback_min - 0.03).abs() < 0.001);
        assert!((settings.feedback_max - 0.97).abs() < 0.001);
        assert!((settings.clip_k - 1.5).abs() < 0.001);
        assert!((settings.clip_k_hist - 2.0).abs() < 0.001);
        assert!((settings.motion_sensitivity - 0.15).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_clamping() {
        let settings = TaaSettings::default()
            .with_jitter_samples(0) // Should be clamped to 1
            .with_feedback(2.0, 2.0) // Should be clamped to 1.0
            .with_clipping(0.1, 0.1); // Should be clamped to 0.5

        assert_eq!(settings.jitter_samples, 1);
        assert!((settings.feedback_max - 1.0).abs() < 0.001);
        assert!((settings.clip_k - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_legacy_api() {
        // Test that legacy methods still work via the helper functions
        let settings = TaaSettings::default();
        // feedback_factor() should return feedback_max
        assert!((settings.feedback_factor() - settings.feedback_max).abs() < 0.001);
        // variance_gamma() should return clip_k
        assert!((settings.variance_gamma() - settings.clip_k).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_serialization() {
        let settings = TaaSettings::default()
            .with_jitter_samples(16)
            .with_feedback(0.03, 0.92)
            .with_clipping(1.5, 2.0)
            .with_motion_sensitivity(0.15);

        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: TaaSettings = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(settings, deserialized);
    }
}
