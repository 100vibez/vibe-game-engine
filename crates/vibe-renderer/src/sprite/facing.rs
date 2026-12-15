//! Sprites that turn to the camera (REQ-RND-068, ADR-0106).
//!
//! The row of such a sprite keeps its sides in the plane that it faces: x to the right and y
//! up. The shader turns them into the world with the axes of the camera of the frame, so the
//! row does not change when the camera turns.

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use super::{SpritePlace, SpriteRow};

/// Where a sprite is turned to.
///
/// A sprite that faces the camera keeps the scale of its entity, without its sign, and its
/// anchor stays at the place of the entity: it turns around the anchor. The rotation of the
/// entity does not matter. `mirror_x` and `mirror_y` mirror it as before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum SpriteFacing {
    /// Where its entity is turned to. From behind, it is seen mirrored.
    #[default]
    Entity = 0,
    /// To the camera, upright on the screen: it lies in a plane of the view. For particles,
    /// smoke, sparks and grass that is seen from above.
    Camera = 1,
    /// To the camera, but upright in the world: up stays +Y, and it turns only around the Y
    /// axis through its anchor. For trees and characters that stand on the ground. The higher
    /// the camera, the shorter it looks; from straight above it is not seen.
    CameraUpright = 2,
}

/// The right and the up in the world of the sprites that face a camera, for each facing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FacingAxes {
    /// For [`SpriteFacing::Camera`]: those of the camera.
    pub camera: [Vec3; 2],
    /// For [`SpriteFacing::CameraUpright`]: a right that is level, and +Y.
    pub upright: [Vec3; 2],
}

impl FacingAxes {
    /// The axes for a camera with this view matrix, from the world to the camera.
    pub fn of(view: &Mat4) -> Self {
        let axis = |row: usize| view.row(row).truncate().normalize_or_zero();
        let (right, up, toward) = (axis(0), axis(1), axis(2));
        // Level and across the view. A camera that looks straight down or up has no such
        // direction: then its right, made level, is used.
        let across = Vec3::Y.cross(toward);
        let level = if across.length_squared() > 1e-8 {
            across.normalize()
        } else {
            Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X)
        };
        Self {
            camera: [right, up],
            upright: [level, Vec3::Y],
        }
    }

    /// The right and the up of a facing, given as its number. `None` for
    /// [`SpriteFacing::Entity`], and for a number that names no facing.
    fn of_facing(&self, facing: u16) -> Option<[Vec3; 2]> {
        const CAMERA: u16 = SpriteFacing::Camera as u16;
        const UPRIGHT: u16 = SpriteFacing::CameraUpright as u16;
        match facing {
            CAMERA => Some(self.camera),
            UPRIGHT => Some(self.upright),
            _ => None,
        }
    }
}

impl SpriteRow {
    /// Where the picture of the sprite is in the world, for a camera with this view matrix,
    /// from the world to the camera. For a sprite that faces its entity it is
    /// [`Self::place`]; one that faces the camera is turned to it, as the shader turns it.
    #[must_use]
    pub fn place_seen_from(&self, view: &Mat4) -> SpritePlace {
        let Some([right, up]) = FacingAxes::of(view).of_facing(self.facing) else {
            return self.place;
        };
        let turn = |side: [f32; 3]| (right * side[0] + up * side[1]).to_array();
        SpritePlace {
            right: turn(self.place.right),
            down: turn(self.place.down),
            anchor: self.place.anchor,
        }
    }
}
