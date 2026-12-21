//! REQ-CORE-028 criterion 5, run by both physics crates.

use crate::prelude::*;
use crate::rapier::math::Vector;
use vibe_core::ecs::{Entity, EventReader, Res, ResMut};
use vibe_core::{App, Clock, FixedTime, Phase, Transform};

#[cfg(dim2)]
fn ball() -> Collider {
    Collider::circle(0.5)
}

#[cfg(dim3)]
fn ball() -> Collider {
    Collider::sphere(0.5)
}

#[derive(Default)]
struct Observations {
    counts_at_input: (usize, usize),
    started: Vec<CollisionStarted>,
    stopped: Vec<CollisionStopped>,
    impacts: Vec<ContactImpact>,
}
vibe_core::resource!(Observations);

fn input(physics: Res<PhysicsWorld>, mut observed: ResMut<Observations>) {
    observed.counts_at_input = (physics.bodies().len(), physics.colliders().len());
}

fn listen(
    mut starts: EventReader<CollisionStarted>,
    mut stops: EventReader<CollisionStopped>,
    mut impacts: EventReader<ContactImpact>,
    mut observed: ResMut<Observations>,
) {
    observed.started.extend(starts.read().cloned());
    observed.stopped.extend(stops.read().cloned());
    observed.impacts.extend(impacts.read().cloned());
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vector::ZERO),
    ));
    app.insert_resource(Observations::default());
    app.add_system_in(Phase::Input, input);
    app.add_system_in(Phase::Update, listen);
    app
}

fn frame(app: &mut App, steps: u32) {
    let length = app.world().resource::<FixedTime>().step() * steps;
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
}

fn physics(app: &App) -> &PhysicsWorld {
    app.world().resource::<PhysicsWorld>()
}

fn velocity(app: &App, entity: Entity) -> Vector {
    let handle = physics(app).body_handle(entity).expect("live body");
    physics(app).bodies()[handle].linvel()
}

fn observed(app: &App) -> &Observations {
    app.world().resource::<Observations>()
}

fn hit(app: &App, x: f32, entity: Option<Entity>) {
    let point = Vector::X * x;
    let ray = physics(app).ray_cast(point + Vector::Y, -Vector::Y, 2.0, true);
    assert_eq!(ray.map(|hit| hit.entity), entity);
    assert_eq!(
        physics(app).point_intersections(point),
        entity.into_iter().collect::<Vec<_>>()
    );
}

#[test]
fn req_core_028_physics_queries_follow_the_parent_before_any_step() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(Transform::from_xyz(3.0, 0.0, 0.0));
    let child = world.spawn((
        Transform::from_xyz(2.0, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Velocity::linear(Vector::X),
        ball(),
    ));
    world.set_parent(child, parent).expect("parent");
    let other = world.spawn((Transform::default(), RigidBodyType::Static, ball()));
    frame(&mut app, 1);
    hit(&app, 5.0, Some(child));
    app.world_mut().set_active(parent, false);
    frame(&mut app, 0);
    assert_eq!(observed(&app).counts_at_input, (1, 1));
    hit(&app, 5.0, None);
    hit(&app, 0.0, Some(other));
    app.world_mut()
        .insert(parent, Transform::from_xyz(9.0, 0.0, 0.0));
    app.world_mut().insert(child, Velocity::linear(Vector::Y));
    frame(&mut app, 3);
    assert_eq!(observed(&app).counts_at_input, (1, 1));
    app.world_mut().set_active(parent, true);
    frame(&mut app, 0);
    assert_eq!(observed(&app).counts_at_input, (2, 2));
    hit(&app, 11.0, Some(child));
    hit(&app, 5.0, None);
    assert_eq!(velocity(&app, child), Vector::Y);
    frame(&mut app, 1);
    let at = app.world().get::<Transform>(child).expect("child").position;
    let dt = app.world().resource::<FixedTime>().step().as_secs_f32();
    assert!((at.y - dt).abs() < 1e-5 && (at.x - 2.0 - dt).abs() < 1e-5);
}

