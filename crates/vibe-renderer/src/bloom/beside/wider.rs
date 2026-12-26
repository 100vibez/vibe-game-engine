//! How much wider than it is a small or thin body is drawn.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use crate::objects::Bounds;

/// How far from a point the shader reads the depth of small bodies, in pixels of the small picture:
/// one to each side.
const READ: f32 = std::f32::consts::SQRT_2;

/// How the camera sees a place.
#[derive(Debug, Clone, Copy)]
pub(in crate::bloom) struct Sight {
    /// The direction in which it looks there.
    pub ahead: Vec3,
    /// How large a pixel of the small picture is there, in metres.
    pub pixel: f32,
}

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
    /// How far before a point of the body another point of it may be that is read for the first, in
    /// metres. Only what is nearer than that hides the point, so the body never hides itself. 0 for
    /// a body that is drawn as it is: it is not in the depth that is read.
    pub ahead: f32,
}

impl Wider {
    /// For a body with a ball of this radius around it, which is drawn as it is.
    pub fn none(radius: f32) -> Self {
        Self {
            narrow: Vec3::ZERO,
            times: Vec2::ONE,
            radius,
            ahead: 0.0,
        }
    }

    /// `half_sides` go from the middle of the box of the body to its sides, `radius` is that of the
    /// ball around it, and `sight` tells how the camera sees a place so far from the middle. A body
    /// that is seen at least two times `least` wide in every direction is drawn as it is.
    pub fn of(
        half_sides: [Vec3; 3],
        radius: f32,
        least: f32,
        sight: impl Fn(Vec3) -> Sight,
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
                ahead: if round > 1.0 { 2.0 * radius } else { 0.0 },
            };
        }
        let (across, up) = sight(Vec3::ZERO).ahead.any_orthonormal_pair();
        let seen = half_sides.map(|side| Vec2::new(side.dot(across), side.dot(up)));
        let narrow = narrowest(seen);
        let half = [narrow, narrow.perp()].map(|direction| {
            let half: f32 = seen.iter().map(|side| side.dot(direction).abs()).sum();
            half.max(least * 1e-3)
        });
        let times = Vec2::from(half.map(|half| (least / half).max(1.0)));
        let mut wider = Self {
            narrow: across * narrow.x + up * narrow.y,
            times,
            radius,
            ahead: 0.0,
        };
        if wider.is_any() {
            // At most `least` to both sides, so not more than one and a half of it farther.
            wider.radius += 1.5 * least;
            let by_length = |a: &Vec3, b: &Vec3| a.length_squared().total_cmp(&b.length_squared());
            let long = half_sides.into_iter().max_by(by_length).unwrap_or_default();
            // The pixels are larger and the lines of sight flatter at one end than at the other.
            let ends = [-long, Vec3::ZERO, long].map(|place| deepest(half_sides, sight(place)));
            wider.ahead = ends.into_iter().fold(0.0, f32::max).min(2.0 * radius);
        }
        wider
    }

    /// Whether another body may hide a part of this one although it is not nearer than the ball
    /// around it, which has the given radius.
    pub fn is_long(&self, radius: f32) -> bool {
        self.is_any() && self.ahead < 2.0 * radius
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

/// How much nearer than a point of a box another point of it may be, at most, that the camera sees
/// up to [`READ`] pixels beside the first.
///
/// From one point to the other it goes at most two times each half side. For any direction
/// `slope` across the line of sight, the way ahead is the way along `slope` and the rest, and each is
/// at most the length of its parts. So every `slope` gives a bound: none, that of the longest side,
/// and that of the plane of the two longest. The least of them counts. One that is not a number,
/// for a box that is seen from its end, is left out by `min`.
pub(in crate::bloom) fn deepest(half_sides: [Vec3; 3], sight: Sight) -> f32 {
    let (ahead, apart) = (sight.ahead, READ * sight.pixel);
    let mut sides = half_sides;
    sides.sort_by(|a, b| b.length_squared().total_cmp(&a.length_squared()));
    let across = |way: Vec3| way - ahead * way.dot(ahead);
    let bound = |slope: Vec3| {
        let rest: f32 = sides.iter().map(|side| side.dot(ahead - slope).abs()).sum();
        slope.length() * apart + 2.0 * rest
    };
    let [long, second, _] = sides;
    let along = across(long) * (long.dot(ahead) / across(long).length_squared());
    let normal = long.cross(second);
    let flat = -across(normal) / normal.dot(ahead);
    // Beside the middle of the picture, a way across the line of sight goes a little deeper too.
    apart + bound(Vec3::ZERO).min(bound(along)).min(bound(flat))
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
    pub radius: f32,
    /// [`Wider::ahead`].
    ahead: f32,
    _padding: [f32; 2],
}

impl Enlarged {
    pub fn new(bounds: &Bounds, wider: &Wider) -> Self {
        Self {
            middle: bounds.center.to_array(),
            wider: wider.times.y,
            narrow: wider.narrow.to_array(),
            wider_narrow: wider.times.x,
            radius: bounds.radius,
            ahead: wider.ahead,
            _padding: [0.0; 2],
        }
    }
}
