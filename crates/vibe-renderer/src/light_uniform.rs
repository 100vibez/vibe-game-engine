//! GPU uniform structs for the lighting system.
//!
//! These structs are designed for efficient GPU transfer with proper alignment
//! and packing. All types use `#[repr(C)]` for predictable memory layout and
//! implement `bytemuck::Pod` and `bytemuck::Zeroable` for safe GPU buffer operations.
//!
//! # Converting from ECS Components
//!
//! Each uniform type provides a `from_component()` method to convert from the
//! corresponding ECS component:
//!
//! ```ignore
//! use vibe_renderer::{DirectionalLight, DirectionalLightUniform};
//! use glam::Vec3;
//!
//! let component = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE);
//! let uniform = DirectionalLightUniform::from_component(&component);
//! ```

use crate::light::{AmbientLight, DirectionalLight, PointLight, SpotLight};
use glam::Vec3;

/// Maximum number of directional lights supported.
pub const MAX_DIRECTIONAL_LIGHTS: usize = 4;

/// Maximum number of point lights supported.
pub const MAX_POINT_LIGHTS: usize = 64;

/// Maximum number of spot lights supported.
pub const MAX_SPOT_LIGHTS: usize = 32;

/// GPU uniform for directional lights.
///
/// Directional lights represent infinitely distant light sources (like the sun)
/// that cast parallel rays in a single direction.
///
/// # Memory Layout
/// - Total size: 32 bytes (2 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DirectionalLightUniform {
    /// Direction vector (xyz) with padding (w).
    /// The direction points FROM the light source (i.e., the direction light travels).
    pub direction: [f32; 4],
    /// Color multiplied by intensity (xyz) with unused padding (w).
    pub color: [f32; 4],
}

impl DirectionalLightUniform {
    /// Creates a new directional light uniform with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            direction: [0.0, -1.0, 0.0, 0.0], // Default: pointing straight down
            color: [0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a directional light uniform from individual components.
    ///
    /// # Arguments
    /// * `direction` - The direction the light travels (will be normalized)
    /// * `color` - The base color of the light (RGB, 0.0-1.0)
    /// * `intensity` - The brightness multiplier
    #[must_use]
    pub fn from_components(direction: Vec3, color: Vec3, intensity: f32) -> Self {
        let normalized_dir = direction.normalize_or_zero();
        let final_color = color * intensity;
        Self {
            direction: [normalized_dir.x, normalized_dir.y, normalized_dir.z, 0.0],
            color: [final_color.x, final_color.y, final_color.z, 0.0],
        }
    }

    /// Creates a GPU uniform from a [`DirectionalLight`] ECS component.
    ///
    /// # Arguments
    /// * `component` - The [`DirectionalLight`] ECS component
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{DirectionalLight, DirectionalLightUniform};
    /// use glam::Vec3;
    ///
    /// let light = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE);
    /// let uniform = DirectionalLightUniform::from_component(&light);
    /// ```
    #[must_use]
    pub fn from_component(component: &DirectionalLight) -> Self {
        Self::from_components(component.direction, component.color, component.intensity)
    }
}

impl Default for DirectionalLightUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// GPU uniform for point lights.
///
/// Point lights emit light in all directions from a single point in space,
/// with intensity falling off over distance.
///
/// # Memory Layout
/// - Total size: 32 bytes (2 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PointLightUniform {
    /// Position (xyz) and range (w).
    /// Range defines the maximum distance the light affects.
    pub position: [f32; 4],
    /// Color multiplied by intensity (xyz) with unused padding (w).
    pub color: [f32; 4],
}

