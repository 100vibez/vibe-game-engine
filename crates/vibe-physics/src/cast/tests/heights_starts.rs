//! Casts of a ball that begins in the ground of a grid of heights (REQ-PHYS-046, criterion 8).
//!
//! A ball that overlaps several triangles at its start meets each of them at the time 0,
//! and each gives the direction from its own nearest point to the middle of the ball as the
//! normal. For a triangle beside the one that the ball lies in, that point is on an edge,
//! and the normal rises over that of the face: a wheel then takes a wall for ground (the
//! review of pull request 1730). Of the triangles that the ball begins in, the cast gives
//! the one whose point is nearest to the middle of the ball. What a cast against one
//! triangle gives, and which triangle is first after the start, stay as they were.

use super::heights_faces::{cliff, nearest_on};
use super::*;
use crate::rapier::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags};
use crate::rapier::parry::utils::Array2;

pub(super) const RADIUS: f32 = 0.3;

/// A grid of 32 by 32 cells of 0.25 m around the origin: level at 0 m up to x = 0, a face
/// that rises to 0.5 m at x = 0.25 m (its normal is 0.4472 high), and level from there.
pub(super) fn step() -> HeightField {
    let (posts, size) = (33, 8.0);
    let mut heights = Vec::with_capacity(posts * posts);
    for column in 0..posts {
        let x = column as f32 * 0.25 - size / 2.0;
        heights.extend((0..posts).map(|_| if x > 0.125 { 0.5 } else { 0.0 }));
    }
    HeightField::with_flags(
        Array2::new(posts, posts, heights),
        Vec3::new(size, 1.0, size),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    )
}

