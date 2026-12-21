//! Between points of a picture and points of the world (REQ-RND-042).

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::camera::{Camera, Projection};

/// A line in the world that starts at a point and goes on in one direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// Where it starts.
    pub origin: Vec3,
    /// Where it goes, with a length of 1.
    pub direction: Vec3,
}

impl Ray {
    /// A ray from `origin` in this direction, which can have any length but zero.
    #[must_use]
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize(),
        }
    }

    /// The point of the ray at this distance from its origin.
    #[must_use]
    pub fn point_at(&self, distance: f32) -> Vec3 {
        self.origin + self.direction * distance
    }

    /// Where the ray meets the plane through `point` that is perpendicular to `normal`. `None`
    /// when the plane is behind the origin, or the ray is parallel to it.
    ///
    /// A game in the plane of X and Y finds the point of its world under the cursor with
    /// `ray.meets_plane(Vec3::ZERO, Vec3::Z)`.
    #[must_use]
    pub fn meets_plane(&self, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let distance = normal.dot(point - self.origin) / normal.dot(self.direction);
        (distance.is_finite() && distance >= 0.0).then(|| self.point_at(distance))
    }
}

/// How a camera maps the world to a picture of a certain size, and back.
///
/// Points are in pixels of the window from its top left corner, to the right and down, as the
/// positions of the mouse and of touches are. The picture fills the window, unless it is shown
/// smaller or larger at a place of its own ([`CameraView::shown_at`]), as a
/// [`FixedView`](crate::FixedView) is.
///
/// In a game, `vibe-engine` keeps the one of the last picture as a resource. Any other is made
/// with [`CameraView::new`]. A game in the editor's Viewport sends the one of each frame to the
/// editor, which draws its tools over the frame with it (ADR-0130).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraView {
    position: Vec3,
    rotation: Quat,
    /// What a point in front of the camera is multiplied with to get its place in the picture,
    /// from -1 to 1. With perspective it is also divided by the depth.
    scale: Vec2,
    perspective: bool,
    near: f32,
    size: Vec2,
    /// Where the top left corner of the picture is in the window.
    corner: Vec2,
    /// Pixels of the window for one of the picture.
    factor: f32,
}
vibe_core::resource!(CameraView);

impl CameraView {
    /// The view of a camera with this place in the world, in a picture of `size` pixels.
    ///
    /// The camera looks along the -Z axis of its place, whose scale does not count. A width or
    /// a height below one pixel counts as one.
    #[must_use]
    pub fn new(camera: &Camera, place: Mat4, size: Vec2) -> Self {
        let size = size.max(Vec2::ONE);
        let (_, rotation, position) = place.to_scale_rotation_translation();
        let projection = camera.projection_matrix(size.x / size.y);
        let (perspective, near) = match camera.projection {
            Projection::Perspective { near, .. } => (true, near),
            Projection::Orthographic { near, .. } => (false, near),
        };
        Self {
            position,
            rotation,
            scale: Vec2::new(projection.x_axis.x, projection.y_axis.y),
            perspective,
            near,
            size,
            corner: Vec2::ZERO,
            factor: 1.0,
        }
    }

    /// The same view, with the picture shown in the window with its top left corner at
    /// `corner`, and each of its pixels `factor` pixels of the window wide and high. A factor
    /// that is not a finite number above 0 counts as 1.
    #[must_use]
    pub fn shown_at(self, corner: Vec2, factor: f32) -> Self {
        let factor = if factor > 0.0 && factor.is_finite() {
            factor
        } else {
            1.0
        };
        Self {
            corner,
            factor,
            ..self
        }
    }

    /// Orientation in world space, including the roll around the viewing direction.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    /// The height in world units at a depth of one unit, independent of display scaling.
    #[must_use]
    pub fn height_at_unit_depth(&self) -> f32 {
        2.0 / self.scale.y
    }

    /// Where the camera is in the world.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        self.position
    }

    /// Whether things far away are drawn smaller: `false` for an orthographic projection.
    #[must_use]
    pub fn is_perspective(&self) -> bool {
        self.perspective
    }

    /// The size of the picture in pixels of the window.
    #[must_use]
    pub fn size(&self) -> Vec2 {
        self.size * self.factor
    }

    /// Where the top left corner of the picture is in the window: (0, 0) unless the picture is
    /// shown at a place of its own. The picture covers the window from here to here plus
    /// [`CameraView::size`].
    #[must_use]
    pub fn corner(&self) -> Vec2 {
        self.corner
    }

    /// The ray of everything that is seen at a point of the window, such as
    /// `mouse.position()`. It starts where the view starts: at the near plane of the camera.
    ///
    /// A point outside the picture gives the ray that a larger picture would have there.
    #[must_use]
    pub fn ray(&self, point: impl Into<Vec2>) -> Ray {
        let part = (point.into() - self.corner) / self.size();
        let from_middle = Vec2::new(2.0 * part.x - 1.0, 1.0 - 2.0 * part.y) / self.scale;
        let (origin, direction) = if self.perspective {
            let direction = from_middle.extend(-1.0);
            (direction * self.near, direction)
        } else {
            (from_middle.extend(-self.near), Vec3::NEG_Z)
        };
        Ray::new(
            self.position + self.rotation * origin,
            self.rotation * direction,
        )
    }

    /// Where a point of the world is in the window. `None` when it is nearer than the near
    /// plane of the camera, as everything behind the camera is.
    ///
    /// The result can be outside the picture: compare it with [`CameraView::corner`] and
    /// [`CameraView::size`]. A point farther away than the camera draws has a place too, and one
    /// that something hides.
    #[must_use]
    pub fn point_of(&self, world: Vec3) -> Option<Vec2> {
        let seen = self.rotation.inverse() * (world - self.position);
        let depth = -seen.z;
        if depth < self.near || (self.perspective && depth <= 0.0) {
            return None;
        }
        let divisor = if self.perspective { depth } else { 1.0 };
        let place = seen.truncate() * self.scale / divisor;
        Some(self.corner + Vec2::new(0.5 + place.x * 0.5, 0.5 - place.y * 0.5) * self.size())
    }
}

#[cfg(test)]
mod tests;
