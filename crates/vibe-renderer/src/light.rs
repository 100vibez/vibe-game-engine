//! Lighting components and resources for the Vibe renderer.
//!
//! This module provides various light types for illuminating 3D scenes:
//!
//! - [`DirectionalLight`] - Parallel rays from an infinitely distant source (like the sun)
//! - [`PointLight`] - Omnidirectional light emanating from a single point
//! - [`SpotLight`] - Cone-shaped light with configurable falloff
//! - [`AmbientLight`] - Global illumination affecting all surfaces equally
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{DirectionalLight, PointLight, AmbientLight};
//! use glam::Vec3;
//!
//! // Create a sun-like directional light
//! let sun = DirectionalLight::new(
//!     Vec3::new(-0.5, -1.0, -0.3),
//!     Vec3::new(1.0, 0.95, 0.8),
//! );
//!
//! // Create a point light with 10 unit range
//! let lamp = PointLight::new(Vec3::new(1.0, 0.8, 0.6), 10.0);
//!
//! // Set ambient lighting
//! let ambient = AmbientLight {
//!     color: Vec3::new(0.1, 0.1, 0.15),
//!     intensity: 0.2,
//! };
//! ```

use bevy_ecs::prelude::{Component, Resource};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// A directional light that casts parallel rays from an infinitely distant source.
///
/// Directional lights are commonly used to simulate sunlight or moonlight.
/// The light direction is specified as a vector pointing from the light source
/// toward the scene (i.e., the direction the light travels).
///
/// # Fields
///
/// - `direction` - The direction the light rays travel (will be normalized)
/// - `color` - RGB color of the light (typically in range 0.0 to 1.0)
/// - `intensity` - Brightness multiplier for the light
/// - `cast_shadows` - Whether this light should cast shadows
/// - `shadow_resolution` - Shadow map resolution (512, 1024, 2048, 4096)
/// - `shadow_bias` - Bias to prevent shadow acne artifacts
/// - `shadow_distance` - Maximum distance from camera where shadows are rendered
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::DirectionalLight;
/// use glam::Vec3;
///
/// // Create a warm afternoon sun with high-quality shadows
/// let sun = DirectionalLight::new(
///     Vec3::new(-0.3, -1.0, -0.5),
///     Vec3::new(1.0, 0.9, 0.7),
/// ).with_intensity(1.5)
///  .with_shadows(true)
///  .with_shadow_resolution(2048)
///  .with_shadow_distance(100.0);
/// ```
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectionalLight {
    /// The direction the light rays travel (should be normalized), in the local
    /// space of the entity. Rotating the entity or its parents turns the light.
    pub direction: Vec3,
    /// RGB color of the light.
    pub color: Vec3,
    /// Brightness multiplier.
    pub intensity: f32,
    /// Whether this light casts shadows.
    pub cast_shadows: bool,
    /// Shadow map resolution (default: 2048). Common values: 512, 1024, 2048, 4096.
    pub shadow_resolution: u32,
    /// Shadow bias to prevent shadow acne (default: 0.002).
    pub shadow_bias: f32,
    /// Maximum distance from camera where shadows are rendered (default: 50.0).
    pub shadow_distance: f32,
}

impl DirectionalLight {
    /// Creates a new directional light with the given direction and color.
    ///
    /// The direction will be normalized. Intensity defaults to 1.0 and
    /// shadow casting is disabled by default.
    ///
    /// # Arguments
    ///
    /// * `direction` - The direction the light rays travel
    /// * `color` - RGB color of the light
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::DirectionalLight;
    /// use glam::Vec3;
    ///
    /// let light = DirectionalLight::new(
    ///     Vec3::new(0.0, -1.0, 0.0),
    ///     Vec3::ONE,
    /// );
    /// ```
    #[must_use]
    pub fn new(direction: Vec3, color: Vec3) -> Self {
        Self {
            direction: direction.normalize_or_zero(),
            color,
            intensity: 1.0,
            cast_shadows: false,
            shadow_resolution: 2048,
            shadow_bias: 0.002,
            shadow_distance: 50.0,
        }
    }

