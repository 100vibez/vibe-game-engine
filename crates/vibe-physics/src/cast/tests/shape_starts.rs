//! Casts of every shape that begin in several triangles (REQ-PHYS-018, Notes; REQ-PHYS-046,
//! criterion 8).
//!
//! The place where a long shape touches a triangle can be far from its middle: a capsule
//! that stands against a wall touches it at its upper end, and the floor right under it. So
//! the place of the hit does not say which triangle the shape lies in; the distance from its
//! middle to the triangle does (the second review of pull request 1730).

use super::super::exact;
use super::heights_faces::nearest_on;
use super::heights_starts::{bits, step};
use super::*;
use crate::rapier::parry::shape::{HeightField, Triangle};

/// A wall at x = 0 and a floor at y = 0, each one triangle that faces the open.
fn corner() -> Vec<Triangle> {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    vec![
        Triangle::new(at(0.0, -4.0, -4.0), at(0.0, 4.0, -4.0), at(0.0, 0.0, 4.0)),
        Triangle::new(at(-4.0, 0.0, -4.0), at(0.0, 0.0, 4.0), at(4.0, 0.0, -4.0)),
    ]
}

fn mesh_of(triangles: &[Triangle]) -> TriMesh {
    let corners = triangles.iter().flat_map(|all| [all.a, all.b, all.c]);
    let numbers = (0..triangles.len() as u32).map(|number| [0, 1, 2].map(|at| 3 * number + at));
    TriMesh::new(corners.collect(), numbers.collect()).expect("a mesh")
}

/// The triangles of a grid, in the order in which a cast searches them.
pub(super) fn triangles_of(field: &HeightField) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    field.map_elements_in_local_aabb(field.root_aabb(), &mut |_, triangle| {
        triangles.push(*triangle);
    });
    triangles
}

/// The number of the triangle that is nearest to the middle of a shape, of those that the
/// shape begins in, and the hit of the cast against it alone; and how many it begins in. Of
/// several that are exactly as near it is the first.
pub(super) fn nearest(
    triangles: &[Triangle],
    pose: &Pose,
    shape: &dyn Shape,
) -> (Option<(u32, ShapeCastHit)>, u32) {
    let middle = pose.translation.as_dvec3();
    let mut met = Vec::new();
    for (number, triangle) in (0..).zip(triangles) {
        let options = ShapeCastOptions::with_max_time_of_impact(0.1);
        let alone = hit((pose, Vec3::NEG_Y), triangle, shape, options);
        if let Some(alone) = alone.filter(|hit| hit.time_of_impact == 0.0) {
            let corners = [triangle.a, triangle.b, triangle.c];
            let place = nearest_on(corners.map(|corner| corner.as_dvec3()), middle);
            let apart = (place - middle).length();
            met.push((corners.map(|at| at.to_array()), apart, (number, alone)));
        }
    }
    let corners: Vec<_> = met.iter().map(|(corners, ..)| *corners).collect();
    let nearest = exact::nearest(&corners, pose.translation.to_array()).map(|index| {
        let (_, apart, nearest) = met[index];
        // The distance in 64 bits, made in another way, says the same to a picometre.
        let least = met.iter().map(|(_, apart, _)| *apart);
        let least = least.fold(f64::INFINITY, f64::min);
        assert!(apart < least + 1e-12, "{apart} and {least}");
        nearest
    });
    (nearest, met.len() as u32)
}

/// The case of the review: a capsule 0.10 m from the wall and 0.20 m over the floor is in
/// both. It touches the wall 0.6 m over its middle, and lies in the wall more.
#[test]
fn req_phys_018_a_capsule_that_begins_in_a_wall_and_a_floor_gets_the_nearer_one() {
    let pose = Pose::from_parts(Vec3::new(0.10, 0.20, 0.0), Quat::IDENTITY);
    let options = ShapeCastOptions::with_max_time_of_impact(0.1);
    let capsule = Capsule::new_y(0.6, 0.3);
    let hit = hit((&pose, Vec3::NEG_Y), &mesh_of(&corner()), &capsule, options).expect("a hit");
    assert_eq!((hit.time_of_impact, hit.subshape1), (0.0, 0), "{hit:?}");
    assert!(hit.normal1.x > 0.9999, "the wall: {hit:?}");
}

/// Places in the corner, nearer to the wall, nearer to the floor and as near to both, each at
/// three turns.
fn places() -> Vec<Pose> {
    let near = [0.10_f32, 0.20, 0.25, 0.27];
    let across = near.iter().flat_map(|x| near.map(|y| (*x, y)));
    let along = across.flat_map(|(x, y)| [0.0_f32, 0.4, -0.5].map(|z| Vec3::new(x, y, z)));
    let turned = along.flat_map(|at| {
        [0.0_f32, 0.3, 1.2].map(|turn| Pose::from_parts(at, Quat::from_rotation_z(turn)))
    });
    turned.collect()
}

/// Every shape at every place in the corner.
#[test]
fn req_phys_018_every_shape_that_begins_in_several_triangles_gets_the_nearest_to_its_middle() {
    let triangles = corner();
    let mesh = mesh_of(&triangles);
    for (name, shape, _) in shapes() {
        let (mut wrong, mut both) = (Vec::new(), 0);
        for pose in places() {
            let options = ShapeCastOptions::with_max_time_of_impact(0.1);
            let hit = hit((&pose, Vec3::NEG_Y), &mesh, &*shape, options).expect("a hit");
            let (nearest, count) = nearest(&triangles, &pose, &*shape);
            let (number, alone) = nearest.expect("it begins in a triangle");
            both += u32::from(count == 2);
            if (hit.subshape1, bits(&hit)) != (number, bits(&alone)) {
                wrong.push(pose);
            }
        }
        assert!(both > 100, "{name}: only {both} casts begin in both");
        assert!(wrong.is_empty(), "{name}: {} wrong: {wrong:?}", wrong.len());
    }
}

/// The same on a grid of heights, where the shapes begin in the face of a step and in the
/// level ground at its foot.
#[test]
fn req_phys_046_every_shape_that_begins_in_a_step_gets_the_nearest_triangle_to_its_middle() {
    let field = step();
    let triangles = triangles_of(&field);
    for (name, shape, _) in shapes() {
        let (mut wrong, mut several) = (0, 0);
        for at in 0..60_u8 {
            let along = f32::from(at);
            let start = Vec3::new(-0.15 + along * 0.005, 0.2 + along * 0.004, along * 0.013);
            let pose = Pose::from_parts(start, Quat::from_rotation_z(along * 0.05));
            let (nearest, count) = nearest(&triangles, &pose, &*shape);
            let Some((_, alone)) = nearest else { continue };
            several += u32::from(count > 1);
            let options = ShapeCastOptions::with_max_time_of_impact(0.1);
            let hit = hit((&pose, Vec3::NEG_Y), &field, &*shape, options).expect("a hit");
            wrong += u32::from(bits(&hit) != bits(&alone));
        }
        assert!(several > 40, "{name}: {several} casts begin in several");
        assert_eq!(wrong, 0, "{name}: of {several} casts");
    }
}
