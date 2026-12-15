//! A contact that starts with force sends a `ContactImpact` with the impulse and the speed of
//! the hit, in physical units (REQ-PHYS-032).

mod common;

use common::{app as new_app, app_without_gravity, body, steps};
use glam::{Quat, Vec3};
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{resource, App, FixedTime, Phase, Transform};
use vibe_physics::prelude::*;

/// The events that a system read, with the step in which each was sent.
#[derive(Default)]
struct Heard {
    step: u32,
    impacts: Vec<(u32, ContactImpact)>,
}
resource!(Heard);

fn hear(mut impacts: EventReader<ContactImpact>, mut heard: ResMut<Heard>) {
    heard.step += 1;
    let step = heard.step;
    heard
        .impacts
        .extend(impacts.read().map(|impact| (step, impact.clone())));
}

/// An app that keeps the impacts, with a floor whose top is at y = 0.
fn with_floor(mut app: App, floor: Collider) -> (App, Entity) {
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    let floor = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        floor.with_friction(0.5),
    ));
    (app, floor)
}

fn floor() -> Collider {
    Collider::cuboid(10.0, 0.5, 10.0)
}

fn heard(app: &App) -> &[(u32, ContactImpact)] {
    &app.world().resource::<Heard>().impacts
}

fn dropped(collider: Collider, height: f32) -> (App, Entity) {
    let (mut app, _) = with_floor(new_app(), floor());
    let ball = app.world_mut().spawn((
        Transform::from_xyz(0.0, 0.5 + height, 0.0),
        RigidBodyType::Dynamic,
        collider,
    ));
    (app, ball)
}

/// The length of a step, in seconds.
fn step_length(app: &App) -> f32 {
    app.world().resource::<FixedTime>().step().as_secs_f32()
}

/// Drops a ball of radius 0.5 from `height` over the floor, and returns its one impact and its
/// mass.
fn landing(height: f32) -> (ContactImpact, f32, App) {
    let (mut app, ball) = dropped(Collider::sphere(0.5).with_impact_events(0.5), height);
    steps(&mut app, 180);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 1, "one landing: {impacts:?}");
    let impact = impacts[0].1.clone();
    let mass = body(&app, ball).mass();
    (impact, mass, app)
}

#[test]
fn req_phys_032_a_ball_from_higher_up_hits_harder() {
    let (low, mass, _) = landing(0.5);
    let (high, _, app) = landing(2.0);
    assert!(high.impulse > 1.5 * low.impulse, "{low:?} {high:?}");
    assert!(high.relative_speed > 1.5 * low.relative_speed);

    let gravity: f32 = 9.81;
    for (height, impact) in [(0.5, &low), (2.0, &high)] {
        // The speed of a fall from that height, within the steps of the simulation.
        let speed = (2.0 * gravity * height).sqrt();
        let error = (impact.relative_speed - speed).abs() / speed;
        assert!(error < 0.03, "{height} m: {impact:?}, {speed} m/s");
        // The ball stops: the contact takes its momentum and holds its weight for the step.
        let momentum = mass * (impact.relative_speed + gravity * step_length(&app));
        let error = (impact.impulse - momentum).abs() / momentum;
        assert!(error < 0.01, "{height} m: {impact:?}, {momentum} N·s");
    }
}

#[test]
fn req_phys_032_the_event_has_the_point_and_the_normal_from_a_to_b() {
    let (impact, _, app) = landing(1.0);
    let world = app.world();
    let place = |entity| {
        let transform = world.get::<Transform>(entity).expect("a transform");
        transform.position
    };
    let (a, b) = (place(impact.entity_a), place(impact.entity_b));
    assert!(impact.normal.dot(b - a) > 0.0, "{impact:?}");
    assert!((impact.normal.length() - 1.0).abs() < 1e-4);
    assert!(impact.normal.abs().abs_diff_eq(Vec3::Y, 1e-3), "{impact:?}");
    // Under the ball, on the floor.
    assert!(impact.point.abs_diff_eq(Vec3::ZERO, 0.02), "{impact:?}");
}

#[test]
fn req_phys_032_a_box_at_rest_stays_silent() {
    let box_of_1_kg = Collider::cuboid(0.5, 0.5, 0.5).with_impact_events(0.5);
    let (mut app, crate_) = dropped(box_of_1_kg, 0.5);
    // Ten seconds: it lands, settles and lies there.
    steps(&mut app, 600);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    assert!(
        impacts[0].0 < 60,
        "it lands in the first second: {impacts:?}"
    );
    assert!(body(&app, crate_).linvel().length() < 1e-3);
}

/// A box of 10 kg at rest pushes with 1.6 N·s in every step, above its threshold: the push
/// stays above it, so it does not start again.
#[test]
fn req_phys_032_a_heavy_box_at_rest_above_the_threshold_stays_silent() {
    let box_of_10_kg = Collider::cuboid(0.5, 0.5, 0.5)
        .with_density(10.0)
        .with_impact_events(0.5);
    let (mut app, crate_) = dropped(box_of_10_kg, 0.5);
    steps(&mut app, 600);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    let weight = body(&app, crate_).mass() * 9.81 * step_length(&app);
    assert!(weight > 1.5, "{weight} N·s in a step");
}