    /// Sets the intensity of this light.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Enables or disables shadow casting for this light.
    #[must_use]
    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }

    /// Sets the shadow map resolution.
    ///
    /// Common values are 512 (low), 1024 (medium), 2048 (high), 4096 (ultra).
    /// Higher values produce sharper shadows but use more VRAM.
    #[must_use]
    pub fn with_shadow_resolution(mut self, resolution: u32) -> Self {
        self.shadow_resolution = resolution;
        self
    }

    /// Sets the shadow bias to prevent shadow acne artifacts.
    ///
    /// Typical values are 0.001 to 0.01. Lower values may cause shadow acne,
    /// higher values may cause "peter-panning" (shadows detaching from objects).
    #[must_use]
    pub fn with_shadow_bias(mut self, bias: f32) -> Self {
        self.shadow_bias = bias;
        self
    }

    /// Sets the maximum distance from the camera where shadows are rendered.
    ///
    /// Objects beyond this distance won't cast or receive shadows.
    /// Larger values cover more area but reduce shadow quality.
    #[must_use]
    pub fn with_shadow_distance(mut self, distance: f32) -> Self {
        self.shadow_distance = distance;
        self
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            // Default to pointing downward (noon sun)
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Vec3::ONE,
            intensity: 1.0,
            cast_shadows: false,
            shadow_resolution: 2048,
            shadow_bias: 0.002,
            shadow_distance: 50.0,
        }
    }
}

/// A point light that emits light uniformly in all directions from a single point.
///
/// Point lights are commonly used for lamps, torches, light bulbs, and other
/// localized light sources. The light intensity falls off with distance based
/// on the `range` parameter.
///
/// # Fields
///
/// - `color` - RGB color of the light (typically in range 0.0 to 1.0)
/// - `intensity` - Brightness multiplier for the light
/// - `range` - Maximum distance the light can reach (affects attenuation)
/// - `cast_shadows` - Whether this light should cast shadows
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::PointLight;
/// use glam::Vec3;
///
/// // Create a warm candle light
/// let candle = PointLight::new(Vec3::new(1.0, 0.7, 0.3), 5.0)
///     .with_intensity(0.8);
/// ```
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PointLight {
    /// RGB color of the light.
    pub color: Vec3,
    /// Brightness multiplier.
    pub intensity: f32,
    /// Maximum distance the light can reach.
    pub range: f32,
    /// Whether this light casts shadows.
    pub cast_shadows: bool,
}

impl PointLight {
    /// Creates a new point light with the given color and range.
    ///
    /// Intensity defaults to 1.0 and shadow casting is disabled by default.
    ///
    /// # Arguments
    ///
    /// * `color` - RGB color of the light
    /// * `range` - Maximum distance the light can reach
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::PointLight;
    /// use glam::Vec3;
    ///
    /// let light = PointLight::new(Vec3::ONE, 10.0);
    /// ```
    #[must_use]
    pub fn new(color: Vec3, range: f32) -> Self {
        Self {
            color,
            intensity: 1.0,
            range,
            cast_shadows: false,
        }
    }

    /// Sets the intensity of this light.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Enables or disables shadow casting for this light.
    #[must_use]
    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: Vec3::ONE,
            intensity: 1.0,
            range: 10.0,
            cast_shadows: false,
        }
    }
}

