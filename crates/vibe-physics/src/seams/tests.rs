//! What is not a triangle of a cooked mesh goes to the library unchanged (REQ-PHYS-047).

use super::admitted::Folds;
use super::Contacts;
use crate::prelude::*;
use crate::rapier::math::{Pose, Vector};
use crate::rapier::parry::query::details::NormalConstraints;
use crate::rapier::parry::query::{ContactManifold, PersistentQueryDispatcher};
use crate::rapier::parry::shape::{Cylinder, TriMesh, TriMeshFlags};
use crate::rapier::prelude::{NarrowPhase, SharedShape};
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, FixedTime, Transform};

/// A ground of 10 by 10 squares of 2 m whose corners lie up to 0.3 m high, as triangles
/// that are not cooked.
fn ground() -> Collider {
    let mut vertices = Vec::new();
    for z in 0..11_u32 {
        for x in 0..11_u32 {
            let height = ((x * 7 + z * 13) % 4) as f32 * 0.1;
            let (x, z) = (x as f32 * 2.0 - 10.0, z as f32 * 2.0 - 10.0);
            vertices.push(Vec3::new(x, height, z));
        }
    }
    let mut indices = Vec::new();
    for z in 0..10_u32 {
        for x in 0..10_u32 {
            let corner = z * 11 + x;
            indices.push([corner, corner + 11, corner + 1]);
            indices.push([corner + 1, corner + 11, corner + 12]);
        }
    }
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// Puts the ground into the world with its triangles as they are given. The triangles that a
/// game makes in code are cooked too (issue #1709), so once the ground has its collider, the
/// collider gets the same triangles without the cooking.
fn spawn_the_ground_as_given(app: &mut App) -> Entity {
    let collider = ground();
    let ColliderShape::TriMesh { vertices, indices } = collider.shape.clone() else {
        panic!("the ground is made of triangles");
    };
    let entity = app.world_mut().spawn((Transform::IDENTITY, collider));
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
    let mut physics = app.world_mut().resource_mut::<PhysicsWorld>();
    let handle = physics.collider_handle(entity);
    let handle = handle.expect("the ground has a collider");
    let given = SharedShape::trimesh(vertices, indices).expect("triangles");
    physics.colliders[handle].set_shape(given);
    entity
}

/// One of 64 bodies of four shapes, each turned, moving and spinning.
fn body(number: u32) -> (Transform, RigidBodyType, Collider, Velocity) {
    let part = |by: u32| ((number * by) % 17) as f32 / 17.0;
    let place = Vec3::new(
        part(5) * 12.0 - 6.0,
        1.5 + number as f32 * 0.4,
        part(11) * 12.0 - 6.0,
    );
    let turn = Quat::from_euler(glam::EulerRot::XYZ, part(3) * 3.0, part(7) * 3.0, part(13));
    let collider = match number % 4 {
        0 => Collider::cuboid(0.3 + part(2) * 0.3, 0.2, 0.4),
        1 => Collider::sphere(0.2 + part(2) * 0.3),
        2 => Collider::capsule(0.3, 0.2 + part(2) * 0.1),
        _ => Collider::cylinder(0.25, 0.3 + part(2) * 0.2),
    };
    let velocity = Velocity {
        linear: Vec3::new(part(4) * 4.0 - 2.0, -part(6) * 5.0, part(8) * 4.0 - 2.0),
        angular: Vec3::new(
            part(9) * 6.0 - 3.0,
            part(10) * 6.0 - 3.0,
            part(12) * 6.0 - 3.0,
        ),
    };
    let pose = Transform::from_position(place).with_rotation(turn);
    (pose, RigidBodyType::Dynamic, collider, velocity)
}

/// The bits of the place and the turn of every body that `scene` makes, after each of
/// `count` steps, with the dispatcher of this module or with the library alone.
fn poses(alone: bool, count: usize, scene: impl FnOnce(&mut App) -> Vec<Entity>) -> Vec<[u32; 7]> {
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    if alone {
        let mut physics = app.world_mut().resource_mut::<PhysicsWorld>();
        physics.narrow_phase = NarrowPhase::new();
    }
    let bodies = scene(&mut app);
    let step = app.world().resource::<FixedTime>().step();
    let mut seen = Vec::new();
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
        let physics = app.world().resource::<PhysicsWorld>();
        for &entity in &bodies {
            let handle = physics.body_handle(entity).expect("the entity has a body");
            let pose = physics.bodies()[handle].position();
            let (at, turn) = (pose.translation, pose.rotation);
            let bits = [at.x, at.y, at.z, turn.x, turn.y, turn.z, turn.w].map(f32::to_bits);
            seen.push(bits);
        }
    }
    seen
}

/// A heap of 64 bodies over a floor and a ground of triangles that are not cooked.
fn heap(app: &mut App) -> Vec<Entity> {
    let floor = (
        Transform::from_xyz(0.0, -1.0, 0.0),
        Collider::cuboid(30.0, 0.5, 30.0),
    );
    app.world_mut().spawn(floor);
    spawn_the_ground_as_given(app);
    let bodies = (0..64).map(|number| app.world_mut().spawn(body(number)));
    bodies.collect()
}

