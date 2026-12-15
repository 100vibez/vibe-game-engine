//! What the Viewport pane tells the code that renders the scene about its markers, and what
//! that code measures for them (REQ-EDITOR-157).

use std::collections::HashMap;

use glam::Vec3;
use uuid::Uuid;

/// A marker that the Viewport pane drew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnMarker {
    /// The entity it stands for.
    pub entity: Uuid,
    /// The place of the entity in the world.
    pub position: Vec3,
    /// Its centre in the window, in points.
    pub centre: egui::Pos2,
    /// The radius of its disc, in points.
    pub radius: f32,
}

/// The markers of the last frame of the Viewport pane, and how much of each the scene hides.
#[derive(Debug, Clone, Default)]
pub struct MarkerLink {
    /// The markers drawn, the far ones first. The pane writes them in each frame.
    pub drawn: Vec<DrawnMarker>,
    /// How much of the disc of each marker the scene hides, from 0 to 1, by its entity. The
    /// code that renders the scene measures it in the depth of its picture; until it has, or
    /// without one, nothing is hidden.
    pub hidden: HashMap<Uuid, f32>,
}

impl MarkerLink {
    /// How much of the marker of `entity` the scene hides, from 0 to 1.
    #[must_use]
    pub fn hidden(&self, entity: Uuid) -> f32 {
        self.hidden.get(&entity).copied().unwrap_or(0.0)
    }
}