/// A spot light that emits light in a cone shape.
///
/// Spot lights are commonly used for flashlights, stage lighting, and
/// focused illumination effects. The cone is defined by inner and outer
/// angles, with smooth falloff between them.
///
/// # Fields
///
/// - `direction` - The direction the spotlight is pointing (will be normalized)
/// - `color` - RGB color of the light (typically in range 0.0 to 1.0)
/// - `intensity` - Brightness multiplier for the light
/// - `range` - Maximum distance the light can reach
/// - `inner_angle` - Half-angle of the inner cone (full intensity) in radians
/// - `outer_angle` - Half-angle of the outer cone (falloff to zero) in radians
/// - `cast_shadows` - Whether this light should cast shadows
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::SpotLight;
/// use glam::Vec3;
/// use std::f32::consts::PI;
///
/// // Create a flashlight
/// let flashlight = SpotLight::new(
///     Vec3::new(0.0, 0.0, -1.0),
///     Vec3::ONE,
///     20.0,
///     PI / 12.0,  // 15 degrees
/// ).with_shadows(true);
/// ```
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotLight {
    /// The direction the spotlight is pointing (should be normalized), in the
    /// local space of the entity. Rotating the entity or its parents turns it.
    pub direction: Vec3,
    /// RGB color of the light.
    pub color: Vec3,
    /// Brightness multiplier.
    pub intensity: f32,
    /// Maximum distance the light can reach.
    pub range: f32,
    /// Half-angle of the inner cone (full intensity) in radians.
    pub inner_angle: f32,
    /// Half-angle of the outer cone (falloff to zero) in radians.
    pub outer_angle: f32,
    /// Whether this light casts shadows.
    pub cast_shadows: bool,
}

impl SpotLight {
    /// Creates a new spot light with the given parameters.
    ///
    /// The `angle` parameter sets both inner and outer angles, with inner
    /// being 80% of outer for a default falloff. Use the builder methods
    /// to customize the cone angles individually.
    ///
    /// # Arguments
    ///
    /// * `direction` - The direction the spotlight is pointing
    /// * `color` - RGB color of the light
    /// * `range` - Maximum distance the light can reach
    /// * `angle` - Half-angle of the outer cone in radians
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::SpotLight;
    /// use glam::Vec3;
    /// use std::f32::consts::PI;
    ///
    /// let light = SpotLight::new(
    ///     Vec3::NEG_Z,
    ///     Vec3::ONE,
    ///     15.0,
    ///     PI / 6.0,  // 30 degrees
    /// );
    /// ```
    #[must_use]
    pub fn new(direction: Vec3, color: Vec3, range: f32, angle: f32) -> Self {
        Self {
            direction: direction.normalize_or_zero(),
            color,
            intensity: 1.0,
            range,
            inner_angle: angle * 0.8,
            outer_angle: angle,
            cast_shadows: false,
        }
    }

    /// Sets the intensity of this light.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets the inner cone angle in radians.
    ///
    /// The inner cone is the area of full intensity. Should be less than
    /// the outer angle.
    #[must_use]
    pub fn with_inner_angle(mut self, angle: f32) -> Self {
        self.inner_angle = angle;
        self
    }

    /// Sets the outer cone angle in radians.
    ///
    /// The outer cone defines where the light falls off to zero. Should be
    /// greater than the inner angle.
    #[must_use]
    pub fn with_outer_angle(mut self, angle: f32) -> Self {
        self.outer_angle = angle;
        self
    }

    /// Enables or disables shadow casting for this light.
    #[must_use]
    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
}

impl Default for SpotLight {
    fn default() -> Self {
        Self {
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Vec3::ONE,
            intensity: 1.0,
            range: 10.0,
            inner_angle: std::f32::consts::PI / 8.0, // ~22.5 degrees
            outer_angle: std::f32::consts::PI / 6.0, // 30 degrees
            cast_shadows: false,
        }
    }
}

/// Global ambient light that affects all surfaces equally.
///
/// Ambient light provides a base level of illumination to prevent
/// completely dark areas in a scene. It simulates indirect lighting
/// from light bouncing off surfaces.
///
/// This is a resource, not a component, as there should only be one
/// ambient light setting per scene.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::AmbientLight;
/// use glam::Vec3;
///
/// // Subtle blue-tinted ambient for an outdoor night scene
/// let ambient = AmbientLight {
///     color: Vec3::new(0.1, 0.1, 0.2),
///     intensity: 0.3,
/// };
/// ```
#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct AmbientLight {
    /// RGB color of the ambient light.
    pub color: Vec3,
    /// Brightness multiplier.
    pub intensity: f32,
}

impl Default for AmbientLight {
    fn default() -> Self {
        Self {
            color: Vec3::ONE,
            intensity: 0.1,
        }
    }
}

