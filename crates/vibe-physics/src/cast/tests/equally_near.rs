//! Casts that begin equally near two triangles (REQ-PHYS-018, Notes).
//!
//! The lengths to two triangles are made from their corners, each with its own rounding, so that
//! equal ones differ in their last bits. The triangle with the lowest number is the one to keep,
//! and not the one that is rounded down (the third review of pull request 1730).

use super::super::nearest::{to_corners, to_keep, to_triangle, Apart, Met};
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

/// 20,000 triangles of every size and thinness, each with a place near it.
fn triangles() -> Vec<([DVec3; 3], DVec3, f64)> {
    let mut numbers = Numbers(37);
    let mut one = |_| {
        let size = 2.0_f32.powf(numbers.next(-6.0, 10.0));
        let thin = 2.0_f32.powf(numbers.next(-16.0, 0.0));
        let mut place = |by: f32| Vec3::from([0; 3].map(|_| numbers.next(-by, by)));
        let (a, middle) = (place(size), place(size * 0.5));
        let b = a + place(size);
        let c = a + (b - a) * 0.6 + place(size * thin);
        let corners = [a, b, c].map(|at| at.as_dvec3());
        (corners, middle.as_dvec3(), f64::from(size))
    };
    (0..20_000).map(&mut one).collect()
}

/// One triangle has one distance: to the last bit the same in all six ways to write it.
#[test]
fn req_phys_018_the_distance_of_a_triangle_is_the_same_in_all_six_ways_to_write_it() {
    let mut differ = 0;
    for (corners, middle, _) in triangles() {
        let found = WAYS.map(|way| {
            let apart = to_triangle(way.map(|corner| corners[corner]), middle);
            [apart.least, apart.most].map(f64::to_bits)
        });
        differ += u32::from(found.iter().any(|apart| *apart != found[0]));
    }
    assert_eq!(differ, 0, "of 20,000 triangles");
}

/// The true distance lies between the two numbers: made from the corners in each of the six
/// orders, and so with other roundings, they always have a length in common. And they are close:
/// within a millionth of a millionth of the size, if the triangle is not almost a line.
#[test]
fn req_phys_018_the_distance_of_a_triangle_lies_within_its_bounds() {
    let mut close = 0;
    for (corners, middle, size) in triangles() {
        let found = WAYS.map(|way| to_corners(way.map(|corner| corners[corner]), middle));
        let least = found.iter().map(|apart| apart.least).fold(0.0, f64::max);
        let most = found.iter().map(|apart| apart.most);
        let most = most.fold(f64::INFINITY, f64::min);
        assert!(least <= most, "{found:?} for {corners:?} from {middle}");
        close += u32::from(found[0].most - found[0].least < 1e-12 * size);
    }
    assert!(close > 19_000, "{close} of 20,000");
}

/// Three parts of which each can be as near as the next, but the first not as near as the last:
/// whatever the order in which they are found, the second is kept, the lowest number of those
/// that can be as near as the nearest one.
#[test]
fn req_phys_018_the_part_to_keep_does_not_depend_on_the_order_in_which_parts_are_found() {
    let ball = Ball::new(0.3);
    let pose = Pose::from_parts(Vec3::new(0.0, 0.1, 0.0), Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(0.1);
    let corners = [[-1.0, -1.0], [0.0, 2.0], [2.0, -1.0]].map(|[x, z]| Vec3::new(x, 0.0, z));
    let floor = TriMesh::new(corners.to_vec(), vec![[0, 1, 2]]).expect("a mesh");
    let hit = hit((&pose, Vec3::NEG_Y), &floor, &ball, options).expect("it begins in the floor");
    let parts = [[5.0, 6.0], [4.0, 5.5], [3.0, 4.5]];
    for way in WAYS {
        let met = way.map(|number| Met {
            apart: Apart {
                least: parts[number][0],
                most: parts[number][1],
            },
            number: number as u32,
            hit,
        });
        assert_eq!(to_keep(&met).map(|met| met.number), Some(1), "{way:?}");
    }
}
