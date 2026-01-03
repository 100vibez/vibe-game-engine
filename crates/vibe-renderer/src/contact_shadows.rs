//! Contact shadow rendering for fine shadow detail.
//!
//! Contact shadows add fine shadow detail that traditional shadow maps miss,
//! particularly in areas where objects are close together. They work by ray
//! marching from the fragment position toward the light in screen space and
//! checking for occlusion using the depth buffer.
//!
//! # Overview
//!
//! Contact shadows complement regular shadow maps by providing:
//! - Fine shadow detail for small occluders
//! - Shadows for geometry too small for shadow map resolution
//! - Better grounding of objects on surfaces
//!
//! # Usage
//!
//! Contact shadows are enabled through [`ContactShadowSettings`] in the render
//! settings. The settings control quality vs performance trade-offs.
//!
//! # Example
//!
//! ```
//! use vibe_renderer::contact_shadows::ContactShadowSettings;
//!
//! // High quality settings
//! let settings = ContactShadowSettings {
//!     enabled: true,
//!     max_distance: 0.7,
//!     thickness: 0.1,
//!     steps: 12,
//!     intensity: 0.6,
//! };
//! ```

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::settings::QualityLevel;

/// Configuration settings for contact shadows.
///
/// Contact shadows ray march from the fragment toward the light in screen space
/// to detect fine occlusion that shadow maps might miss.
///
/// # Performance Considerations
///
/// - `steps`: Higher values = better quality but more expensive
/// - `max_distance`: Larger distances require more steps for same quality
/// - Recommended: 8-16 steps for real-time applications
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContactShadowSettings {
    /// Whether contact shadows are enabled.
    pub enabled: bool,
    /// Maximum ray distance in world units (default: 0.5m).
    /// Larger values cast longer contact shadows but require more steps.
    pub max_distance: f32,
    /// Object thickness assumption in world units (default: 0.1m).
    /// Determines how deep behind geometry is still considered shadowed.
    pub thickness: f32,
    /// Number of ray march steps (default: 8, range: 4-16).
    /// Higher values provide smoother shadows at higher cost.
    pub steps: u32,
    /// Shadow intensity multiplier (0.0-1.0, default: 0.5).
    /// Controls how dark contact shadows appear.
    pub intensity: f32,
}

impl Default for ContactShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_distance: 0.5,
            thickness: 0.1,
            steps: 8,
            intensity: 0.5,
        }
    }
}

impl ContactShadowSettings {
    /// Creates contact shadow settings for the given quality level.
    ///
    /// # Quality Presets
    ///
    /// | Preset | Steps | Max Distance |
    /// |--------|-------|--------------|
    /// | Low    | 4     | 0.3m         |
    /// | Medium | 8     | 0.5m         |
    /// | High   | 12    | 0.7m         |
    /// | Ultra  | 16    | 1.0m         |
    #[must_use]
    pub fn from_quality(quality: QualityLevel) -> Self {
        match quality {
            QualityLevel::Low => Self {
                enabled: true,
                max_distance: 0.3,
                thickness: 0.1,
                steps: 4,
                intensity: 0.4,
            },
            QualityLevel::Medium => Self {
                enabled: true,
                max_distance: 0.5,
                thickness: 0.1,
                steps: 8,
                intensity: 0.5,
            },
            QualityLevel::High => Self {
                enabled: true,
                max_distance: 0.7,
                thickness: 0.1,
                steps: 12,
                intensity: 0.6,
            },
            QualityLevel::Ultra => Self {
                enabled: true,
                max_distance: 1.0,
                thickness: 0.15,
                steps: 16,
                intensity: 0.7,
            },
        }
    }

    /// Creates disabled contact shadow settings.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Sets the enabled state.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Sets the maximum ray distance.
    pub fn set_max_distance(&mut self, distance: f32) {
        self.max_distance = distance.max(0.0);
    }

    /// Sets the thickness assumption.
    pub fn set_thickness(&mut self, thickness: f32) {
        self.thickness = thickness.max(0.0);
    }

    /// Sets the number of ray march steps.
    pub fn set_steps(&mut self, steps: u32) {
        self.steps = steps.clamp(1, 32);
    }

    /// Sets the shadow intensity.
    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.clamp(0.0, 1.0);
    }
}

/// GPU uniform data for contact shadows.
///
/// This struct matches the layout expected by the PBR shader for contact
/// shadow calculations. It is updated each frame based on the current
/// [`ContactShadowSettings`].
///
/// # Memory Layout
///
/// - Total size: 48 bytes
/// - Alignment: 4 bytes (f32 alignment)
///
/// WGSL struct has vec3<f32> padding which, combined with the enabled u32,
/// requires the struct to be 48 bytes total to match alignment.
///
/// ```text
/// | Field        | Type    | Offset | Size |
/// |--------------|---------|--------|------|
/// | max_distance | f32     | 0      | 4    |
/// | thickness    | f32     | 4      | 4    |
/// | steps        | u32     | 8      | 4    |
/// | intensity    | f32     | 12     | 4    |
/// | enabled      | u32     | 16     | 4    |
/// | _padding     | [f32;7] | 20     | 28   |
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ContactShadowUniform {
    /// Maximum ray distance in world units.
    pub max_distance: f32,
    /// Object thickness assumption in world units.
    pub thickness: f32,
    /// Number of ray march steps.
    pub steps: u32,
    /// Shadow intensity multiplier (0.0-1.0).
    pub intensity: f32,
    /// Whether contact shadows are enabled (1 = enabled, 0 = disabled).
    pub enabled: u32,
    /// Padding to match WGSL struct (vec3 requires 16-byte alignment).
    pub _padding: [f32; 7],
}

