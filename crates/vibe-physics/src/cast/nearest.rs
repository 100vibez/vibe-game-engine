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

/// A place in numbers of 64 bits, which hold every place in 32 bits. Differences of two are rounded.
fn in_space(at: Vector) -> DVec3 {
    DVec3::from(place(at).map(f64::from))
}

/// What rounding can make of a length, as a part of the lengths that it was added up from.
///
/// One step rounds by at most a part `u` of its result, half of `f64::EPSILON`, and this is 16 of
/// them. The corners are exact, and a place counted from the middle is off by 1 `u` of its length.
/// The length of a vector adds 3 `u`. Everything is counted against the lengths of the places that
/// take part (`Spot::size`), before anything in them cancels out:
///
/// - A place of a side: 1 for its corner, 2 for the way times its part, 1 for the sum: 4, 7 with
///   its length, and 8 with this added on. Its part is the number that it is, so it has no error.
/// - A place of a face: 1 for a corner, 1 for it times its share, 2 for the sum, 2 for the sum of
///   the shares, 1 for the division: 7, 10 with its length, and 11 with this added on. The shares
///   have no error either: any three that are not below zero give a place of the triangle.
/// - A corner along a direction: 1 for the corner, 3 for the product, 3 for the length of the
///   direction, 1 for the division, 1 for taking this off: 9.
///
/// What is left, 5 `u` or more, covers the products of two such errors, and what follows.
///
/// A step rounds by a part of its result only down to 2^-1022. Below that it rounds by up to
/// 2^-1075, however small the result is. Nothing gets too large, and up to the division nothing
/// gets that small: places and their differences are whole steps of 2^-149, and no number has more
/// than six of them as factors. But a place of the triangle can be as near the middle as it likes
/// where its corners cancel out, and then its squares are that small.
///
/// - For [`Spot::most`]: three squares are off by 3 times 2^-1075 at most, so their root is off by
///   less than 2^-536. If no corner is at the middle, each is 2^-149 away or more, and so is
///   `Spot::size`, which is a mean of them or more. Of that 5 `u` are more than 2^-200. If a corner
///   is at the middle, the distance is zero, and no number here is below that.
/// - For a lower bound see [`least`].
const ROUNDING: f64 = 8.0 * f64::EPSILON;

/// A place of a triangle, from the middle of the shape.
#[derive(Clone, Copy)]
struct Spot {
    at: DVec3,
    /// The lengths that it was added up from.
    size: f64,
}

impl Spot {
    fn corner(at: DVec3) -> Self {
        let size = at.length();
        Self { at, size }
    }

    /// A place of the side from one corner to another, as near the middle as it can be found. It
    /// is a place of the side whatever was rounded, because its part of the way is held from 0
    /// to 1.
    fn on_side([from, to]: [Self; 2], way: DVec3) -> Self {
        // From the nearer end: the other can be far away, and would bring its own rounding.
        let (near, along) = if from.size <= to.size {
            (from, way)
        } else {
            (to, -way)
        };
        let length = along.length_squared();
        if length <= 0.0 {
            return near;
        }
        let part = (-near.at.dot(along) / length).clamp(0.0, 1.0);
        Self {
            at: near.at + along * part,
            size: near.size + along.length() * part,
        }
    }

    /// The place of a triangle under the middle, where there is one. It is a place of the triangle
    /// whatever was rounded, because no corner has a share below zero.
    fn on_face(corners: [Self; 3], ways: [DVec3; 3], across: DVec3) -> Option<Self> {
        // The share of a corner is the area between the middle and the side across from it.
        let shares = [1, 2, 0].map(|side: usize| {
            let area = corners[side].at.cross(ways[side]);
            area.dot(across).max(0.0)
        });
        let all = shares[0] + shares[1] + shares[2];
        if all <= 0.0 {
            return None;
        }
        let [a, b, c] = [0, 1, 2].map(|corner| corners[corner].at * shares[corner]);
        let [d, e, f] = [0, 1, 2].map(|corner| corners[corner].size * shares[corner]);
        Some(Self {
            at: (a + b + c) / all,
            size: (d + e + f) / all,
        })
    }

    /// No place of a triangle is nearer than its nearest one, so this is no less than the distance
    /// to the triangle.
    fn most(self) -> f64 {
        self.at.length() + ROUNDING * self.size
    }
}