/// A box that lands on an edge, tips over and falls flat gives two impacts: the edge, and
/// the face. In the steps while it tips, its edge pushes less than the threshold, so the face
/// is a new start. One step never gives two events for one pair.
#[test]
fn req_phys_032_a_box_that_lands_on_an_edge_and_then_flat_gives_two() {
    let (mut app, _) = with_floor(new_app(), floor());
    app.world_mut().spawn((
        Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_z(0.4)),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5).with_impact_events(0.5),
    ));
    steps(&mut app, 300);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 2, "{impacts:?}");
    let ((edge_step, edge), (face_step, face)) = (&impacts[0], &impacts[1]);
    assert!(face_step > edge_step);
    assert!(edge.impulse > face.impulse, "{impacts:?}");
    // The edge lands away from the middle.
    assert!(edge.point.x.abs() > 0.2, "{edge:?}");
}

#[test]
fn req_phys_032_a_sensor_and_a_collider_that_does_not_ask_give_none() {
    // The ball falls through a sensor that asks, onto a floor; neither the ball nor the floor
    // asks.
    let (mut app, _) = with_floor(new_app(), floor());
    let world = app.world_mut();
    world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(2.0, 0.2, 2.0)
            .sensor()
            .with_impact_events(0.0),
    ));
    world.spawn((
        Transform::from_xyz(0.0, 3.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 180);
    assert!(heard(&app).is_empty(), "{:?}", heard(&app));

    // A sensor that asks, which a ball that asks falls through onto a floor that asks: only
    // the floor is hit.
    let (mut app, floor) = with_floor(new_app(), floor().with_impact_events(0.5));
    let world = app.world_mut();
    let sensor = world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(2.0, 0.2, 2.0)
            .sensor()
            .with_impact_events(0.0),
    ));
    world.spawn((
        Transform::from_xyz(0.0, 3.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5).with_impact_events(0.5),
    ));
    steps(&mut app, 180);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    let impact = &impacts[0].1;
    assert!(impact.entity_a == floor || impact.entity_b == floor);
    assert!(impact.entity_a != sensor && impact.entity_b != sensor);
}

#[test]
fn req_phys_032_the_lower_threshold_of_the_two_counts() {
    // A ball of 0.52 kg from 0.5 m hits with about 1.7 N·s.
    let (mut app, _) = dropped(Collider::sphere(0.5).with_impact_events(5.0), 0.5);
    steps(&mut app, 120);
    assert!(heard(&app).is_empty(), "above the threshold of the ball");

    let (mut app, _) = with_floor(new_app(), floor().with_impact_events(1.0));
    app.world_mut().spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5).with_impact_events(5.0),
    ));
    steps(&mut app, 120);
    assert_eq!(heard(&app).len(), 1, "the floor asks from 1 N·s on");
}

#[test]
fn req_phys_032_a_change_of_the_collider_turns_the_events_on_and_off() {
    let (mut app, ball) = dropped(Collider::sphere(0.5), 0.5);
    steps(&mut app, 120);
    assert!(heard(&app).is_empty());

    // Lifted and dropped again, now asking.
    let world = app.world_mut();
    *world.get_mut::<Collider>(ball).expect("a collider") =
        Collider::sphere(0.5).with_impact_events(0.5);
    world
        .get_mut::<Transform>(ball)
        .expect("a transform")
        .position
        .y = 1.0;
    steps(&mut app, 120);
    assert_eq!(heard(&app).len(), 1);

    let world = app.world_mut();
    *world.get_mut::<Collider>(ball).expect("a collider") = Collider::sphere(0.5);
    world
        .get_mut::<Transform>(ball)
        .expect("a transform")
        .position
        .y = 1.0;
    steps(&mut app, 120);
    assert_eq!(heard(&app).len(), 1, "no event after it stopped asking");
}

/// Two balls of equal mass meet head on at 2 m/s each. They come together at 4 m/s, and the
/// contact stops both: the impulse is the momentum of one.
#[test]
fn req_phys_032_the_speed_is_that_of_both_bodies() {
    let (mut app, _) = with_floor(app_without_gravity(), floor());
    let world = app.world_mut();
    let ball = |x: f32, speed: f32| {
        (
            Transform::from_xyz(x, 3.0, 0.0),
            RigidBodyType::Dynamic,
            Collider::sphere(0.5).with_impact_events(0.1),
            Velocity::linear(Vec3::new(speed, 0.0, 0.0)),
        )
    };
    let left = world.spawn(ball(-2.0, 2.0));
    world.spawn(ball(2.0, -2.0));
    steps(&mut app, 120);
    let impacts = heard(&app);
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    let impact = &impacts[0].1;
    assert!((impact.relative_speed - 4.0).abs() < 0.01, "{impact:?}");
    let mass = body(&app, left).mass();
    assert!(
        (impact.impulse - 2.0 * mass).abs() < 0.02 * mass,
        "{impact:?}"
    );
    assert!(impact.point.abs_diff_eq(Vec3::new(0.0, 3.0, 0.0), 0.02));
}
