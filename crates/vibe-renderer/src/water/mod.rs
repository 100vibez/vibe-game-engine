//! A second view of opaque geometry above a level water mesh (ADR-0173).

mod depth;
mod lookup;
mod mirror;
mod pass;
mod pipeline;
mod seen;
mod visible;
mod wind;

use crate::WaterWaves;
use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;
use wgpu::TextureFormat;

use crate::pbr::SurfaceShader;
use crate::HDR_FORMAT;

pub use depth::{DepthOfWater, WaterDepth};
pub(crate) use mirror::MirroredDetail;
pub use mirror::MirroredPart;
pub(crate) use pass::WaterPass;
pub(crate) use visible::water_pieces;
pub use wind::WaterWind;

/// Mirror the scene above this horizontal opaque mesh in its water surface.
/// A strength of zero gives still water. One gives gentle ripples.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelWater {
    /// Multiplier for the slopes of the ripples.
    pub ripples: f32,
}
vibe_core::component!(LevelWater);

impl Default for LevelWater {
    fn default() -> Self {
        Self { ripples: 1.0 }
    }
}

/// The active body of water in this scene. The render table supplies its world-space plane.
#[derive(Clone, Debug)]
pub struct WaterBody {
    /// Entity carrying the mesh and the component.
    pub entity: Entity,
    /// Reflection settings for this frame.
    pub water: LevelWater,
    /// The time of the world in the picture, in seconds, if the world has a clock. The
    /// ripples are at this time, and without one they stand (REQ-RND-093, criterion 1).
    pub time: Option<f32>,
    /// How deep it is, if the scene says so with [`WaterDepth`]. The bed is seen through it then.
    pub depth: Option<DepthOfWater>,
    /// The wind that makes its ripples, if the scene has one for it.
    pub wind: Option<WaterWind>,
}

impl WaterBody {
    /// The steepest slope that its ripples can have.
    pub(crate) fn steepest(&self) -> f32 {
        let ripples = self.water.ripples.clamp(0.0, 2.0);
        match &self.wind {
            Some(wind) => wind.steepest(ripples),
            None => mirror::STEEPEST * ripples,
        }
    }
}

/// What the pass of the water is made for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WaterParts {
    /// How its own colour is lit.
    pub shader: SurfaceShader,
    /// What is in the view of the scene that it mirrors, or `None` for the sky and the probes.
    pub mirrored: Option<MirroredDetail>,
    /// Whether the bed is seen through it.
    pub has_depth: bool,
    /// Whether it reads the bed from a copy of the picture, and is not blended over it.
    pub copies_bed: bool,
    /// Whether it marks its pixels, so that they and what lies under them send no rays for the
    /// reflections on the screen.
    pub hides_rays: bool,
    /// How many waves of a wind it has, or `None` for the three that need none.
    pub waves: Option<WaterWaves>,
}

impl WaterParts {
    /// The formats of the pictures that the water is drawn into.
    fn pictures(self) -> Vec<TextureFormat> {
        let marks = self.hides_rays.then_some(lookup::MARKS_FORMAT);
        std::iter::once(HDR_FORMAT).chain(marks).collect()
    }
}
