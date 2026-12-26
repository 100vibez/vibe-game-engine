//! The parts of a mesh that the measure leaves out cannot be the ground (REQ-PHYS-022,
//! criterion 4; issue #1405): what it finds on a mesh is compared with a measure of every
//! triangle of the mesh.

mod count;
mod end;
mod far;
mod kerb;

use glam::{Quat, Vec3};

use super::*;
use crate::rapier::geometry::{Ball, Capsule, ColliderBuilder, Cuboid, Cylinder};
use crate::rapier::parry::query::DefaultQueryDispatcher;

const SKIN: f32 = 0.02;
const REACH: f32 = 3.0;

/// The shapes of a character, each with how far its bottom is under its centre.
fn shapes() -> [(&'static str, Box<dyn Shape>, f32); 4] {
    [
        ("capsule", Box::new(Capsule::new_y(0.6, 0.3)), 0.9),
        ("ball", Box::new(Ball::new(0.4)), 0.4),
        ("box", Box::new(Cuboid::new(Vec3::new(0.3, 0.9, 0.3))), 0.9),
        ("cylinder", Box::new(Cylinder::new(0.9, 0.3)), 0.9),
    ]
}

/// How far two answers of the measure for a shape at `pose` may be apart: twice the
/// rounding of the measure there, which is 2 µm near the origin and six spacings of `f32`
/// at 200 m. A part that could win by less than that rounding is left out, as one of many
/// level triangles under a flat bottom; a bound that is wrong shows as millimetres.
fn few_spacings(pose: &Pose) -> f32 {
    2.0 * rounding(pose.translation.abs())
}

/// Whether two answers are the same ground: both none, or as far down within a few
/// spacings.
fn same(found: Option<f32>, every: Option<f32>, pose: &Pose) -> bool {
    match (found, every) {
        (Some(found), Some(every)) => (found - every).abs() <= few_spacings(pose),
        (None, None) => true,
        _ => false,
    }
}

/// Numbers between 0 and 1 that are the same in every run.
struct Numbers(u32);

impl Numbers {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    /// A number from `low` to `high`.
    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// A mesh of triangles that share no corners.
#[derive(Default)]
struct Triangles {
    vertices: Vec<Vector>,
    indices: Vec<[u32; 3]>,
}

impl Triangles {
    fn collider(self, pose: Pose) -> Collider {
        ColliderBuilder::trimesh(self.vertices, self.indices)
            .expect("the triangles make a mesh")
            .position(pose)
            .build()
    }

    fn add(&mut self, corners: [Vec3; 3]) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(corners);
        self.indices.push([first, first + 1, first + 2]);
    }

    /// Hills of 6 × 6 m in squares of half a metre, up to 1.5 m high: most triangles are
    /// steeper than a character stands on.
    fn hills(&mut self, numbers: &mut Numbers) {
        const SIDE: usize = 12;
        let heights: Vec<f32> = (0..(SIDE + 1) * (SIDE + 1))
            .map(|_| numbers.within(0.0, 1.5))
            .collect();
        let corner = |x: usize, z: usize| {
            let height = heights[z * (SIDE + 1) + x];
            Vec3::new(x as f32 * 0.5 - 3.0, height, z as f32 * 0.5 - 3.0)
        };
        for z in 0..SIDE {
            for x in 0..SIDE {
                self.add([corner(x, z), corner(x, z + 1), corner(x + 1, z)]);
                self.add([corner(x + 1, z), corner(x, z + 1), corner(x + 1, z + 1)]);
            }
        }
    }

    /// Triangles of tens of metres that lean through the hills.
    fn large(&mut self, numbers: &mut Numbers) {
        for _ in 0..4 {
            let mut corner = |x: f32, z: f32| Vec3::new(x, numbers.within(-0.5, 1.5), z);
            self.add([corner(-40.0, -30.0), corner(0.0, 45.0), corner(40.0, -30.0)]);
        }
    }

    /// Triangles of some metres that are a few millimetres wide, lying and leaning.
    fn slivers(&mut self, numbers: &mut Numbers) {
        for _ in 0..24 {
            let from = Vec3::new(numbers.within(-3.0, 3.0), numbers.within(0.5, 1.8), -3.5);
            let to = Vec3::new(numbers.within(-3.0, 3.0), numbers.within(0.5, 1.8), 3.5);
            let wide = Vec3::new(numbers.within(0.001, 0.005), 0.0, 0.0);
            self.add([from, to, from + wide]);
        }
    }

    /// Triangles that stand upright, as walls.
    fn upright(&mut self, numbers: &mut Numbers) {
        for _ in 0..12 {
            let foot = Vec3::new(numbers.within(-3.0, 3.0), 0.0, numbers.within(-3.0, 3.0));
            let along = Vec3::new(numbers.within(-1.0, 1.0), 0.0, numbers.within(-1.0, 1.0));
            self.add([foot, foot + along, foot + Vec3::Y * 2.5]);
        }
    }
}

/// A mesh with steep, large, thin and upright triangles, at a pose.
fn mesh(pose: Pose) -> Collider {
    let mut numbers = Numbers(1405);
    let mut triangles = Triangles::default();
    triangles.hills(&mut numbers);
    triangles.large(&mut numbers);
    triangles.slivers(&mut numbers);
    triangles.upright(&mut numbers);
    triangles.collider(pose)
}

/// The ground that the measure found, if it found one.
fn known(found: Found) -> Option<Ground> {
    match found {
        Found::Ground(ground) => Some(ground),
        Found::Nothing | Found::Unknown => None,
    }
}

/// The ground on a mesh by a measure of every one of its triangles. Where the shape is deep in
/// the mesh, that is the triangle that it is under.
fn by_every_part(probe: &Probe<'_>, collider: &Collider) -> Option<Ground> {
    let mesh = collider.shape().as_trimesh().expect("a mesh");
    let parts = collider.shape().as_composite_shape().expect("a mesh");
    let mut lowest = None;
    let mut sunk = Sunk::new(probe);
    for part in 0..mesh.indices().len() as u32 {
        parts.map_part_at(part, &mut |_, shape, _| {
            let pair = Pair::new(probe, collider.position(), shape);
            let found = pair.ground(&DefaultQueryDispatcher, ColliderHandle::invalid());
            lowest = first_of(lowest.take(), known(found));
            sunk.add(shape, collider.position());
        });
    }
    sunk.ground(ColliderHandle::invalid(), probe.skin)
        .or(lowest)
}

/// How many of the places over a mesh have a ground, after the comparison of each.
fn compare(shape: &dyn Shape, collider: &Collider, name: &str) -> usize {
    let mut grounds = 0;
    for index in 0..13 * 13 * 2 {
        let (x, z, high) = (index % 13, index / 13 % 13, index / 169);
        let at = Vec3::new(x as f32 * 0.55 - 3.3, 0.0, z as f32 * 0.55 - 3.3);
        let over = Vec3::Y * [1.9, 2.8][high];
        let pose = Pose::from_translation(collider.position().transform_point(at) + over);
        let probe = Probe {
            shape,
            pose: &pose,
            skin: SKIN,
            reach: REACH,
        };
        let found = probe.onto(&DefaultQueryDispatcher, ColliderHandle::invalid(), collider);
        let every = by_every_part(&probe, collider);
        let found = known(found);
        let (found, every) = (found.map(|g| g.distance), every.map(|g| g.distance));
        assert!(
            same(found, every, &pose),
            "a {name} at {:?}: {found:?}, and by every part {every:?}",
            pose.translation
        );
        grounds += usize::from(every.is_some());
    }
    grounds
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_the_parts_of_a_mesh_that_are_left_out_cannot_be_the_ground() {
    let turned = Pose::from_parts(
        Vec3::new(40.0, 7.0, -25.0),
        Quat::from_euler(glam::EulerRot::YXZ, 0.7, 0.2, -0.15),
    );
    let high = Pose::from_translation(Vec3::new(0.0, 200.0, 0.0));
    for pose in [Pose::IDENTITY, turned, high] {
        let collider = mesh(pose);
        for (name, shape, _) in &shapes() {
            let grounds = compare(shape.as_ref(), &collider, name);
            // The comparison says something only where there is a ground.
            assert!(grounds >= 100, "a {name} has a ground at {grounds} places");
        }
    }
}
