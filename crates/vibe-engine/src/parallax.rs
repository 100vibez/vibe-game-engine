//! Layers that follow the camera by a part, for depth in a 2D game (REQ-RND-070,
//! `docs/decisions/ADR-0109-layers-that-follow-the-camera.md`).

use serde::{Deserialize, Serialize};

/// Makes the sprites and the tile layers of its entity, and of all entities under it, go by on
/// the screen slower or faster than the world when the camera moves: far hills slower, a bush
/// in front faster.
///
/// They are drawn moved by `(1 - factor)` times the place of the camera, along the right and the
/// up of the camera. With the camera at the origin of the world they are where their transforms
/// put them. The place is that of the camera in the same frame, so the layer never lags behind:
/// also when the camera follows a body between two steps of physics. The transforms do not
/// change.
///
/// With a [`PixelArtView`](vibe_renderer::PixelArtView) the move is a whole number of pixels of
/// the art, so a layer of pixel art stays sharp at any factor.
///
/// Only the picture that the camera of the game draws moves the layer: the view of the editor
/// shows it where its transform puts it. Models, texts in the world and lights on the same
/// entities do not move. Of two of these components, the one nearer to the sprite counts.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_hills(mut commands: Commands) {
///     // Half as fast as the world to the sides, and a quarter as fast up and down.
///     commands.spawn((
///         Transform::from_xyz(0.0, 20.0, -5.0),
///         TileLayer::new("levels/hills.vtiles", "sprites/hills.vsheet"),
///         Parallax::new([0.5, 0.25]),
///     ));
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "Parallax": { "factor": [0.5, 0.25] }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parallax {
    /// How far the layer goes by on the screen when the camera moves, as a part of how far the
    /// world goes by: along the right of the camera, and along its up. 1 is as the world, 0.5
    /// half as far, and 0 not at all: the layer stays on the screen. Above 1 it goes by
    /// faster than the world. A number that is not finite counts as 1, with a warning.
    /// Default: 0.5 and 0.5.
    pub factor: [f32; 2],
}
vibe_core::component!(Parallax);

impl Default for Parallax {
    fn default() -> Self {
        Self { factor: [0.5; 2] }
    }
}

impl Parallax {
    /// A layer that goes by `factor` as fast as the world, along the right and the up of the
    /// camera.
    #[must_use]
    pub const fn new(factor: [f32; 2]) -> Self {
        Self { factor }
    }
}
