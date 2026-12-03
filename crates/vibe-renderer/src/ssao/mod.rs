//! Screen-Space Ambient Occlusion (SSAO) implementation.
//!
//! This module provides SSAO rendering capabilities for adding depth and realism
//! to 3D scenes by approximating ambient occlusion in screen space.
//!
//! # Algorithm
//!
//! 1. For every second pixel in each direction, reconstruct its position from the
//!    depth buffer, and count how many points in a hemisphere above the surface
//!    are behind something.
//! 2. Smooth the result, without mixing surfaces at different distances.
//! 3. Bring it to the resolution of the picture. Each pixel takes the results that
//!    belong to its own surface, so that edges stay sharp.
//!
//! Occlusion is soft, so a quarter of the pixels is enough for steps 1 and 2.
//!
//! # References
//!
//! - [John Chapman's SSAO Tutorial](http://john-chapman-graphics.blogspot.com/2013/01/ssao-tutorial.html)
//! - [Learn OpenGL: SSAO](https://learnopengl.com/Advanced-Lighting/SSAO)

mod pipeline;

pub use pipeline::SsaoPipeline;

use serde::{Deserialize, Serialize};

/// Default number of samples for SSAO.
pub const DEFAULT_SSAO_SAMPLE_COUNT: u32 = 16;

/// Default SSAO radius.
pub const DEFAULT_SSAO_RADIUS: f32 = 0.5;

/// Default SSAO bias.
pub const DEFAULT_SSAO_BIAS: f32 = 0.025;

/// Default SSAO intensity.
pub const DEFAULT_SSAO_INTENSITY: f32 = 1.0;

/// Default number of times that the result is smoothed.
pub const DEFAULT_BLUR_RADIUS: u32 = 1;

/// Size of the noise texture (4x4).
pub const NOISE_TEXTURE_SIZE: u32 = 4;

/// Maximum number of samples supported in the shader.
pub const MAX_SSAO_SAMPLES: usize = 64;

/// SSAO configuration settings.
///
/// Controls the quality and appearance of the ambient occlusion effect.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SsaoSettings {
    /// Sample radius in world units. Larger values detect occlusion at greater distances.
    /// Default: 0.5
    pub radius: f32,

    /// Depth bias to prevent self-occlusion artifacts.
    /// Default: 0.025
    pub bias: f32,

    /// Intensity/strength of the ambient occlusion effect.
    /// Values > 1.0 increase darkness, < 1.0 reduce it.
    /// Default: 1.0
    pub intensity: f32,

    /// Number of samples for each computed pixel (1-64).
    /// Higher values produce smoother results but are more expensive.
    /// Default: 16
    pub sample_count: u32,

    /// How many times the result is smoothed, in both directions.
    /// Default: 1
    pub blur_radius: u32,

    /// Whether SSAO is enabled.
    /// Default: true
    pub enabled: bool,
}

impl Default for SsaoSettings {
    fn default() -> Self {
        Self {
            radius: DEFAULT_SSAO_RADIUS,
            bias: DEFAULT_SSAO_BIAS,
            intensity: DEFAULT_SSAO_INTENSITY,
            sample_count: DEFAULT_SSAO_SAMPLE_COUNT,
            blur_radius: DEFAULT_BLUR_RADIUS,
            enabled: true,
        }
    }
}

impl SsaoSettings {
    /// Creates settings for high quality SSAO (more samples, larger radius).
    #[must_use]
    pub fn high_quality() -> Self {
        Self {
            radius: 0.75,
            bias: 0.02,
            intensity: 1.2,
            sample_count: 32,
            blur_radius: 1,
            enabled: true,
        }
    }

    /// Creates settings for low quality SSAO (fewer samples, smaller radius).
    /// Suitable for lower-end hardware.
    #[must_use]
    pub fn low_quality() -> Self {
        Self {
            radius: 0.3,
            bias: 0.03,
            intensity: 0.8,
            sample_count: 8,
            blur_radius: 1,
            enabled: true,
        }
    }

