//! Casts onto a grid of heights that lies in a plane (REQ-PHYS-046): at the borders of its
//! cells, at their diagonals, at its posts and at the border between two grids. A cast may
//! end where the plane is and nowhere else, with the normal of the plane.
//!
//! The library's own cast onto its grid of heights does not do that: of 115,200 such casts
//! 147 found no ground, 4,811 had a normal more than half a degree wrong, and the worst
//! ended 1.77 m from the plane (issue #1620). So the grid is searched here, triangle by
//! triangle ([`super::super::heights`]).

use super::*;
use crate::rapier::parry::shape::{HeightField, HeightFieldFlags};
use crate::rapier::parry::utils::Array2;

/// Casts for each kind of place, lean, spacing and slope.
const CASTS: usize = 40;

/// A grid of `cells` cells of `spacing` m a side around `centre`, on the plane
/// `y = slope.0 * x + slope.1 * z` of the world.
fn grid(cells: usize, spacing: f32, centre: Vec3, slope: (f32, f32)) -> HeightField {
    let posts = cells + 1;
    let size = cells as f32 * spacing;
    let mut heights = Vec::with_capacity(posts * posts);
    // Column by column: a column is a place in x, a row a place in z.
    for column in 0..posts {
        for row in 0..posts {
            let x = centre.x + column as f32 * spacing - size / 2.0;
            let z = centre.z + row as f32 * spacing - size / 2.0;
            heights.push(slope.0 * x + slope.1 * z);
        }
    }
    let heights = Array2::new(posts, posts, heights);
    HeightField::with_flags(
        heights,
        Vec3::new(size, 1.0, size),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    )
}

/// Where a cast lands: on a border of cells, on a diagonal, on a post, anywhere, or on the
/// border between two grids at x = 0.
#[derive(Clone, Copy, Debug)]
enum Place {
    Border,
    Diagonal,
    OtherDiagonal,
    Post,
    Anywhere,
    BetweenGrids,
}

/// What a set of casts showed: the largest error of the time in m, how many normals were off
/// the plane's by more than 0.0001 of their cosine, the largest such angle in degrees, and
/// how many casts found nothing.
#[derive(Default, Debug)]
struct Shown {
    most: f64,
    off: u32,
    angle: f32,
    none: u32,
}

impl Shown {
    /// Takes in where a cast ended that had `length` m to go to the plane with the normal
    /// `normal`, or that it found nothing.
    fn add(&mut self, first: Option<ShapeCastHit>, length: f32, normal: Vec3) {
        let Some(first) = first else {
            self.none += 1;
            return;
        };
        self.most = self
            .most
            .max((f64::from(first.time_of_impact) - f64::from(length)).abs());
        let cosine = first.normal1.dot(normal);
        if cosine < 0.9999 {
            self.off += 1;
            self.angle = self.angle.max(cosine.clamp(-1.0, 1.0).acos().to_degrees());
        }
    }
}

/// The x and z of a place of the kind `place`, at most `reach` m from the middle, on a grid
/// whose posts are `spacing` m apart.
fn spot(place: Place, numbers: &mut Numbers, reach: f32, spacing: f32) -> (f32, f32) {
    let cell = |numbers: &mut Numbers| (numbers.next(-reach, reach) / spacing).round() * spacing;
    let (x, z) = (numbers.next(-reach, reach), numbers.next(-reach, reach));
    let near = numbers.next(-0.02, 0.02);
    let part = numbers.next(0.0, spacing);
    match place {
        Place::Border => (cell(numbers) + near, z),
        Place::Diagonal => (cell(numbers) + part + near, cell(numbers) + part),
        Place::OtherDiagonal => (cell(numbers) + part + near, cell(numbers) + spacing - part),
        Place::Post => (cell(numbers) + near, cell(numbers) + near),
        Place::Anywhere => (x, z),
        Place::BetweenGrids => (near, z),
    }
}

fn casts(
    (cells, spacing): (usize, f32),
    slope: (f32, f32),
    place: Place,
    (shape, depth): (&dyn Shape, Depth),
    degrees: f32,
) -> Shown {
    let size = cells as f32 * spacing;
    let two = matches!(place, Place::BetweenGrids);
    let centres = if two {
        vec![Vec3::X * -size / 2.0, Vec3::X * size / 2.0]
    } else {
        vec![Vec3::ZERO]
    };
    let grids: Vec<_> = centres
        .iter()
        .map(|centre| grid(cells, spacing, *centre, slope))
        .collect();
    let normal = Vec3::new(-slope.0, 1.0, -slope.1).normalize();
    let mut numbers = Numbers(29);
    let mut shown = Shown::default();
    for index in 0..CASTS {
        let (x, z) = spot(place, &mut numbers, size / 2.0 - 2.0, spacing);
        let on_plane = Vec3::new(x, slope.0 * x + slope.1 * z, z);
        let turn = if index % 2 == 0 {
            Quat::IDENTITY
        } else {
            numbers.turn()
        };
        // A way that leans by `degrees` from the normal of the plane.
        let (sin, cos) = degrees.to_radians().sin_cos();
        let around = numbers.next(-3.0, 3.0);
        let beside = normal.any_orthonormal_vector();
        let beside = Quat::from_axis_angle(normal, around) * beside;
        let to = beside * sin - normal * cos;
        let length = [0.1_f32, 1.0, 10.0][index % 3];
        let deep = depth(turn.as_dquat().normalize().inverse() * -DVec3::from(normal));
        let start = on_plane + normal * deep as f32 - to * length;
        let options = ShapeCastOptions::with_max_time_of_impact(length + 2.0);
        let hits = grids.iter().zip(&centres).filter_map(|(grid, centre)| {
            let pose = Pose::from_parts(start - *centre, turn);
            hit((&pose, to), grid, shape, options)
        });
        let first = hits.min_by(|a, b| a.time_of_impact.total_cmp(&b.time_of_impact));
        shown.add(first, length, normal);
    }
    shown
}

