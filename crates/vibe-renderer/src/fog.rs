//! Fog system for atmospheric effects in the renderer.
//!
//! This module provides configurable fog effects including:
//! - Linear distance fog
//! - Exponential fog
//! - Exponential squared fog
//! - Height-based fog falloff
//!
//! Fog is applied in the fragment shader after lighting calculations but before
//! tonemapping, allowing fog color to be HDR-capable.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{FogSettings, FogMode};
//!
//! // Create exponential fog with blue-gray color
//! let fog = FogSettings {
//!     enabled: true,
//!     mode: FogMode::ExponentialSquared,
//!     color: [0.7, 0.8, 0.9],
//!     density: 0.02,
//!     ..Default::default()
//! };
//!
//! // Or use linear fog for more precise control
//! let linear_fog = FogSettings {
//!     enabled: true,
//!     mode: FogMode::Linear,
//!     color: [0.5, 0.6, 0.7],
//!     start: 10.0,
//!     end: 100.0,
//!     ..Default::default()
//! };
//! ```

use bevy_ecs::prelude::Resource;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Fog falloff mode.
///
/// Different fog modes produce different visual effects:
/// - `Linear`: Fog increases linearly between start and end distances
/// - `Exponential`: Fog increases exponentially based on density
/// - `ExponentialSquared`: More aggressive exponential falloff
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FogMode {
    /// Linear fog falloff between start and end distances.
    /// Use this for precise control over where fog begins and ends.
    Linear,
    /// Exponential fog falloff based on density.
    /// Produces a natural-looking fog that never fully obscures distant objects.
    Exponential,
    /// Exponential squared fog falloff (more aggressive than Exponential).
    /// This is the default mode and produces the most visually appealing results
    /// for most scenarios.
    #[default]
    ExponentialSquared,
}

/// Fog settings for atmospheric effects.
///
/// This struct configures all fog parameters and can be used as an ECS resource
/// to control scene fog globally.
///
/// # Fog Modes
///
/// - **Linear**: Fog factor = (end - distance) / (end - start)
/// - **Exponential**: Fog factor = exp(-density * distance)
/// - **ExponentialSquared**: Fog factor = exp(-(density * distance)^2)
///
/// # Height Fog
///
/// Height fog adds vertical falloff, making fog denser near the ground.
/// This is useful for creating ground mist or valley fog effects.
///
/// # Example
///
/// ```ignore
/// let fog = FogSettings {
///     enabled: true,
///     mode: FogMode::ExponentialSquared,
///     color: [0.7, 0.8, 0.9], // Blue-gray fog
///     density: 0.02,
///     height_falloff: 0.1,    // Fog density decreases with height
///     base_height: 0.0,       // Fog is thickest at y=0
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Resource)]
pub struct FogSettings {
    /// Whether fog is enabled. When false, no fog calculations are performed.
    pub enabled: bool,
    /// The fog falloff mode (linear, exponential, or exponential squared).
    pub mode: FogMode,
    /// Fog color in linear RGB (HDR values > 1.0 are supported for bright fog).
    pub color: [f32; 3],
    /// Fog density for exponential modes. Higher values create denser fog.
    /// Typical range: 0.001 to 0.1
    pub density: f32,
    /// Start distance for linear fog mode. Fog begins at this distance.
    pub start: f32,
    /// End distance for linear fog mode. Fog is fully opaque at this distance.
    pub end: f32,
    /// Height-based fog falloff rate. Higher values make fog dissipate faster
    /// as altitude increases.
    pub height_falloff: f32,
    /// Base height for height fog. Fog is thickest at this Y coordinate.
    pub base_height: f32,
}

impl Default for FogSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: FogMode::ExponentialSquared,
            color: [0.7, 0.8, 0.9], // Slight blue-gray
            density: 0.01,
            start: 10.0,
            end: 100.0,
            height_falloff: 0.1,
            base_height: 0.0,
        }
    }
}

