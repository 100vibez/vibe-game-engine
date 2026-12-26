//! REQ-PHYS-034. A collider's local pose is independent of its body pivot.
mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::{components::Parent, Transform};
use vibe_physics::prelude::*;

fn shape() -> Collider {
    Collider::cuboid(0.5, 0.25, 0.125).with_local_pose(Vec3::X, Vec3::Z * 90.)
}

fn placement() -> Transform {
    let mut at = Transform::from_xyz(5., 0., 0.);
    at.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    at.scale = Vec3::new(2., 1., 1.);
    at
}

#[test]
fn req_phys_034_the_shape_turns_after_scaling_and_its_offset_uses_signed_scale() {
    for attached in [false, true] {
        let mut app = app_without_gravity();
        let entity = app.world_mut().spawn((placement(), shape()));
        if attached {
            app.world_mut().insert(entity, RigidBodyType::Static);
        }
        steps(&mut app, 1);
        let centre = Vec3::new(5., 0., -2.);
        assert!(collider_position(&app, entity).abs_diff_eq(centre, 0.0001));
        let ray = physics(&app)
            .ray_cast(centre + Vec3::Y * 10., Vec3::NEG_Y, 20., true)
            .expect("top");
        assert_eq!(ray.entity, entity);
        assert!((ray.point.y - 1.).abs() < 0.0001);
        assert_eq!(hit_from_above(&app, centre + Vec3::X * 0.13), None);
        assert_eq!(hit_from_above(&app, centre + Vec3::Z * 0.24), Some(entity));
        assert_eq!(hit_from_above(&app, Vec3::X * 5.), None);
    }
}

#[test]
fn req_phys_034_a_mirrored_displacement_matches_the_child() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default().with_scale(Vec3::new(1., -1., 1.)),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.2, 0.2, 0.2).with_local_pose(Vec3::new(1., 2., 0.), Vec3::ZERO),
    ));
    let child = app
        .world_mut()
        .spawn((Transform::from_xyz(1., 2., 0.), Parent(entity)));
    steps(&mut app, 120);
    let at = Vec3::new(1., -2., 0.);
    assert!(collider_position(&app, entity).abs_diff_eq(at, 0.0001));
    let local = app.world().get::<Transform>(child).expect("child").position;
    let world = app
        .world()
        .get::<Transform>(entity)
        .expect("entity")
        .to_matrix();
    assert!(world.transform_point3(local).abs_diff_eq(at, 0.0001));
    assert_eq!(hit_from_above(&app, at), Some(entity));
    assert_eq!(hit_from_above(&app, Vec3::new(-1., -2., 0.)), None);
}

#[test]
fn req_phys_034_attaching_editing_and_detaching_a_collider_preserves_its_pivot() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((placement(), shape()));
    steps(&mut app, 1);
    let centre = collider_position(&app, entity);
    app.world_mut().insert(entity, RigidBodyType::Static);
    steps(&mut app, 1);
    assert!(collider_position(&app, entity).abs_diff_eq(centre, 0.0001));
    assert!(body_position(&app, entity).abs_diff_eq(placement().position, 0.0001));

    app.world_mut()
        .get_mut::<Collider>(entity)
        .expect("shape")
        .local_position = Vec3::Y * 3.;
    steps(&mut app, 1);
    let edited = placement().position + Vec3::Y * 3.;
    assert!(collider_position(&app, entity).abs_diff_eq(edited, 0.0001));
    assert!(body_position(&app, entity).abs_diff_eq(placement().position, 0.0001));
    assert_eq!(hit_from_above(&app, centre), None);
    app.world_mut().remove::<RigidBodyType>(entity);
    steps(&mut app, 120);
    assert_eq!(counts(&app), (0, 1));
    assert!(collider_position(&app, entity).abs_diff_eq(edited, 0.0001));
    assert_eq!(hit_from_above(&app, edited), Some(entity));
    assert_eq!(hit_from_above(&app, centre), None);
}

#[test]
fn req_phys_034_a_placed_shape_decomposes_its_translated_rotated_parent() {
    let mut app = app_without_gravity();
    let mut at = Transform::from_xyz(0., 4., 0.).with_scale(Vec3::splat(2.));
    at.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let parent = app.world_mut().spawn(at);
    let child = app
        .world_mut()
        .spawn((Transform::default(), Parent(parent), shape()));
    steps(&mut app, 1);
    assert!(collider_position(&app, child).abs_diff_eq(Vec3::new(0., 4., -2.), 1e-4));
}

fn spinning(offset: bool) -> (vibe_core::App, vibe_core::ecs::Entity) {
    let mut app = app_without_gravity();
    let centre = Vec3::new(1., 2., 3.);
    let turn = Vec3::Z * 90.;
    let mut at = Transform::from_xyz(centre.x, centre.y, centre.z);
    let mut shape = Collider::cuboid(0.5, 0.25, 0.125);
    if offset {
        let local = Vec3::new(0.4, -0.3, 0.2);
        at.position -= local;
        shape = shape.with_local_pose(local, turn);
    } else {
        at.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    }
    let entity = app.world_mut().spawn((
        at,
        shape,
        RigidBodyType::Dynamic,
        Velocity::new(Vec3::new(0.3, 0.2, 0.1), Vec3::Y),
    ));
    steps(&mut app, 1);
    (app, entity)
}