/// Casts of the shape `name` onto every kind of place, at every lean, on one grid: each
/// ends on its plane with the normal of the plane.
fn end_on_one_plane(name: &str, size: (usize, f32), slope: (f32, f32), shape: (&dyn Shape, Depth)) {
    let places = [
        Place::Border,
        Place::Diagonal,
        Place::OtherDiagonal,
        Place::Post,
        Place::Anywhere,
        Place::BetweenGrids,
    ];
    for place in places {
        for degrees in [0.0_f32, 30.0, 60.0, 75.0] {
            let shown = casts(size, slope, place, shape, degrees);
            let what = format!(
                "{name}, posts {} m apart, slope {slope:?}, {place:?}, {degrees} degrees",
                size.1
            );
            assert_eq!(shown.none, 0, "{what}: casts that found no ground");
            assert_eq!(
                shown.off, 0,
                "{what}: normals off by up to {} degrees",
                shown.angle
            );
            assert!(
                shown.most < 5e-5,
                "{what}: a cast ended {} mm from the plane",
                shown.most * 1000.0
            );
        }
    }
}

/// Casts of one shape onto every kind of place, at every lean, on fine and wide cells,
/// level and sloped.
fn all_end_on_the_plane(shape: usize) {
    let (name, shape, depth) = &shapes()[shape];
    for size in [(256, 0.25_f32), (256, 1.0)] {
        for slope in [(0.0_f32, 0.0_f32), (0.2, -0.1)] {
            end_on_one_plane(name, size, slope, (&**shape, *depth));
        }
    }
}

#[test]
fn req_phys_046_a_ball_cast_onto_a_grid_of_heights_ends_on_its_plane() {
    all_end_on_the_plane(0);
}

#[test]
fn req_phys_046_a_capsule_cast_onto_a_grid_of_heights_ends_on_its_plane() {
    all_end_on_the_plane(1);
}

#[test]
fn req_phys_046_a_box_cast_onto_a_grid_of_heights_ends_on_its_plane() {
    all_end_on_the_plane(2);
}

#[test]
fn req_phys_046_a_cylinder_cast_onto_a_grid_of_heights_ends_on_its_plane() {
    all_end_on_the_plane(3);
}

#[test]
fn req_phys_046_a_cast_passes_a_cell_without_ground() {
    use crate::rapier::parry::shape::HeightFieldCellStatus;
    let mut field = grid(8, 1.0, Vec3::ZERO, (0.0, 0.0));
    // The cell from (0, 0) to (1, 1): row 4 and column 4 of eight.
    field.set_cell_status(4, 4, HeightFieldCellStatus::CELL_REMOVED);
    let ball = Ball::new(0.2);
    let down = |x: f32, z: f32| {
        let pose = Pose::from_parts(Vec3::new(x, 2.0, z), Quat::IDENTITY);
        let options = ShapeCastOptions::with_max_time_of_impact(10.0);
        hit((&pose, Vec3::NEG_Y), &field, &ball, options)
    };
    assert!(down(0.5, 0.5).is_none(), "through the middle of the hole");
    let beside = down(1.5, 0.5).expect("ground beside the hole");
    assert!((beside.time_of_impact - 1.8).abs() < 1e-5, "{beside:?}");
    // At the rim the ball rests on the edge of the cell beside the hole.
    let rim = down(0.9, 0.5).expect("the rim of the hole");
    assert!(
        rim.time_of_impact > 1.8 && rim.time_of_impact < 2.0,
        "{rim:?}"
    );
}

/// A cast that is to stop a distance before the ground finds the ground whenever the shape
/// comes that near, however short its way is (the review of pull request 1730): the ball
/// begins 0.14 m over level ground and stops 0.05 m over it, after 0.09 m.
#[test]
fn req_phys_046_a_cast_that_keeps_a_distance_finds_the_ground_on_a_short_way_too() {
    let field = grid(16, 0.25, Vec3::ZERO, (0.0, 0.0));
    let ball = Ball::new(0.3);
    let pose = Pose::from_parts(Vec3::new(0.04, 0.44, 0.03), Quat::IDENTITY);
    let cast = |to: Vec3, length: f32| {
        let options = ShapeCastOptions {
            max_time_of_impact: length,
            target_distance: 0.05,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        hit((&pose, to), &field, &ball, options).map(|hit| hit.time_of_impact)
    };
    let long = cast(Vec3::NEG_Y, 0.18).expect("the ground on a way of 0.18 m");
    assert!((long - 0.09).abs() < 1e-6, "{long}");
    // On a way of 0.12 m the lowest point of the ball ends 0.02 m over the ground.
    assert_eq!(cast(Vec3::NEG_Y, 0.12), Some(long), "a way of 0.12 m");
    assert_eq!(cast(Vec3::NEG_Y, 0.091), Some(long), "a way of 0.091 m");
    assert_eq!(cast(Vec3::NEG_Y, 0.089), None, "a way that ends before");
    // The same leaning: the way down is what counts.
    let leaning = Vec3::new(0.6, -0.8, 0.0);
    let long = cast(leaning, 0.2).expect("the ground on a leaning way of 0.2 m");
    assert!((long - 0.1125).abs() < 1e-6, "{long}");
    assert_eq!(cast(leaning, 0.115), Some(long), "a leaning way of 0.115 m");
}
