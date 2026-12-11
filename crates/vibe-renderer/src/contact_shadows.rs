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
//! Contact shadows are chosen with
//! [`ContactShadows::ScreenSpace`](crate::ContactShadows::ScreenSpace) in the render
//! configuration. Its [`ContactShadowSettings`] control quality vs performance trade-offs.
//!
//! # Example
//!
//! ```
//! use vibe_renderer::contact_shadows::ContactShadowSettings;
//!
//! // High quality settings
//! let settings = ContactShadowSettings {
//!     max_distance: 0.7,
//!     thickness: 0.1,
//!     steps: 12,
//!     intensity: 0.6,
//! };
//! ```

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::pipeline_config::QualityTier;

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
    pub fn from_quality(quality: QualityTier) -> Self {
        match quality {
            QualityTier::Low => Self {
                max_distance: 0.3,
                thickness: 0.1,
                steps: 4,
                intensity: 0.4,
            },
            QualityTier::Medium => Self {
                max_distance: 0.5,
                thickness: 0.1,
                steps: 8,
                intensity: 0.5,
            },
            QualityTier::High => Self {
                max_distance: 0.7,
                thickness: 0.1,
                steps: 12,
                intensity: 0.6,
            },
            QualityTier::Ultra => Self {
                max_distance: 1.0,
                thickness: 0.15,
                steps: 16,
                intensity: 0.7,
            },
        }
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
/// [`ContactShadowSettings`]. Only a shader that contains contact shadows reads it.
///
/// # Memory Layout
///
/// ```text
/// | Field        | Type    | Offset | Size |
/// |--------------|---------|--------|------|
/// | max_distance | f32     | 0      | 4    |
/// | thickness    | f32     | 4      | 4    |
/// | steps        | u32     | 8      | 4    |
/// | intensity    | f32     | 12     | 4    |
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
    pub fn from_values(max_distance: f32, thickness: f32, steps: u32, intensity: f32) -> Self {
        Self {
            max_distance,
            thickness,
            steps,
            intensity,
        }
    }

    /// Updates the uniform from settings.
    pub fn update(&mut self, settings: &ContactShadowSettings) {
        self.max_distance = settings.max_distance;
        self.thickness = settings.thickness;
        self.steps = settings.steps;
        self.intensity = settings.intensity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contact_shadow_settings_default() {
        let settings = ContactShadowSettings::default();
        assert!((settings.max_distance - 0.5).abs() < f32::EPSILON);
        assert!((settings.thickness - 0.1).abs() < f32::EPSILON);
        assert_eq!(settings.steps, 8);
        assert!((settings.intensity - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_settings_from_quality() {
        let low = ContactShadowSettings::from_quality(QualityTier::Low);
        assert_eq!(low.steps, 4);
        assert!((low.max_distance - 0.3).abs() < f32::EPSILON);

        let high = ContactShadowSettings::from_quality(QualityTier::High);
        assert_eq!(high.steps, 12);
        assert!((high.max_distance - 0.7).abs() < f32::EPSILON);

        let ultra = ContactShadowSettings::from_quality(QualityTier::Ultra);
        assert_eq!(ultra.steps, 16);
        assert!((ultra.max_distance - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_uniform_from_settings() {
        let settings = ContactShadowSettings {
            max_distance: 0.7,
            thickness: 0.15,
            steps: 12,
            intensity: 0.8,
        };

        let uniform = ContactShadowUniform::from(&settings);
        assert!((uniform.max_distance - 0.7).abs() < f32::EPSILON);
        assert!((uniform.thickness - 0.15).abs() < f32::EPSILON);
        assert_eq!(uniform.steps, 12);
        assert!((uniform.intensity - 0.8).abs() < f32::EPSILON);
    }

    #[test]
    fn test_contact_shadow_uniform_size() {
        // Four fields of 4 bytes, as `ContactShadowParams` in contact_screen_space.wgsl
        assert_eq!(std::mem::size_of::<ContactShadowUniform>(), 16);
    }

    #[test]
    fn test_contact_shadow_uniform_alignment() {
        // Should be 4-byte aligned (f32 alignment)
        assert_eq!(std::mem::align_of::<ContactShadowUniform>(), 4);
    }

    #[test]
    fn test_contact_shadow_settings_setters() {
        let mut settings = ContactShadowSettings::default();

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
            max_distance: 0.9,
            thickness: 0.2,
            steps: 10,
            intensity: 0.3,
        };

        uniform.update(&settings);
        assert!((uniform.max_distance - 0.9).abs() < f32::EPSILON);
        assert!((uniform.thickness - 0.2).abs() < f32::EPSILON);
        assert_eq!(uniform.steps, 10);
        assert!((uniform.intensity - 0.3).abs() < f32::EPSILON);
    }
}