#[test]
fn req_phys_034_a_displaced_shape_spins_about_its_own_centre_of_mass() {
    let (mut control, centred) = spinning(false);
    let (mut placed, displaced) = spinning(true);
    let a = body(&control, centred);
    let b = body(&placed, displaced);
    assert!((a.mass() - b.mass()).abs() < a.mass() * 0.001);
    let inertia = |body: &vibe_physics::advanced::rapier3d::dynamics::RigidBody| {
        body.mass_properties().local_mprops.principal_inertia()
    };
    assert!(inertia(a).abs_diff_eq(inertia(b), 1e-5));
    for _ in 0..60 {
        let ca = body(&control, centred).center_of_mass();
        let cb = body(&placed, displaced).center_of_mass();
        assert!(ca.abs_diff_eq(cb, 0.001), "{ca:?} {cb:?}");
        assert!(collider_position(&placed, displaced).abs_diff_eq(cb, 1e-4));
        assert!(body_position(&placed, displaced).distance(cb) > 0.4);
        steps(&mut control, 1);
        steps(&mut placed, 1);
    }
}

fn character(offset: bool) -> (vibe_core::App, vibe_core::ecs::Entity) {
    let mut app = app();
    collider_at(
        &mut app,
        Vec3::new(0., -0.5, 0.),
        Collider::cuboid(10., 0.5, 10.),
    );
    collider_at(
        &mut app,
        Vec3::new(2.5, 0.05, 0.),
        Collider::cuboid(1.5, 0.05, 1.),
    );
    collider_at(
        &mut app,
        Vec3::new(4., 0.6, 0.),
        Collider::cuboid(0.5, 0.6, 1.),
    );
    let mut at = Transform::from_xyz(0., 0.34, 0.);
    let mut shape = Collider::capsule(0.6, 0.3);
    if offset {
        let displacement = Vec3::new(1., 0.5, 0.);
        at.position -= displacement;
        shape = shape.with_local_pose(displacement, Vec3::Z * 90.);
    } else {
        at.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    }
    let player = app.world_mut().spawn((
        at,
        shape,
        RigidBodyType::KinematicPositionBased,
        CharacterController::default(),
        CharacterMotion::walking(Vec3::X * 2.),
    ));
    (app, player)
}

#[test]
fn req_phys_034_character_queries_start_at_the_turned_capsule() {
    let (mut a, centred) = character(false);
    let (mut b, offset) = character(true);
    for step in 0..180 {
        steps(&mut a, 1);
        steps(&mut b, 1);
        let ca = collider_position(&a, centred);
        let cb = collider_position(&b, offset);
        assert!(ca.abs_diff_eq(cb, 0.001), "{ca:?} {cb:?}");
        let state = |app: &vibe_core::App, id| {
            app.world()
                .get::<CharacterState>(id)
                .expect("character")
                .grounded
        };
        assert_eq!(
            state(&a, centred),
            state(&b, offset),
            "step {step}: {ca:?} {cb:?}"
        );
        assert!((cb - body_position(&b, offset)).abs_diff_eq(Vec3::new(1., 0.5, 0.), 1e-4));
    }
    let final_position = collider_position(&b, offset);
    // It lies on the low step, 0.1 m high, with its skin of 0.02 m under its radius.
    assert!(
        (final_position.y - 0.42).abs() < 1.1e-4,
        "does not lie on the low step: {final_position:?}"
    );
    assert!(final_position.x < 3., "passed the high wall");
}

#[test]
fn req_phys_034_each_shape_moves_with_the_same_local_pose() {
    let points = [-0.4, 0.4]
        .into_iter()
        .flat_map(|x| {
            [-0.3, 0.3]
                .into_iter()
                .flat_map(move |y| [-0.2, 0.2].map(move |z| Vec3::new(x, y, z)))
        })
        .collect();
    let shapes = [
        ColliderShape::cuboid(0.4, 0.3, 0.2),
        ColliderShape::sphere(0.4),
        ColliderShape::capsule(0.5, 0.2),
        ColliderShape::cylinder(0.5, 0.2),
        ColliderShape::Cone {
            half_height: 0.5,
            radius: 0.2,
        },
        ColliderShape::ConvexHull { points },
        ColliderShape::TriMesh {
            vertices: vec![
                Vec3::new(-0.4, 0., -0.4),
                Vec3::new(0.4, 0., -0.4),
                Vec3::new(0.4, 0., 0.4),
                Vec3::new(-0.4, 0., 0.4),
            ],
            indices: vec![[0, 2, 1], [0, 3, 2]],
        },
    ];
    for shape in shapes {
        let mut app = app_without_gravity();
        let collider = Collider::new(shape).with_local_pose(Vec3::X * 3., Vec3::Y * 90.);
        let entity = app
            .world_mut()
            .spawn((Transform::default(), collider, RigidBodyType::Static));
        steps(&mut app, 1);
        assert!(collider_position(&app, entity).abs_diff_eq(Vec3::X * 3., 1e-4));
        assert_eq!(hit_from_above(&app, Vec3::X * 3.), Some(entity));
        assert_eq!(hit_from_above(&app, Vec3::ZERO), None);
    }
}
