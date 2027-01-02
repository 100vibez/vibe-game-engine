//! Casts of a ball that begins in a mesh of triangles (REQ-PHYS-018; REQ-PHYS-046,
//! criterion 8).
//!
//! The library searches a mesh through its tree and keeps the first triangle that the ball
//! meets. A ball that lies in several triangles at its start meets each of them at the
//! time 0, and the one that the tree gave first won: beside the triangle that the ball lies
//! in, the normal comes from an edge and rises over the face (the review of pull request
//! 1730). Of the triangles that the ball begins in, the cast now gives the one whose point
//! is nearest to the middle of the ball, as on a grid of heights. A cast that meets the
//! mesh after its start, and a mesh of one triangle, give what the search of the library
//! gives, to the bit.

use super::heights_starts::{ball_cast, bits, step, RADIUS};
use super::shape_starts::nearest;
use super::*;
use crate::rapier::parry::query::details::cast_shapes_composite_shape_shape as search_of_library;

/// The triangles of the step of [`step`] as a mesh.
fn step_as_mesh() -> TriMesh {
    let (corners, triangles) = step().to_trimesh();
    TriMesh::new(corners, triangles).expect("a mesh")
}

/// The cast of the ball onto a mesh as the search of the library alone makes it: what a
/// cast onto a mesh was before the triangles at its start were compared.
fn as_before(mesh: &TriMesh, start: Vec3, to: Vec3, length: f32) -> Option<ShapeCastHit> {
    let pose = Pose::from_parts(start, Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(length);
    search_of_library(&DISPATCHER, &pose, to, mesh, &Ball::new(RADIUS), options)
}

/// The case of the review on a mesh: the ball lies in the face of the step, which is 0.4472
/// high, and is cast 0.1 m down from 250 places along one cell. With the search of the
/// library alone, 130 of the casts gave a normal of 0.5 and more.
#[test]
fn req_phys_018_a_ball_that_begins_in_a_face_of_a_mesh_gets_the_normal_of_that_face() {
    let mesh = step_as_mesh();
    let face = Vec3::new(-2.0, 1.0, 0.0).normalize();
    let (mut as_ground, mut raised) = (0, 0.0_f32);
    for place in 0..250 {
        let start = Vec3::new(-0.02, 0.365, place as f32 * 0.001);
        let hit = ball_cast(&mesh, start, Vec3::NEG_Y, 0.1).expect("the face");
        assert_eq!(hit.time_of_impact, 0.0, "{start}: {hit:?}");
        as_ground += u32::from(hit.normal1.y >= 0.5);
        raised = raised.max(hit.normal1.y - face.y);
    }
    assert_eq!(
        as_ground, 0,
        "of 250 casts that begin in a face 0.4472 high, those with a normal of 0.5 and \
         more; the worst rises {raised} over the face"
    );
    assert!(raised < 0.0001, "{raised}");
}

/// Of the triangles that the ball begins in, the cast gives the hit of one of them as the
/// cast against that triangle alone gives it, to the bit, with the number of that triangle:
/// the one whose point is nearest to the middle of the ball, and of several as near the
/// one with the lowest number.
#[test]
fn req_phys_018_a_ball_that_begins_in_several_triangles_of_a_mesh_gets_the_hit_of_the_nearest() {
    let mesh = step_as_mesh();
    let triangles: Vec<_> = mesh.triangles().collect();
    for place in 0..250 {
        let start = Vec3::new(-0.02, 0.365, place as f32 * 0.001);
        let pose = Pose::from_parts(start, Quat::IDENTITY);
        let (nearest, _) = nearest(&triangles, &pose, &Ball::new(RADIUS));
        let (number, nearest) = nearest.expect("the ball begins in a triangle");
        let hit = ball_cast(&mesh, start, Vec3::NEG_Y, 0.1).expect("the face");
        assert_eq!(
            bits(&hit),
            bits(&nearest),
            "{start}: {hit:?} for {nearest:?}"
        );
        assert_eq!(hit.subshape1, number, "{start}: {hit:?}");
    }
}

/// The same casts against an answer that needs no distance: the face is y = 2x, so the place of it
/// under the middle has x = (x0 + 2 y0) / 5 and z = z0, and the sign of x0 + 2 y0 + 5 z0 - 1.25
/// says on which side of the line between its two triangles it lies. In 64 bits that sign is exact
/// for these places. One of them, 0.108 m along, is 7 nm from the line.
#[test]
fn req_phys_018_a_ball_in_the_face_of_a_step_gets_the_triangle_on_its_side_of_the_line() {
    let mesh = step_as_mesh();
    let triangles: Vec<_> = mesh.triangles().collect();
    for place in 1..250 {
        let start = Vec3::new(-0.02, 0.365, place as f32 * 0.001);
        let [x, y, z] = start.to_array().map(f64::from);
        let side = x + 2.0 * y + 5.0 * z - 1.25;
        let hit = ball_cast(&mesh, start, Vec3::NEG_Y, 0.1).expect("the face");
        let found = triangles[hit.subshape1 as usize];
        let middle = (found.a + found.b + found.c) / 3.0;
        let found_side = middle.x + middle.z - 0.25;
        assert!(
            side != 0.0 && (side > 0.0) == (found_side > 0.0),
            "{start}: {side:e}, and the middle of the triangle is at {middle}"
        );
    }
}

/// A ball that begins in the open ends on the mesh as the search of the library alone has
/// it end, to the bit and with the same triangle: 600 casts, every third over a post of the
/// step, where several triangles are met at one time.
#[test]
fn req_phys_018_a_cast_that_meets_a_mesh_after_its_start_ends_as_before() {
    let mesh = step_as_mesh();
    let mut numbers = Numbers(29);
    for cast in 0..600 {
        let on_line = |at: f32| (at / 0.25).round() * 0.25;
        let (x, z) = (numbers.next(-1.5, 1.5), numbers.next(-1.5, 1.5));
        let (x, z) = if cast % 3 == 0 {
            (on_line(x), on_line(z))
        } else {
            (x, z)
        };
        let start = Vec3::new(x, 1.5, z);
        let to = Vec3::new(numbers.next(-0.3, 0.3), -1.0, numbers.next(-0.3, 0.3)).normalize();
        let before = as_before(&mesh, start, to, 4.0).expect("ground under the ball");
        assert!(
            before.time_of_impact > 0.0,
            "{start}: it begins in the open"
        );
        let hit = ball_cast(&mesh, start, to, 4.0).expect("ground under the ball");
        assert_eq!(
            bits(&hit),
            bits(&before),
            "{start} {to}: {hit:?} for {before:?}"
        );
        assert_eq!(hit.subshape1, before.subshape1, "{start} {to}");
    }
}

/// A mesh of one triangle gives what the search of the library alone gives, to the bit, for
/// a ball that begins in the triangle and for one that comes to it: the choice between
/// triangles changes no hit.
#[test]
fn req_phys_018_a_mesh_of_one_triangle_gives_the_hit_of_that_triangle() {
    let corners = vec![
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(-1.0, 0.3, 1.0),
        Vec3::new(1.0, 0.0, -1.0),
    ];
    let mesh = TriMesh::new(corners, vec![[0, 1, 2]]).expect("a mesh");
    let mut numbers = Numbers(31);
    let (mut at_start, mut later) = (0, 0);
    for _ in 0..600 {
        let over = Vec3::new(numbers.next(-0.6, 0.2), 0.0, numbers.next(-0.6, 0.2));
        let start = over + Vec3::Y * numbers.next(0.1, 1.2);
        let to = Vec3::new(numbers.next(-0.4, 0.4), -1.0, numbers.next(-0.4, 0.4)).normalize();
        let before = as_before(&mesh, start, to, 2.0);
        let hit = ball_cast(&mesh, start, to, 2.0);
        assert_eq!(
            hit.as_ref().map(bits),
            before.as_ref().map(bits),
            "{start} {to}: {hit:?} for {before:?}"
        );
        at_start += u32::from(before.is_some_and(|hit| hit.time_of_impact == 0.0));
        later += u32::from(before.is_some_and(|hit| hit.time_of_impact > 0.0));
    }
    assert!(at_start > 50 && later > 50, "{at_start} {later}");
}