impl PointLightUniform {
    /// Creates a new point light uniform with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            position: [0.0, 0.0, 0.0, 10.0], // Default range: 10 units
            color: [0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a point light uniform from individual components.
    ///
    /// # Arguments
    /// * `position` - World-space position of the light
    /// * `range` - Maximum distance the light affects
    /// * `color` - The base color of the light (RGB, 0.0-1.0)
    /// * `intensity` - The brightness multiplier
    #[must_use]
    pub fn from_components(position: Vec3, range: f32, color: Vec3, intensity: f32) -> Self {
        let final_color = color * intensity;
        Self {
            position: [position.x, position.y, position.z, range],
            color: [final_color.x, final_color.y, final_color.z, 0.0],
        }
    }

    /// Creates a GPU uniform from a [`PointLight`] ECS component and its world position.
    ///
    /// Note: The [`PointLight`] component doesn't store position (it comes from the
    /// Transform component), so position must be provided separately.
    ///
    /// # Arguments
    /// * `component` - The [`PointLight`] ECS component
    /// * `position` - World-space position from the entity's Transform
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{PointLight, PointLightUniform};
    /// use glam::Vec3;
    ///
    /// let light = PointLight::new(Vec3::ONE, 15.0);
    /// let position = Vec3::new(0.0, 5.0, 0.0);
    /// let uniform = PointLightUniform::from_component(&light, position);
    /// ```
    #[must_use]
    pub fn from_component(component: &PointLight, position: Vec3) -> Self {
        Self::from_components(
            position,
            component.range,
            component.color,
            component.intensity,
        )
    }
}

impl Default for PointLightUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// GPU uniform for spot lights.
///
/// Spot lights emit light in a cone from a single point, with both distance
/// and angular attenuation.
///
/// # Memory Layout
/// - Total size: 64 bytes (4 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpotLightUniform {
    /// Position (xyz) and range (w).
    pub position: [f32; 4],
    /// Direction the spotlight points (xyz) with unused padding (w).
    pub direction: [f32; 4],
    /// Color multiplied by intensity (xyz) with unused padding (w).
    pub color: [f32; 4],
    /// Spotlight parameters:
    /// - x: `cos(inner_angle)` - full intensity inside this cone
    /// - y: `cos(outer_angle)` - no intensity outside this cone
    /// - z: unused
    /// - w: unused
    pub params: [f32; 4],
}

impl SpotLightUniform {
    /// Creates a new spot light uniform with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            position: [0.0, 0.0, 0.0, 10.0],  // Default range: 10 units
            direction: [0.0, -1.0, 0.0, 0.0], // Default: pointing straight down
            color: [0.0, 0.0, 0.0, 0.0],
            params: [
                (30.0_f32).to_radians().cos(), // inner angle: 30 degrees
                (45.0_f32).to_radians().cos(), // outer angle: 45 degrees
                0.0,
                0.0,
            ],
        }
    }

    /// Creates a spot light uniform from individual components.
    ///
    /// # Arguments
    /// * `position` - World-space position of the light
    /// * `direction` - Direction the spotlight points (will be normalized)
    /// * `range` - Maximum distance the light affects
    /// * `color` - The base color of the light (RGB, 0.0-1.0)
    /// * `intensity` - The brightness multiplier
    /// * `inner_angle` - Inner cone angle in radians (full intensity)
    /// * `outer_angle` - Outer cone angle in radians (falloff to zero)
    #[must_use]
    pub fn from_components(
        position: Vec3,
        direction: Vec3,
        range: f32,
        color: Vec3,
        intensity: f32,
        inner_angle: f32,
        outer_angle: f32,
    ) -> Self {
        let normalized_dir = direction.normalize_or_zero();
        let final_color = color * intensity;
        Self {
            position: [position.x, position.y, position.z, range],
            direction: [normalized_dir.x, normalized_dir.y, normalized_dir.z, 0.0],
            color: [final_color.x, final_color.y, final_color.z, 0.0],
            params: [inner_angle.cos(), outer_angle.cos(), 0.0, 0.0],
        }
    }

    /// Creates a GPU uniform from a [`SpotLight`] ECS component and its world position.
    ///
    /// Note: The [`SpotLight`] component doesn't store position (it comes from the
    /// Transform component), so position must be provided separately.
    ///
    /// # Arguments
    /// * `component` - The [`SpotLight`] ECS component
    /// * `position` - World-space position from the entity's Transform
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{SpotLight, SpotLightUniform};
    /// use glam::Vec3;
    /// use std::f32::consts::PI;
    ///
    /// let light = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 20.0, PI / 6.0);
    /// let position = Vec3::new(0.0, 10.0, 0.0);
    /// let uniform = SpotLightUniform::from_component(&light, position);
    /// ```
    #[must_use]
    pub fn from_component(component: &SpotLight, position: Vec3) -> Self {
        Self::from_components(
            position,
            component.direction,
            component.range,
            component.color,
            component.intensity,
            component.inner_angle,
            component.outer_angle,
        )
    }
}