#[test]
fn req_core_028_physics_pressure_plate_starts_again_without_an_exit() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(Transform::default());
    let sensor = world.spawn((Transform::default(), ball().sensor()));
    world.set_parent(sensor, parent).expect("parent");
    let other = world.spawn((Transform::default(), RigidBodyType::Dynamic, ball()));
    frame(&mut app, 1);
    assert_eq!(observed(&app).started.len(), 1);
    for steps in [0, 3] {
        app.world_mut().set_active(parent, false);
        frame(&mut app, steps);
        hit(&app, 0.0, Some(other));
        assert_eq!(velocity(&app, other), Vector::ZERO);
        let before = observed(&app).started.len();
        app.world_mut().set_active(parent, true);
        frame(&mut app, 0);
        assert!(physics(&app)
            .point_intersections(Vector::ZERO)
            .contains(&sensor));
        assert_eq!(observed(&app).started.len(), before);
        frame(&mut app, 1);
        assert_eq!(observed(&app).started.len(), before + 1);
        frame(&mut app, 3);
        assert_eq!(observed(&app).started.len(), before + 1);
    }
    let events = observed(&app);
    for event in &events.started {
        assert_eq!(event.other(other), Some(sensor));
        assert_eq!(event.other(sensor), Some(other));
        assert!(event.is_sensor_collision());
    }
    assert!(events.stopped.is_empty() && events.impacts.is_empty());
}

#[test]
fn req_core_028_physics_saves_velocity_without_a_velocity_component() {
    let mut app = app();
    let body = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        ExternalImpulse::linear(Vector::X),
        ball(),
    ));
    frame(&mut app, 1);
    let saved = velocity(&app, body);
    assert!(saved.x > 0.0);
    app.world_mut().set_active(body, false);
    frame(&mut app, 2);
    app.world_mut().set_active(body, true);
    frame(&mut app, 0);
    assert_eq!(velocity(&app, body), saved);
    assert!(app.world().get::<Velocity>(body).is_none());
}

#[test]
fn req_core_028_physics_initially_off_branch_cannot_push_or_hit() {
    let mut app = app();
    let world = app.world_mut();
    let wall = world.spawn((
        Transform::default(),
        RigidBodyType::Static,
        ball().with_impact_events(0.0),
    ));
    world.start_inactive(wall);
    let mover = world.spawn((
        Transform::from_xyz(-1.0, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Velocity::linear(Vector::X),
        ball(),
    ));
    frame(&mut app, 3);
    assert_eq!(velocity(&app, mover), Vector::X);
    assert!(observed(&app).impacts.is_empty());
    assert!(observed(&app).started.is_empty());
    app.world_mut().set_active(wall, true);
    frame(&mut app, 0);
    hit(&app, 0.0, Some(wall));
    frame(&mut app, 1);
    assert_eq!(observed(&app).impacts.len(), 1);
    assert_eq!(observed(&app).started.len(), 1);
    app.world_mut().set_active(wall, false);
    frame(&mut app, 3);
    assert!(observed(&app).stopped.is_empty());
    assert_eq!(observed(&app).impacts.len(), 1);
}

#[derive(Clone, Copy)]
struct Pair(Entity, Entity);
vibe_core::resource!(Pair);

#[test]
fn req_core_028_physics_reparent_after_the_first_step_waits_for_the_boundary() {
    use vibe_core::ecs::{world_system, World};
    let mut app = app();
    let off = app.world_mut().spawn_empty();
    app.world_mut().set_active(off, false);
    app.add_system_in(
        Phase::Input,
        world_system(move |world: &mut World| {
            if world.contains_resource::<Pair>() {
                return;
            }
            let a = world.spawn((Transform::default(), RigidBodyType::Dynamic, ball()));
            let b = world.spawn((
                Transform::from_xyz(3., 0., 0.),
                RigidBodyType::Dynamic,
                ball(),
            ));
            world
                .set_parent(b, off)
                .expect("start under inactive parent");
            world.insert_resource(Pair(a, b));
        }),
    );
    app.add_system(world_system(move |world: &mut World| {
        let Pair(a, b) = *world.resource::<Pair>();
        if !world.is_active(a) {
            return;
        }
        assert!(!world.start_inactive(a), "already took a physics step");
        world
            .set_parent(a, off)
            .expect("move under inactive parent");
        assert!(world.remove_parent(b));
        assert!(world.is_active(a));
        assert!(!world.is_active(b));
    }));
    frame(&mut app, 1);
    let Pair(a, b) = *app.world().resource::<Pair>();
    hit(&app, 0., Some(a));
    hit(&app, 3., None);
    frame(&mut app, 0);
    assert_eq!(observed(&app).counts_at_input, (1, 1));
    hit(&app, 0., None);
    hit(&app, 3., Some(b));
    frame(&mut app, 2);
    hit(&app, 0., None);
    hit(&app, 3., Some(b));
}
