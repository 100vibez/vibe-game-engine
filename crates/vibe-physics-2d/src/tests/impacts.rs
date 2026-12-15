//! A contact that starts with force in 2D: the same code as in 3D, with 2D vectors
//! (REQ-PHYS-032).

use glam::Vec2;
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{resource, App, FixedTime, Phase, Transform};

use super::{app, body, steps};
use crate::{Collider, ContactImpact, RigidBodyType};

#[derive(Default)]
struct Heard(Vec<ContactImpact>);
resource!(Heard);

fn hear(mut impacts: EventReader<ContactImpact>, mut heard: ResMut<Heard>) {
    heard.0.extend(impacts.read().cloned());
}

/// An app that keeps the impacts, with a floor whose top is at y = 0, and a body dropped from
/// `height` over it.
fn dropped(body: Collider, height: f32) -> (App, Entity) {
    let mut app = app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    let world = app.world_mut();
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5),
    ));
    let entity = world.spawn((
        Transform::from_xyz(0.0, 0.5 + height, 0.0),
        RigidBodyType::Dynamic,
        body,
    ));
    (app, entity)
}

fn heard(app: &App) -> &[ContactImpact] {
    &app.world().resource::<Heard>().0
}

#[test]
fn req_phys_032_a_ball_from_higher_up_hits_harder_in_2d() {
    let landing = |height: f32| {
        let (mut app, ball) = dropped(Collider::circle(0.5).with_impact_events(0.5), height);
        steps(&mut app, 180);
        assert_eq!(heard(&app).len(), 1, "{:?}", heard(&app));
        let impact = heard(&app)[0].clone();
        let mass = body(&app, ball).mass();
        let step = app.world().resource::<FixedTime>().step().as_secs_f32();
        (impact, mass * step * 9.81, mass)
    };
    let (low, _, _) = landing(0.5);
    let (high, weight, mass) = landing(2.0);
    assert!(high.impulse > 1.5 * low.impulse, "{low:?} {high:?}");

    let speed = (2.0_f32 * 9.81 * 2.0).sqrt();
    assert!(
        (high.relative_speed - speed).abs() < 0.03 * speed,
        "{high:?}"
    );
    let momentum = mass * high.relative_speed + weight;
    assert!(
        (high.impulse - momentum).abs() < 0.01 * momentum,
        "{high:?}"
    );
    assert!(high.normal.abs().abs_diff_eq(Vec2::Y, 1e-3), "{high:?}");
    assert!(high.point.abs_diff_eq(Vec2::ZERO, 0.02), "{high:?}");
}

#[test]
fn req_phys_032_a_box_at_rest_stays_silent_in_2d() {
    for density in [1.0, 10.0] {
        let box_ = Collider::cuboid(0.5, 0.5)
            .with_density(density)
            .with_impact_events(0.5);
        let (mut app, _) = dropped(box_, 0.5);
        steps(&mut app, 600);
        assert_eq!(heard(&app).len(), 1, "{density}: {:?}", heard(&app));
    }
}

#[test]
fn req_phys_032_a_sensor_gives_none_in_2d() {
    let sensor = Collider::cuboid(0.5, 0.5).sensor().with_impact_events(0.0);
    let (mut app, _) = dropped(sensor, 0.5);
    // A second floor where the first is, which asks too. The sensor falls through both.
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5).with_impact_events(0.0),
    ));
    steps(&mut app, 180);
    assert!(heard(&app).is_empty(), "{:?}", heard(&app));
}