impl Default for ContactShadowUniform {
    fn default() -> Self {
        Self::from(&ContactShadowSettings::default())
    }
}

impl From<&ContactShadowSettings> for ContactShadowUniform {
    fn from(settings: &ContactShadowSettings) -> Self {
        Self {
            max_distance: settings.max_distance,
            thickness: settings.thickness,
            steps: settings.steps,
            intensity: settings.intensity,
            enabled: if settings.enabled { 1 } else { 0 },
            _padding: [0.0; 7],
        }
    }
}

impl ContactShadowUniform {
    /// Creates a new uniform with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a uniform from explicit values.
    #[must_use]
    pub fn from_values(
        max_distance: f32,
        thickness: f32,
        steps: u32,
        intensity: f32,
        enabled: bool,
    ) -> Self {
        Self {
            max_distance,
            thickness,
            steps,
            intensity,
            enabled: if enabled { 1 } else { 0 },
            _padding: [0.0; 7],
        }
    }

    /// Updates the uniform from settings.
    pub fn update(&mut self, settings: &ContactShadowSettings) {
        self.max_distance = settings.max_distance;
        self.thickness = settings.thickness;
        self.steps = settings.steps;
        self.intensity = settings.intensity;
        self.enabled = if settings.enabled { 1 } else { 0 };
    }

    /// Sets the enabled state.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = if enabled { 1 } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contact_shadow_settings_default() {
        let settings = ContactShadowSettings::default();
        assert!(settings.enabled);
        assert!((settings.max_distance - 0.5).abs() < f32::EPSILON);
        assert!((settings.thickness - 0.1).abs() < f32::EPSILON);
        assert_eq!(settings.steps, 8);
        assert!((settings.intensity - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_settings_from_quality() {
        let low = ContactShadowSettings::from_quality(QualityLevel::Low);
        assert_eq!(low.steps, 4);
        assert!((low.max_distance - 0.3).abs() < f32::EPSILON);

        let high = ContactShadowSettings::from_quality(QualityLevel::High);
        assert_eq!(high.steps, 12);
        assert!((high.max_distance - 0.7).abs() < f32::EPSILON);

        let ultra = ContactShadowSettings::from_quality(QualityLevel::Ultra);
        assert_eq!(ultra.steps, 16);
        assert!((ultra.max_distance - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_settings_disabled() {
        let settings = ContactShadowSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    fn test_contact_shadow_uniform_from_settings() {
        let settings = ContactShadowSettings {
            enabled: true,
            max_distance: 0.7,
            thickness: 0.15,
            steps: 12,
            intensity: 0.8,
        };

        let uniform = ContactShadowUniform::from(&settings);
        assert_eq!(uniform.enabled, 1);
        assert!((uniform.max_distance - 0.7).abs() < f32::EPSILON);
        assert!((uniform.thickness - 0.15).abs() < f32::EPSILON);
        assert_eq!(uniform.steps, 12);
        assert!((uniform.intensity - 0.8).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_uniform_disabled() {
        let settings = ContactShadowSettings::disabled();
        let uniform = ContactShadowUniform::from(&settings);
        assert_eq!(uniform.enabled, 0);
    }

    #[test]
    fn test_contact_shadow_uniform_size() {
        // 5 fields (4 + 4 + 4 + 4 + 4) + padding (28) = 48 bytes
        // Matches WGSL struct with vec3<f32> padding (16-byte alignment)
        assert_eq!(std::mem::size_of::<ContactShadowUniform>(), 48);
    }

    #[test]
    fn test_contact_shadow_uniform_alignment() {
        // Should be 4-byte aligned (f32 alignment)
        assert_eq!(std::mem::align_of::<ContactShadowUniform>(), 4);
    }

    #[test]
    fn test_contact_shadow_settings_setters() {
        let mut settings = ContactShadowSettings::default();

        settings.set_enabled(false);
        assert!(!settings.enabled);

        settings.set_max_distance(1.5);
        assert!((settings.max_distance - 1.5).abs() < f32::EPSILON);

        // Test clamping for negative values
        settings.set_max_distance(-0.5);
        assert!((settings.max_distance - 0.0).abs() < f32::EPSILON);

        settings.set_thickness(0.2);
        assert!((settings.thickness - 0.2).abs() < f32::EPSILON);

        settings.set_steps(20);
        assert_eq!(settings.steps, 20);

        // Test clamping for steps
        settings.set_steps(50);
        assert_eq!(settings.steps, 32);

        settings.set_intensity(0.9);
        assert!((settings.intensity - 0.9).abs() < f32::EPSILON);

        // Test clamping for intensity
        settings.set_intensity(1.5);
        assert!((settings.intensity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_uniform_update() {
        let mut uniform = ContactShadowUniform::new();
        let settings = ContactShadowSettings {
            enabled: false,
            max_distance: 0.9,
            thickness: 0.2,
            steps: 10,
            intensity: 0.3,
        };

        uniform.update(&settings);
        assert_eq!(uniform.enabled, 0);
        assert!((uniform.max_distance - 0.9).abs() < f32::EPSILON);
        assert!((uniform.thickness - 0.2).abs() < f32::EPSILON);
        assert_eq!(uniform.steps, 10);
        assert!((uniform.intensity - 0.3).abs() < f32::EPSILON);
    }
}