impl FogSettings {
    /// Creates new fog settings with the given parameters.
    #[must_use]
    pub fn new(mode: FogMode, color: [f32; 3], density: f32) -> Self {
        Self {
            enabled: true,
            mode,
            color,
            density,
            ..Default::default()
        }
    }

    /// Creates linear fog with start and end distances.
    ///
    /// # Arguments
    ///
    /// * `color` - Fog color in linear RGB
    /// * `start` - Distance at which fog begins
    /// * `end` - Distance at which fog is fully opaque
    #[must_use]
    pub fn linear(color: [f32; 3], start: f32, end: f32) -> Self {
        Self {
            enabled: true,
            mode: FogMode::Linear,
            color,
            start,
            end,
            ..Default::default()
        }
    }

    /// Creates exponential fog with the given density.
    ///
    /// # Arguments
    ///
    /// * `color` - Fog color in linear RGB
    /// * `density` - Fog density (typical range: 0.001 to 0.1)
    #[must_use]
    pub fn exponential(color: [f32; 3], density: f32) -> Self {
        Self {
            enabled: true,
            mode: FogMode::Exponential,
            color,
            density,
            ..Default::default()
        }
    }

    /// Creates exponential squared fog with the given density.
    ///
    /// This mode produces more visually appealing fog in most scenarios.
    ///
    /// # Arguments
    ///
    /// * `color` - Fog color in linear RGB
    /// * `density` - Fog density (typical range: 0.001 to 0.1)
    #[must_use]
    pub fn exponential_squared(color: [f32; 3], density: f32) -> Self {
        Self {
            enabled: true,
            mode: FogMode::ExponentialSquared,
            color,
            density,
            ..Default::default()
        }
    }

    /// Sets the height fog parameters.
    ///
    /// # Arguments
    ///
    /// * `base_height` - Y coordinate where fog is thickest
    /// * `falloff` - Rate at which fog dissipates with altitude
    #[must_use]
    pub fn with_height_fog(mut self, base_height: f32, falloff: f32) -> Self {
        self.base_height = base_height;
        self.height_falloff = falloff;
        self
    }

    /// Enables or disables the fog.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// GPU uniform for fog parameters.
///
/// This struct is used to pass fog settings to the shader. It uses a layout
/// compatible with WGSL uniform buffers.
///
/// # Memory Layout
/// - Total size: 48 bytes (3 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FogUniform {
    /// Fog color (xyz) and density (w).
    pub color_density: [f32; 4],
    /// Start distance (x), end distance (y), height falloff (z), base height (w).
    pub distance_params: [f32; 4],
    /// Mode (x as u32), enabled (y as u32), padding (z, w).
    pub mode_enabled: [f32; 4],
}

impl FogUniform {
    /// Creates a new fog uniform with default values (fog disabled).
    #[must_use]
    pub fn new() -> Self {
        Self::from(&FogSettings::default())
    }
}

impl Default for FogUniform {
    fn default() -> Self {
        Self::new()
    }
}

impl From<&FogSettings> for FogUniform {
    fn from(settings: &FogSettings) -> Self {
        let mode: u32 = match settings.mode {
            FogMode::Linear => 0,
            FogMode::Exponential => 1,
            FogMode::ExponentialSquared => 2,
        };
        let enabled: u32 = if settings.enabled { 1 } else { 0 };

        Self {
            color_density: [
                settings.color[0],
                settings.color[1],
                settings.color[2],
                settings.density,
            ],
            distance_params: [
                settings.start,
                settings.end,
                settings.height_falloff,
                settings.base_height,
            ],
            mode_enabled: [
                f32::from_bits(mode),
                f32::from_bits(enabled),
                0.0,
                0.0,
            ],
        }
    }
}

