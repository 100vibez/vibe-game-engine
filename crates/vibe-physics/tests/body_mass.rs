//! A mass given in numbers, and a push at a point of a body (REQ-PHYS-040).

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// A kart of 190 kg whose centre of mass is 0.27 m over its origin.
const KART: BodyMass = BodyMass {
    mass: 190.0,
    centre: Vec3::new(0.0, 0.27, 0.0),
    inertia: Vec3::new(90.0, 99.0, 72.0),
};

/// A dynamic box with the mass of the kart, far from every other one.
fn kart(app: &mut App, x: f32) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(x, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.8, 0.3, 0.96),
        KART,
    ))
}

fn world(app: &mut App) -> vibe_core::ecs::Mut<'_, PhysicsWorld> {
    app.world_mut().resource_mut::<PhysicsWorld>()
}

fn near(have: Vec3, wanted: Vec3, by: f32) -> bool {
    (have - wanted).abs().max_element() <= by
}

#[test]
fn req_phys_040_a_body_has_the_mass_the_centre_and_the_inertia_of_its_component() {
    let mut app = app_without_gravity();
    let light = kart(&mut app, 0.0);
    let dense = kart(&mut app, 10.0);
    app.world_mut()
        .insert(dense, Collider::cuboid(0.8, 0.3, 0.96).with_density(50.0));

    steps(&mut app, 1);

    for entity in [light, dense] {
        let body = body(&app, entity);
        assert!((body.mass() - 190.0).abs() < 1.0e-3, "{} kg", body.mass());
        assert_eq!(body.local_center_of_mass(), KART.centre);
        let inertia = body.mass_properties().local_mprops.principal_inertia();
        assert!(near(inertia, KART.inertia, 1.0e-2), "{inertia}");
    }
}

#[test]
fn req_phys_040_the_centre_of_mass_is_where_the_body_carries_it() {
    let mut app = app_without_gravity();
    let entity = kart(&mut app, 0.0);
    let quarter = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let turned = Transform::from_xyz(1.0, 2.0, 3.0).with_rotation(quarter);
    app.world_mut().insert(entity, turned);

    steps(&mut app, 1);

    // The up of the body points along -X after a quarter turn about Z.
    let centre = physics(&app).centre_of_mass(entity).expect("a body");
    assert!(near(centre, Vec3::new(0.73, 2.0, 3.0), 1.0e-5), "{centre}");
}

#[test]
fn req_phys_040_an_impulse_through_the_centre_moves_the_body_and_does_not_turn_it() {
    let mut app = app_without_gravity();
    let entity = kart(&mut app, 0.0);
    steps(&mut app, 1);

    let centre = physics(&app).centre_of_mass(entity).expect("a body");
    let pushed = world(&mut app).apply_impulse_at_point(entity, Vec3::Z * 190.0, centre);

    assert!(pushed);
    let body = body(&app, entity);
    assert!(near(body.linvel(), Vec3::Z, 1.0e-5), "{}", body.linvel());
    assert_eq!(body.angvel(), Vec3::ZERO);
}

#[test]
fn req_phys_040_an_impulse_beside_the_centre_turns_the_body_by_its_inertia() {
    let mut app = app_without_gravity();
    let entity = kart(&mut app, 0.0);
    steps(&mut app, 1);

    // 99 N·s forward, one metre to the right of the centre: 99 N·m·s about -Y, and the
    // inertia about Y is 99 kg·m².
    let centre = physics(&app).centre_of_mass(entity).expect("a body");
    let beside = centre + Vec3::X;
    world(&mut app).apply_impulse_at_point(entity, Vec3::Z * 99.0, beside);

    let body = body(&app, entity);
    assert!(
        near(body.angvel(), Vec3::NEG_Y, 1.0e-4),
        "{}",
        body.angvel()
    );
    assert!((body.linvel().z - 99.0 / 190.0).abs() < 1.0e-5);
    // The point that was pushed moves with the body and with its turning.
    let there = physics(&app).velocity_at_point(entity, beside);
    let wanted = Vec3::Z * (99.0 / 190.0 + 1.0);
    assert!(near(there.expect("a body"), wanted, 1.0e-4), "{there:?}");
}