/// Whether the ground of the heap is cooked, as the library has it.
fn the_ground_is_cooked() -> bool {
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    let ground = spawn_the_ground_as_given(&mut app);
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
    let physics = app.world().resource::<PhysicsWorld>();
    let handle = physics.collider_handle(ground);
    let handle = handle.expect("the ground has a collider");
    let shape = physics.colliders()[handle].shape();
    let mesh = shape.as_trimesh().expect("a mesh");
    mesh.flags().contains(TriMeshFlags::FIX_INTERNAL_EDGES)
}

#[test]
fn req_phys_047_without_a_cooked_mesh_every_pose_is_that_of_the_library_bit_for_bit() {
    // The scene has no cooked mesh, also after a step.
    assert!(!the_ground_is_cooked());
    let (ours, library) = (poses(false, 300, heap), poses(true, 300, heap));
    assert_eq!(ours.len(), 300 * 64);
    let first = ours
        .iter()
        .zip(&library)
        .position(|(one, other)| one != other);
    assert_eq!(
        first, None,
        "the first pose that differs, counted over steps of 64 bodies"
    );
    // The heap came to lie on the ground of triangles and on the floor under it.
    let height = |bits: &[u32; 7]| f32::from_bits(bits[1]);
    let last = &ours[ours.len() - 64..];
    let lowest = last.iter().map(height).fold(f32::MAX, f32::min);
    let highest = last.iter().map(height).fold(f32::MIN, f32::max);
    assert!(
        lowest > -0.6 && highest < 4.0,
        "the heap lies from {lowest} to {highest} m"
    );
}

/// A block between two corners as 12 cooked triangles, on a floor. Its corners are numbered by
/// one for x, two for y and four for z. Each face is cut from its first corner, and the faces
/// at corner 6 from that corner, or when they are cut `past` it from the next one.
fn block_on_a_floor(app: &mut App, low: Vec3, high: Vec3, past: Option<bool>) {
    let floor = (
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(20.0, 0.5, 20.0),
    );
    app.world_mut().spawn(floor);
    let corner = |number: u32| {
        let pick = |bit: u32, low: f32, high: f32| if number & bit == 0 { low } else { high };
        Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    };
    let faces: [[u32; 4]; 6] = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let cut = |mut face: [u32; 4]| {
        let at = face.iter().position(|&corner| corner == 6);
        if let (Some(at), Some(past)) = (at, past) {
            face.rotate_left((at + usize::from(past)) % 4);
        }
        let [a, b, c, d] = face;
        [[a, b, c], [a, c, d]]
    };
    let indices = faces.into_iter().flat_map(cut).collect();
    let cooked = crate::CookedShape::triangles((0..8).map(corner).collect(), indices);
    let mut block = Collider::model_trimesh();
    let (model, _) = block.shape.model_shape_mut().expect("a shape of a model");
    model.set_cooked(cooked.expect("the block has triangles"));
    app.world_mut().spawn((Transform::IDENTITY, block));
}

/// A ball of the size of a wheel, 0.3 m.
fn wheel(at: Vec3, velocity: Vec3) -> (Transform, RigidBodyType, Collider, Velocity) {
    (
        Transform::from_position(at),
        RigidBodyType::Dynamic,
        Collider::sphere(0.3),
        Velocity::linear(velocity),
    )
}

/// A step of `height` m, and a wheel that goes onto its edge at 3 m/s.
fn onto_a_step(app: &mut App, height: f32) -> Vec<Entity> {
    let (low, high) = (Vec3::new(0.0, 0.0, -2.0), Vec3::new(2.0, height, 2.0));
    block_on_a_floor(app, low, high, None);
    let wheel = wheel(Vec3::new(-1.0, 0.3, 0.0), Vec3::X * 3.0);
    vec![app.world_mut().spawn(wheel)]
}

/// A kerb of 105 mm, and a wheel that goes past its end at 10 m/s, its middle `beside` it.
fn past_a_kerb(app: &mut App, beside: f32, past: bool) -> Vec<Entity> {
    let (low, high) = (Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.3, 0.105, 0.0));
    block_on_a_floor(app, low, high, Some(past));
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
    let wheel = wheel(Vec3::new(-beside, 0.3, 1.5), Vec3::NEG_Z * 10.0);
    vec![app.world_mut().spawn(wheel)]
}

#[test]
fn req_phys_047_a_wheel_is_pushed_across_the_edge_of_a_kerb_as_before() {
    // The edge of the step takes the ball in a direction that is 45, 49.5 and 57 degrees
    // from upright: a real fold, which pushes it as the library alone does, bit for bit.
    for height in [0.087_87_f32, 0.105, 0.136_6] {
        let ours = poses(false, 90, |app| onto_a_step(app, height));
        let library = poses(true, 90, |app| onto_a_step(app, height));
        assert_eq!(ours, library, "a step of {height} m");
        // The edge moved the ball: it is higher than it rolled, or on its way back.
        let highest = ours.iter().map(|bits| f32::from_bits(bits[1]));
        let highest = highest.fold(f32::MIN, f32::max);
        assert!(
            highest > 0.3 + 0.5 * height,
            "a step of {height} m: up to {highest} m"
        );
    }
}

