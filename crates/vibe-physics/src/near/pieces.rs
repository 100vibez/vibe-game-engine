//! The piece of a collider that is in a box around the way of a cast.

use crate::rapier::math::{Real, Vector};
use crate::rapier::parry::bounding_volume::Aabb;
#[cfg(dim2)]
use crate::rapier::parry::shape::Segment;
#[cfg(dim3)]
use crate::rapier::parry::shape::Triangle;
use crate::rapier::parry::shape::{Cuboid, Shape, SupportMap};

#[cfg(dim2)]
type Exact = glam::DVec2;
#[cfg(dim3)]
type Exact = glam::DVec3;

/// The dimensions of the world.
const AXES: usize = if cfg!(dim2) { 2 } else { 3 };

/// Whether a collider is one of which this module makes pieces.
pub(super) fn can_be_cut(collider: &dyn Shape) -> bool {
    #[cfg(dim2)]
    let is_flat = collider.as_segment().is_some();
    #[cfg(dim3)]
    let is_flat = collider.as_triangle().is_some();
    is_flat || collider.as_cuboid().is_some()
}

/// A piece of a collider in a frame of its own, near which the numbers are small.
pub(super) trait Piece: SupportMap {
    /// The side that looks most towards a direction: its normal, and how far it is from the
    /// origin of the frame.
    fn side(&self, towards: Vector) -> Option<(Vector, Real)>;

    /// Whether a point is over the side with that normal, and not beside it.
    fn is_over(&self, normal: Vector, point: Vector) -> bool;
}

impl Piece for Cuboid {
    fn side(&self, towards: Vector) -> Option<(Vector, Real)> {
        let most = towards.abs().max_element();
        let axis = (0..AXES).find(|axis| towards[*axis].abs() == most)?;
        let mut normal = Vector::ZERO;
        normal[axis] = towards[axis].signum();
        Some((normal, self.half_extents[axis]))
    }

    fn is_over(&self, normal: Vector, point: Vector) -> bool {
        let is_beside = |axis: usize| point[axis].abs() > self.half_extents[axis];
        !(0..AXES).any(|axis| normal[axis] == 0.0 && is_beside(axis))
    }
}

/// What of a box around the origin is in `bounds`: a box again, and its centre. `None` when
/// nothing is.
pub(super) fn of_box(cuboid: &Cuboid, bounds: &Aabb) -> Option<(Cuboid, Vector)> {
    let half = cuboid.half_extents;
    let (mins, maxs) = (bounds.mins.max(-half), bounds.maxs.min(half));
    if mins.cmpgt(maxs).any() {
        return None;
    }
    Some((Cuboid::new(0.5 * (maxs - mins)), 0.5 * (maxs + mins)))
}

/// Whether the side of a piece of a box that looks towards a direction is no side of the box.
pub(super) fn is_cut(cuboid: &Cuboid, (piece, centre): (&Cuboid, Vector), towards: Vector) -> bool {
    let sides = cuboid.side(towards).zip(piece.side(towards));
    sides.is_some_and(|((normal, height), (_, of_piece))| {
        // Both are rounded.
        height - (of_piece + normal.dot(centre)) > 1.0e-3 * height
    })
}

/// The most corners of an [`Outline`]: those of a triangle, and one more for each side of a box.
const CORNERS: usize = 9;

/// A flat piece with straight sides: of a triangle, and in 2D of a segment.
#[derive(Clone, Copy)]
pub(super) struct Outline {
    points: [Vector; CORNERS],
    count: usize,
    normal: Vector,
}

impl Outline {
    fn points(&self) -> &[Vector] {
        &self.points[..self.count]
    }
}

impl SupportMap for Outline {
    fn local_support_point(&self, dir: Vector) -> Vector {
        let first = self.points[0];
        let further = |best: Vector, point: &Vector| {
            if point.dot(dir) > best.dot(dir) {
                *point
            } else {
                best
            }
        };
        self.points().iter().fold(first, further)
    }
}

impl Piece for Outline {
    fn side(&self, towards: Vector) -> Option<(Vector, Real)> {
        let normal = self.normal * self.normal.dot(towards).signum();
        (normal != Vector::ZERO).then(|| (normal, normal.dot(self.points[0])))
    }

