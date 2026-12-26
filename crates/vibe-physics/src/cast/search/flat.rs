//! The flat sides of a box, a triangle and a segment as the first step of a search.
//!
//! The whole collider lies behind the plane of each of its sides, so nothing of the shape can
//! meet it before the lowest point of the shape is at that plane. That holds for every side
//! that the shape is outside of, and the side that it reaches last says the most.

use glam::DVec3;

use super::{exact, Pair, Point};
#[cfg(dim2)]
use crate::rapier::parry::shape::Segment as Face;
#[cfg(dim3)]
use crate::rapier::parry::shape::Triangle as Face;
use crate::rapier::parry::shape::{Cuboid, Shape};

/// A collider with flat sides.
#[derive(Clone, Copy)]
pub(super) enum Flat<'a> {
    Box(&'a Cuboid),
    /// A triangle, or a segment in 2D: one side, seen from both.
    Face(&'a Face),
}

impl<'a> Flat<'a> {
    pub(super) fn of(shape: &'a dyn Shape) -> Option<Self> {
        if let Some(cuboid) = shape.as_cuboid() {
            return Some(Self::Box(cuboid));
        }
        #[cfg(dim3)]
        let face = shape.as_triangle();
        #[cfg(dim2)]
        let face = shape.as_segment();
        face.map(Self::Face)
    }
}

/// The shape at the plane of a side.
pub(super) struct Side {
    /// When the shape is there. Zero when it is as near as it may be at the start.
    pub(super) time: f64,
    pub(super) normal: DVec3,
    /// How high the lowest point of the core of the shape is over the plane, then.
    pub(super) height: f64,
    /// Whether that point is over the side.
    pub(super) is_over: bool,
    /// That point and the one right below it when it is over the side, and else a furthest
    /// point of the difference along the normal.
    pub(super) point: Point,
}

impl Pair<'_> {
    /// The side that the shape reaches last of those it is outside of, or never reaches: then
    /// its time is infinite. `None` when it is outside of none.
    pub(super) fn flat_side(&self, speed: DVec3, keep: f64) -> Option<Side> {
        match self.flat.as_ref()? {
            Flat::Box(cuboid) => self.side_of_box(cuboid, (speed, keep)),
            Flat::Face(face) => self.side_of_face(face, (speed, keep)),
        }
    }

    fn side_of_box(&self, cuboid: &Cuboid, way: (DVec3, f64)) -> Option<Side> {
        let half = exact(cuboid.half_extents);
        let side = |axis: DVec3| {
            let normal = axis * self.at.dot(axis).signum();
            let is_on = |place: DVec3| {
                let beyond = place.abs() - half;
                (beyond * (DVec3::ONE - axis)).max_element() <= 0.0
            };
            self.side((normal, half.dot(axis)), way, is_on)
        };
        let last = |a: Side, b: Side| {
            let is_later = (a.time, a.height) < (b.time, b.height);
            if is_later {
                b
            } else {
                a
            }
        };
        let sides = [DVec3::X, DVec3::Y, DVec3::Z].into_iter().filter_map(side);
        sides.reduce(last)
    }

    fn side_of_face(&self, face: &Face, way: (DVec3, f64)) -> Option<Side> {
        let corners = corners(face);
        let across = normal(face);
        let normal = across.try_normalize()?;
        let height = normal.dot(corners[0]);
        let is_above = normal.dot(self.at) >= height;
        let side = if is_above { 1.0 } else { -1.0 };
        let is_on = |place: DVec3| is_over(&corners, across, place);
        self.side((normal * side, height * side), way, is_on)
    }

    /// The shape at the plane with a normal and a height, where `is_on` says whether a place is
    /// over the side.
    fn side(
        &self,
        (normal, plane): (DVec3, f64),
        (speed, keep): (DVec3, f64),
        is_on: impl Fn(DVec3) -> bool,
    ) -> Option<Side> {
        let lowest = self.lowest(normal);
        let height = normal.dot(lowest) - plane;
        if height <= 0.0 {
            return None;
        }
        let closing = -normal.dot(speed);
        let time = match height - keep {
            left if left <= 0.0 => 0.0,
            left if closing > 0.0 => left / closing,
            _ => f64::INFINITY,
        };
        let place = if time.is_finite() {
            lowest + speed * time
        } else {
            lowest
        };
        let height = normal.dot(place) - plane;
        let is_over = is_on(place);
        let on_collider = if is_over {
            place - normal * height
        } else {
            self.collider.furthest(normal)
        };
        Some(Side {
            time,
            normal,
            height,
            is_over,
            point: Point {
                difference: on_collider - lowest,
                on_collider,
            },
        })
    }
}

/// Whether a place is over the triangle with these corners and with `across` as its normal, of
/// any length: it is on the inner side of each edge.
#[cfg(dim3)]
fn is_over(corners: &[DVec3; 3], across: DVec3, place: DVec3) -> bool {
    let [a, b, c] = *corners;
    let is_inside = |from: DVec3, to: DVec3| across.cross(to - from).dot(place - from) >= 0.0;
    is_inside(a, b) && is_inside(b, c) && is_inside(c, a)
}

/// The same for a segment: the place is between its ends.
#[cfg(dim2)]
fn is_over(corners: &[DVec3; 2], _across: DVec3, place: DVec3) -> bool {
    let [a, b] = *corners;
    (b - a).dot(place - a) >= 0.0 && (a - b).dot(place - b) >= 0.0
}

#[cfg(dim3)]
fn corners(face: &Face) -> [DVec3; 3] {
    [face.a, face.b, face.c].map(exact)
}

#[cfg(dim3)]
fn normal(face: &Face) -> DVec3 {
    let [a, b, c] = corners(face);
    (b - a).cross(c - a)
}

#[cfg(dim2)]
fn corners(face: &Face) -> [DVec3; 2] {
    [face.a, face.b].map(exact)
}

#[cfg(dim2)]
fn normal(face: &Face) -> DVec3 {
    let [a, b] = corners(face);
    DVec3::Z.cross(b - a)
}
