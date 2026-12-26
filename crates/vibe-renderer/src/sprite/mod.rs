//! Sprites: pictures, or parts of pictures, in the world (REQ-RND-044, REQ-RND-045,
//! `docs/decisions/ADR-0038-sprites.md`).
//!
//! [`Sprite`] is the component. [`SpriteRow`] is what the GPU gets for one, and [`Sprites`]
//! holds the rows of a frame, which [`SpritePass`](crate::pass::SpritePass) draws.

mod balls;
mod facing;
mod gpu;
mod pictures;
mod row;

use glam::Vec4;
use serde::{Deserialize, Serialize};

pub(crate) use facing::FacingAxes;
pub use facing::SpriteFacing;
pub use gpu::{SpriteBlock, SpriteFrame, SpriteRun, SpriteShift, Sprites};
pub(crate) use gpu::{BLOCK_PLACE_LAYOUT, PLACE_LAYOUT, ROW_LAYOUT};
pub(crate) use pictures::picture_layout;
pub use pictures::{SpritePicture, SpritePictures, PICTURES_PER_DRAW};
pub use row::{SpritePlace, SpriteRow};

/// A picture in the world, or a part of one, at the place of its entity.
///
/// It is flat, and follows the position, the rotation and the scale of the entity and its
/// parents. Without a rotation it lies in the plane of X and Y and is seen from +Z: to the
/// right is +X, and up is +Y. From behind it is seen mirrored. With [`Self::facing`] it turns
/// to the camera instead.
///
/// No light of the scene changes it. Its colours are those of the picture, until exposure and
/// the tone curve of the frame change them as they change everything in the world, and fog.
///
/// Solid objects in front of it hide it. It does not hide them, and casts no shadow. Sprites
/// are drawn from far to near by the depth of their entities along the view. Of two sprites at
/// the same depth, that of the later entity is in front.
///
/// ```
/// use vibe_renderer::{PictureRect, Sprite, SpriteFacing};
///
/// // The whole picture. 100 of its pixels are one unit of the world.
/// let card = Sprite::new("cards/queen.png");
///
/// // The third cell in the first row of a sheet, one unit wide, that stands on its entity.
/// let hero = Sprite::new("sprites/hero.png")
///     .with_rect(PictureRect::new(32, 0, 16, 24))
///     .with_pixels_per_unit(16.0)
///     .with_anchor([0.5, 1.0]);
///
/// // A tree in a 3D forest, that stands on its entity and turns to the camera.
/// let tree = Sprite::new("trees/pine.png")
///     .with_anchor([0.5, 1.0])
///     .with_facing(SpriteFacing::CameraUpright);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sprite {
    /// The picture, as the path of its file. How it is read, and whether it has smaller
    /// versions, is in the settings beside the file.
    ///
    /// A sprite whose picture is not loaded yet is not drawn. One without a picture shows its
    /// colour alone, and so does one whose picture failed, like the texture of a
    /// [`Material`](crate::Material). Without a [`rect`](Self::rect), it is then one pixel
    /// large.
    pub picture: Option<String>,
    /// The part of the picture that is shown. `None` for the whole picture.
    ///
    /// Nothing beside the part shows at its edges. Where the part reaches out of the picture,
    /// the pixels at the edge of the picture go on. A part without a width or a height is not
    /// drawn.
    pub rect: Option<PictureRect>,
    /// How many pixels of the picture make one unit of the world. A sprite is not drawn when
    /// this is not a finite number above 0.
    pub pixels_per_unit: f32,
    /// The point of the sprite that is at the place of the entity, and around which it turns
    /// and is mirrored: parts of the width and the height, from the top left corner.
    /// `[0.5, 1.0]` is the middle of the lower edge. It can be outside the sprite.
    pub anchor: [f32; 2],
    /// Multiplies the colours and the transparency of the picture, linear RGBA. Colours above
    /// 1 are brighter than the picture, and glow when bloom is on.
    pub color: [f32; 4],
    /// Whether left and right change places, around the anchor.
    pub mirror_x: bool,
    /// Whether top and bottom change places, around the anchor.
    pub mirror_y: bool,
    /// Where it is turned to: where its entity is turned to, or to the camera.
    pub facing: SpriteFacing,
    /// Whether the sprite is drawn.
    pub visible: bool,
}
vibe_core::component!(Sprite);

/// A part of a picture, in its pixels from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PictureRect {
    /// The pixels to the left of the part.
    pub x: u32,
    /// The pixels above the part.
    pub y: u32,
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

impl PictureRect {
    /// A part from its left and upper edge, its width and its height.
    #[must_use]
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether all of the part is inside a picture of this width and height.
    #[must_use]
    pub fn is_inside(&self, [width, height]: [u32; 2]) -> bool {
        let fits =
            |first: u32, size: u32, all: u32| first.checked_add(size).is_some_and(|end| end <= all);
        fits(self.x, self.width, width) && fits(self.y, self.height, height)
    }
}

impl From<[u32; 4]> for PictureRect {
    /// From the left edge, the upper edge, the width and the height, as a sheet file has them.
    fn from([x, y, width, height]: [u32; 4]) -> Self {
        Self::new(x, y, width, height)
    }
}

impl Default for Sprite {
    /// White, with its middle at the entity, and 100 pixels for each unit of the world. A
    /// picture of some hundred pixels is then some units large, which is the size that
    /// physics, lights and cameras start with.
    fn default() -> Self {
        Self {
            picture: None,
            rect: None,
            pixels_per_unit: 100.0,
            anchor: [0.5; 2],
            color: [1.0; 4],
            mirror_x: false,
            mirror_y: false,
            facing: SpriteFacing::Entity,
            visible: true,
        }
    }
}

impl Sprite {
    /// A whole picture, as the path of its file.
    #[must_use]
    pub fn new(picture: impl Into<String>) -> Self {
        Self {
            picture: Some(picture.into()),
            ..Self::default()
        }
    }

    /// Shows a part of the picture.
    #[must_use]
    pub fn with_rect(mut self, rect: PictureRect) -> Self {
        self.rect = Some(rect);
        self
    }

    /// Sets how many pixels of the picture make one unit of the world.
    #[must_use]
    pub fn with_pixels_per_unit(mut self, pixels: f32) -> Self {
        self.pixels_per_unit = pixels;
        self
    }

    /// Sets the point of the sprite that is at the place of the entity.
    #[must_use]
    pub fn with_anchor(mut self, anchor: [f32; 2]) -> Self {
        self.anchor = anchor;
        self
    }

    /// Sets the colour that multiplies the picture.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<Vec4>) -> Self {
        self.color = color.into().to_array();
        self
    }

    /// Sets where the sprite is turned to.
    #[must_use]
    pub fn with_facing(mut self, facing: SpriteFacing) -> Self {
        self.facing = facing;
        self
    }
}

#[cfg(test)]
mod tests;
