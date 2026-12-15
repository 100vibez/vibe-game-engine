//! What the GPU gets for a sprite.

use glam::{Mat4, Vec3};

use super::{PictureRect, Sprite, SpriteFacing};

/// Where the picture of a sprite is in the world.
///
/// For a sprite that faces the camera, `right` and `down` are in the plane that it faces: x to
/// the right and y up. [`SpriteRow::place_seen_from`] gives them in the world.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpritePlace {
    /// From a pixel of the picture to the one on its right.
    pub right: [f32; 3],
    /// From a pixel of the picture to the one below it.
    pub down: [f32; 3],
    /// The place of the anchor.
    pub anchor: [f32; 3],
}

/// A sprite as the shader reads it. The size of its picture is not in it: the shader asks the
/// texture.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpriteRow {
    /// Where it is.
    pub place: SpritePlace,
    /// [`Sprite::anchor`].
    pub anchor: [f32; 2],
    /// The part of the picture: x, y, width and height. A width of 0 is the whole picture.
    pub rect: [u16; 4],
    /// The colour, with the transparency from 0 to 1.
    pub color: [f32; 4],
    /// Which of the pictures of its draw call it shows, from 0 to
    /// [`PICTURES_PER_DRAW`](super::PICTURES_PER_DRAW) - 1: the place of its picture in
    /// [`Sprites::pictures`](super::Sprites::pictures). [`Self::new`] leaves it 0.
    pub picture: u16,
    /// Where it is turned to: a [`SpriteFacing`] as its number, `SpriteFacing::Camera as u16`.
    pub facing: u16,
}

impl SpriteRow {
    /// The row of a sprite whose entity is at `entity`, a matrix from the entity to the world.
    ///
    /// # Errors
    ///
    /// Why the sprite cannot be drawn, for a message.
    pub fn new(sprite: &Sprite, entity: &Mat4) -> Result<Self, &'static str> {
        let unit = 1.0 / sprite.pixels_per_unit;
        if !(unit > 0.0 && unit.is_finite()) {
            return Err("`pixels_per_unit` has to be a finite number above 0");
        }
        let [red, green, blue, alpha] = sprite.color;
        let color = [red.max(0.0), green.max(0.0), blue.max(0.0)];
        let mut numbers = sprite.color.iter().chain(&sprite.anchor);
        if !numbers.all(|number| number.is_finite()) {
            return Err("every number of `color` and `anchor` has to be finite");
        }
        let towards = |axis: Vec3, mirrored: bool| axis * if mirrored { -unit } else { unit };
        let [right, up] = sides_of(entity, sprite.facing);
        let place = SpritePlace {
            right: towards(right, sprite.mirror_x).to_array(),
            // The rows of a picture go down, and the world goes up.
            down: towards(up, !sprite.mirror_y).to_array(),
            anchor: entity.w_axis.truncate().to_array(),
        };
        let numbers = [place.right, place.down, place.anchor];
        if !numbers.as_flattened().iter().all(|n| n.is_finite()) {
            return Err("the place, the turn and the scale of its entity have to be finite");
        }
        Ok(Self {
            place,
            anchor: sprite.anchor,
            rect: sprite.rect.map_or(Ok([0; 4]), rect_of)?,
            color: [color[0], color[1], color[2], alpha.clamp(0.0, 1.0)],
            picture: 0,
            facing: sprite.facing as u16,
        })
    }
}

/// The right and the up of a sprite on an entity at `entity`: those of the entity, or, for
/// one that faces the camera, its scale along the right and the up of the plane it faces.
fn sides_of(entity: &Mat4, facing: SpriteFacing) -> [Vec3; 2] {
    let [right, up] = [entity.x_axis, entity.y_axis].map(|axis| axis.truncate());
    match facing {
        SpriteFacing::Entity => [right, up],
        SpriteFacing::Camera | SpriteFacing::CameraUpright => {
            [Vec3::X * right.length(), Vec3::Y * up.length()]
        }
    }
}

/// The part of a picture in 16 bits, which is more than the largest texture has pixels.
fn rect_of(rect: PictureRect) -> Result<[u16; 4], &'static str> {
    if rect.width == 0 || rect.height == 0 {
        return Err("`rect` has to have a width and a height");
    }
    let PictureRect {
        x,
        y,
        width,
        height,
    } = rect;
    Ok([x, y, width, height].map(|number| u16::try_from(number).unwrap_or(u16::MAX)))
}