/// The cast of the ball from `start` along `to`, as a query of the world makes it.
pub(super) fn ball_cast(
    field: &dyn Shape,
    start: Vec3,
    to: Vec3,
    length: f32,
) -> Option<ShapeCastHit> {
    let pose = Pose::from_parts(start, Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(length);
    hit((&pose, to), field, &Ball::new(RADIUS), options)
}

/// Every number of a hit, to the bit.
pub(super) fn bits(hit: &ShapeCastHit) -> Vec<u32> {
    let vectors = [hit.witness1, hit.witness2, hit.normal1, hit.normal2];
    let numbers = vectors.iter().flat_map(|vector| vector.to_array());
    let numbers = numbers.chain([hit.time_of_impact]).map(f32::to_bits);
    numbers.chain([hit.status as u32]).collect()
}

/// The hits of the cast against each triangle of a grid alone, in the order in which the
/// grid gives its triangles.
fn each_alone(field: &HeightField, start: Vec3, to: Vec3, length: f32) -> Vec<ShapeCastHit> {
    let mut hits = Vec::new();
    field.map_elements_in_local_aabb(field.root_aabb(), &mut |_, triangle| {
        hits.extend(ball_cast(triangle, start, to, length));
    });
    hits
}

/// The case of the review: the ball lies in the face of the step, 0.119 m deep, and is
/// cast 0.1 m down from 250 places along one cell. The normal of the face is 0.4472 high;
/// 130 of the casts gave one of 0.5 and more, from an edge of a triangle beside.
#[test]
fn req_phys_046_a_ball_that_begins_in_a_face_gets_the_normal_of_that_face() {
    let step = step();
    let face = Vec3::new(-2.0, 1.0, 0.0).normalize();
    let (mut as_ground, mut raised, mut worst) = (0, 0.0_f32, None);
    for place in 0..250 {
        let start = Vec3::new(-0.02, 0.365, place as f32 * 0.001);
        let hit = ball_cast(&step, start, Vec3::NEG_Y, 0.1).expect("the face");
        assert_eq!(hit.time_of_impact, 0.0, "{start}: {hit:?}");
        as_ground += u32::from(hit.normal1.y >= 0.5);
        if hit.normal1.y - face.y > raised {
            (raised, worst) = (hit.normal1.y - face.y, Some((start, hit.normal1)));
        }
    }
    assert_eq!(
        as_ground, 0,
        "of 250 casts that begin in a face 0.4472 high, those with a normal of 0.5 and \
         more; the worst rises {raised} over the face: {worst:?}"
    );
    assert!(raised < 0.0001, "{raised}: {worst:?}");
}

/// The same in the face of 85 degrees: 5,000 balls that begin in it, from 0.05 m to
/// 0.275 m from its plane, along its height and across a cell. No normal rises over the
/// direction from the nearest point of all triangles to the middle of the ball by more than
/// 0.01.
#[test]
fn req_phys_046_a_ball_that_begins_in_a_steep_face_gets_no_normal_that_rises_over_it() {
    let cliff = cliff();
    let triangles: Vec<[DVec3; 3]> = cliff
        .triangles()
        .map(|triangle| [triangle.a, triangle.b, triangle.c].map(DVec3::from))
        .collect();
    let face = DVec3::new(-3.0, 0.25, 0.0).normalize();
    let (mut starts, mut over, mut most) = (0, 0, 0.0_f64);
    for place in 0..5000 {
        let (depth, up, along) = (place % 10, place / 10 % 20, place / 200);
        let apart = 0.05 + f64::from(depth) * 0.025;
        let part = 0.15 + f64::from(up) * 0.035;
        let z = 0.003 + f64::from(along) * 0.0101;
        let centre = DVec3::new(0.25 * part, 3.0 * part, z) + face * apart;
        let start = centre.as_vec3();
        let centre = DVec3::from(start);
        let nearest = triangles
            .iter()
            .map(|triangle| nearest_on(*triangle, centre));
        let nearest = nearest
            .min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)))
            .expect("a grid with triangles");
        assert!(nearest.distance(centre) < f64::from(RADIUS) - 0.02);
        let truth = (centre - nearest).normalize();
        let hit = ball_cast(&cliff, start, Vec3::NEG_Y, 0.1).expect("the face");
        assert_eq!(hit.time_of_impact, 0.0, "{start}: {hit:?}");
        let raised = f64::from(hit.normal1.y) - truth.y;
        starts += 1;
        over += u32::from(raised > 0.01);
        most = most.max(raised);
    }
    assert_eq!(starts, 5000);
    assert_eq!(
        over, 0,
        "of 5,000 balls that begin in the face, those with a normal more than 0.01 over \
         the true one; the most is {most}"
    );
}

/// Of the triangles that the ball begins in, the cast gives the hit of one of them as the
/// cast against that triangle alone gives it, to the bit: the one whose point is nearest
/// to the middle of the ball, and of several as near the first.
#[test]
fn req_phys_046_a_ball_that_begins_in_several_triangles_gets_the_hit_of_the_nearest() {
    let step = step();
    for place in 0..250 {
        let start = Vec3::new(-0.02, 0.365, place as f32 * 0.001);
        let mut alone = each_alone(&step, start, Vec3::NEG_Y, 0.1);
        // Without the level ground before the face, which the ball comes to later.
        alone.retain(|hit| hit.time_of_impact == 0.0);
        assert!(
            alone.len() > 1,
            "{start}: the ball begins in several triangles"
        );
        let from_middle = |hit: &ShapeCastHit| DVec3::from(hit.witness1 - start).length();
        let mut nearest = &alone[0];
        for hit in &alone[1..] {
            if from_middle(hit) < from_middle(nearest) {
                nearest = hit;
            }
        }
        let hit = ball_cast(&step, start, Vec3::NEG_Y, 0.1).expect("the face");
        assert_eq!(
            bits(&hit),
            bits(nearest),
            "{start}: {hit:?} for {nearest:?}"
        );
    }
}

