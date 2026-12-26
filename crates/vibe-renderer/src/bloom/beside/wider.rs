//! How much wider than it is a small or thin body is drawn.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use crate::objects::Bounds;

/// How much deeper than wide the surface of a body may be that is drawn wider, over the pixel and a
/// half around a point that the shader reads.
const DEEPEST: f32 = 9.0;

/// How many times wider a body is drawn, across the line of sight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::bloom) struct Wider {
    /// The direction in which the body is narrowest, for the camera. Zero for a compact body, which
    /// gets as much wider in all.
    pub narrow: Vec3,
    /// How many times wider in that direction, and in the one that is square to it.
    pub times: Vec2,
    /// The radius of a ball around the body as it is drawn.
    pub radius: f32,
    /// The width of the body where it is narrowest, in metres.
    pub width: f32,
}

impl Wider {
    /// `half_sides` go from the middle of the box of the body to its sides, `radius` is that of the
    /// ball around it, and `ahead` the line of sight. A body that is seen at least two times
    /// `least` wide in every direction is drawn as it is.
    pub fn of(
        half_sides: [Vec3; 3],
        radius: f32,
        least: f32,
        ahead: impl FnOnce() -> Vec3,
    ) -> Self {
        let round = (least / radius.max(1e-6)).max(1.0);
        let shortest = half_sides.map(Vec3::length_squared);
        let shortest = shortest.into_iter().fold(f32::MAX, f32::min);
        // A cube has a third, and a ball more.
        if shortest > 0.3 * radius * radius {
            return Self {
                narrow: Vec3::ZERO,
                times: Vec2::splat(round),
                radius: radius * round,
                width: 2.0 * radius,
            };
        }
        let (across, up) = ahead().any_orthonormal_pair();
        let seen = half_sides.map(|side| Vec2::new(side.dot(across), side.dot(up)));
        let narrow = narrowest(seen);
        let half = [narrow, narrow.perp()].map(|direction| {
            let half: f32 = seen.iter().map(|side| side.dot(direction).abs()).sum();
            half.max(least * 1e-3)
        });
        let times = Vec2::from(half.map(|half| (least / half).max(1.0)));
        // At most `least` to both sides, so not more than one and a half of it farther.
        let more = if times == Vec2::ONE { 0.0 } else { 1.5 * least };
        Self {
            narrow: across * narrow.x + up * narrow.y,
            times,
            radius: radius + more,
            width: 2.0 * half[0],
        }
    }

    /// Whether the body is drawn wider than it is.
    pub fn is_any(&self) -> bool {
        self.times.max_element() > 1.0
    }
}

/// The direction in which a few vectors reach the least, by the sum of their squares.
fn narrowest(seen: [Vec2; 3]) -> Vec2 {
    let across: f32 = seen
        .iter()
        .map(|side| side.x * side.x - side.y * side.y)
        .sum();
    let both: f32 = seen.iter().map(|side| 2.0 * side.x * side.y).sum();
    // The long direction, and a quarter of a turn from it the narrow one.
    Vec2::from_angle(both.atan2(across) / 2.0).perp()
}

/// How a glowing body is drawn, as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub(in crate::bloom) struct Enlarged {
    pub middle: [f32; 3],
    /// How many times wider it is drawn, square to `narrow`. 0 for a body that is not among these.
    pub wider: f32,
    /// [`Wider::narrow`].
    pub narrow: [f32; 3],
    /// How many times wider it is drawn in that direction.
    pub wider_narrow: f32,
    /// The radius of the ball around it.
    radius: f32,
    /// How far before a point of it another point of it may be that the shader reads for the first,
    /// in metres.
    ahead: f32,
    _padding: [f32; 2],
}

impl Enlarged {
    /// `pixel` is how large a pixel of the small picture is there, in metres.
    pub fn new(bounds: &Bounds, wider: &Wider, pixel: f32) -> Self {
        Self {
            middle: bounds.center.to_array(),
            wider: wider.times.y,
            narrow: wider.narrow.to_array(),
            wider_narrow: wider.times.x,
            radius: bounds.radius,
            ahead: 2.0 * wider.width + DEEPEST * pixel,
            _padding: [0.0; 2],
        }
    }
}
