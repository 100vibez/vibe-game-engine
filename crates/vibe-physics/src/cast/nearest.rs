//! How near a part of a collider is to the middle of a shape, and which of the parts that it
//! lies in is the one to keep (REQ-PHYS-018, Notes; REQ-PHYS-046, criterion 8).
//!
//! The distances are found in `f64`, each with the two numbers that it lies between. Where these
//! leave open which part is the nearest, the parts are compared without rounding
//! ([`super::exact`]). That `f64` cannot tell two distances apart does not make them equal.

use glam::DVec3;

use super::exact::{self, Place};
use crate::rapier::math::Vector;
use crate::rapier::parry::query::ShapeCastHit;
use crate::rapier::parry::shape::Shape;

/// A part of a collider that a shape lies in when its cast begins.
#[derive(Clone, Copy)]
pub(super) struct Met {
    /// The number of the part in its collider.
    pub number: u32,
    pub part: Part,
    /// What the cast against the part alone gives.
    pub hit: ShapeCastHit,
}

/// Of the parts that a shape lies in when its cast begins, the one to keep.
///
/// It meets each of them at the time 0. The part that is nearest to the middle of the shape is
/// the one that it lies in most, and its normal is that of the ground there; of those that are
/// exactly as near it is the one with the lowest number. It is the nearest place of the part
/// itself that counts, and not the place of the hit: of a long shape that is where the shape lies
/// deepest, which can be far from its middle.
pub(super) fn to_keep(met: &[Met], middle: Vector) -> Option<ShapeCastHit> {
    let most = met.iter().map(|met| met.part.apart.most);
    let nearest = most.fold(f64::INFINITY, f64::min);
    let mut can_be: Vec<&Met> = met.iter().collect();
    can_be.retain(|met| met.part.apart.least <= nearest);
    if let [only] = can_be[..] {
        return Some(only.hit);
    }
    can_be.sort_unstable_by_key(|met| met.number);
    let corners: Vec<_> = can_be.iter().map(|met| met.part.corners).collect();
    let index = exact::nearest(&corners, place(middle))?;
    Some(can_be[index].hit)
}

/// A triangle, or in 2D the side of a polygon, and how far it is from the middle of a shape.
#[derive(Clone, Copy)]
pub(super) struct Part {
    /// The corners. A side has its second end twice.
    corners: [Place; 3],
    pub apart: Apart,
}

impl Part {
    /// `None` for a shape that is neither: a mesh and a grid of heights have no other parts.
    pub(super) fn new(shape: &dyn Shape, middle: Vector) -> Option<Self> {
        let corners = match (shape.as_triangle(), shape.as_segment()) {
            (Some(triangle), _) => [triangle.a, triangle.b, triangle.c],
            (_, Some(side)) => [side.a, side.b, side.b],
            _ => return None,
        };
        let apart = to_triangle(corners.map(in_space), in_space(middle));
        let corners = corners.map(place);
        Some(Self { corners, apart })
    }
}

/// How far a part is from the middle of a shape, in metres: no less than `least` and no more
/// than `most`, between which the arithmetic leaves it open.
#[derive(Clone, Copy, Debug)]
pub(super) struct Apart {
    pub least: f64,
    pub most: f64,
}

impl Apart {
    /// A length that was made from a place `size` metres from where it is counted. The steps
    /// below round fewer than 32 times, each by at most half of the last bit of `size`.
    fn rounded(metres: f64, size: f64) -> Self {
        let error = size * 16.0 * f64::EPSILON;
        Self {
            least: metres - error,
            most: metres + error,
        }
    }

    /// The smaller of two lengths.
    fn or_nearer(self, other: Self) -> Self {
        Self {
            least: self.least.min(other.least),
            most: self.most.min(other.most),
        }
    }
}

/// A place as the numbers that it was given in.
#[cfg(dim3)]
fn place(at: Vector) -> Place {
    at.to_array()
}

/// A place as the numbers that it was given in.
#[cfg(dim2)]
fn place(at: Vector) -> Place {
    [at.x, at.y, 0.0]
}

/// A place in numbers of 64 bits, which hold the differences of places in 32 bits.
fn in_space(at: Vector) -> DVec3 {
    DVec3::from(place(at).map(f64::from))
}

/// A side of a triangle. What is made from it is counted from its nearer end: the other can be
/// far away, and would bring its own rounding.
struct Side {
    /// The nearer end, from the middle of the shape.
    near: DVec3,
    /// From the nearer end to the other.
    along: DVec3,
    /// From the first end to the second.
    way: DVec3,
}

impl Side {
    fn new([first, second]: [DVec3; 2], middle: DVec3) -> Self {
        let (from_first, from_second) = (first - middle, second - middle);
        let way = second - first;
        if from_first.length_squared() <= from_second.length_squared() {
            let (near, along) = (from_first, way);
            return Self { near, along, way };
        }
        let (near, along) = (from_second, -way);
        Self { near, along, way }
    }

    /// The distance from the middle to the nearest place of the side.
    fn apart(&self) -> Apart {
        let length = self.along.length_squared();
        let part = (-self.near.dot(self.along)).max(0.0);
        // The nearer end is the near one, so the place is never beyond the other.
        let to = if length > 0.0 { part / length } else { 0.0 };
        let place = self.near + self.along * to;
        Apart::rounded(place.length(), self.near.length())
    }
}

/// The distance from `middle` to a triangle: to its plane where the triangle
/// lies under the middle, and else to the nearest of its sides. In the plane a triangle is its
/// three sides.
pub(super) fn to_triangle([a, b, c]: [DVec3; 3], middle: DVec3) -> Apart {
    let sides = [[a, b], [b, c], [c, a]].map(|ends| Side::new(ends, middle));
    let [first, second, third] = [0, 1, 2].map(|side: usize| sides[side].apart());
    let to_sides = first.or_nearer(second).or_nearer(third);
    if cfg!(dim2) {
        return to_sides;
    }
    // The plane is that of the two short sides: between the long ones of a thin triangle the
    // angle is small, and the plane would be known less well than it is.
    let lengths = [0, 1, 2].map(|side: usize| sides[side].way.length());
    let longest = (0..3).fold(0, |found, side| {
        if lengths[side] > lengths[found] {
            side
        } else {
            found
        }
    });
    let [one, other] = [(longest + 1) % 3, (longest + 2) % 3];
    let across = sides[one].way.cross(sides[other].way);
    let area = across.length();
    let is_under = |side: &Side| side.near.cross(side.way).dot(across) >= 0.0;
    if area <= 0.0 || !sides.iter().all(is_under) {
        return to_sides;
    }
    let near = sides.iter().map(|side| side.near);
    let near = near.fold(sides[0].near, |found, corner| {
        if corner.length_squared() < found.length_squared() {
            corner
        } else {
            found
        }
    });
    let thin = lengths[one] * lengths[other] / area;
    Apart::rounded(near.dot(across).abs() / area, near.length() * thin)
}
