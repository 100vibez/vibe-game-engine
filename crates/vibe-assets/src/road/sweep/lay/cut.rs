//! Cutting a flat polygon along a line.

use glam::{DVec2, DVec3};

/// A corner of a mesh that is laid on a road.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Corner {
    /// To the right of the centre line and the station, in metres.
    pub(super) at: DVec2,
    /// Over the band, in metres.
    pub(super) height: f64,
    /// The normal as the mesh has it.
    pub(super) normal: DVec3,
    /// The place on a picture.
    pub(super) uv: DVec2,
}

impl Corner {
    /// The corner a part of the way from one corner to another.
    fn between(from: &Self, to: &Self, part: f64) -> Self {
        Self {
            at: from.at.lerp(to.at, part),
            height: from.height + (to.height - from.height) * part,
            normal: from.normal.lerp(to.normal, part),
            uv: from.uv.lerp(to.uv, part),
        }
    }
}

/// How near to a line a point is on it, in metres.
const ON_THE_LINE: f64 = 1.0e-9;

/// A line across the plane of a mesh, with a side that is in front of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    point: DVec2,
    front: DVec2,
}

impl Line {
    /// The line through two points. Its front is to the right of the way from the first to
    /// the second, where the first number of a point is to the right and the second ahead.
    pub(super) fn through(from: DVec2, to: DVec2) -> Self {
        let along = (to - from).normalize_or_zero();
        Self {
            point: from,
            front: DVec2::new(along.y, -along.x),
        }
    }

    /// How far in front of the line a point is, in metres. A point nearer to the line than
    /// [`ON_THE_LINE`] is on it: a corner that was cut to lie on a line is not cut again
    /// into a sliver by the rounding of its numbers.
    fn side(&self, point: DVec2) -> f64 {
        let side = (point - self.point).dot(self.front);
        if side.abs() < ON_THE_LINE {
            0.0
        } else {
            side
        }
    }
}

/// The two parts of a polygon whose corners all bend the same way: the part behind a line
/// and the part in front of it, each with its corners in the order they had.
///
/// A corner where a side crosses the line is worked out from the end behind the line to the
/// end in front of it. Two polygons that share a side then get the same corner, to the last
/// digit, and no gap opens between them.
pub(super) fn split(polygon: &[Corner], line: &Line) -> [Vec<Corner>; 2] {
    let mut parts = [Vec::new(), Vec::new()];
    for (index, corner) in polygon.iter().enumerate() {
        let next = &polygon[(index + 1) % polygon.len()];
        let (here, there) = (line.side(corner.at), line.side(next.at));
        if here <= 0.0 {
            parts[0].push(*corner);
        }
        if here >= 0.0 {
            parts[1].push(*corner);
        }
        let crossing = if here < 0.0 && there > 0.0 {
            Corner::between(corner, next, here / (here - there))
        } else if here > 0.0 && there < 0.0 {
            Corner::between(next, corner, there / (there - here))
        } else {
            continue;
        };
        parts[0].push(crossing);
        parts[1].push(crossing);
    }
    parts
}
