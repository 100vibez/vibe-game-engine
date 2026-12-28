//! Fog system for atmospheric effects in the renderer.
//!
//! This module provides configurable fog effects including:
//! - Linear distance fog
//! - Exponential fog
//! - Exponential squared fog
//! - Height-based fog falloff
//!
//! Fog is applied in the fragment shader after lighting calculations but before
//! tonemapping. By default it is lit by the scene's sun and sky, and its colour is its
//! albedo (ADR-0129); the sky is seen through it too.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{FogSettings, FogMode};
//!
//! // Exponential fog of white droplets, lit by the sun and the sky
//! let fog = FogSettings {
//!     enabled: true,
//!     mode: FogMode::ExponentialSquared,
//!     color: [1.0, 1.0, 1.0],
//!     density: 0.02,
//!     ..Default::default()
//! };
//!
//! // Or linear fog of a fixed colour that ignores the lights
//! let linear_fog = FogSettings {
//!     enabled: true,
//!     mode: FogMode::Linear,
//!     color: [0.5, 0.6, 0.7],
//!     lit: false,
//!     start: 10.0,
//!     end: 100.0,
//!     ..Default::default()
//! };
//! ```

use crate::work::CountedDevice;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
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
/// The modes apply to the way through the fog, `s`: the distance, or with a height falloff the
/// distance in fog as thick as at the base height that the way is worth (ADR-0129).
///
/// - **Linear**: part that the fog hides = (s - start) / (end - start)
/// - **Exponential**: part that is seen through it = exp(-density * s)
/// - **`ExponentialSquared`**: part that is seen through it = exp(-(density * s)^2)
///
/// In the two exponential modes the first `clear_distance` metres from the camera hold no fog:
/// the way through it begins there. Linear fog has its `start` for that.
///
/// # Height Fog
///
/// Height fog adds vertical falloff, making fog denser near the ground: its density falls by
/// `exp(-height_falloff * (y - base_height))` above the base height and stays as it is below.
/// The sky above the horizon is seen through the fog of a rising ray, so it thins upwards.
///
/// # Light
///
/// With `lit` (the default), `color` is the albedo of the fog: it is lit by the scene's first
/// directional light, more brightly towards it (`anisotropy`), and by the sky and the ambient
/// light. Without, `color` is the light of the fog as the camera shows it, whatever the lights.
///
/// # Example
///
/// ```ignore
/// let fog = FogSettings {
///     enabled: true,
///     mode: FogMode::ExponentialSquared,
///     color: [1.0, 1.0, 1.0], // The albedo of white droplets
///     density: 0.02,
///     height_falloff: 0.1,    // Fog density decreases with height
///     base_height: 0.0,       // Fog is thickest at y=0
///     ..Default::default()
/// };
/// ```
///
/// In a scene file, a field that is left out takes its value from [`Default`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct FogSettings {
    /// Whether fog is enabled. When false, no fog calculations are performed.
    pub enabled: bool,
    /// The fog falloff mode (linear, exponential, or exponential squared).
    pub mode: FogMode,
    /// With `lit`, the albedo of the fog in linear RGB, from 0 to 1: the part of the light that
    /// it scatters. Without, the light of the fog after the exposure of the camera (values
    /// above 1.0 are brighter than white).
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
    /// Whether the fog is lit by the scene's sun, sky and ambient light, with `color` as its
    /// albedo. When false, `color` is its light, as the camera shows it.
    pub lit: bool,
    /// How much more of the sun's light the fog scatters forward than back: the `g` of the
    /// Henyey-Greenstein phase function, from -0.9 to 0.9. 0 scatters alike in all directions;
    /// the fog seen towards the sun is brighter the larger it is.
    pub anisotropy: f32,
    /// The distance from the camera that the exponential modes leave clear, in metres: what is
    /// nearer keeps its light as it is, and the fog of what is farther counts from there. 0, the
    /// default, has the fog begin at the camera. Linear fog uses `start`.
    pub clear_distance: f32,
}
vibe_core::resource!(FogSettings);

/// The default `anisotropy`: a glow around the sun about 65 times as bright as the sun's part
/// of the fog away from it (ADR-0129).
pub const DEFAULT_ANISOTROPY: f32 = 0.6;
/// The largest `anisotropy` that the shader uses, either way.
const MAX_ANISOTROPY: f32 = 0.9;

impl Default for FogSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: FogMode::ExponentialSquared,
            color: [1.0, 1.0, 1.0],
            density: 0.01,
            start: 10.0,
            end: 100.0,
            height_falloff: 0.1,
            base_height: 0.0,
            lit: true,
            anisotropy: DEFAULT_ANISOTROPY,
            clear_distance: 0.0,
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

    /// Leaves the first `distance` metres from the camera clear, in the exponential modes.
    #[must_use]
    pub fn with_clear_distance(mut self, distance: f32) -> Self {
        self.clear_distance = distance;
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
/// - Total size: 96 bytes (6 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FogUniform {
    /// Fog color (xyz) and density (w).
    pub color_density: [f32; 4],
    /// Start distance (x), end distance (y), height falloff (z), base height (w).
    pub distance_params: [f32; 4],
    /// Mode (x), enabled (y), lit (z), anisotropy (w).
    pub mode_enabled: [f32; 4],
    /// The direction towards the sun that lights the fog (xyz).
    pub sun_direction: [f32; 4],
    /// The light of that sun after the exposure: its colour times its illuminance (xyz).
    pub sun_light: [f32; 4],
    /// The ambient light of the scene after the exposure (xyz), and the distance from the
    /// camera that the exponential modes leave clear (w).
    pub ambient: [f32; 4],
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

/// The distance that the shader leaves clear: none in linear fog, and never less than none.
fn clear_distance(settings: &FogSettings) -> f32 {
    match settings.mode {
        FogMode::Linear => 0.0,
        FogMode::Exponential | FogMode::ExponentialSquared => settings.clear_distance.max(0.0),
    }
}

impl From<&FogSettings> for FogUniform {
    fn from(settings: &FogSettings) -> Self {
        let mode: u32 = match settings.mode {
            FogMode::Linear => 0,
            FogMode::Exponential => 1,
            FogMode::ExponentialSquared => 2,
        };
        let enabled: u32 = u32::from(settings.enabled);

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
                mode as f32,
                enabled as f32,
                f32::from(u8::from(settings.lit)),
                settings.anisotropy.clamp(-MAX_ANISOTROPY, MAX_ANISOTROPY),
            ],
            sun_direction: [0.0; 4],
            sun_light: [0.0; 4],
            ambient: [0.0, 0.0, 0.0, clear_distance(settings)],
        }
    }
}

impl FogUniform {
    /// The same fog lit by a sun, given as the direction towards it and its light (colour
    /// times illuminance), and by the scene's ambient light, both after the exposure.
    #[must_use]
    pub fn lit_by(mut self, sun: Option<(Vec3, Vec3)>, ambient: Vec3) -> Self {
        let (towards, light) = sun.unwrap_or((Vec3::Y, Vec3::ZERO));
        self.sun_direction = towards.normalize_or_zero().extend(0.0).to_array();
        self.sun_light = light.extend(0.0).to_array();
        self.ambient = ambient.extend(self.ambient[3]).to_array();
        self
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
#[must_use]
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
#[must_use]
pub fn create_fog_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Fog Bind Group"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

#[cfg(test)]
mod tests;