/// A length that no place between `corners` is nearer than: along any `direction`, each of them is
/// at least as far as the corner that is the least far. A direction that was rounded, or a bad
/// one, gives another such length and not a wrong one.
///
/// [`ROUNDING`] counts the length of the direction as off by 3 `u`. That holds from 2^-480 on,
/// where the squares are not too small for an `f64`. A direction across a triangle is longer: what
/// is not zero in it is 2^-298 or more. But the direction to a place of the triangle can be shorter.
/// Then this is zero, and so not wrong either:
///
/// 1. If the length comes out as zero, zero is given. Otherwise it is at least 0.63 of the true
///    one: the sum of the squares is then 2^-1074 or more, and no more than 1.5 times 2^-1074 was
///    lost from it, and the root of 1 / 2.5 is 0.632.
/// 2. To give more than zero, each corner has to be further along than its margin, measured with
///    that length: by 16 `u` times 0.63, which is 10 `u` of its distance. The product can be off
///    by 3 of these, so the corner is truly along by 7 `u` of its distance.
/// 3. The same then holds for the mean of the corners by their shares: it is along by 7 `u` of the
///    mean of their distances. But the direction is that very mean, but for the rounding of its
///    own steps: 6 `u` of the mean distance on a face (the count of 7 without the one for the
///    corners, which are taken here as they were rounded), and 5 on a side.
/// 4. So the direction itself would be 1 `u` of the mean distance long, or more. That is 2^-202 or
///    more, as a corner that is at the middle has nothing along, and the others are 2^-149 away or
///    more. It is shorter than 2^-480, so there is no such case.
fn least(corners: &[Spot], direction: DVec3) -> f64 {
    let length = direction.length();
    if length <= 0.0 || !length.is_finite() {
        // No direction: all that is known is that a distance is not below zero.
        return 0.0;
    }
    let along = corners
        .iter()
        .map(|corner| direction.dot(corner.at) / length - ROUNDING * corner.size);
    along.fold(f64::INFINITY, f64::min).max(0.0)
}

/// The distance from `middle` to a triangle; in the plane, to the nearest of its three sides.
///
/// Why the exact distance lies between the two numbers, step by step:
///
/// 1. The distance to a triangle is the least of the distances to its places. So the distance to
///    any place of it is no less than that: it is an upper bound, and the place need not be the
///    nearest.
/// 2. [`Spot::on_side`] and [`Spot::on_face`] give a place of the triangle whatever was rounded.
///    On a side it is the near corner and a part of the way to the other, and the part is held
///    from 0 to 1. On the face it is the corners by their shares, divided by the sum of the
///    shares, and no share is below zero. A rounded part or share is another part or share, and
///    names another place of the same triangle.
/// 3. Along any direction of length 1 a place is no further than its distance. And a place of the
///    triangle is a mean of its corners, so along that direction it is at least as far as the
///    least far of the three. So that corner gives a lower bound, for every direction. The best
///    direction only gives the highest ([`least`]).
/// 4. What is left is the rounding of the lengths themselves. [`ROUNDING`] counts it, against the
///    lengths of all the places that take part and before they cancel out. Each corner is moved
///    out by it before the least is taken. Where a square is too small for an `f64` to be rounded
///    by a part of itself, the count does not hold, and there [`ROUNDING`] has the argument for the
///    upper number and [`least`] that for the lower one.
/// 5. A direction without a length, or with one that is not finite, says nothing, and the lower
///    bound stays at zero.
///
/// So a bad choice moves the two numbers apart, and the exact order is asked once more. It cannot
/// put the distance outside of them.
pub(super) fn to_triangle(corners: [DVec3; 3], middle: DVec3) -> Apart {
    let spots = corners.map(|corner| Spot::corner(corner - middle));
    // From the corners themselves: a short side is lost in the rounding of the places.
    let ways = [0, 1, 2].map(|side: usize| corners[(side + 1) % 3] - corners[side]);
    let ends = [0, 1, 2].map(|side: usize| [spots[side], spots[(side + 1) % 3]]);
    let on_sides = [0, 1, 2].map(|side: usize| Spot::on_side(ends[side], ways[side]));
    if cfg!(dim2) {
        let [first, second, third] = [0, 1, 2].map(|side: usize| Apart {
            least: least(&ends[side], on_sides[side].at),
            most: on_sides[side].most(),
        });
        return first.or_nearer(second).or_nearer(third);
    }
    let across = across(ways);
    let on_face = Spot::on_face(spots, ways, across);
    let [first, second, third] = on_sides;
    let others = [Some(second), Some(third), on_face].into_iter().flatten();
    let nearest = others.fold(first, |found, spot| {
        if spot.most() < found.most() {
            spot
        } else {
            found
        }
    });
    let directions = [nearest.at, across, -across];
    let [toward, above, below] = directions.map(|direction| least(&spots, direction));
    Apart {
        least: toward.max(above).max(below),
        most: nearest.most(),
    }
}

/// The direction across a triangle. It is that of the two short sides: between the long ones of a
/// thin triangle the angle is small, and the plane would be known less well than it is.
fn across(ways: [DVec3; 3]) -> DVec3 {
    let lengths = ways.map(DVec3::length_squared);
    let longest = (0..3).fold(0, |found, side| {
        if lengths[side] > lengths[found] {
            side
        } else {
            found
        }
    });
    ways[(longest + 1) % 3].cross(ways[(longest + 2) % 3])
}
