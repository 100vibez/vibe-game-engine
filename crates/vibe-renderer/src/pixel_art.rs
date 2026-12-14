//! What a camera needs to know to keep pixel art sharp (REQ-RND-049,
//! `docs/decisions/ADR-0043-pixel-art-camera.md`).

use serde::{Deserialize, Serialize};

/// Keeps pixel art sharp in the view of the [`Camera`](crate::Camera) on the same entity, which
/// has to be one without perspective.
///
/// The view is drawn a little higher than the height of the camera asks for, so that a pixel of
/// the art is a whole number of pixels of the screen, at every size of the window. It never
/// shows less than the camera asks for, unless the window has fewer pixels than the art. The
/// camera, the sprites and the texts in the world are drawn at whole pixels of the art.
///
/// Only the picture knows of this: the `Transform` of the camera and of the sprites, and the
/// height of the camera, stay what the game wrote.
///
/// With perspective, and with a number that cannot be used, the camera draws as if this were
/// not there, and the log says so once.
///
/// ```
/// use vibe_renderer::{Camera, PixelArtView};
///
/// // A view of 320x180 pixels of the art in a window of 1920x1080. 16 of them are one unit.
/// let camera = (Camera::orthographic(180.0 / 16.0, 0.1, 100.0), PixelArtView::new(16.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PixelArtView {
    /// How many pixels of the art are one unit of the world, a finite number above 0: the same
    /// number as the [`pixels_per_unit`](crate::Sprite::pixels_per_unit) of the sprites.
    pub pixels_per_unit: f32,
}
vibe_core::component!(PixelArtView);

impl PixelArtView {
    /// For art of which this many pixels are one unit of the world.
    #[must_use]
    pub const fn new(pixels_per_unit: f32) -> Self {
        Self { pixels_per_unit }
    }
}

impl Default for PixelArtView {
    /// 100 pixels for each unit of the world, as a [`Sprite`](crate::Sprite) has.
    fn default() -> Self {
        Self::new(100.0)
    }
}