    /// Creates settings for medium quality SSAO.
    #[must_use]
    pub fn medium_quality() -> Self {
        Self::default()
    }
}

/// SSAO uniform data for GPU.
///
/// This structure is passed to the SSAO shader and contains all necessary
/// parameters for the SSAO calculation.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SsaoParams {
    /// Sample kernel (xyz = direction, w = unused).
    /// 64 samples maximum.
    pub samples: [[f32; 4]; MAX_SSAO_SAMPLES],

    /// Number of samples to use (clamped to `MAX_SSAO_SAMPLES`).
    pub sample_count: u32,

    /// Sample radius in view space.
    pub radius: f32,

    /// Depth bias to prevent self-occlusion.
    pub bias: f32,

    /// AO intensity multiplier.
    pub intensity: f32,
}

impl Default for SsaoParams {
    fn default() -> Self {
        Self {
            samples: [[0.0; 4]; MAX_SSAO_SAMPLES],
            sample_count: DEFAULT_SSAO_SAMPLE_COUNT,
            radius: DEFAULT_SSAO_RADIUS,
            bias: DEFAULT_SSAO_BIAS,
            intensity: DEFAULT_SSAO_INTENSITY,
        }
    }
}

/// Camera uniform for SSAO.
///
/// Contains the projection and inverse projection matrices needed
/// to reconstruct view-space positions from depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SsaoCameraUniform {
    /// Projection matrix.
    pub proj: [[f32; 4]; 4],

    /// Inverse projection matrix for position reconstruction.
    pub inverse_proj: [[f32; 4]; 4],

    /// Near plane distance.
    pub near: f32,

    /// Far plane distance.
    pub far: f32,

    /// Padding for alignment.
    pub _padding: [f32; 2],
}

impl Default for SsaoCameraUniform {
    fn default() -> Self {
        Self {
            proj: [[0.0; 4]; 4],
            inverse_proj: [[0.0; 4]; 4],
            near: 0.1,
            far: 1000.0,
            _padding: [0.0; 2],
        }
    }
}

/// Generates hemisphere sample points for SSAO.
///
/// The samples are distributed in a hemisphere oriented along +Z,
/// with more samples concentrated near the origin for better
/// close-range occlusion detection.
///
/// # Arguments
///
/// * `count` - Number of samples to generate (clamped to `MAX_SSAO_SAMPLES`)
///
/// # Returns
///
/// A vector of sample points as [x, y, z, w] where xyz is the direction
/// and w is unused.
#[must_use]
pub fn generate_hemisphere_samples(count: u32) -> Vec<[f32; 4]> {
    let count = count.min(MAX_SSAO_SAMPLES as u32) as usize;
    let mut samples = Vec::with_capacity(count);

    for i in 0..count {
        // Use Hammersley sequence for better distribution
        let xi = hammersley(i as u32, count as u32);

        // Generate point on hemisphere using cosine-weighted distribution
        let phi = 2.0 * std::f32::consts::PI * xi.0;
        let cos_theta = (1.0 - xi.1).sqrt();
        let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

        let x = sin_theta * phi.cos();
        let y = sin_theta * phi.sin();
        let z = cos_theta;

        // Scale sample to be more concentrated near the origin
        // This gives better close-range occlusion
        // The golden ratio spreads distances evenly over all directions. Using
        // the index directly would make all far samples point the same way.
        let scale = (i as f32 * 0.618_034).fract();
        let scale = lerp(0.1, 1.0, scale * scale);

        samples.push([x * scale, y * scale, z * scale, 0.0]);
    }

    samples
}

/// Generates a 2D point from the Hammersley sequence.
fn hammersley(i: u32, n: u32) -> (f32, f32) {
    (i as f32 / n as f32, radical_inverse_vdc(i))
}

/// Computes the radical inverse in base 2 (Van der Corput sequence).
fn radical_inverse_vdc(mut bits: u32) -> f32 {
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);

    bits as f32 * 2.328_306_4e-10 // 1.0 / 0x100000000
}

/// Linear interpolation between two values.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests;