    #[cfg(dim2)]
    fn is_over(&self, _: Vector, point: Vector) -> bool {
        let points = self.points();
        let (first, last) = (points[0], points[points.len() - 1]);
        let along = last - first;
        (point - first).dot(along) >= 0.0 && (point - last).dot(along) <= 0.0
    }

    #[cfg(dim3)]
    fn is_over(&self, _: Vector, point: Vector) -> bool {
        // The corners go around the normal of the outline, whichever side is asked for.
        let points = self.points();
        let next = points.iter().cycle().skip(1);
        (points.iter().zip(next))
            .all(|(from, to)| (*to - *from).cross(point - *from).dot(self.normal) >= 0.0)
    }
}

/// What of a segment is in `bounds`, and its centre.
#[cfg(dim2)]
pub(super) fn of_segment(segment: &Segment, bounds: &Aabb) -> Option<(Outline, Vector)> {
    let corners = [segment.a, segment.b].map(Exact::from);
    let along = corners[1] - corners[0];
    of_corners(&corners, along.perp(), bounds)
}

/// What of a triangle is in `bounds`, and its centre.
#[cfg(dim3)]
pub(super) fn of_triangle(triangle: &Triangle, bounds: &Aabb) -> Option<(Outline, Vector)> {
    let corners = [triangle.a, triangle.b, triangle.c].map(Exact::from);
    let [a, b, c] = corners;
    of_corners(&corners, (b - a).cross(c - a), bounds)
}

/// The outline with `corners` in turn, cut at the sides of `bounds`. The corners of a cut are
/// computed in `f64`, and kept from the centre of the piece.
fn of_corners(corners: &[Exact], normal: Exact, bounds: &Aabb) -> Option<(Outline, Vector)> {
    let mut piece = Corners::default();
    for corner in corners {
        piece.push(*corner);
    }
    let (mins, maxs) = (Exact::from(bounds.mins), Exact::from(bounds.maxs));
    for axis in 0..AXES {
        piece = piece.cut(|point| point[axis] - mins[axis]);
        piece = piece.cut(|point| maxs[axis] - point[axis]);
    }
    let points = &piece.points[..piece.count];
    let sum: Exact = points.iter().sum();
    let centre = (sum / (piece.count > 0).then_some(piece.count as f64)?).rounded();
    let mut outline = Outline {
        points: [Vector::ZERO; CORNERS],
        count: piece.count,
        normal: normal.normalize_or_zero().rounded(),
    };
    for (to, from) in outline.points.iter_mut().zip(points) {
        *to = (*from - Exact::from(centre)).rounded();
    }
    Some((outline, centre))
}

/// The rounding of a point to the numbers of the library.
trait Rounded {
    fn rounded(self) -> Vector;
}

impl Rounded for Exact {
    fn rounded(self) -> Vector {
        #[cfg(dim2)]
        return self.as_vec2();
        #[cfg(dim3)]
        return self.as_vec3();
    }
}

/// The corners of an outline while it is cut.
#[derive(Clone, Copy, Default)]
struct Corners {
    points: [Exact; CORNERS],
    count: usize,
}

impl Corners {
    fn push(&mut self, point: Exact) {
        // A convex outline gets one corner more from each cut, so there is always room. The
        // two ends of a segment are walked there and back, and stay two.
        let is_new = !self.points[..self.count].contains(&point);
        if is_new && self.count < CORNERS {
            self.points[self.count] = point;
            self.count += 1;
        }
    }

    /// What of the outline has an `inside` that is not negative.
    fn cut(&self, inside: impl Fn(Exact) -> f64) -> Self {
        let mut kept = Self::default();
        for index in 0..self.count {
            let (from, to) = (self.points[index], self.points[(index + 1) % self.count]);
            let (at_from, at_to) = (inside(from), inside(to));
            if at_from >= 0.0 {
                kept.push(from);
            }
            if (at_from < 0.0) != (at_to < 0.0) {
                kept.push(from + (to - from) * (at_from / (at_from - at_to)));
            }
        }
        kept
    }
}
