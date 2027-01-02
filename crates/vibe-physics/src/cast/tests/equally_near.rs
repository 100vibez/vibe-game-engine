//! Casts that begin equally near two triangles (REQ-PHYS-018, Notes).
//!
//! The lengths to two triangles are made from their corners, each with its own rounding, so that
//! equal ones differ in their last bits. The triangle with the lowest number is the one to keep,
//! and not the one that is rounded down (the third review of pull request 1730).

use super::super::nearest::{to_keep, Met, Part};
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

/// The six ways to write a triangle: three corners to begin with, and both windings.
const WAYS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [1, 2, 0],
    [2, 0, 1],
    [0, 2, 1],
    [2, 1, 0],
    [1, 0, 2],
];

/// A ball in a long thin floor and in a wall that share the long side of the floor.
#[derive(Debug)]
struct Beside {
    /// How far the floor goes back, and how wide it is at its near end.
    size: [f32; 2],
    /// How the floor is written.
    way: [usize; 3],
    floor_first: bool,
    radius: f32,
    /// How far the middle of the ball is from the wall. It is half of the width over the floor.
    x: f32,
    /// The number of the face to keep.
    kept: u32,
}

impl Beside {
    /// The three sizes of the review with the floor written in each way, both orders of the two
    /// faces, two balls, and the wall nearer by the least step, as near, and further.
    fn all() -> Vec<Self> {
        let sizes = [[64.0, 0.015_625], [256.0, 0.0625], [1024.0, 0.25_f32]];
        let mut all = Vec::new();
        let ways = sizes.iter().flat_map(|size| WAYS.map(|way| (*size, way)));
        for ((size, way), n) in ways.flat_map(|one| (0..12_u8).map(move |n| (one, n))) {
            let (up, floor_first) = (size[1] / 2.0, n % 2 == 0);
            let (of_floor, of_wall) = (u32::from(!floor_first), u32::from(floor_first));
            let places = [(up.next_down(), of_wall), (up, 0), (up.next_up(), of_floor)];
            let (x, kept) = places[usize::from(n / 4)];
            let radius = if n / 2 % 2 == 0 { 0.3 } else { up * 1.008 };
            all.push(Self {
                size,
                way,
                floor_first,
                radius,
                x,
                kept,
            });
        }
        all
    }

    /// What the cast of the ball down 0.1 m gives.
    fn hit(&self) -> ShapeCastHit {
        let [far, wide] = self.size;
        let [a, b] = [-far, 2.0].map(|z: f32| Vec3::new(0.0, 0.0, z));
        let corners = vec![a, b, Vec3::new(wide, 0.0, 2.0), Vec3::new(0.0, 1.0, 2.0)];
        let (floor, wall) = (self.way.map(|corner| corner as u32), [0, 3, 1]);
        let mut faces = vec![floor, wall];
        if !self.floor_first {
            faces.reverse();
        }
        let mesh = TriMesh::new(corners, faces).expect("a mesh");
        let pose = Pose::from_parts(Vec3::new(self.x, wide / 2.0, 0.0), Quat::IDENTITY);
        let options = ShapeCastOptions::with_max_time_of_impact(0.1);
        let hit = hit(
            (&pose, Vec3::NEG_Y),
            &mesh,
            &Ball::new(self.radius),
            options,
        );
        hit.expect("it begins in both")
    }
}

/// Of a thin floor and a wall beside it the nearer is kept, and the first when both are as near,
/// in whichever way the floor is written. Two long sides of a thin triangle say little about its
/// plane: with the bound from its first corner, 12 of the 108 that keep the winding were wrong
/// (the third reading of pull request 1730).
#[test]
fn req_phys_018_a_thin_triangle_is_told_from_the_one_beside_it_in_all_six_ways() {
    let all = Beside::all();
    assert_eq!(all.len(), 216);
    let wrong: Vec<_> = all
        .iter()
        .map(|case| (case, case.hit()))
        .filter(|(case, hit)| (hit.time_of_impact, hit.subshape1) != (0.0, case.kept))
        .collect();
    assert!(wrong.is_empty(), "{} of 216: {wrong:#?}", wrong.len());
}