impl AmbientLight {
    /// Creates a new ambient light with the given color and intensity.
    ///
    /// # Arguments
    ///
    /// * `color` - RGB color of the ambient light
    /// * `intensity` - Brightness multiplier
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::AmbientLight;
    /// use glam::Vec3;
    ///
    /// let ambient = AmbientLight::new(Vec3::new(0.2, 0.2, 0.25), 0.15);
    /// ```
    #[must_use]
    pub fn new(color: Vec3, intensity: f32) -> Self {
        Self { color, intensity }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn directional_light_new_normalizes_direction() {
        let light = DirectionalLight::new(Vec3::new(0.0, -2.0, 0.0), Vec3::ONE);
        assert!((light.direction.length() - 1.0).abs() < 1e-6);
        assert_eq!(light.direction, Vec3::new(0.0, -1.0, 0.0));
    }

    #[test]
    fn directional_light_default_values() {
        let light = DirectionalLight::default();
        assert_eq!(light.direction, Vec3::new(0.0, -1.0, 0.0));
        assert_eq!(light.color, Vec3::ONE);
        assert_eq!(light.intensity, 1.0);
        assert!(!light.cast_shadows);
    }

    #[test]
    fn directional_light_builder_methods() {
        let light = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE)
            .with_intensity(2.0)
            .with_shadows(true);
        assert_eq!(light.intensity, 2.0);
        assert!(light.cast_shadows);
    }

    #[test]
    fn point_light_new_sets_fields() {
        let color = Vec3::new(1.0, 0.5, 0.0);
        let light = PointLight::new(color, 15.0);
        assert_eq!(light.color, color);
        assert_eq!(light.range, 15.0);
        assert_eq!(light.intensity, 1.0);
        assert!(!light.cast_shadows);
    }

    #[test]
    fn point_light_default_values() {
        let light = PointLight::default();
        assert_eq!(light.color, Vec3::ONE);
        assert_eq!(light.intensity, 1.0);
        assert_eq!(light.range, 10.0);
        assert!(!light.cast_shadows);
    }

    #[test]
    fn point_light_builder_methods() {
        let light = PointLight::new(Vec3::ONE, 5.0)
            .with_intensity(3.0)
            .with_shadows(true);
        assert_eq!(light.intensity, 3.0);
        assert!(light.cast_shadows);
    }

    #[test]
    fn spot_light_new_sets_fields() {
        let direction = Vec3::new(0.0, 0.0, -1.0);
        let color = Vec3::new(1.0, 1.0, 0.9);
        let light = SpotLight::new(direction, color, 20.0, PI / 4.0);

        assert_eq!(light.direction, direction.normalize());
        assert_eq!(light.color, color);
        assert_eq!(light.range, 20.0);
        assert_eq!(light.outer_angle, PI / 4.0);
        assert_eq!(light.inner_angle, PI / 4.0 * 0.8);
        assert_eq!(light.intensity, 1.0);
        assert!(!light.cast_shadows);
    }

    #[test]
    fn spot_light_default_values() {
        let light = SpotLight::default();
        assert_eq!(light.direction, Vec3::new(0.0, -1.0, 0.0));
        assert_eq!(light.color, Vec3::ONE);
        assert_eq!(light.intensity, 1.0);
        assert_eq!(light.range, 10.0);
        assert!(!light.cast_shadows);
    }

    #[test]
    fn spot_light_builder_methods() {
        let light = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 10.0, PI / 6.0)
            .with_intensity(2.5)
            .with_inner_angle(PI / 12.0)
            .with_outer_angle(PI / 4.0)
            .with_shadows(true);

        assert_eq!(light.intensity, 2.5);
        assert_eq!(light.inner_angle, PI / 12.0);
        assert_eq!(light.outer_angle, PI / 4.0);
        assert!(light.cast_shadows);
    }

    #[test]
    fn ambient_light_default_values() {
        let light = AmbientLight::default();
        assert_eq!(light.color, Vec3::ONE);
        assert_eq!(light.intensity, 0.1);
    }

    #[test]
    fn ambient_light_new_sets_fields() {
        let color = Vec3::new(0.2, 0.2, 0.3);
        let light = AmbientLight::new(color, 0.25);
        assert_eq!(light.color, color);
        assert_eq!(light.intensity, 0.25);
    }
}
