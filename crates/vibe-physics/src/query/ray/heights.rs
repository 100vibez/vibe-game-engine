//! A ray onto a grid of heights (REQ-PHYS-046), in `f64`.
//!
//! The library puts a ray into one cell by its own arithmetic in `f32` and makes the
//! corners of that cell again from the size of the grid. A ray on a post, or on a line
//! between two cells, then falls a hair beside both triangles of the cell and finds no
//! ground, and far from the middle of a grid a hit is off by parts of a millimetre (the
//! review of pull request 1730).
//!
//! Here the ray is taken into the frame of the grid in `f64`, with a cell as the unit along
//! x and z: the posts are at whole numbers, as they were given. Every cell that the way of
//! the ray touches on the plan is asked, on a line between cells both, and a triangle is met
//! by a test that leaves no gap between two triangles with a common edge (S. Woop, C. Benthin
//! and I. Wald, "Watertight ray/triangle intersection", 2013). A cell without ground is
//! not asked, so a ray on its rim finds the ground of the cell beside it and a ray inside
//! it passes.

use glam::DVec3;

use crate::rapier::geometry::Ray;
use crate::rapier::math::{Pose, Real};
use crate::rapier::parry::query::RayIntersection;
use crate::rapier::parry::shape::{FeatureId, HeightField, HeightFieldCellStatus};

/// How far beside its way on the plan a ray asks the cells, in cells, and how far beyond
/// the heights of the grid in metres. It makes no hit: a triangle is met or not by its own
/// test. It only keeps the rounding of the walk from leaving out a cell.
const BESIDE: f64 = 1.0e-6;

/// A ray in the frame of a grid with a cell as the unit along x and z, and metres along y.
struct InCells {
    from: DVec3,
    to: DVec3,
}

/// Where a ray meets the ground.
struct Met {
    /// In the time of the ray.
    time: f64,
    /// The triangle, in the frame of the grid, in cells.
    corners: [DVec3; 3],
}

/// The first place of a grid of heights at `pose` that a ray meets within `longest` of its
/// length. The normal is that of the triangle, on the side that the ray comes from.
pub(super) fn cast(
    field: &HeightField,
    pose: &Pose,
    ray: &Ray,
    longest: Real,
) -> Option<RayIntersection> {
    let cells = [field.ncols(), field.nrows()];
    let scale = DVec3::from(field.scale());
    // The length of a cell along x and z, in metres.
    let cell = [scale.x / cells[0] as f64, scale.z / cells[1] as f64];
    let turn = pose.rotation.as_dquat().normalize();
    let from = turn.inverse() * (DVec3::from(ray.origin) - DVec3::from(pose.translation));
    let to = turn.inverse() * DVec3::from(ray.dir);
    if !from.is_finite() || !to.is_finite() || to == DVec3::ZERO {
        return None;
    }
    let half = [cells[0] as f64 / 2.0, cells[1] as f64 / 2.0];
    let in_cells = InCells {
        from: DVec3::new(
            from.x / cell[0] + half[0],
            from.y,
            from.z / cell[1] + half[1],
        ),
        to: DVec3::new(to.x / cell[0], to.y, to.z / cell[1]),
    };
    let heights = [field.root_aabb().mins.y, field.root_aabb().maxs.y].map(f64::from);
    let times = within(&in_cells, cells, heights, longest.into())?;
    let met = first(field, &in_cells, times)?;
    // The normal in metres: a cell is not as long as a metre.
    let metres = |corner: DVec3| DVec3::new(corner.x * cell[0], corner.y, corner.z * cell[1]);
    let [a, b, c] = met.corners.map(metres);
    let up = (b - a).cross(c - a).normalize();
    let from_above = up.dot(to) < 0.0;
    let normal = turn * if from_above { up } else { -up };
    let side = FeatureId::Face(u32::from(!from_above));
    Some(RayIntersection::new(
        met.time as Real,
        normal.as_vec3(),
        side,
    ))
}

/// The part of the time of a ray, up to `longest`, in which it is over the grid and
/// between its lowest and its highest height. `None` when it never is.
fn within(ray: &InCells, cells: [usize; 2], heights: [f64; 2], longest: f64) -> Option<(f64, f64)> {
    let sides = [
        (ray.from.x, ray.to.x, 0.0, cells[0] as f64),
        (ray.from.y, ray.to.y, heights[0], heights[1]),
        (ray.from.z, ray.to.z, 0.0, cells[1] as f64),
    ];
    let (mut begin, mut end) = (0.0_f64, longest);
    for (from, to, low, high) in sides {
        let (low, high) = (low - BESIDE, high + BESIDE);
        if to == 0.0 {
            if from < low || from > high {
                return None;
            }
            continue;
        }
        let (one, other) = ((low - from) / to, (high - from) / to);
        begin = begin.max(one.min(other));
        end = end.min(one.max(other));
    }
    (begin <= end).then_some((begin, end))
}