impl Default for SpotLightUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// Main lighting uniform struct for GPU bind group.
///
/// This struct contains all lighting data needed for a frame, including
/// ambient lighting and arrays of all light types.
///
/// # Memory Layout
/// - `ambient_color`: 16 bytes (vec4)
/// - `directional_lights`: 32 * 4 = 128 bytes
/// - `point_lights`: 32 * 64 = 2048 bytes
/// - `spot_lights`: 64 * 32 = 2048 bytes
/// - counts + padding: 16 bytes (4 x u32)
/// - Total: 4256 bytes
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LightingUniform {
    /// Ambient light color (xyz) with intensity baked in, padding (w).
    pub ambient_color: [f32; 4],
    /// Array of directional lights.
    pub directional_lights: [DirectionalLightUniform; MAX_DIRECTIONAL_LIGHTS],
    /// Array of point lights.
    pub point_lights: [PointLightUniform; MAX_POINT_LIGHTS],
    /// Array of spot lights.
    pub spot_lights: [SpotLightUniform; MAX_SPOT_LIGHTS],
    /// Number of active directional lights.
    pub num_directional: u32,
    /// Number of active point lights.
    pub num_point: u32,
    /// Number of active spot lights.
    pub num_spot: u32,
    /// Padding to maintain 16-byte alignment (not intended for direct use).
    #[doc(hidden)]
    pub padding: u32,
}

impl LightingUniform {
    /// Creates a new lighting uniform with default ambient light and no active lights.
    #[must_use]
    pub fn new() -> Self {
        Self {
            ambient_color: [0.1, 0.1, 0.1, 1.0], // Dim ambient light
            directional_lights: [DirectionalLightUniform::new(); MAX_DIRECTIONAL_LIGHTS],
            point_lights: [PointLightUniform::new(); MAX_POINT_LIGHTS],
            spot_lights: [SpotLightUniform::new(); MAX_SPOT_LIGHTS],
            num_directional: 0,
            num_point: 0,
            num_spot: 0,
            padding: 0,
        }
    }

    /// Sets the ambient light color and intensity.
    ///
    /// # Arguments
    /// * `color` - The ambient light color (RGB, 0.0-1.0)
    /// * `intensity` - The brightness multiplier
    pub fn set_ambient(&mut self, color: Vec3, intensity: f32) {
        let final_color = color * intensity;
        self.ambient_color = [final_color.x, final_color.y, final_color.z, 1.0];
    }

    /// Sets the ambient light from an [`AmbientLight`] ECS resource.
    ///
    /// # Arguments
    /// * `ambient` - The [`AmbientLight`] resource
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{AmbientLight, LightingUniform};
    /// use glam::Vec3;
    ///
    /// let mut uniform = LightingUniform::new();
    /// let ambient = AmbientLight::new(Vec3::new(0.2, 0.2, 0.25), 0.15);
    /// uniform.set_ambient_from_component(&ambient);
    /// ```
    pub fn set_ambient_from_component(&mut self, ambient: &AmbientLight) {
        self.set_ambient(ambient.color, ambient.intensity);
    }

    /// Adds a directional light to the uniform.
    ///
    /// # Returns
    /// `true` if the light was added, `false` if the maximum was reached.
    pub fn add_directional_light(&mut self, light: DirectionalLightUniform) -> bool {
        let index = self.num_directional as usize;
        if index >= MAX_DIRECTIONAL_LIGHTS {
            return false;
        }
        self.directional_lights[index] = light;
        self.num_directional += 1;
        true
    }

    /// Adds a point light to the uniform.
    ///
    /// # Returns
    /// `true` if the light was added, `false` if the maximum was reached.
    pub fn add_point_light(&mut self, light: PointLightUniform) -> bool {
        let index = self.num_point as usize;
        if index >= MAX_POINT_LIGHTS {
            return false;
        }
        self.point_lights[index] = light;
        self.num_point += 1;
        true
    }

