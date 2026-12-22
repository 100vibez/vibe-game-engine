//! Light components and the ambient light resource.
//!
//! See [Light Units and Exposure](https://docs-next.vibe-engine.com/rendering/light-units)
//! and [Shadows](https://docs-next.vibe-engine.com/rendering/shadows) in the manual.

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Parallel rays from a distant source such as the sun.
///
/// The default light shines straight down at 1 lux. A scene without any
/// directional, point or spot lights gets a fallback sun of π lux.
///
/// For a clear day use about 100,000 lux and set the camera exposure for daylight. See
/// [Light Units and Exposure](https://docs-next.vibe-engine.com/rendering/light-units).
///
/// To cast shadows, enable cascades in
/// [`RenderConfig::sun_shadows`](crate::RenderConfig::sun_shadows)
/// and request shadows on the light. The renderer uses the first directional light
/// that requests them.
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::{CsmConfig, DirectionalLight, RenderConfig, SunShadows};
///
/// let config = RenderConfig {
///     sun_shadows: SunShadows::Cascades(CsmConfig::high()),
///     ..Default::default()
/// };
/// let sun = DirectionalLight::new(Vec3::new(-0.3, -1.0, -0.5), Vec3::ONE)
///     .with_intensity(100_000.0)
///     .with_shadows(true)
///     .with_shadow_distance(100.0);
/// # assert!(sun.cast_shadows);
/// # assert_ne!(config.sun_shadows, SunShadows::None);
/// ```
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectionalLight {
    /// The direction the light rays travel (should be normalized), in the local
    /// space of the entity. Rotating the entity or its parents turns the light.
    pub direction: Vec3,
    /// Linear RGB colour multiplied by the illuminance. Defaults to white.
    pub color: Vec3,
    /// Illuminance in lux on a surface facing a white light. Defaults to 1 lux.
    pub intensity: f32,
    /// Requests [shadows](https://docs-next.vibe-engine.com/rendering/shadows#directional-lights)
    /// from this light. Off by default. Requires `SunShadows::Cascades`.
    pub cast_shadows: bool,
    /// Stored with the light (default 2048) but has no effect on rendering.
    /// Set [`CsmConfig::cascade_resolution`](crate::CsmConfig::cascade_resolution) instead.
    pub shadow_resolution: u32,
    /// Stored with the light (default 0.002) but has no effect on rendering.
    /// Set [`CsmConfig::depth_bias`](crate::CsmConfig::depth_bias) instead.
    pub shadow_bias: f32,
    /// Base reach in metres for the light that casts shadows. Defaults to 50 m.
    /// The engine uses the shorter of this and
    /// [`CsmConfig::shadow_distance`](crate::CsmConfig::shadow_distance).
    /// It can extend the reach for a distant or orthographic camera.
    pub shadow_distance: f32,
}

impl DirectionalLight {
    /// Creates a light of 1 lux with shadows off. Normalizes the direction
    /// the rays travel, leaving a zero vector at zero.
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

    /// Sets the illuminance in lux for a surface facing the light.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets whether this light requests [shadows](Self::cast_shadows).
    #[must_use]
    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }

    /// Stores [`shadow_resolution`](Self::shadow_resolution) without changing the shadow maps.
    /// Set their size with [`CsmConfig::cascade_resolution`](crate::CsmConfig::cascade_resolution).
    ///
    /// For example, to use 1024-pixel maps with a 5 mm offset, configure the
    /// cascades. The light keeps its own stored values even when they differ.
    ///
    /// ```
    /// use vibe_renderer::{CsmConfig, DirectionalLight, RenderConfig, SunShadows};
    ///
    /// let sun = DirectionalLight::default().with_shadows(true);
    /// let cascades = CsmConfig {
    ///     cascade_resolution: 1024,
    ///     depth_bias: 0.005,
    ///     ..CsmConfig::high()
    /// };
    /// let config = RenderConfig {
    ///     sun_shadows: SunShadows::Cascades(cascades),
    ///     ..Default::default()
    /// };
    /// assert_eq!(sun.shadow_resolution, 2048);
    /// assert_eq!(sun.shadow_bias, 0.002);
    /// # assert_eq!(config.sun_shadows, SunShadows::Cascades(cascades));
    /// ```
    #[must_use]
    pub fn with_shadow_resolution(mut self, resolution: u32) -> Self {
        self.shadow_resolution = resolution;
        self
    }

    /// Stores [`shadow_bias`](Self::shadow_bias) without changing the shadow comparison.
    /// Set the offset with [`CsmConfig::depth_bias`](crate::CsmConfig::depth_bias).
    #[must_use]
    pub fn with_shadow_bias(mut self, bias: f32) -> Self {
        self.shadow_bias = bias;
        self
    }

    /// Sets the [base reach of the shadows](Self::shadow_distance) in metres.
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

