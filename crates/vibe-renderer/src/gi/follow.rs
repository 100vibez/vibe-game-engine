//! Where the grid of a scene that is too large for one grid lies: around the camera, or
//! where the view comes down into the scene, and always over as much of the scene as it can
//! cover (ADR-0100).

use glam::{IVec3, Vec3};

/// How far, in cells, the place that the view asks for may be from the grid before the grid
/// moves. The grid then does not move back and forth while the camera stays about one border
/// between cells (Majercik et al. 2021, section 7.2).
const MOVE_AFTER: f32 = 1.0;
/// How far along its view line a camera outside of the scene may put the grid, as a multiple of
/// its distance from the scene. Up to there the grid is where the line comes in. A line flatter
/// than that brings it back, and from twice as far on the grid is at the camera: a turn past the
/// horizon then has no step (ADR-0190). A view from 40 m up at a place of the ground 150 m ahead
/// needs 4.14 to have the grid there (REQ-RND-066, criterion 2).
const FOLLOWS: f32 = 4.25;
/// Larger cell numbers than this are not used, so that the numbers of the cells fit.
const LARGEST_CELL: f32 = 1e9;

/// The line along which a camera looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewLine {
    /// Where the line begins: the camera; for an orthographic camera, the place on its view
    /// axis where the view meets the scene, as for the shadows of the sun (REQ-RND-006).
    pub from: Vec3,
    /// The direction of the view.
    pub direction: Vec3,
}

impl ViewLine {
    /// A camera at `eye` that looks in no particular direction.
    #[must_use]
    pub fn at(eye: Vec3) -> Self {
        Self {
            from: eye,
            direction: Vec3::ZERO,
        }
    }
}

/// The first cells of the grids that cover as much of the scene from `min` to `max` as one
/// grid can. On an axis on which the scene is shorter than the grid, the grid holds all of
/// it, with one probe beyond it on each side; on an axis on which it is longer, the grid
/// lies inside of it, with one probe to spare on each side. Returns the lowest and the
/// highest first cell.
fn allowed(scene: (Vec3, Vec3), count: IVec3, spacing: f32) -> (Vec3, Vec3) {
    let (min, max) = scene;
    let last = (count - 1).as_vec3();
    let holds_the_top = (max / spacing).ceil() + 1.0 - last;
    let holds_the_bottom = (min / spacing).floor() - 1.0;
    let limit = Vec3::splat(LARGEST_CELL);
    let (a, b) = (
        holds_the_top.clamp(-limit, limit),
        holds_the_bottom.clamp(-limit, limit),
    );
    (a.min(b), a.max(b))
}

/// How far a line from `from` in `direction` goes until it has come in between the sides of the
/// box from `low` to `high` on every axis, in lengths of `direction`: 0 when `from` is inside,
/// `None` when it goes away from the box on an axis. A line that passes beside the box has a
/// length too, that of the place where it would come in, so that nothing jumps at its edges.
fn enter(from: Vec3, direction: Vec3, (low, high): (Vec3, Vec3)) -> Option<f32> {
    if from.cmpge(low).all() && from.cmple(high).all() {
        return Some(0.0);
    }
    let inverse = direction.recip();
    let (to_low, to_high) = ((low - from) * inverse, (high - from) * inverse);
    let comes_in = to_low.min(to_high).max_element();
    let goes_out = to_low.max(to_high).min_element();
    (comes_in.is_finite() && comes_in >= 0.0 && goes_out >= 0.0).then_some(comes_in)
}

/// The first cell that puts the middle of a grid where the view asks for it, not rounded.
/// `allowed` are the first cells between which the grid may be.
///
/// A camera in the scene has the grid at itself, whichever way it turns, also where a grid
/// cannot be: `allowed` then brings it as near as it can be.
fn wanted(
    scene: (Vec3, Vec3),
    view: ViewLine,
    (count, spacing): (IVec3, f32),
    allowed: (Vec3, Vec3),
) -> Vec3 {
    let half = (count - 1).as_vec3() * 0.5;
    let from = view.from / spacing;
    let centres = (allowed.0 + half, allowed.1 + half);
    let outside = (scene.0 - view.from)
        .max(view.from - scene.1)
        .max(Vec3::ZERO);
    let farthest = 2.0 * FOLLOWS * outside.length() / spacing;
    let along = enter(from, view.direction, centres)
        .map_or(0.0, |along| along.min((farthest - along).max(0.0)));
    from + view.direction * along - half
}

/// Where a grid that follows the view would be if it could stand anywhere between the cells and
/// did not wait before it moves: a place that goes as evenly as the camera.
pub(super) struct EvenPlace {
    /// Its first cell.
    pub first: Vec3,
    /// How far the camera is past the place, in cells, from which on [`first_cell`] keeps the
    /// grid at the lowest end of the scene, and at the highest. The grid gets there at 0.
    pub past: [Vec3; 2],
    /// 1 on each axis on which the grid holds all of the scene wherever it is, and 0 otherwise.
    pub holds_all: Vec3,
}

