//! A character that starts in the ground beside something higher, and coplanar triangles
//! under a flat bottom (REQ-PHYS-022, criterion 4; issue #1405).
//!
//! The box around a part says how far a shape has to go down to it only while the shape is
//! not in the skin of the part already. A capsule that is 7 cm in level ground, with the
//! rim of a kerb 0.21 m beside its axis and 0.10 m over the ground, has to go up by 0.09 m
//! for the ground and by 0.1115 m for the rim, though the box of the kerb is further from
//! it than the box of the ground.

use super::*;

/// Level ground of two triangles, and a kerb beside it: a triangle with its top edge along
/// Z at x = -0.21 m, 0.10 m over the ground, that goes down and away from there.
fn ground_with_a_kerb() -> Collider {
    let mut triangles = Triangles::default();
    let corner = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    triangles.add([corner(-4.0, -4.0), corner(-4.0, 4.0), corner(4.0, -4.0)]);
    triangles.add([corner(4.0, -4.0), corner(-4.0, 4.0), corner(4.0, 4.0)]);
    let (near, far) = (Vec3::new(-0.21, 0.10, -1.0), Vec3::new(-0.21, 0.10, 1.0));
    triangles.add([near, far, Vec3::new(-0.5, -0.9, 0.0)]);
    triangles.collider(Pose::IDENTITY)
}

/// The two answers for a shape whose centre is at `centre`: of the measure, and of a
/// measure of every part.
fn answers(shape: &dyn Shape, collider: &Collider, centre: Vec3) -> (Option<f32>, Option<f32>) {
    let pose = Pose::from_translation(centre);
    let probe = Probe {
        shape,
        pose: &pose,
        skin: SKIN,
        reach: REACH,
    };
    let found = probe.onto(&DefaultQueryDispatcher, ColliderHandle::invalid(), collider);
    let every = by_every_part(&probe, collider);
    (known(found).map(|g| g.distance), every.map(|g| g.distance))
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_a_capsule_in_the_ground_beside_a_kerb_comes_out_by_the_kerb() {
    let collider = ground_with_a_kerb();
    let capsule = Capsule::new_y(0.6, 0.3);
    // The capsule rests on the level ground with its centre at 0.92 m.
    for deep in [0.03_f32, 0.05, 0.07, 0.10] {
        let centre = Vec3::Y * (0.92 - 0.02 - deep);
        let (found, every) = answers(&capsule, &collider, centre);
        let pose = Pose::from_translation(centre);
        assert!(
            same(found, every, &pose),
            "{deep} m deep: {found:?}, and by every part {every:?}"
        );
        // Up by more than the level ground asks: the kerb decides.
        let up = -every.expect("a ground");
        assert!(up > deep + SKIN + 0.01, "{deep} m deep: up by {up}");
    }
    // The numbers of the case that the review of the pruning gave.
    let (found, _) = answers(&capsule, &collider, Vec3::Y * 0.83);
    let found = found.expect("a ground");
    assert!((found + 0.1115).abs() < 1.0e-4, "{found}");
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_coplanar_triangles_under_a_flat_bottom_give_the_answer_of_every_part() {
    for height in [0.0_f32, 200.0] {
        let mut triangles = Triangles::default();
        for index in 0..64 {
            let (x, z) = (
                (index % 8) as f32 * 0.25 - 1.0,
                (index / 8) as f32 * 0.25 - 1.0,
            );
            let corner = |right: f32, back: f32| Vec3::new(x + right, height, z + back);
            triangles.add([corner(0.0, 0.0), corner(0.0, 0.25), corner(0.25, 0.0)]);
            triangles.add([corner(0.25, 0.0), corner(0.0, 0.25), corner(0.25, 0.25)]);
        }
        let collider = triangles.collider(Pose::IDENTITY);
        for (name, shape, bottom) in &shapes() {
            for over in [-0.05_f32, 0.0, 0.02, 0.021, 0.3] {
                let centre = Vec3::new(0.07, height + bottom + over, -0.11);
                let (found, every) = answers(shape.as_ref(), &collider, centre);
                let pose = Pose::from_translation(centre);
                assert!(
                    same(found, every, &pose),
                    "a {name} {over} m over ground at {height} m: {found:?}, every part {every:?}"
                );
            }
        }
    }
}
