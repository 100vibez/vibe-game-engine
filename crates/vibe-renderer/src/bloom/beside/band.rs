//! The band around the edge of the picture, and what lies in it.

use glam::{Mat4, Vec3};

use super::hidden::Small;
use super::wider::Enlarged;
use super::{Canvas, SMALLER};
use crate::culling::Frustum;

/// How far from a pixel the filter of bloom reads this picture, in its own pixels: one for the
/// place in the filter, one for the four pixels that are read there, and one for a body that
/// covers a part of a pixel.
const REACH: f32 = 3.0;

/// The band around the edge of the picture, as the camera sees it.
pub(in crate::bloom) struct Band {
    outer: Frustum,
    inner: Frustum,
    pub eye: Vec3,
    pub view: Mat4,
    /// Pixels of the small picture that a metre has at a distance of one, or at every distance.
    pixels: f32,
    perspective: bool,
}

impl Band {
    /// The band of a camera with a projection and a view, which stands at `eye`.
    #[allow(clippy::cast_precision_loss)]
    pub fn new(canvas: Canvas, projection: Mat4, view: Mat4, eye: Vec3) -> Self {
        let seen = projection * view;
        let inside = canvas.inside() as f32;
        Self {
            outer: Frustum::from_view_proj(&canvas.widened(seen, canvas.border as f32)),
            inner: Frustum::from_view_proj(&canvas.widened(seen, -inside)),
            eye,
            view,
            pixels: projection.y_axis.y.abs() * canvas.height as f32 / 2.0 / SMALLER as f32,
            perspective: projection.w_axis.w == 0.0,
        }
    }

    /// How large a pixel of the small picture is at a place, in metres.
    pub fn pixel(&self, place: Vec3) -> f32 {
        let away = place.distance(self.eye).max(0.01);
        if self.perspective {
            away / self.pixels
        } else {
            1.0 / self.pixels
        }
    }

    /// The direction in which the camera looks at a place.
    pub fn ahead(&self, place: Vec3) -> Vec3 {
        if self.perspective {
            (place - self.eye).try_normalize().unwrap_or(Vec3::NEG_Z)
        } else {
            -self.view.row(2).truncate()
        }
    }

    /// The sides of the picture at which bloom may read the light of a sphere that is drawn into
    /// the small picture, a bit for each: left, right, bottom and top. At a corner there are two.
    ///
    /// This is the test of [`Self::has`] with [`REACH`] more, so each sphere in the band has a side.
    pub fn sides(&self, middle: Vec3, radius: f32) -> u32 {
        let reach = radius + REACH * self.pixel(middle);
        let sides = self.inner.as_vec4_array().into_iter().take(4).enumerate();
        let near = sides.filter(|(_, side)| side.dot(middle.extend(1.0)) < reach);
        near.fold(0, |all, (side, _)| all | 1 << side)
    }

    /// Whether a small body may hide a part of one that is drawn as wide as it is.
    pub fn hides(&self, small: &Enlarged, large: &Enlarged) -> bool {
        let [front, middle] = [small, large].map(|body| Vec3::from(body.middle));
        let deep = |place: Vec3| -self.view.transform_point3(place).z;
        let ahead = self.ahead(front);
        // What a ball hides gets wider with the distance from the eye.
        let grows = if self.perspective {
            let near = front.distance(self.eye) - small.radius;
            (middle.distance(self.eye) + large.radius) / near.max(0.01)
        } else {
            1.0
        };
        let beside = (middle - front).reject_from_normalized(ahead).length();
        // The shader reads the depth up to a pixel to each side of a point.
        let reach = small.radius + 2.0 * self.pixel(front);
        deep(front) - small.radius < deep(middle) + large.radius
            && beside < large.radius + reach * grows
    }

    /// Where the camera sees a small or thin body with a sphere around it, in pixels of the small
    /// picture.
    pub fn small(&self, row: usize, middle: Vec3, radius: f32, is_long: bool) -> Small {
        let seen = self.view.transform_point3(middle);
        let deep = -seen.z;
        // A sphere beside the line of sight is seen longer than wide.
        let (nearer, longer) = if self.perspective {
            let deep = deep.max(1e-3);
            (self.pixels / deep, seen.length() / deep)
        } else {
            (self.pixels, 1.0)
        };
        Small {
            row,
            place: seen.truncate() * nearer,
            // The shader reads the depth up to one pixel and a half from a point.
            reach: radius * nearer * longer + 1.5,
            front: deep - radius,
            is_long,
        }
    }

    /// Whether a sphere reaches into the band: it is in the wide picture, and not whole in the
    /// inner part, which does without the small one.
    pub fn has(&self, middle: Vec3, radius: f32) -> bool {
        let sides = &self.inner.as_vec4_array()[..4];
        self.outer.intersects_sphere(middle, radius)
            && sides
                .iter()
                .any(|side| side.dot(middle.extend(1.0)) < radius)
    }
}