#[must_use]
pub(super) fn even_place(scene: (Vec3, Vec3), grid: (IVec3, f32), view: ViewLine) -> EvenPlace {
    let (count, spacing) = grid;
    let (low, high) = allowed(scene, count, spacing);
    let first = wanted(scene, view, grid, (low, high)).clamp(low, high);
    let camera = view.from / spacing - (count - 1).as_vec3() * 0.5;
    // The view line can bring the grid away from an end that the camera is past.
    let there = |cells: Vec3| 1.0 - cells.clamp(Vec3::ZERO, Vec3::ONE);
    let needed = (scene.1 / spacing).ceil() - (scene.0 / spacing).floor() + 2.0;
    EvenPlace {
        first,
        past: [
            (low - camera).max(Vec3::ZERO) * there(first - low),
            (camera - high).max(Vec3::ZERO) * there(high - first),
        ],
        holds_all: Vec3::select(needed.cmple((count - 1).as_vec3()), Vec3::ONE, Vec3::ZERO),
    }
}

/// The first cell of a grid of `count` probes `spacing` apart that follows the view of a
/// scene from `scene.0` to `scene.1`. `now` is the first cell of the grid as it is.
///
/// The grid is centred on the start of the view line, as long as that lies in the scene: a
/// camera in the scene keeps the grid around itself whichever way it turns. A camera outside,
/// high above the ground or beside the scene, gets the grid where its view line comes into the
/// scene, unless the line is so flat that this is far away ([`FOLLOWS`]). Then the grid is moved
/// as far as it must to cover the scene as far as it can.
#[must_use]
pub(super) fn first_cell(
    scene: (Vec3, Vec3),
    (count, spacing): (IVec3, f32),
    view: ViewLine,
    now: Option<IVec3>,
) -> IVec3 {
    let (low, high) = allowed(scene, count, spacing);
    let wanted = wanted(scene, view, (count, spacing), (low, high));
    let mut first = wanted.round();
    if let Some(now) = now.map(IVec3::as_vec3) {
        let stays = (wanted - now).abs().cmplt(Vec3::splat(MOVE_AFTER));
        first = Vec3::select(stays, now, first);
    }
    first.clamp(low, high).as_ivec3()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNT: IVec3 = IVec3::new(22, 8, 22);
    const SPACING: f32 = 2.5;

    /// The floor of a new scene of the editor, 2000 m wide, with a pillar 6 m high.
    fn floor() -> (Vec3, Vec3) {
        (
            Vec3::new(-1000.0, -0.1, -1000.0),
            Vec3::new(1000.0, 6.0, 1000.0),
        )
    }

    fn first(view: ViewLine, now: Option<IVec3>) -> IVec3 {
        first_cell(floor(), (COUNT, SPACING), view, now)
    }

    /// Whether a point lies inside the grid, at least `cells` from its border.
    fn covers(first: IVec3, point: Vec3, cells: f32) -> bool {
        let place = point / SPACING - first.as_vec3();
        place.cmpge(Vec3::splat(cells)).all() && place.cmple((COUNT - 1).as_vec3() - cells).all()
    }

    fn looking(from: Vec3, at: Vec3) -> ViewLine {
        ViewLine {
            from,
            direction: (at - from).normalize(),
        }
    }

    // REQ-RND-066, criterion 1
    #[test]
    fn a_camera_in_the_scene_has_the_grid_around_it_whichever_way_it_turns() {
        let eye = Vec3::new(30.0, 1.7, -40.0);
        // Little above the horizon the line of the view is far ahead before it is high.
        let ways = [Vec3::X, Vec3::NEG_Z, Vec3::new(0.0, -1.0, 0.1), Vec3::Y];
        let ways = ways.into_iter().chain([Vec3::new(1.0, 0.02, 0.0)]);
        let views: Vec<_> = ways.map(|way| looking(eye, eye + way)).collect();
        // Also in a scene so high that no grid can have the eye in its middle.
        let high = (
            Vec3::new(-1000.0, -0.1, -1000.0),
            Vec3::new(1000.0, 12.0, 1000.0),
        );
        for scene in [floor(), high] {
            let grid = |view: &ViewLine| first_cell(scene, (COUNT, SPACING), *view, None);
            let grids: Vec<_> = views.iter().map(grid).collect();
            assert!(grids.iter().all(|grid| *grid == grids[0]), "{grids:?}");
        }
        let grid = first(views[0], None);
        assert!(covers(grid, eye, 2.0), "{grid:?}");
        assert!(covers(grid, Vec3::new(30.0, 0.0, -40.0), 1.0));
    }

    // REQ-RND-066, criterion 2
    #[test]
    fn the_ground_below_a_high_camera_is_inside_the_grid() {
        for height in [15.0, 60.0, 500.0] {
            let eye = Vec3::new(4.0, height, -3.0);
            let below = Vec3::new(4.0, 0.0, -3.0);
            let grid = first(looking(eye, below), None);
            assert!(covers(grid, below, 1.0), "{height}: {grid}");
            assert!(
                covers(grid, Vec3::new(4.0, 6.0, -3.0), 1.0),
                "{height}: {grid}"
            );
        }
    }

    // REQ-RND-066, criterion 2
    #[test]
    fn the_ground_that_a_high_view_looks_at_is_inside_the_grid() {
        // Three places across a cell: the grid stands at whole cells.
        for z in [20.0, 20.9, 21.9] {
            let target = Vec3::new(100.0, 0.0, z);
            for (back, up) in [(60.0, 60.0), (150.0, 40.0), (20.0, 300.0)] {
                let grid = first(looking(target + Vec3::new(0.0, up, back), target), None);
                assert!(covers(grid, target, 1.0), "{back}, {up}, {z}: {grid}");
            }
        }
    }

    // REQ-RND-066, criterion 3
    #[test]
    fn an_orthographic_view_far_back_has_the_grid_of_one_near() {
        let target = Vec3::new(-7.0, 0.0, 12.0);
        // The Top view begins at its near plane when it shows nothing, 20 m or 150 m above
        // what it shows: its line comes down into the scene at the same place.
        let top = |back: f32| ViewLine {
            from: target + Vec3::Y * back,
            direction: Vec3::NEG_Y,
        };
        let (near, far) = (first(top(20.0), None), first(top(150.0), None));
        assert_eq!(near, far);
        assert!(covers(far, target, 1.0), "{far}");
        // The Front view begins where it meets the scene, which `cascade_center` finds.
        let front = ViewLine {
            from: target,
            direction: Vec3::NEG_Z,
        };
        let grid = first(front, None);
        assert!(covers(grid, target, 1.0), "{grid}");
    }

    // REQ-RND-066, criterion 4
    #[test]
    fn the_grid_moves_only_when_the_view_is_more_than_a_cell_away() {
        let eye = |x: f32| ViewLine::at(Vec3::new(x, 1.7, 0.0));
        let start = first(eye(0.2), None);
        let mut grid = start;
        // To and fro across the border between two cells.
        for x in [2.05, 0.2, 2.05, 0.2] {
            grid = first(eye(x), Some(grid));
            assert_eq!(grid, start, "{x}");
        }
        let moved = first(eye(5.2), Some(grid));
        assert_eq!(moved, start + IVec3::X * 2, "{moved}");
    }

    /// The largest way, in metres, that the view asks of the grid between two directions a
    /// quarter of a degree apart, from 30 degrees down to 30 degrees up.
    fn largest_move(scene: (Vec3, Vec3), eye: Vec3) -> f32 {
        let place = |quarter: i32| {
            let up = (quarter as f32 * 0.25).to_radians();
            let view = ViewLine {
                from: eye,
                direction: Vec3::new(0.17 * up.cos(), up.sin(), -0.985 * up.cos()).normalize(),
            };
            even_place(scene, (COUNT, SPACING), view).first * SPACING
        };
        let moves = (-120..120).map(|i| place(i).distance(place(i + 1)));
        moves.fold(0.0, f32::max)
    }

    // REQ-RND-066, criteria 1 and 6
    #[test]
    fn a_turn_past_the_horizon_does_not_throw_the_grid_ahead() {
        // Near the floor of a hall higher than the grid, no grid can have the eye in its middle.
        let hall = (Vec3::new(-30.0, 0.0, -120.0), Vec3::new(30.0, 30.0, 120.0));
        assert_eq!(largest_move(hall, Vec3::new(0.0, 1.7, 60.0)), 0.0);
        // Above the land the grid follows the view down into it, and lets go of it evenly.
        let above = largest_move(floor(), Vec3::new(0.0, 26.0, 60.0));
        assert!(above > 0.0 && above < 6.0, "{above}");
    }

    #[test]
    fn a_grid_stays_inside_a_scene_that_is_larger_on_every_axis() {
        let scene = (Vec3::splat(-500.0), Vec3::splat(500.0));
        for eye in [Vec3::ZERO, Vec3::splat(499.0), Vec3::splat(-2_000.0)] {
            let grid = first_cell(scene, (COUNT, SPACING), ViewLine::at(eye), None);
            let (low, high) = (
                grid.as_vec3() * SPACING,
                (grid + COUNT - 1).as_vec3() * SPACING,
            );
            assert!(low.cmpge(Vec3::splat(-502.5)).all(), "{eye}: {low}");
            assert!(high.cmple(Vec3::splat(502.5)).all(), "{eye}: {high}");
        }
    }

    #[test]
    fn a_line_that_goes_away_from_the_box_does_not_enter_it() {
        let cell = (Vec3::ZERO, Vec3::ONE);
        let into = enter(Vec3::new(0.5, 3.0, 0.5), Vec3::NEG_Y, cell);
        assert_eq!(into, Some(2.0));
        assert_eq!(enter(Vec3::new(0.5, 3.0, 0.5), Vec3::Y, cell), None);
        assert_eq!(enter(Vec3::new(3.0, 3.0, 0.5), Vec3::ZERO, cell), None);
    }
}