/// Creates a fog bind group layout for the PBR pipeline.
///
/// The fog bind group contains a single uniform buffer with fog parameters.
/// This is typically bound as group 6 in the PBR pipeline.
///
/// # Arguments
///
/// * `device` - The WebGPU device
///
/// # Returns
///
/// A bind group layout for fog data.
pub fn create_fog_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Fog Bind Group Layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Creates a fog bind group from a fog uniform buffer.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `layout` - The fog bind group layout
/// * `buffer` - Buffer containing `FogUniform` data
///
/// # Returns
///
/// A bind group for fog data.
pub fn create_fog_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Fog Bind Group"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fog_settings_default() {
        let fog = FogSettings::default();
        assert!(!fog.enabled);
        assert_eq!(fog.mode, FogMode::ExponentialSquared);
        assert_eq!(fog.color, [0.7, 0.8, 0.9]);
        assert_eq!(fog.density, 0.01);
    }

    #[test]
    fn test_fog_settings_linear() {
        let fog = FogSettings::linear([0.5, 0.5, 0.5], 5.0, 50.0);
        assert!(fog.enabled);
        assert_eq!(fog.mode, FogMode::Linear);
        assert_eq!(fog.start, 5.0);
        assert_eq!(fog.end, 50.0);
    }

    #[test]
    fn test_fog_settings_exponential() {
        let fog = FogSettings::exponential([0.6, 0.7, 0.8], 0.05);
        assert!(fog.enabled);
        assert_eq!(fog.mode, FogMode::Exponential);
        assert_eq!(fog.density, 0.05);
    }

    #[test]
    fn test_fog_settings_exponential_squared() {
        let fog = FogSettings::exponential_squared([0.6, 0.7, 0.8], 0.03);
        assert!(fog.enabled);
        assert_eq!(fog.mode, FogMode::ExponentialSquared);
        assert_eq!(fog.density, 0.03);
    }

    #[test]
    fn test_fog_settings_with_height_fog() {
        let fog = FogSettings::exponential_squared([0.5, 0.5, 0.5], 0.02)
            .with_height_fog(-5.0, 0.2);
        assert_eq!(fog.base_height, -5.0);
        assert_eq!(fog.height_falloff, 0.2);
    }

    #[test]
    fn test_fog_uniform_from_settings() {
        let settings = FogSettings {
            enabled: true,
            mode: FogMode::Linear,
            color: [0.5, 0.6, 0.7],
            density: 0.02,
            start: 10.0,
            end: 100.0,
            height_falloff: 0.1,
            base_height: -2.0,
        };

        let uniform = FogUniform::from(&settings);

        // Check color and density
        assert_eq!(uniform.color_density[0], 0.5);
        assert_eq!(uniform.color_density[1], 0.6);
        assert_eq!(uniform.color_density[2], 0.7);
        assert_eq!(uniform.color_density[3], 0.02);

        // Check distance params
        assert_eq!(uniform.distance_params[0], 10.0);
        assert_eq!(uniform.distance_params[1], 100.0);
        assert_eq!(uniform.distance_params[2], 0.1);
        assert_eq!(uniform.distance_params[3], -2.0);

        // Check mode and enabled
        assert_eq!(f32::to_bits(uniform.mode_enabled[0]), 0); // Linear = 0
        assert_eq!(f32::to_bits(uniform.mode_enabled[1]), 1); // enabled = true
    }

    #[test]
    fn test_fog_uniform_mode_values() {
        let linear = FogSettings {
            mode: FogMode::Linear,
            ..Default::default()
        };
        let exp = FogSettings {
            mode: FogMode::Exponential,
            ..Default::default()
        };
        let exp2 = FogSettings {
            mode: FogMode::ExponentialSquared,
            ..Default::default()
        };

        assert_eq!(f32::to_bits(FogUniform::from(&linear).mode_enabled[0]), 0);
        assert_eq!(f32::to_bits(FogUniform::from(&exp).mode_enabled[0]), 1);
        assert_eq!(f32::to_bits(FogUniform::from(&exp2).mode_enabled[0]), 2);
    }

    #[test]
    fn test_fog_uniform_size() {
        // 3 x vec4 = 48 bytes
        assert_eq!(std::mem::size_of::<FogUniform>(), 48);
    }

    #[test]
    fn test_fog_uniform_alignment() {
        // Should be 4-byte aligned (f32 alignment)
        assert_eq!(std::mem::align_of::<FogUniform>(), 4);
    }
}