#[test]
fn req_phys_047_a_wheel_leaves_the_end_of_a_kerb_as_with_the_library_alone() {
    // At 208 mm the triangles, with either dispatcher, turn the ball by 96 mm/s otherwise than
    // a box does: the library stops the swept ball 4 mm earlier before the triangles. That is
    // older than this rule, which must not add to it.
    for millimetres in 195..=226_u16 {
        let beside = f32::from(millimetres) / 1000.0;
        for past in [false, true] {
            let ours = poses(false, 30, |app| past_a_kerb(app, beside, past));
            let library = poses(true, 30, |app| past_a_kerb(app, beside, past));
            assert_eq!(ours, library, "{millimetres} mm beside, cut past: {past}");
        }
    }
}

/// The top of a wall: a face that looks along -x and a top, cut at every metre.
fn top_of_a_wall() -> TriMesh {
    let mut vertices = Vec::new();
    for ring in -2..3_i8 {
        let z = f32::from(ring);
        vertices.push(Vec3::new(0.0, -1.0, z));
        vertices.push(Vec3::new(0.0, 0.0, z));
        vertices.push(Vec3::new(1.0, 0.0, z));
    }
    let cells = [0, 3, 6, 9].into_iter();
    let indices = cells.flat_map(|b: u32| {
        [[4, 1, 3], [1, 0, 3], [4, 5, 1], [5, 2, 1]].map(|of| of.map(|corner| b + corner))
    });
    let flags = TriMeshFlags::MERGE_DUPLICATE_VERTICES
        | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES
        | TriMeshFlags::DELETE_DUPLICATE_TRIANGLES
        | TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
    TriMesh::with_flags(vertices, indices.collect(), flags).expect("a mesh")
}

#[test]
fn req_phys_047_a_contact_that_is_made_again_is_admitted_where_it_then_touches() {
    // An upright cylinder of 0.24 m leans over the edge at a corner of the mesh. The contact of
    // triangle 4 is refused there. Made again with the rule of the corner, its deepest point lies
    // 39 mm down a flat seam of the face, where only the normal of the face is right: with that
    // it is made once more.
    let mesh = top_of_a_wall();
    let cylinder = Cylinder::new(0.12, 0.25);
    let turn = Quat::from_euler(glam::EulerRot::XYZ, -0.6, 0.1, -0.13);
    let place = Pose::from_parts(Vec3::new(-0.053_499_777, 0.192_711_64, 0.12), turn);
    let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();
    let mut workspace = None;
    let contacts = Contacts::default();
    let made = contacts.contact_manifolds(
        &place,
        &mesh,
        &cylinder,
        0.002,
        &mut manifolds,
        &mut workspace,
    );
    made.expect("a mesh and a cylinder have contacts");
    let on_the_mesh = Contacts { mesh: Some(&mesh) };
    for manifold in &manifolds {
        let Some(deepest) = manifold.find_deepest_contact() else {
            continue;
        };
        let (at, direction) = (deepest.local_p1, manifold.local_n1);
        let told = format!("triangle {} at {at}: {direction}", manifold.subshape1);
        println!("{told}");
        assert!(on_the_mesh.refused(manifold, true).is_none(), "{told}");
    }
    // Both triangles of the face that are near still hold the cylinder, straight out of it: 4,
    // whose contact was made again, and 9, which touches the same seam. None is lost.
    for triangle in [4, 9] {
        let of = manifolds
            .iter()
            .find(|manifold| manifold.subshape1 == triangle);
        let of = of.unwrap_or_else(|| panic!("triangle {triangle} is near"));
        assert!(
            of.find_deepest_contact().is_some(),
            "triangle {triangle} has lost its contact"
        );
        let direction = of.local_n1;
        assert!(
            direction.distance(Vec3::NEG_X) < 1.0e-3,
            "triangle {triangle}: {direction}"
        );
    }
}

/// REQ-PHYS-049: the library drops a contact when the rule says no, and one from the back of
/// a triangle of a closed mesh is dropped.
#[test]
fn req_phys_049_a_contact_from_the_back_is_kept_on_two_sides_alone() {
    let corners = [Vector::ZERO, Vector::X, Vector::Y];
    let inside = Vector::new(0.25, 0.25, 0.0);
    for is_two_sided in [false, true] {
        let folds = Folds::of(corners, Vector::Z, [Vector::Z * 2.0; 3], is_two_sided);
        let rule = folds.at(inside);
        let mut front = (Vector::X + Vector::Z).normalize();
        assert!(rule.project_local_normal_mut(&mut front));
        assert!(front.distance(Vector::Z) < 1.0e-5, "{front}");
        let mut back = (Vector::X - Vector::Z).normalize();
        assert_eq!(rule.project_local_normal_mut(&mut back), is_two_sided);
    }
}
