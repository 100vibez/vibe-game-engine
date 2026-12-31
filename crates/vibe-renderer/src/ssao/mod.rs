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

/// A reach on the screen that nothing has, in heights of the picture.
const NO_LIMIT: f32 = 1.0e6;

/// Settings of ambient occlusion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsaoSettings {
    /// Distance in which surroundings count, in world units.
    pub radius: f32,

    /// How thick things are assumed to be, in world units. The picture shows only
    /// their front. Light passes behind what is thinner than its distance to the
    /// surface.
    pub thickness: f32,

    /// The most that the radius covers on the screen, as a part of the height of the picture
    /// (REQ-RND-177). `None`, the default, sets no limit. Nor does a number that is not
    /// greater than zero.
    ///
    /// Close to the camera the radius covers most of the picture, and the few samples lie far
    /// apart in the depth, which is slow to read. A limit saves that time, as in front of a
    /// dashboard, and makes corners lighter that are nearer than the distance where it begins,
    /// `radius / (2 * tan(view / 2) * largest_reach)` with the angle of view from top to
    /// bottom. With 0.1, a radius of 0.5 and 60 degrees, that is 4.3 units, so it is not for a
    /// room.
    #[serde(default)]
    pub largest_reach: Option<f32>,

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
}

impl Default for SsaoSettings {
    fn default() -> Self {
        Self {
            radius: DEFAULT_SSAO_RADIUS,
            thickness: DEFAULT_SSAO_THICKNESS,
            largest_reach: None,
            intensity: 1.0,
            slices: 1,
            steps: 6,
            blur_passes: 1,
            half_resolution: true,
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

    /// The largest reach as the shader takes it, which knows no missing one.
    fn reach_limit(&self) -> f32 {
        let limit = self.largest_reach.filter(|part| *part > 0.0);
        limit.map_or(NO_LIMIT, |part| part.min(NO_LIMIT))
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
    pub largest_reach: f32,
    pub _padding: u32,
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