/// A grid with one triangle gives what the cast against that triangle alone gives, to the
/// bit, for a ball that begins in it and for one that comes to it: the choice between
/// triangles changes no hit.
#[test]
fn req_phys_046_a_grid_of_one_triangle_gives_the_hit_of_that_triangle() {
    let mut one = step();
    for row in 0..32 {
        for column in 0..32 {
            let status = if (row, column) == (16, 16) {
                HeightFieldCellStatus::RIGHT_TRIANGLE_REMOVED
            } else {
                HeightFieldCellStatus::CELL_REMOVED
            };
            one.set_cell_status(row, column, status);
        }
    }
    let triangle = one.triangles().next().expect("one triangle");
    assert_eq!(one.triangles().count(), 1);
    let mut numbers = Numbers(53);
    let (mut at_start, mut later) = (0, 0);
    for _ in 0..2000 {
        let over = Vec3::new(numbers.next(-0.2, 0.45), 0.0, numbers.next(-0.2, 0.45));
        let start = over + Vec3::Y * numbers.next(0.1, 1.2);
        let to = Vec3::new(numbers.next(-0.4, 0.4), -1.0, numbers.next(-0.4, 0.4)).normalize();
        let alone = ball_cast(&triangle, start, to, 2.0);
        let in_grid = ball_cast(&one, start, to, 2.0);
        assert_eq!(
            in_grid.as_ref().map(bits),
            alone.as_ref().map(bits),
            "{start} {to}: {in_grid:?} for {alone:?}"
        );
        at_start += u32::from(alone.is_some_and(|hit| hit.time_of_impact == 0.0));
        later += u32::from(alone.is_some_and(|hit| hit.time_of_impact > 0.0));
    }
    assert!(at_start > 200 && later > 200, "{at_start} {later}");
}

/// A ball that begins in the open ends on the triangle that it meets first, and of several
/// at one time on the first in the order of the grid, as before: each hit is that of the
/// cast against this triangle alone, to the bit.
#[test]
fn req_phys_046_a_ball_that_begins_in_the_open_ends_on_the_first_triangle_as_before() {
    let (step, cliff) = (step(), cliff());
    let mut numbers = Numbers(71);
    let (mut hits, mut ties) = (0, 0);
    for cast in 0..1500 {
        let field = if cast % 2 == 0 { &step } else { &cliff };
        // Every fourth over a post or a line of the grid, where two and more triangles are
        // met at one time.
        let on_line = |at: f32| (at / 0.25).round() * 0.25;
        let (x, z) = (numbers.next(-0.9, 0.9), numbers.next(-0.9, 0.9));
        let (x, z) = match cast % 8 {
            0 | 1 => (on_line(x), on_line(z)),
            2 | 3 => (x, on_line(z)),
            _ => (x, z),
        };
        let start = Vec3::new(x, 3.5, z);
        let lean = if cast % 8 < 4 { 0.0 } else { 0.3 };
        let to = Vec3::new(numbers.next(-lean, lean), -1.0, numbers.next(-lean, lean));
        let to = to.normalize();
        let alone = each_alone(field, start, to, 6.0);
        let mut first: Option<&ShapeCastHit> = None;
        for hit in &alone {
            if first.is_none_or(|first| hit.time_of_impact < first.time_of_impact) {
                first = Some(hit);
            }
        }
        let first = first.expect("ground under the ball");
        assert!(first.time_of_impact > 0.0, "{start}: it begins in the open");
        let at_one_time = alone
            .iter()
            .filter(|hit| hit.time_of_impact == first.time_of_impact);
        ties += u32::from(at_one_time.count() > 1);
        let hit = ball_cast(field, start, to, 6.0).expect("ground under the ball");
        assert_eq!(
            bits(&hit),
            bits(first),
            "{start} {to}: {hit:?} for {first:?}"
        );
        hits += 1;
    }
    assert!(
        hits == 1500 && ties > 100,
        "{hits} casts, {ties} with several triangles at one time"
    );
}