#[test]
fn req_phys_040_a_force_at_a_point_pushes_and_turns_in_every_step() {
    let mut app = app_without_gravity();
    let entity = kart(&mut app, 0.0);
    steps(&mut app, 1);

    let centre = physics(&app).centre_of_mass(entity).expect("a body");
    let force = ExternalForce::at_point(Vec3::Y * 190.0, centre + Vec3::Z, centre);
    assert_eq!(force.torque, Vec3::new(-190.0, 0.0, 0.0));
    app.world_mut().insert(entity, force);
    steps(&mut app, 60);

    // One second of 190 N on 190 kg, and of 190 N·m on 90 kg·m² about X.
    let body = body(&app, entity);
    assert!((body.linvel().y - 1.0).abs() < 1.0e-3, "{}", body.linvel());
    let turning = body.angvel();
    assert!((turning.x + 190.0 / 90.0).abs() < 1.0e-2, "{turning}");
}

#[test]
fn req_phys_040_only_a_dynamic_body_is_pushed() {
    let mut app = app_without_gravity();
    let fixed = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Static,
        Collider::cuboid(1.0, 1.0, 1.0),
    ));
    let alone = collider_at(&mut app, Vec3::X * 10.0, Collider::sphere(0.5));
    steps(&mut app, 1);

    assert!(!world(&mut app).apply_impulse_at_point(fixed, Vec3::Z, Vec3::ZERO));
    assert!(!world(&mut app).apply_impulse_at_point(alone, Vec3::Z, Vec3::ZERO));
    assert_eq!(physics(&app).velocity_at_point(alone, Vec3::ZERO), None);
    assert_eq!(physics(&app).centre_of_mass(alone), None);
    assert_eq!(body(&app, fixed).linvel(), Vec3::ZERO);
}

#[test]
fn req_phys_040_a_component_added_or_changed_later_counts_from_the_next_step() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5).with_density(3.0),
    ));
    steps(&mut app, 1);
    // A cube of one cubic metre.
    assert!((body(&app, entity).mass() - 3.0).abs() < 1.0e-4);

    app.world_mut().insert(entity, KART);
    steps(&mut app, 1);
    assert!((body(&app, entity).mass() - 190.0).abs() < 1.0e-3);

    let heavier = BodyMass {
        mass: 250.0,
        ..KART
    };
    app.world_mut().insert(entity, heavier);
    steps(&mut app, 1);
    assert!((body(&app, entity).mass() - 250.0).abs() < 1.0e-3);

    // A collider that changes does not bring its own mass back.
    let other = Collider::cuboid(1.0, 1.0, 1.0).with_density(7.0);
    app.world_mut().insert(entity, other);
    steps(&mut app, 2);
    assert!((body(&app, entity).mass() - 250.0).abs() < 1.0e-3);
}

#[test]
fn req_phys_040_a_removed_component_gives_the_mass_of_the_collider_back() {
    let mut app = app_without_gravity();
    let entity = kart(&mut app, 0.0);
    app.world_mut()
        .insert(entity, Collider::cuboid(0.5, 0.5, 0.5).with_density(3.0));
    steps(&mut app, 1);
    assert!((body(&app, entity).mass() - 190.0).abs() < 1.0e-3);

    app.world_mut().remove::<BodyMass>(entity);
    steps(&mut app, 1);

    let body = body(&app, entity);
    assert!((body.mass() - 3.0).abs() < 1.0e-4, "{} kg", body.mass());
    assert_eq!(body.local_center_of_mass(), Vec3::ZERO);
}

#[test]
fn req_phys_040_a_body_made_after_the_component_has_its_mass() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((Transform::default(), KART));
    steps(&mut app, 2);
    assert_eq!(physics(&app).body_handle(entity), None);

    app.world_mut()
        .insert(entity, (RigidBodyType::Dynamic, Collider::sphere(0.5)));
    steps(&mut app, 1);

    assert!((body(&app, entity).mass() - 190.0).abs() < 1.0e-3);
}

#[test]
fn req_phys_040_a_push_in_the_first_step_moves_the_body_by_its_mass() {
    let mut app = app_without_gravity();
    let push = ExternalImpulse {
        impulse: Vec3::Z * 190.0,
        ..ExternalImpulse::default()
    };
    let entity = kart(&mut app, 0.0);
    app.world_mut().insert(entity, push);

    steps(&mut app, 1);

    // Counted a step later, the mass would not be there for the push of the first step.
    let speed = body(&app, entity).linvel();
    assert!(near(speed, Vec3::Z, 1.0e-5), "{speed}");
}

#[test]
fn req_phys_040_the_box_of_one_density_has_the_inertia_of_the_formula() {
    // A kart of 1.6 m width, 1.42 m height and 2.1 m length.
    let mass = BodyMass::of_box(190.0, Vec3::new(1.6, 1.42, 2.1));
    let wanted = Vec3::new(101.75, 110.36, 72.46);
    assert!(near(mass.inertia, wanted, 0.01), "{}", mass.inertia);
    assert_eq!(mass.centre, Vec3::ZERO);
}