/// The hit of a ball of 0.3 m that is cast down 0.1 m from where it lies in a mesh.
fn hit_in(corners: &[[f32; 3]], faces: &[[u32; 3]], middle: Vec3) -> ShapeCastHit {
    let corners = corners.iter().map(|at| Vec3::from(*at)).collect();
    let mesh = TriMesh::new(corners, faces.to_vec()).expect("a mesh");
    let pose = Pose::from_parts(middle, Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(0.1);
    let hit = hit((&pose, Vec3::NEG_Y), &mesh, &Ball::new(0.3), options);
    hit.expect("it begins in the mesh")
}

/// The number of the triangle that the ball lies in most.
fn kept(corners: &[[f32; 3]], faces: &[[u32; 3]], middle: Vec3) -> u32 {
    hit_in(corners, faces, middle).subshape1
}

/// How a level floor is cut into triangles says nothing about the wall beside it: with a needle
/// of 1e-15 m in the floor, and with either diagonal of a long thin floor, the wall is nearer.
/// The two floors are those of the fourth reading of pull request 1730.
#[test]
fn req_phys_018_how_a_floor_is_cut_does_not_hide_a_nearer_wall() {
    let needle = [
        [0.0, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [1e-15, 0.0, 0.5],
        [1.0, 0.0, 0.0],
        [-0.05, -1.0, -1.0],
        [-0.05, 1.0, -1.0],
        [-0.05, 0.0, 1.0],
    ];
    let long = [
        [0.0, 0.0, -128.0],
        [0.0, 0.0, 128.0],
        [0.015_625, 0.0, 64.0],
        [0.015_625, 0.0, -128.0],
        [0.0, 1.0, 0.0],
    ];
    let half = 0.007_812_5_f32;
    for way in WAYS {
        let turned = |face: [u32; 3]| way.map(|corner| face[corner]);
        let faces = [[0, 1, 2], [0, 2, 3], [2, 1, 3], [4, 5, 6]].map(turned);
        let middle = Vec3::new(0.0, 0.125, 0.0);
        assert_eq!(kept(&needle, &faces, middle), 3, "the needle, {way:?}");
        let middle = Vec3::new(half.next_down(), half, 0.0);
        for floor in [[[0, 1, 2], [0, 2, 3]], [[0, 1, 3], [3, 1, 2]]] {
            let faces = [floor[0], floor[1], [0, 4, 1]].map(turned);
            assert_eq!(kept(&long, &faces, middle), 2, "{floor:?}, {way:?}");
        }
    }
}

/// A needle whose nearest place is its first corner or the one beside it, 0.160 m away, and a wall
/// 0.14 m away. Where the two ends of a short side looked as far, the bound was taken to the line
/// beyond the side, 0.125 m, and the wall was passed over, in one winding and not in the other
/// (the fifth reading of pull request 1730).
#[test]
fn req_phys_018_a_side_shorter_than_a_step_does_not_hide_a_nearer_wall() {
    let middle = Vec3::new(0.1, 0.125, 0.0);
    for width in [1e-19, 1e-18, 1e-17, 1e-16] {
        let corners = [
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [-0.04, -1.0, -1.0],
            [-0.04, 1.0, -1.0],
            [-0.04, 0.0, 1.0],
        ];
        for way in WAYS {
            let needle = way.map(|corner| [0, 1, 2][corner]);
            let wall = [3, 4, 5];
            for (faces, number) in [([needle, wall], 1), ([wall, needle], 0)] {
                let hit = hit_in(&corners, &faces, middle);
                let told = (hit.time_of_impact, hit.subshape1, hit.normal1);
                assert_eq!(told, (0.0, number, Vec3::X), "{width:e}, {way:?}");
            }
        }
    }
}

/// Two halves of one floor that are exactly as near, and a wall further away by the last bit of
/// its place: whatever the order in which they are found, the half with the lower number is kept.
#[test]
fn req_phys_018_the_part_to_keep_does_not_depend_on_the_order_in_which_parts_are_found() {
    let far = 0.125_f32.next_up();
    let parts = [
        [[-far, -1.0, -1.0], [-far, 1.0, -1.0], [-far, 0.0, 2.0]],
        [[-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
        [[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
    ];
    let middle = Vec3::new(0.0, 0.125, 0.0);
    let pose = Pose::from_parts(middle, Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(0.1);
    for way in WAYS {
        let met = way.map(|index| {
            let [a, b, c] = parts[index].map(Vec3::from);
            let triangle = Triangle::new(a, b, c);
            let hit = hit((&pose, Vec3::NEG_Y), &triangle, &Ball::new(0.3), options);
            let hit = hit.expect("it begins in all three");
            let number = index as u32;
            let hit = ShapeCastHit {
                subshape1: number,
                ..hit
            };
            let part = Part::new(&triangle, middle).expect("a triangle");
            Met { number, part, hit }
        });
        let kept = to_keep(&met, middle).map(|hit| hit.subshape1);
        assert_eq!(kept, Some(1), "{way:?}");
    }
}
