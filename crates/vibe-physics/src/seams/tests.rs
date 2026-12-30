//! What is not a triangle of a cooked mesh goes to the library unchanged (REQ-PHYS-047).

use crate::prelude::*;
use crate::rapier::parry::shape::TriMeshFlags;
use crate::rapier::prelude::NarrowPhase;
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
    app.world_mut().spawn((Transform::IDENTITY, ground()));
    let bodies = (0..64).map(|number| app.world_mut().spawn(body(number)));
    bodies.collect()
}

/// Whether the ground of the heap is cooked, as the library has it.
fn the_ground_is_cooked() -> bool {
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    let ground = app.world_mut().spawn((Transform::IDENTITY, ground()));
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
    // The scene has no cooked mesh: when the triangles that a game makes in code are
    // cooked, this ground has to be the kind that is left as given.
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

/// A step of `height` m as 12 cooked triangles on a floor, and a ball of the size of a
/// wheel, 0.3 m, that goes onto its edge at 3 m/s.
fn onto_a_step(app: &mut App, height: f32) -> Vec<Entity> {
    let floor = (
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(20.0, 0.5, 20.0),
    );
    app.world_mut().spawn(floor);
    let corner = |number: u32| {
        let pick = |bit: u32, low: f32, high: f32| if number & bit == 0 { low } else { high };
        Vec3::new(pick(1, 0.0, 2.0), pick(2, 0.0, height), pick(4, -2.0, 2.0))
    };
    let faces: [[u32; 4]; 6] = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let cut = |[a, b, c, d]: [u32; 4]| [[a, b, c], [a, c, d]];
    let indices = faces.into_iter().flat_map(cut).collect();
    let cooked = crate::CookedShape::triangles((0..8).map(corner).collect(), indices);
    let mut step = Collider::model_trimesh();
    let (model, _) = step.shape.model_shape_mut().expect("a shape of a model");
    model.set_cooked(cooked.expect("the step has triangles"));
    app.world_mut().spawn((Transform::IDENTITY, step));
    let wheel = (
        Transform::from_xyz(-1.0, 0.3, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.3),
        Velocity::linear(Vec3::X * 3.0),
    );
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
