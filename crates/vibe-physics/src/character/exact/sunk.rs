//! How a character that is deep in a mesh is told from one over it (issue #1467).
//!
//! A mesh has no inside, and a shape that crosses a triangle has no closest point to it. What
//! tells is where the triangles cross the upright axis of the character, between the middle of
//! its round bottom and its top. Under that the measure itself brings the character out.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::rapier::geometry::{ColliderHandle, Shape};
use crate::rapier::math::Pose;

use super::super::ground::{turned_box, width_of, Ground};
use super::{Probe, LEAST_FALL};

/// Where a triangle crosses the axis.
#[derive(Clone, Copy)]
struct Crossing {
    /// How high over the middle of the character.
    height: f32,
    /// The normal, to the side that the order of the corners gives.
    normal: Vec3,
}

/// The triangles of one mesh that cross the axis of a character.
pub(super) struct Sunk {
    middle: Vec3,
    /// From where to where along the axis a crossing counts, against the middle.
    low: f32,
    high: f32,
    /// The highest one at the middle or under it.
    under: Option<Crossing>,
    /// The lowest one over the middle.
    over: Option<Crossing>,
}

impl Sunk {
    pub(super) fn new(probe: &Probe<'_>) -> Self {
        let half = turned_box(probe.shape, probe.pose);
        Self {
            middle: probe.pose.translation,
            low: (width_of(half) - half.y).min(0.0),
            high: half.y,
            under: None,
            over: None,
        }
    }

    /// Takes a part of the mesh at `pose` into account.
    pub(super) fn add(&mut self, part: &dyn Shape, pose: &Pose) {
        let Some(triangle) = part.as_triangle() else {
            return;
        };
        let corners = [triangle.a, triangle.b, triangle.c];
        let corners = corners.map(|corner| pose.transform_point(corner) - self.middle);
        // Most of the triangles near a character are all under it.
        if corners.iter().all(|corner| corner.y <= self.low) {
            return;
        }
        let Some(found) = crossing(corners) else {
            return;
        };
        if found.height <= self.low || found.height >= self.high {
            return;
        }
        if found.height > 0.0 {
            let is_first = self.over.is_none_or(|over| found.height < over.height);
            self.over = if is_first { Some(found) } else { self.over };
        } else {
            let is_last = self.under.is_none_or(|under| found.height > under.height);
            self.under = if is_last { Some(found) } else { self.under };
        }
    }

    /// The ground that the character is in, with the way up onto it. It comes out in one step, as
    /// a round shape does that is less deep. `None` when it is in none.
    ///
    /// A triangle that crosses it at its middle or lower is ground, whichever side it shows,
    /// since most of the character is over it. Over the middle, the first triangle tells: when
    /// its front looks up, the middle is in the ground under it. When its front looks down, it
    /// is a ceiling, which the head is in.
    pub(super) fn ground(&self, collider: ColliderHandle, skin: f32) -> Option<Ground> {
        let over = self.over.filter(|over| over.normal.y > 0.0);
        let found = over.or(self.under)?;
        Some(Ground {
            collider,
            distance: -(found.height + self.high + skin),
            normal: found.normal * found.normal.y.signum(),
            point: self.middle + Vec3::Y * found.height,
        })
    }
}

/// Where a triangle crosses the upright line through the origin. `None` when it does not, or
/// is as steep as a wall.
fn crossing([a, b, c]: [Vec3; 3]) -> Option<Crossing> {
    let normal = (b - a).cross(c - a).try_normalize()?;
    if normal.y.abs() <= LEAST_FALL {
        return None;
    }
    // An edge belongs to both of its triangles, so that no line passes between them.
    let side = |from: Vec3, to: Vec3| {
        let (from, to): (Vec2, Vec2) = (from.xz(), to.xz());
        from.perp_dot(to)
    };
    let sides = [side(a, b), side(b, c), side(c, a)];
    let is_in = sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
    let height = normal.dot(a) / normal.y;
    is_in.then_some(Crossing { height, normal })
}
