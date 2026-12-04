//! Screen-space ambient occlusion: how much of the surroundings is free.
//!
//! 1. For every second pixel in each direction, look along a line through the depth
//!    of the picture, and mark which directions are closed. The sum is the integral
//!    that a path tracer computes, as far as the picture shows the surroundings.
//! 2. Smooth the result, without mixing surfaces at different distances.
//! 3. Bring it to the resolution of the picture. Each pixel takes the results that
//!    belong to its own surface, so that edges stay sharp.
//!
//! The method is GTAO with a visibility bitmask, and a way of our own to tell thin
//! things from surfaces that continue unseen. `devlog/research/study-ambient-occlusion.md`
//! has the sources and the comparison with a path tracer.

mod pipeline;

pub use pipeline::SsaoPipeline;

use serde::{Deserialize, Serialize};

/// Default distance in which surroundings count, in world units.
pub const DEFAULT_SSAO_RADIUS: f32 = 0.5;

/// Default thickness of things, in world units.
pub const DEFAULT_SSAO_THICKNESS: f32 = 0.1;

/// Settings of ambient occlusion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsaoSettings {
    /// Distance in which surroundings count, in world units.
    pub radius: f32,

    /// How thick things are assumed to be, in world units. The picture shows only
    /// their front. Light passes behind what is thinner than its distance to the
    /// surface.
    pub thickness: f32,

    /// Strength. 1 is what a path tracer gives.
    pub intensity: f32,

    /// Directions in which each pixel looks.
    pub slices: u32,

    /// Samples in each of the two halves of a direction.
    pub steps: u32,

    /// How many times the result is smoothed, in both directions.
    pub blur_passes: u32,

    /// Computes one result for four pixels.
    pub half_resolution: bool,

    /// Whether the effect is on.
    pub enabled: bool,
}

impl Default for SsaoSettings {
    fn default() -> Self {
        Self {
            radius: DEFAULT_SSAO_RADIUS,
            thickness: DEFAULT_SSAO_THICKNESS,
            intensity: 1.0,
            slices: 1,
            steps: 6,
            blur_passes: 1,
            half_resolution: true,
            enabled: true,
        }
    }
}

impl SsaoSettings {
    /// For fast machines.
    #[must_use]
    pub fn high_quality() -> Self {
        Self {
            slices: 2,
            ..Self::default()
        }
    }

    /// For slow machines.
    #[must_use]
    pub fn low_quality() -> Self {
        Self {
            steps: 3,
            ..Self::default()
        }
    }

    /// The default.
    #[must_use]
    pub fn medium_quality() -> Self {
        Self::default()
    }

    /// Pixels of the picture for one result, in both directions.
    fn scale(&self) -> u32 {
        if self.half_resolution {
            2
        } else {
            1
        }
    }
}

/// The settings as the shader reads them.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SsaoParams {
    pub radius: f32,
    pub thickness: f32,
    pub intensity: f32,
    pub slices: u32,
    pub steps: u32,
    pub scale: u32,
    pub _padding: [u32; 2],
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

#[cfg(test)]
mod tests;