    /// Adds a spot light to the uniform.
    ///
    /// # Returns
    /// `true` if the light was added, `false` if the maximum was reached.
    pub fn add_spot_light(&mut self, light: SpotLightUniform) -> bool {
        let index = self.num_spot as usize;
        if index >= MAX_SPOT_LIGHTS {
            return false;
        }
        self.spot_lights[index] = light;
        self.num_spot += 1;
        true
    }

    /// Clears all lights from the uniform.
    pub fn clear_lights(&mut self) {
        self.num_directional = 0;
        self.num_point = 0;
        self.num_spot = 0;
    }
}

impl Default for LightingUniform {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_directional_light_uniform_default() {
        let light = DirectionalLightUniform::default();
        assert_eq!(light.direction, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(light.color, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_directional_light_from_components() {
        let light = DirectionalLightUniform::from_components(
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(1.0, 1.0, 1.0),
            2.0,
        );
        assert_eq!(light.direction, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(light.color, [2.0, 2.0, 2.0, 0.0]);
    }

    #[test]
    fn test_point_light_uniform_default() {
        let light = PointLightUniform::default();
        assert_eq!(light.position[3], 10.0); // Default range
        assert_eq!(light.color, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_point_light_from_components() {
        let light = PointLightUniform::from_components(
            Vec3::new(1.0, 2.0, 3.0),
            15.0,
            Vec3::new(1.0, 0.5, 0.0),
            1.0,
        );
        assert_eq!(light.position, [1.0, 2.0, 3.0, 15.0]);
        assert_eq!(light.color, [1.0, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn test_spot_light_uniform_default() {
        let light = SpotLightUniform::default();
        assert_eq!(light.position[3], 10.0); // Default range
        assert_eq!(light.direction, [0.0, -1.0, 0.0, 0.0]);
        // Check that params contain valid cosine values
        assert!(light.params[0] > 0.0 && light.params[0] <= 1.0);
        assert!(light.params[1] > 0.0 && light.params[1] <= 1.0);
    }

    #[test]
    fn test_spot_light_from_components() {
        let inner = std::f32::consts::FRAC_PI_6; // 30 degrees
        let outer = std::f32::consts::FRAC_PI_4; // 45 degrees
        let light = SpotLightUniform::from_components(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            20.0,
            Vec3::new(1.0, 1.0, 1.0),
            3.0,
            inner,
            outer,
        );
        assert_eq!(light.position, [0.0, 5.0, 0.0, 20.0]);
        assert_eq!(light.direction, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(light.color, [3.0, 3.0, 3.0, 0.0]);
        assert!((light.params[0] - inner.cos()).abs() < 1e-6);
        assert!((light.params[1] - outer.cos()).abs() < 1e-6);
    }

    #[test]
    fn test_lighting_uniform_default() {
        let uniform = LightingUniform::default();
        assert_eq!(uniform.num_directional, 0);
        assert_eq!(uniform.num_point, 0);
        assert_eq!(uniform.num_spot, 0);
        // Default ambient is dim gray
        assert!(uniform.ambient_color[0] > 0.0);
    }

    #[test]
    fn test_lighting_uniform_add_lights() {
        let mut uniform = LightingUniform::new();

        // Add directional light
        let dir_light =
            DirectionalLightUniform::from_components(Vec3::new(0.0, -1.0, -1.0), Vec3::ONE, 1.0);
        assert!(uniform.add_directional_light(dir_light));
        assert_eq!(uniform.num_directional, 1);

        // Add point light
        let point_light = PointLightUniform::from_components(
            Vec3::new(0.0, 5.0, 0.0),
            10.0,
            Vec3::new(1.0, 0.0, 0.0),
            2.0,
        );
        assert!(uniform.add_point_light(point_light));
        assert_eq!(uniform.num_point, 1);

        // Add spot light
        let spot_light = SpotLightUniform::from_components(
            Vec3::ZERO,
            Vec3::NEG_Y,
            15.0,
            Vec3::new(0.0, 1.0, 0.0),
            1.5,
            0.5,
            0.7,
        );
        assert!(uniform.add_spot_light(spot_light));
        assert_eq!(uniform.num_spot, 1);
    }

    #[test]
    fn test_lighting_uniform_max_lights() {
        let mut uniform = LightingUniform::new();

        // Fill directional lights
        for _ in 0..MAX_DIRECTIONAL_LIGHTS {
            assert!(uniform.add_directional_light(DirectionalLightUniform::new()));
        }
        // Should fail to add more
        assert!(!uniform.add_directional_light(DirectionalLightUniform::new()));
    }

    #[test]
    fn test_lighting_uniform_clear() {
        let mut uniform = LightingUniform::new();
        uniform.add_directional_light(DirectionalLightUniform::new());
        uniform.add_point_light(PointLightUniform::new());
        uniform.add_spot_light(SpotLightUniform::new());

        uniform.clear_lights();

        assert_eq!(uniform.num_directional, 0);
        assert_eq!(uniform.num_point, 0);
        assert_eq!(uniform.num_spot, 0);
    }

    #[test]
    fn test_lighting_uniform_set_ambient() {
        let mut uniform = LightingUniform::new();
        uniform.set_ambient(Vec3::new(0.5, 0.3, 0.2), 2.0);
        assert_eq!(uniform.ambient_color, [1.0, 0.6, 0.4, 1.0]);
    }

    #[test]
    fn test_struct_sizes_and_alignment() {
        // Verify struct sizes are as expected for GPU alignment
        assert_eq!(std::mem::size_of::<DirectionalLightUniform>(), 32);
        assert_eq!(std::mem::size_of::<PointLightUniform>(), 32);
        assert_eq!(std::mem::size_of::<SpotLightUniform>(), 64);

        // LightingUniform size calculation:
        // ambient_color: 16 bytes
        // directional_lights: 32 * 4 = 128 bytes
        // point_lights: 32 * 64 = 2048 bytes
        // spot_lights: 64 * 32 = 2048 bytes
        // counts + padding: 16 bytes
        // Total: 4256 bytes
        assert_eq!(std::mem::size_of::<LightingUniform>(), 4256);
    }

    #[test]
    fn test_directional_light_from_component() {
        let component =
            DirectionalLight::new(Vec3::new(0.0, -1.0, -1.0), Vec3::ONE).with_intensity(2.0);
        let uniform = DirectionalLightUniform::from_component(&component);

        // Direction should be normalized
        let expected_dir = Vec3::new(0.0, -1.0, -1.0).normalize();
        assert!((uniform.direction[0] - expected_dir.x).abs() < 1e-6);
        assert!((uniform.direction[1] - expected_dir.y).abs() < 1e-6);
        assert!((uniform.direction[2] - expected_dir.z).abs() < 1e-6);

        // Color should be multiplied by intensity
        assert_eq!(uniform.color, [2.0, 2.0, 2.0, 0.0]);
    }

    #[test]
    fn test_point_light_from_component() {
        let component = PointLight::new(Vec3::new(1.0, 0.5, 0.0), 20.0).with_intensity(1.5);
        let position = Vec3::new(5.0, 10.0, -3.0);
        let uniform = PointLightUniform::from_component(&component, position);

        assert_eq!(uniform.position, [5.0, 10.0, -3.0, 20.0]);
        assert_eq!(uniform.color, [1.5, 0.75, 0.0, 0.0]);
    }

    #[test]
    fn test_spot_light_from_component() {
        use std::f32::consts::PI;

        let component = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 25.0, PI / 4.0)
            .with_intensity(2.0)
            .with_inner_angle(PI / 8.0)
            .with_outer_angle(PI / 3.0);
        let position = Vec3::new(0.0, 5.0, 0.0);
        let uniform = SpotLightUniform::from_component(&component, position);

        assert_eq!(uniform.position, [0.0, 5.0, 0.0, 25.0]);
        assert_eq!(uniform.direction, [0.0, 0.0, -1.0, 0.0]);
        assert_eq!(uniform.color, [2.0, 2.0, 2.0, 0.0]);
        assert!((uniform.params[0] - (PI / 8.0).cos()).abs() < 1e-6);
        assert!((uniform.params[1] - (PI / 3.0).cos()).abs() < 1e-6);
    }

    #[test]
    fn test_lighting_uniform_set_ambient_from_component() {
        let mut uniform = LightingUniform::new();
        let ambient = AmbientLight::new(Vec3::new(0.2, 0.3, 0.4), 0.5);
        uniform.set_ambient_from_component(&ambient);

        assert_eq!(uniform.ambient_color, [0.1, 0.15, 0.2, 1.0]);
    }
}