/// A lamp that shines in all directions from its entity's position.
///
/// The entity needs a transform. Illuminance follows the inverse square of the
/// distance, with an additional smooth fade to zero at [`range`](Self::range).
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::PointLight;
///
/// // A candle with a warm tint and a range of five metres.
/// let candle = PointLight::new(Vec3::new(1.0, 0.7, 0.3), 5.0).with_intensity(0.8);
/// # assert_eq!(candle.intensity, 0.8);
/// ```
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PointLight {
    /// Linear RGB colour multiplied by the luminous intensity. Defaults to white.
    pub color: Vec3,
    /// Luminous intensity in candela, the same in all directions. Defaults to 1 cd.
    pub intensity: f32,
    /// Distance in metres where the light reaches zero. Defaults to 10 m.
    /// The renderer caps the range at 1,000,000 m. A nonpositive range
    /// contributes no light.
    pub range: f32,
    /// Apparent emitting sphere radius in metres for shadow maps and ray shadows. Zero is a point.
    pub radius: f32,
    /// Requests shadows. Off by default. Set
    /// [`RenderConfig::lamp_shadows`](crate::RenderConfig::lamp_shadows) to
    /// `LampShadows::SharedMaps`.
    /// This light needs six maps from the 24 shared by point and spot lights.
    /// The renderer
    /// [assigns maps](https://docs-next.vibe-engine.com/rendering/shadows#point-and-spot-lights)
    /// first to lights nearest the camera in perspective or nearest the view
    /// axis in an orthographic view.
    pub cast_shadows: bool,
}

impl PointLight {
    /// Creates a light of 1 cd with the given range in metres and shadows off.
    #[must_use]
    pub fn new(color: Vec3, range: f32) -> Self {
        Self {
            color,
            intensity: 1.0,
            range,
            radius: 0.0,
            cast_shadows: false,
        }
    }

    /// Sets the luminous intensity in every direction in candela.
    ///
    /// For a bulb rated in lumens, divide by the solid angle of a sphere (4π)
    /// to distribute the light equally in all directions.
    ///
    /// ```
    /// use glam::Vec3;
    /// use std::f32::consts::PI;
    /// use vibe_renderer::PointLight;
    ///
    /// let lumens = 1_000.0;
    /// let bulb = PointLight::new(Vec3::ONE, 10.0).with_intensity(lumens / (4.0 * PI));
    /// assert_eq!(bulb.intensity.round(), 80.0);
    /// ```
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets the emitting radius in metres (used by shadow maps and ray shadows).
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Sets whether this light requests [shadows](Self::cast_shadows).
    ///
    /// Point and spot lights share the same pool. This pair uses seven maps
    /// when both lights get their shadows. Lights without a map still shine.
    ///
    /// ```
    /// use glam::Vec3;
    /// use vibe_renderer::{LampShadows, PointLight, RenderConfig, SpotLight};
    ///
    /// let config = RenderConfig {
    ///     lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
    ///     ..Default::default()
    /// };
    /// let lamp = PointLight::new(Vec3::ONE, 5.0).with_shadows(true);
    /// let beam = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 15.0, 30_f32.to_radians())
    ///     .with_shadows(true);
    /// # assert!(lamp.cast_shadows && beam.cast_shadows);
    /// # assert_ne!(config.lamp_shadows, LampShadows::None);
    /// ```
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
            radius: 0.0,
            cast_shadows: false,
        }
    }
}

