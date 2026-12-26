//! The sides of a triangle and of a box as the ground of a character (issue #1418).
//!
//! The closest points of the library are rough for a triangle with far corners that is not
//! level: its search works with the numbers of the corners, which are tens of metres, where
//! the answer is a few centimetres. So the library is not asked where it does not need to
//! be. When the lowest point of a shape against the plane of the triangle comes down inside
//! the triangle, the plane says how far the shape goes. When it does not, the shape gets onto
//! an edge, or beside the triangle, and the library searches: over the piece of the triangle
//! that is near the character when the corners are far.
//!
//! A box is the triangles of its sides that look up: a shape that comes from above gets onto
//! one of these first. All of the box is under the plane of each of its sides, so what a
//! plane says of a triangle it says of the box too.
//!
//! The corners are taken against the place of the character, in `f64`, so what is near the
//! character has small numbers.

use glam::{DVec2, DVec3, Vec3};

use crate::rapier::geometry::Shape;
use crate::rapier::math::Pose;
use crate::rapier::parry::shape::Triangle;

use super::{Probe, LEAST_FALL};

/// A triangle is far when a corner is further from the character than this many times the
/// size of what the character can touch. Over a nearer one the search is exact already.
const FAR: f64 = 8.0;
/// The plane of a triangle that is steeper than this (the part along Y of its normal) goes
/// far along the way down, so what the character can touch of it is found by the whole way.
const STEEP: f64 = 0.25;

/// What the planes of a part say about a shape over it.
pub(super) enum Plane {
    /// The shape gets onto the part here: how far down, the normal and the point of the
    /// part, against the place of the shape.
    Ground(f32, Vec3, Vec3),
    /// The part is further down than the reach.
    TooFar,
    /// The shape touches an edge of the part first, or nothing of it, or the part is neither a
    /// triangle nor a box.
    Beside,
}

/// The triangles of a part that look up, against the place of a character. None for a part
/// that is neither a triangle nor a box.
/// The rest of the six places is empty.
#[derive(Default)]
pub(super) struct Faces([Option<Face>; 6]);

impl Faces {
    pub(super) fn of(part: &dyn Shape, pose: &Pose, probe: &Probe<'_>) -> Self {
        let mut faces = Self::default();
        if let Some(triangle) = part.as_triangle() {
            faces.0[0] = Face::new(triangle, pose, probe);
        } else if let Some(cuboid) = part.as_cuboid() {
            let sides = [0, 1, 2].map(|axis| side(cuboid.half_extents, axis, pose));
            for (place, triangle) in faces.0.iter_mut().zip(sides.as_flattened()) {
                *place = Face::new(triangle, pose, probe);
            }
        }
        faces
    }

    /// How far `mine`, the shape of the probe without its radius, goes down until it is
    /// `keep` from the part, when the plane of a side answers that.
    pub(super) fn plane(&self, probe: &Probe<'_>, mine: &dyn Shape, keep: f32) -> Plane {
        for face in self.0.iter().flatten() {
            match face.plane(probe, mine, keep) {
                Plane::Beside => {}
                found => return found,
            }
        }
        Plane::Beside
    }

    /// The triangles that cover what the shape can touch of the part on its way down, when a
    /// corner of the part is far. `None` when none is. `mine` and `keep` as in
    /// [`Self::plane`].
    pub(super) fn near<'a>(
        &'a self,
        probe: &Probe<'_>,
        mine: &dyn Shape,
        keep: f32,
    ) -> Option<impl Iterator<Item = Triangle> + 'a> {
        let touched = self.0.each_ref().map(|face| {
            let face = face.as_ref()?;
            Some((face, face.touched(probe, mine, keep)))
        });
        let is_far = |(face, touched): &(&Face, Circle)| face.is_far(*touched);
        let pieces = touched.iter().flatten().any(is_far).then_some(touched)?;
        let pieces = pieces.into_iter().flatten();
        Some(pieces.flat_map(|(face, touched)| face.piece(touched)))
    }
}