/// The first triangle that a ray meets between two of its times.
///
/// The cells are walked along the axis of the plan that the ray goes along most: one
/// column of cells after the other, and in each the cells that the ray is over while it is
/// over that column.
fn first(field: &HeightField, ray: &InCells, (begin, end): (f64, f64)) -> Option<Met> {
    let cells = [field.ncols(), field.nrows()];
    let (from, to) = ([ray.from.x, ray.from.z], [ray.to.x, ray.to.z]);
    let along = usize::from(to[1].abs() > to[0].abs());
    let across = 1 - along;
    // The cells from one place to another along an axis, with those a hair beside.
    let cells_between = |one: f64, other: f64, axis: usize| {
        let last = cells[axis] as f64 - 1.0;
        let first = (one.min(other) - BESIDE).floor().clamp(0.0, last);
        let end = (one.max(other) + BESIDE).floor().clamp(0.0, last);
        (first as usize, end as usize)
    };
    let at = |time: f64, axis: usize| from[axis] + to[axis] * time;
    let (low, high) = cells_between(at(begin, along), at(end, along), along);
    let mut met: Option<Met> = None;
    for step in 0..=high - low {
        let column = if to[along] < 0.0 {
            high - step
        } else {
            low + step
        };
        // The time in which the ray is over this column.
        let (enter, leave) = if to[along] == 0.0 {
            (begin, end)
        } else {
            let one = (column as f64 - BESIDE - from[along]) / to[along];
            let other = (column as f64 + 1.0 + BESIDE - from[along]) / to[along];
            (one.min(other).max(begin), one.max(other).min(end))
        };
        if met.as_ref().is_some_and(|met| met.time < enter) {
            break;
        }
        let (low, high) = cells_between(at(enter, across), at(leave, across), across);
        for row in low..=high {
            let cell = if along == 0 {
                [column, row]
            } else {
                [row, column]
            };
            in_cell(field, ray, cell, end, &mut met);
        }
    }
    met
}

/// Asks the triangles of the cell at a column and a row, and keeps what the ray meets
/// before `end` and before what it has met.
fn in_cell(
    field: &HeightField,
    ray: &InCells,
    [column, row]: [usize; 2],
    end: f64,
    met: &mut Option<Met>,
) {
    let status = field.cell_status(row, column);
    let scale = f64::from(field.scale().y);
    let post = |to_x: usize, to_z: usize| {
        let height = f64::from(field.heights()[(row + to_z, column + to_x)]) * scale;
        DVec3::new((column + to_x) as f64, height, (row + to_z) as f64)
    };
    // The triangles of the library: the common edge goes from the post at +z to the post
    // at +x, or with the other diagonal from the first post to the last.
    let other_diagonal = status.contains(HeightFieldCellStatus::ZIGZAG_SUBDIVISION);
    let (near, far) = if other_diagonal {
        (
            [post(0, 0), post(0, 1), post(1, 1)],
            [post(0, 0), post(1, 1), post(1, 0)],
        )
    } else {
        (
            [post(0, 0), post(0, 1), post(1, 0)],
            [post(0, 1), post(1, 1), post(1, 0)],
        )
    };
    let removed = [
        HeightFieldCellStatus::LEFT_TRIANGLE_REMOVED,
        HeightFieldCellStatus::RIGHT_TRIANGLE_REMOVED,
    ];
    for (corners, removed) in [near, far].into_iter().zip(removed) {
        if status.contains(removed) {
            continue;
        }
        let Some(time) = meets(ray, corners).filter(|time| *time <= end) else {
            continue;
        };
        if met.as_ref().is_none_or(|met| time < met.time) {
            *met = Some(Met { time, corners });
        }
    }
}

/// The time at which a ray meets a triangle, on either side of it. `None` when it passes
/// beside it, or goes along its plane.
///
/// The triangle is seen along the ray: the ray is then a point, and it is in the triangle
/// when it is on the same side of all three edges. The number that says the side of an
/// edge is made of the same products for both triangles of that edge, with the other sign,
/// so a ray on the edge is in one of them at least.
fn meets(ray: &InCells, corners: [DVec3; 3]) -> Option<f64> {
    let to = ray.to.to_array();
    // The axis that the ray goes along most, and the two others in the order of turning.
    let most = (0..3).fold(0, |most, axis| {
        if to[axis].abs() > to[most].abs() {
            axis
        } else {
            most
        }
    });
    let (mut one, mut two) = ((most + 1) % 3, (most + 2) % 3);
    if to[most] < 0.0 {
        std::mem::swap(&mut one, &mut two);
    }
    let lean = [to[one] / to[most], to[two] / to[most]];
    let seen = corners.map(|corner| {
        let corner = (corner - ray.from).to_array();
        [
            corner[one] - lean[0] * corner[most],
            corner[two] - lean[1] * corner[most],
            corner[most] / to[most],
        ]
    });
    let [a, b, c] = seen;
    let sides = [
        c[0] * b[1] - c[1] * b[0],
        a[0] * c[1] - a[1] * c[0],
        b[0] * a[1] - b[1] * a[0],
    ];
    let below = sides.iter().any(|side| *side < 0.0);
    let above = sides.iter().any(|side| *side > 0.0);
    let whole = sides[0] + sides[1] + sides[2];
    if (below && above) || whole == 0.0 {
        return None;
    }
    let time = (sides[0] * a[2] + sides[1] * b[2] + sides[2] * c[2]) / whole;
    (time >= 0.0).then_some(time)
}
