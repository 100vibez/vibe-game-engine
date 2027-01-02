//! Casts that begin equally near two triangles (REQ-PHYS-018, Notes).
//!
//! The lengths to two triangles are made from their corners, each with its own rounding, so that
//! equal ones differ in their last bits. The triangle with the lowest number is the one to keep,
//! and not the one that is rounded down (the third review of pull request 1730).

use super::*;
use crate::rapier::parry::shape::Triangle;

/// The middle of a ball of 0.30 m, 0.1875 m from y = 0 and from 12x + 5y = 0.
const MIDDLE: Vec3 = Vec3::new(0.125, 0.1875, 0.0);

/// A floor and the face of a bank that share a side, of several shapes: the third corner of the
/// bank lies `far` times as far up it, and the shared side begins at `-from`. All of it is made
/// `scale` times as large.
fn bank([far, from]: [f32; 2], scale: f32) -> [Triangle; 2] {
    let (a, b) = (Vec3::new(0.0, 0.0, -from), Vec3::new(0.0, 0.0, 2.0));
    let (floor, up) = (Vec3::new(4.0, 0.0, 0.0), Vec3::new(-0.625, 1.5, 0.0) * far);
    let triangle = |corners: [Vec3; 3]| {
        let [a, b, c] = corners.map(|corner| corner * scale);
        Triangle::new(a, b, c)
    };
    [triangle([a, b, floor]), triangle([a, up, b])]
}

/// Of 144 banks those in which a ball with its middle at `middle` gets another triangle than the
/// floor (`floor`) or the bank; with the floor first in the mesh, and with the bank first.
fn wrong(middle: Vec3, scale: f32, expected: impl Fn(bool) -> usize) -> [usize; 2] {
    [true, false].map(|floor_first| {
        let sizes = (0..144_u8).map(|n| [n % 12 + 1, n / 12 + 1].map(f32::from));
        let others = sizes.filter(|size| {
            let [floor, face] = bank(*size, scale);
            let parts = if floor_first {
                [floor, face]
            } else {
                [face, floor]
            };
            let corners = parts.iter().flat_map(|part| [part.a, part.b, part.c]);
            let mesh = TriMesh::new(corners.collect(), vec![[0, 1, 2], [3, 4, 5]]);
            let pose = Pose::from_parts(middle * scale, Quat::IDENTITY);
            let options = ShapeCastOptions::with_max_time_of_impact(0.1 * scale);
            let ball = Ball::new(0.3 * scale);
            let hit = hit((&pose, Vec3::NEG_Y), &mesh.expect("a mesh"), &ball, options);
            let hit = hit.expect("it begins in both");
            assert_eq!(hit.time_of_impact, 0.0, "{size:?}: {hit:?}");
            hit.subshape1 as usize != expected(floor_first)
        });
        others.count()
    })
}

/// Of two that are equally near the first is kept, in both orders.
#[test]
fn req_phys_018_of_two_triangles_equally_near_the_first_is_kept() {
    for scale in [1.0, 1.0 / 64.0, 64.0] {
        assert_eq!(wrong(MIDDLE, scale, |_| 0), [0, 0], "of 144, {scale} times");
    }
}

/// One that is nearer by the least step of a number of 32 bits is nearer, in both orders.
#[test]
fn req_phys_018_a_triangle_that_is_nearer_by_the_least_step_is_kept() {
    for scale in [1.0, 1.0 / 64.0, 64.0] {
        let beside = |x: f32| Vec3 { x, ..MIDDLE };
        // Further from the bank the floor is nearer, and the other way round.
        let floor = wrong(beside(MIDDLE.x.next_up()), scale, |floor_first| {
            usize::from(!floor_first)
        });
        let face = wrong(beside(MIDDLE.x.next_down()), scale, usize::from);
        assert_eq!((floor, face), ([0, 0], [0, 0]), "of 144, {scale} times");
    }
}
