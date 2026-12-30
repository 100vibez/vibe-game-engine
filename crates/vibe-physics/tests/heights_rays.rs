//! Rays onto ground from a grid of heights (REQ-PHYS-046, criteria 1, 5 and 9): at the
//! posts of the grid, a step of a number beside its lines, and far from its middle.
//!
//! The library asks, for a ray straight down, only the one cell that its own arithmetic
//! puts the ray in, with corners that it makes again from the size of the grid. On a post
//! or a line between two cells the ray then falls a hair beside both triangles of that cell
//! and finds no ground (the review of pull request 1730).

mod common;

use common::*;
use glam::{DVec3, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// A grid of heights with its middle at `middle` of the world.
struct Field {
    /// Cells along x and z.
    cells: [u32; 2],
    spacing: f32,
    middle: Vec3,
    /// By rows.
    heights: Vec<f32>,
    /// By rows.
    holes: Vec<bool>,
}

impl Field {
    fn new(cells: [u32; 2], spacing: f32, middle: Vec3, height: impl Fn(u32, u32) -> f32) -> Self {
        let posts = [cells[0] + 1, cells[1] + 1];
        let heights = (0..posts[0] * posts[1]).map(|post| height(post % posts[0], post / posts[0]));
        Self {
            cells,
            spacing,
            middle,
            heights: heights.collect(),
            holes: vec![false; (cells[0] * cells[1]) as usize],
        }
    }

    fn without(mut self, column: u32, row: u32) -> Self {
        self.holes[(row * self.cells[0] + column) as usize] = true;
        self
    }

    fn lay(&self, app: &mut App) {
        let grid = HeightGrid {
            posts: [self.cells[0] + 1, self.cells[1] + 1],
            spacing: self.spacing,
            heights: &self.heights,
            holes: &self.holes,
        };
        let ground = Collider::heights(&grid).expect("a grid that can be a collider");
        app.world_mut()
            .spawn((Transform::from_position(self.middle), ground));
        steps(app, 1);
    }

    /// The x or the z of a post in the world, as the numbers of the grid give it.
    fn post(&self, axis: usize, index: u32) -> f32 {
        let middle = [self.middle.x, self.middle.z][axis];
        let from_middle = f64::from(index) - f64::from(self.cells[axis]) / 2.0;
        (f64::from(middle) + from_middle * f64::from(self.spacing)) as f32
    }

    fn height(&self, column: u32, row: u32) -> f64 {
        f64::from(self.heights[(row * (self.cells[0] + 1) + column) as usize])
    }

    /// The height of the ground under a place of the world, in numbers of 64 bits: that of
    /// the triangle of its cell, whose common edge goes from the post at +z to the post at
    /// +x. `None` beside the grid and over a cell without ground.
    fn under(&self, x: f32, z: f32) -> Option<f64> {
        let part = |at: f32, axis: usize| {
            let middle = [self.middle.x, self.middle.z][axis];
            (f64::from(at) - f64::from(middle)) / f64::from(self.spacing)
                + f64::from(self.cells[axis]) / 2.0
        };
        let (u, v) = (part(x, 0), part(z, 1));
        let inside = |at: f64, axis: usize| (0.0..=f64::from(self.cells[axis])).contains(&at);
        if !inside(u, 0) || !inside(v, 1) {
            return None;
        }
        // On a line between two cells both are asked: one of them may have no ground.
        let cells = |at: f64, axis: usize| {
            let cell = at.floor() as u32;
            let after = (cell < self.cells[axis]).then_some(cell);
            let before = (at.fract() == 0.0 && cell > 0).then(|| cell - 1);
            [after, before]
        };
        let mut found = None;
        for column in cells(u, 0).into_iter().flatten() {
            for row in cells(v, 1).into_iter().flatten() {
                let inside = [u - f64::from(column), v - f64::from(row)];
                found = self.in_cell([column, row], inside).or(found);
            }
        }
        found
    }

    /// The height of the ground of a cell at a place in it, from 0 at its first post to 1
    /// at its last along x and along z. `None` for a cell without ground.
    fn in_cell(&self, [column, row]: [u32; 2], [fu, fv]: [f64; 2]) -> Option<f64> {
        if self.holes[(row * self.cells[0] + column) as usize] {
            return None;
        }
        let at = |x: u32, z: u32| self.height(column + x, row + z);
        Some(if fu + fv <= 1.0 {
            at(0, 0) + fu * (at(1, 0) - at(0, 0)) + fv * (at(0, 1) - at(0, 0))
        } else {
            at(1, 1) + (1.0 - fu) * (at(0, 1) - at(1, 1)) + (1.0 - fv) * (at(1, 0) - at(1, 1))
        })
    }
}

/// What a set of rays straight down showed.
#[derive(Default, Debug)]
struct Shown {
    rays: u32,
    /// Rays over ground that found none.
    missed: u32,
    /// The first of them: its x and z.
    first_missed: Option<(f32, f32)>,
    /// Rays over no ground that found some.
    through: u32,
    /// The largest error of a height, in m, and where.
    off: f64,
    worst: Option<(f32, f32)>,
}

impl Shown {
    /// A ray straight down from 3 m over the ground at a place, or from 3 m over the
    /// lowest height where the place has no ground.
    fn ray(&mut self, app: &App, field: &Field, x: f32, z: f32) {
        let truth = field.under(x, z);
        let from = Vec3::new(x, truth.unwrap_or(0.0) as f32 + 3.0, z);
        let hit = physics(app).ray_cast(from, Vec3::NEG_Y, 10.0, true);
        self.rays += 1;
        match (truth, hit) {
            (Some(_), None) => {
                self.missed += 1;
                self.first_missed.get_or_insert((x, z));
            }
            (None, Some(_)) => self.through += 1,
            (Some(truth), Some(hit)) => {
                let off = (f64::from(hit.point.y) - truth).abs();
                if off > self.off {
                    (self.off, self.worst) = (off, Some((x, z)));
                }
            }
            (None, None) => {}
        }
    }

    /// The rays at a place and at the numbers one step beside it along x and along z: nine.
    fn rays_beside(&mut self, app: &App, field: &Field, x: f32, z: f32) {
        for x in beside(x) {
            for z in beside(z) {
                self.ray(app, field, x, z);
            }
        }
    }

    /// Every ray over ground found it, within 0.02 mm of its height, and none found ground
    /// where there is none.
    fn assert_true(&self) {
        println!("{self:?}");
        assert_eq!(self.missed, 0, "rays over ground that found none: {self:?}");
        assert_eq!(
            self.through, 0,
            "rays that found ground in a hole: {self:?}"
        );
        assert!(self.off < 2e-5, "a ray ended off the ground: {self:?}");
    }
}

/// A height with no order from post to post, from 0 m to 2 m: the ground is as steep as
/// eight in one, so a place that is a tenth of a millimetre off shows in the height.
fn rough(column: u32, row: u32) -> f32 {
    let mixed = column.wrapping_mul(73_856_093) ^ row.wrapping_mul(19_349_663);
    (mixed.wrapping_mul(2_654_435_761) >> 16) as f32 / 32_768.0
}

impl Field {
    /// Every triangle of the grid in the world, in numbers of 64 bits: of each cell with
    /// ground the two that meet on the edge from the post at +z to the post at +x.
    fn triangles(&self) -> Vec<[DVec3; 3]> {
        let at = |index: u32, axis: usize| {
            let middle = f64::from([self.middle.x, self.middle.z][axis]);
            let from_middle = f64::from(index) - f64::from(self.cells[axis]) / 2.0;
            middle + from_middle * f64::from(self.spacing)
        };
        let post = |column: u32, row: u32| {
            let height = f64::from(self.middle.y) + self.height(column, row);
            DVec3::new(at(column, 0), height, at(row, 1))
        };
        let cells = (0..self.cells[0] * self.cells[1]).filter(|cell| !self.holes[*cell as usize]);
        let cells = cells.map(|cell| (cell % self.cells[0], cell / self.cells[0]));
        cells
            .flat_map(|(x, z)| {
                let (near, far) = (post(x, z), post(x + 1, z + 1));
                let (along_z, along_x) = (post(x, z + 1), post(x + 1, z));
                [[near, along_z, along_x], [along_z, far, along_x]]
            })
            .collect()
    }
}

/// How far along a ray it meets a triangle, on either side of it, in numbers of 64 bits.
/// A ray within a millionth of a millimetre of an edge meets the triangle, so that a ray
/// on the line between two triangles meets one of them.
fn met_at([a, b, c]: [DVec3; 3], from: DVec3, to: DVec3) -> Option<f64> {
    let (ab, ac) = (b - a, c - a);
    let across = to.cross(ac);
    let facing = ab.dot(across);
    if facing == 0.0 {
        return None;
    }
    let (apart, edge) = (from - a, 1e-9);
    let u = apart.dot(across) / facing;
    let v = to.dot(apart.cross(ab)) / facing;
    if u < -edge || v < -edge || u + v > 1.0 + edge {
        return None;
    }
    let at = ac.dot(apart.cross(ab)) / facing;
    (at >= 0.0).then_some(at)
}

/// How far along a ray the first of the triangles is met, within `longest`: every triangle
/// is asked.
fn first_met(triangles: &[[DVec3; 3]], from: Vec3, to: Vec3, longest: f64) -> Option<f64> {
    let (from, to) = (DVec3::from(from), DVec3::from(to));
    let met = triangles
        .iter()
        .filter_map(|triangle| met_at(*triangle, from, to));
    met.filter(|at| *at <= longest).min_by(f64::total_cmp)
}

#[test]
fn req_phys_046_a_ray_straight_down_finds_the_ground_at_every_post() {
    // 48 cells a side, as three tiles of 16: their count is no power of two, so the
    // library's own share of a cell (1/48) is not a number of the machine. The case of the
    // review: 984 of 2,209 rays missed, among them the one at (0.5, 7).
    let field = Field::new([48, 48], 0.5, Vec3::new(12.0, 0.0, 12.0), |_, _| 5.0);
    let mut app = app();
    field.lay(&mut app);
    let mut shown = Shown::default();
    for row in 1..48 {
        for column in 1..48 {
            shown.ray(&app, &field, column as f32 * 0.5, row as f32 * 0.5);
        }
    }
    assert_eq!(shown.rays, 2209);
    shown.assert_true();
}

/// The numbers of the machine next to `at`: one step below, `at` itself, one step above.
fn beside(at: f32) -> [f32; 3] {
    [at.next_down(), at, at.next_up()]
}

#[test]
fn req_phys_046_a_ray_far_from_the_middle_of_a_grid_finds_the_ground_at_its_height() {
    // 1,200 m by 3 m of rough ground, with its middle 2 km and 3 km from the origin of the
    // world: at its ends a number of the machine has steps of a quarter of a millimetre.
    let middle = Vec3::new(2000.0, 0.0, -3000.0);
    let field = Field::new([4800, 12], 0.25, middle, rough);
    let mut app = app();
    field.lay(&mut app);
    let mut shown = Shown::default();
    // Every 97th column from both ends and around the middle, at every row: on the post,
    // and one step of a number beside the lines of the grid on each side.
    let columns = (0..=4800).filter(|column| column % 97 == 0 || (2390..2410).contains(column));
    for column in columns {
        for row in 0..=12 {
            shown.rays_beside(&app, &field, field.post(0, column), field.post(1, row));
        }
    }
    // In the cells too, at places with no order.
    for place in 0..4000_u32 {
        let x = field.post(0, 0) + (place as f32 * 0.299_87) % 1200.0;
        let z = field.post(1, 0) + (place as f32 * 0.071_3) % 3.0;
        shown.ray(&app, &field, x, z);
    }
    shown.assert_true();
}

#[test]
fn req_phys_046_a_ray_on_the_rim_of_a_cell_without_ground_finds_the_ground_beside_it() {
    // The cell from column 20 and row 5 is cut out, far from the middle of the grid, and
    // so is one at the edge of the grid.
    let middle = Vec3::new(-700.0, 0.0, 450.0);
    let field = Field::new([96, 24], 0.25, middle, rough)
        .without(20, 5)
        .without(95, 11)
        .without(0, 0);
    let mut app = app();
    field.lay(&mut app);
    let mut shown = Shown::default();
    for (column, row) in [(20, 5), (95, 11), (0, 0)] {
        // The four posts of the cell, the middles of its sides and its middle, each with
        // the numbers a step beside it: on the rim there is ground, inside there is none.
        for part_x in 0..=2 {
            for part_z in 0..=2 {
                let x = field.post(0, column) + part_x as f32 * 0.125;
                let z = field.post(1, row) + part_z as f32 * 0.125;
                shown.rays_beside(&app, &field, x, z);
            }
        }
    }
    assert_eq!(shown.rays, 3 * 81);
    shown.assert_true();
    // Inside the hole a ray passes, and on its rim it does not.
    let (x, z) = (field.post(0, 20), field.post(1, 5));
    assert!(field.under(x + 0.125, z + 0.125).is_none());
    assert!(field.under(x.next_up(), z.next_up()).is_none());
    assert!(field.under(x, z + 0.125).is_some());
}

/// What a set of leaning rays showed, each against the first of all triangles on its way.
#[derive(Default, Debug)]
struct Leaning {
    rays: u32,
    /// Rays with ground on their way that found none, and the first of them.
    missed: u32,
    first_missed: Option<(Vec3, Vec3)>,
    /// Rays without ground on their way that found some.
    from_nothing: u32,
    /// Rays that ended more than 0.02 mm before or behind the first ground on their way,
    /// the first of them, and the most that one was off, in metres.
    off: u32,
    first_off: Option<(Vec3, Vec3)>,
    most: f64,
    /// Rays that passed the place they were aimed at, a hair over an edge or a post that
    /// stands out, and so have their first ground further on, or none.
    passed: u32,
}

impl Leaning {
    /// Counts a ray from `from` along `lean`: `truth` is how far along it the first of all
    /// triangles is met, and `found` how far the world of physics says.
    fn count(&mut self, (from, lean): (Vec3, Vec3), truth: Option<f64>, found: Option<f64>) {
        self.rays += 1;
        let behind = f64::from(lean.length()) * 3.0 + 1e-4;
        self.passed += u32::from(truth.is_none_or(|truth| truth > behind));
        match (truth, found) {
            (Some(_), None) => {
                self.missed += 1;
                self.first_missed.get_or_insert((from, lean));
            }
            (None, Some(_)) => self.from_nothing += 1,
            (Some(truth), Some(found)) if (found - truth).abs() > 2e-5 => {
                self.most = self.most.max((found - truth).abs());
                self.off += 1;
                self.first_off.get_or_insert((from, lean));
            }
            (Some(truth), Some(found)) => self.most = self.most.max((found - truth).abs()),
            (None, None) => {}
        }
    }

    /// Every ray ended on the first ground on its way, and most of them at the place they
    /// were aimed at.
    fn assert_true(&self) {
        println!("{self:?}");
        assert_eq!(
            self.missed, 0,
            "rays with ground on their way that found none: {self:?}"
        );
        assert_eq!(
            self.from_nothing, 0,
            "rays that found ground where none is: {self:?}"
        );
        assert_eq!(
            self.off, 0,
            "rays that ended off the first ground on their way: {self:?}"
        );
        assert!(self.passed * 4 < self.rays, "{self:?}");
    }
}

#[test]
fn req_phys_046_a_leaning_ray_finds_the_ground_at_the_lines_of_the_grid() {
    // Rough ground around the origin of the world, where the posts are numbers of the
    // machine. Each ray is aimed at a place on a line of the grid; its number can lie a
    // hair beside that place, so what it must find is asked of every triangle of the grid
    // in numbers of 64 bits.
    let field = Field::new([96, 96], 0.25, Vec3::ZERO, rough);
    let mut app = app();
    field.lay(&mut app);
    let triangles = field.triangles();
    let leans = [
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::new(0.3, -1.0, 0.0),
        Vec3::new(0.0, -1.0, -0.7),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(-0.4, -1.0, 0.9),
        Vec3::new(2.5, -1.0, 0.0),
        Vec3::new(0.0, -1.0, 2.5),
    ];
    // At the post, at the middle of the line to the next post along x and along z, and at
    // the middle of the cell, which is on the common edge of its triangles.
    let parts = [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)];
    let posts = (8..=88)
        .step_by(5)
        .flat_map(|column| (8..=88).step_by(7).map(move |row| (column, row)));
    let mut shown = Leaning::default();
    for ((column, row), (part_x, part_z)) in posts.flat_map(|post| parts.map(|part| (post, part))) {
        let x = field.post(0, column) + part_x * 0.25;
        let z = field.post(1, row) + part_z * 0.25;
        let aim = Vec3::new(x, field.under(x, z).expect("ground") as f32, z);
        for lean in leans {
            // From 3 m up along the lean, as far as 30 m.
            let from = aim - lean * 3.0;
            let to = lean.try_normalize().expect("a direction");
            let truth = first_met(&triangles, from, to, 30.0);
            let hit = physics(&app).ray_cast(from, lean, 30.0, true);
            shown.count((from, lean), truth, hit.map(|hit| f64::from(hit.distance)));
        }
    }
    assert_eq!(shown.rays, 17 * 12 * 4 * 7);
    shown.assert_true();
}