/// A lamp that shines in a cone from its entity's position.
///
/// The entity needs a transform. Light falls off with distance as for a [`PointLight`]
/// and fades smoothly from the inner to the outer half-angle.
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::SpotLight;
///
/// let torch = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 20.0, 15_f32.to_radians())
///     .with_intensity(500.0);
/// # assert!(torch.inner_angle < torch.outer_angle);
/// ```
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotLight {
    /// The direction the spotlight is pointing (should be normalized), in the
    /// local space of the entity. Rotating the entity or its parents turns it.
    pub direction: Vec3,
    /// Linear RGB colour multiplied by the luminous intensity. Defaults to white.
    pub color: Vec3,
    /// Luminous intensity in candela inside the inner cone. Defaults to 1 cd.
    pub intensity: f32,
    /// Distance in metres where the light reaches zero. Defaults to 10 m.
    /// The renderer caps the range at 1,000,000 m. A nonpositive range
    /// contributes no light.
    pub range: f32,
    /// Apparent emitting sphere radius in metres for shadow maps and ray shadows. Zero is a point.
    pub radius: f32,
    /// Half-angle of the cone at full intensity, in radians. Defaults to π/8.
    pub inner_angle: f32,
    /// Half-angle where the light reaches zero, in radians. Defaults to π/6.
    pub outer_angle: f32,
    /// Requests shadows. Off by default. Set
    /// [`RenderConfig::lamp_shadows`](crate::RenderConfig::lamp_shadows) to
    /// `LampShadows::SharedMaps`.
    /// This light needs one map from the 24 shared by point and spot lights.
    /// The renderer
    /// [assigns maps](https://docs-next.vibe-engine.com/rendering/shadows#point-and-spot-lights)
    /// first to lights nearest the camera in perspective or nearest the view
    /// axis in an orthographic view.
    pub cast_shadows: bool,
}

impl SpotLight {
    /// Creates a light of 1 cd with the given range in metres and shadows off.
    /// Normalizes the direction, leaving a zero vector at zero. The outer half-angle
    /// is `angle` in radians. The inner half-angle is 80% of that value.
    ///
    /// For a beam 60° across with a 40° centre at full intensity, halve both
    /// angles and convert them to radians.
    ///
    /// ```
    /// use glam::Vec3;
    /// use vibe_renderer::SpotLight;
    ///
    /// let beam = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 15.0, 30_f32.to_radians())
    ///     .with_inner_angle(20_f32.to_radians());
    /// # assert!(beam.inner_angle < beam.outer_angle);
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
            radius: 0.0,
            cast_shadows: false,
        }
    }

    /// Sets the luminous intensity inside the inner cone in candela.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets the inner half-angle in radians. Keep it below the outer half-angle.
    #[must_use]
    pub fn with_inner_angle(mut self, angle: f32) -> Self {
        self.inner_angle = angle;
        self
    }

    /// Sets the outer half-angle in radians. Keep it above the inner half-angle.
    #[must_use]
    pub fn with_outer_angle(mut self, angle: f32) -> Self {
        self.outer_angle = angle;
        self
    }

    /// Sets the emitting radius in metres (used by shadow maps and ray shadows).
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Sets whether this light requests [shadows](Self::cast_shadows).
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
            radius: 0.0,
            cast_shadows: false,
        }
    }
}

/// Light that comes from every direction, set once per scene as a resource.
///
/// The renderer adds it to diffuse lighting. The surface colour, metallic
/// factor and occlusion affect how much reaches the camera. A scene without
/// this resource gets the same white ambient light as [`AmbientLight::default`].
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::AmbientLight;
///
/// let ambient = AmbientLight::new(Vec3::ONE, 0.25);
/// # assert_eq!(ambient.intensity, 0.25);
/// ```
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbientLight {
    /// Linear RGB colour of the ambient light. Defaults to white.
    pub color: Vec3,
    /// Luminance in cd/m² for white ambient light. Defaults to 0.1.
    /// The renderer multiplies this by [`color`](Self::color).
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
    /// Creates ambient light with luminance `color × intensity` in cd/m².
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