/// The two triangles of the side of a box that looks up, of the two sides across an axis.
fn side(half: Vec3, axis: usize, pose: &Pose) -> [Triangle; 2] {
    let along = |axis: usize| {
        let mut to = Vec3::ZERO;
        to[axis] = half[axis];
        to
    };
    let mut out = along(axis);
    if (pose.rotation * out).y < 0.0 {
        out = -out;
    }
    let (one, other) = (along((axis + 1) % 3), along((axis + 2) % 3));
    let corners = [one + other, one - other, -one - other, -one + other];
    let [a, b, c, d] = corners.map(|corner| out + corner);
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// A triangle against the place of a character, with its normal to the side of up.
struct Face {
    corners: [DVec3; 3],
    normal: DVec3,
}

impl Face {
    /// `None` for a triangle without area.
    fn new(triangle: &Triangle, pose: &Pose, probe: &Probe<'_>) -> Option<Self> {
        let turn = pose.rotation.as_dquat().normalize();
        let place = DVec3::from(pose.translation) - DVec3::from(probe.pose.translation);
        let [a, b, c] = [triangle.a, triangle.b, triangle.c].map(DVec3::from);
        let normal = (turn * (b - a).cross(c - a)).try_normalize()?;
        Some(Self {
            corners: [a, b, c].map(|corner| turn * corner + place),
            normal: if normal.y < 0.0 { -normal } else { normal },
        })
    }

    /// How far `mine`, the shape of the probe without its radius, goes down until it is
    /// `keep` from the plane, and whether it is over the triangle then.
    ///
    /// No point of the triangle is nearer to the shape than its plane. So where the plane is
    /// reached inside the triangle, the triangle is reached there, and never before.
    fn plane(&self, probe: &Probe<'_>, mine: &dyn Shape, keep: f32) -> Plane {
        let Some(mine) = mine.as_support_map() else {
            return Plane::Beside;
        };
        if self.normal.y < f64::from(LEAST_FALL) {
            return Plane::Beside;
        }
        let turned = Pose::from_parts(Vec3::ZERO, probe.pose.rotation);
        let lowest = DVec3::from(mine.support_point(&turned, -self.normal.as_vec3()));
        let distance = (lowest - self.corners[0]).dot(self.normal);
        // The search starts a skin higher. A shape that is through the plane there is under
        // the triangle, or too deep in it.
        if distance + f64::from(probe.skin) * self.normal.y <= 0.0 {
            return Plane::Beside;
        }
        let down = (distance - f64::from(keep)) / self.normal.y;
        if down > f64::from(probe.reach) {
            return Plane::TooFar;
        }
        let point = lowest - DVec3::Y * down - self.normal * f64::from(keep);
        if !self.has(point) {
            return Plane::Beside;
        }
        Plane::Ground(down as f32, self.normal.as_vec3(), point.as_vec3())
    }

    /// Whether a point of the plane is in the triangle.
    fn has(&self, point: DVec3) -> bool {
        let [a, b, c] = self.corners;
        let sides = [(a, b), (b, c), (c, a)];
        let sides = sides.map(|(from, to)| (to - from).cross(point - from).dot(self.normal));
        sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
    }

    /// Whether a corner is far from the circle that [`Self::touched`] gives.
    fn is_far(&self, (centre, radius): Circle) -> bool {
        let is_far = |corner: &DVec3| corner.distance(centre) > FAR * radius;
        self.corners.iter().any(is_far)
    }

    /// The triangles that cover what is in a circle on the plane.
    fn piece(&self, (centre, radius): Circle) -> impl Iterator<Item = Triangle> {
        // Two directions along the plane.
        let right = self.normal.any_orthonormal_vector();
        let back = self.normal.cross(right);
        let flat = |point: DVec3| DVec2::new(point.dot(right), point.dot(back));
        let middle = flat(centre);
        // A triangle around the circle with the radius, cut along the sides of this one.
        let around = [(0.0, 2.0), (-3.0_f64.sqrt(), -1.0), (3.0_f64.sqrt(), -1.0)];
        let mut piece = Outline::default();
        for (x, y) in around {
            piece.push(middle + DVec2::new(x, y) * radius);
        }
        let [a, b, c] = self.corners.map(flat);
        let turn = (b - a).perp_dot(c - a).signum();
        for (from, to) in [(a, b), (b, c), (c, a)] {
            piece = piece.cut(from, (to - from) * turn);
        }
        let height = self.normal * self.corners[0].dot(self.normal);
        let place = move |p: DVec2| (right * p.x + back * p.y + height).as_vec3();
        (2..piece.count).map(move |last| {
            let [a, b, c] = [0, last - 1, last].map(|at| place(piece.points[at]));
            Triangle::new(a, b, c)
        })
    }

    /// A circle on the plane with every point of the triangle that the shape can touch, by
    /// its centre and radius: the points beside the way down of the shape on a plane that is
    /// not steep, and near the whole way on one that is.
    fn touched(&self, probe: &Probe<'_>, mine: &dyn Shape, keep: f32) -> Circle {
        let turned = Pose::from_parts(Vec3::ZERO, probe.pose.rotation);
        let bounds = mine.compute_aabb(&turned);
        let half = DVec3::from(bounds.mins.abs().max(bounds.maxs.abs()));
        let height = self.corners[0].dot(self.normal);
        if self.normal.y >= STEEP {
            let beside = DVec2::new(half.x, half.z).length() + f64::from(keep);
            return (DVec3::Y * (height / self.normal.y), beside / self.normal.y);
        }
        let way = 0.5 * f64::from(probe.reach + probe.skin);
        let middle = DVec3::NEG_Y * (way - f64::from(probe.skin));
        let radius = (half + DVec3::Y * way).length() + f64::from(keep);
        let over = height - middle.dot(self.normal);
        (middle + self.normal * over, radius)
    }
}

/// A circle on a plane: its centre and its radius.
type Circle = (DVec3, f64);

/// The most corners of an outline. A cut adds a corner for each two that it finds on its two
/// sides in turn, so a triangle has at most 4, 6 and 9 after three cuts. More than 6 come only
/// from rounding, where corners lie in a line.
const CORNERS: usize = 9;

/// The corners of a flat piece without dents, in their order. They are kept in place, because
/// a character asks for pieces in every step.
#[derive(Clone, Copy, Default)]
struct Outline {
    points: [DVec2; CORNERS],
    count: usize,
}

impl Outline {
    fn push(&mut self, point: DVec2) {
        self.points[self.count] = point;
        self.count += 1;
    }

    /// The part to the left of a line.
    fn cut(&self, from: DVec2, along: DVec2) -> Self {
        let side = |point: DVec2| along.perp_dot(point - from);
        let mut kept = Self::default();
        for index in 0..self.count {
            let point = self.points[index];
            let next = self.points[(index + 1) % self.count];
            let (here, there) = (side(point), side(next));
            if here >= 0.0 {
                kept.push(point);
            }
            if (here >= 0.0) != (there >= 0.0) {
                kept.push(point.lerp(next, here / (here - there)));
            }
        }
        kept
    }
}
