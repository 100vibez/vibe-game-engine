//! How near a part of a collider is to the middle of a shape, and which of the parts that it
//! lies in is the one to keep (REQ-PHYS-018, Notes; REQ-PHYS-046, criterion 8).

use std::cmp::Ordering;

use glam::DVec3;

use crate::rapier::math::Vector;
use crate::rapier::parry::query::ShapeCastHit;
use crate::rapier::parry::shape::Shape;

/// A part of a collider that a shape lies in when its cast begins.
#[derive(Clone, Copy)]
pub(super) struct Met {
    /// How far the part is from the middle of the shape.
    pub apart: Apart,
    /// The number of the part in its collider.
    pub number: u32,
    /// What the cast against the part alone gives.
    pub hit: ShapeCastHit,
}

/// Of the parts that a shape lies in when its cast begins, the one to keep.
///
/// It meets each of them at the time 0. The part that is nearest to the middle of the shape is
/// the one that it lies in most, and its normal is that of the ground there; of those that can be
/// as near, as far as the arithmetic can tell, it is the one with the lowest number. All are held
/// against the nearest one and not against each other, so the order in which they were found
/// says nothing. It is the nearest place of the part itself that counts, and not the place of the
/// hit: of a long shape that is where the shape lies deepest, which can be far from its middle.
pub(super) fn to_keep(met: &[Met]) -> Option<Met> {
    let most = met.iter().map(|met| met.apart.most);
    let nearest = most.fold(f64::INFINITY, f64::min);
    let as_near = met.iter().filter(|met| met.apart.least <= nearest);
    as_near.min_by_key(|met| met.number).copied()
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

/// The distance from `middle` to the nearest place of a part.
pub(super) fn from_the_middle(part: &dyn Shape, middle: Vector) -> Apart {
    let middle_in_space = in_space(middle);
    if let Some(triangle) = part.as_triangle() {
        let corners = [triangle.a, triangle.b, triangle.c].map(in_space);
        return to_triangle(corners, middle_in_space);
    }
    if let Some(line) = part.as_segment() {
        return Side::new([line.a, line.b].map(in_space), middle_in_space).apart();
    }
    let to = (part.project_local_point(middle, false).point - middle).length();
    let error = (middle.length() + to) * 16.0 * f32::EPSILON;
    Apart {
        least: f64::from(to - error),
        most: f64::from(to + error),
    }
}

/// A place in numbers of 64 bits, which hold the differences of places in 32 bits.
#[cfg(dim3)]
fn in_space(at: Vector) -> DVec3 {
    at.as_dvec3()
}

/// A place in numbers of 64 bits, which hold the differences of places in 32 bits.
#[cfg(dim2)]
fn in_space(at: Vector) -> DVec3 {
    at.as_dvec2().extend(0.0)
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

/// The distance from `middle` to a triangle. It is the same to the last bit for all six ways to
/// write the triangle: its corners are put into one order, that of their coordinates, before
/// anything is made from them. So which of two triangles is the nearer one is a matter of where
/// they lie, and not of which corner a file names first.
pub(super) fn to_triangle(mut corners: [DVec3; 3], middle: DVec3) -> Apart {
    corners.sort_by(|one, other| {
        let [one, other] = [one, other].map(|at| at.to_array());
        let axes = one
            .iter()
            .zip(&other)
            .map(|(one, other)| one.total_cmp(other));
        axes.fold(Ordering::Equal, Ordering::then)
    });
    to_corners(corners, middle)
}

/// The distance from `middle` to the triangle of these corners: to its plane where the triangle
/// lies under the middle, and else to the nearest of its sides. In the plane a triangle is its
/// three sides.
pub(super) fn to_corners([a, b, c]: [DVec3; 3], middle: DVec3) -> Apart {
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
