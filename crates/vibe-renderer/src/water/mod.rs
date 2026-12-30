//! A second view of opaque geometry above a level water mesh (ADR-0173).

mod lookup;
mod pass;
mod pipeline;
mod visible;

use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;

pub(crate) use lookup::MARKS_FORMAT;
pub(crate) use pass::WaterPass;
pub(crate) use visible::water_pieces;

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
#[derive(Clone, Copy, Debug)]
pub struct WaterBody {
    /// Entity carrying the mesh and the component.
    pub entity: Entity,
    /// Reflection settings for this frame.
    pub water: LevelWater,
    /// The time of the world in the picture, in seconds, if the world has a clock. The
    /// ripples are at this time, and without one they stand (REQ-RND-093, criterion 1).
    pub time: Option<f32>,
}
