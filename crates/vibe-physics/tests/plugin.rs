//! The plugin runs the simulation in the fixed step (REQ-PHYS-001, 002, 003, 013, 015).
#![cfg(feature = "3d")]

use glam::Vec3;
use std::time::Duration;
use vibe_core::ecs::{Entity, Query, ResMut, With};
use vibe_core::{resource, App, Clock, CorePlugin, FixedTime, GlobalTransform, Phase, Transform};
use vibe_physics::advanced::rapier3d::prelude::RigidBodyBuilder;
use vibe_physics::prelude::*;

const SECOND: Duration = Duration::from_secs(1);

/// Runs frames of the given length.
fn frames(app: &mut App, count: u32, length: Duration) {
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(length);
        app.update();
    }
}

/// Runs frames that have one fixed step each.
fn steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    frames(app, count, step);
}

fn ball(app: &mut App, height: f32) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(0.0, height, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        Velocity::default(),
    ))
}

fn height(app: &App, entity: Entity) -> f32 {
    let transform = app.world().get::<Transform>(entity);
    transform.expect("the entity has a transform").position.y
}

fn speed(app: &App, entity: Entity) -> Vec3 {
    let velocity = app.world().get::<Velocity>(entity);
    velocity.expect("the entity has a velocity").linear
}

fn gravity(app: &App) -> Vec3 {
    app.world().resource::<PhysicsConfig>().gravity
}

fn names_of_the_fixed_step(app: &mut App) -> Vec<String> {
    let systems = app.systems();
    let fixed = systems.iter().find(|(phase, _)| *phase == Phase::FixedStep);
    fixed.expect("the phase is listed").1.clone()
}

#[test]
fn req_phys_001_a_body_falls_in_an_app_with_only_the_plugin() {
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    let ball = ball(&mut app, 100.0);

    steps(&mut app, 60);

    // A second of free fall is about 4.9 m.
    let fallen = 100.0 - height(&app, ball);
    assert!((4.7..5.2).contains(&fallen), "fell {fallen} m");
    assert!((speed(&app, ball).y + 9.81).abs() < 0.1);
}

#[test]
fn req_phys_001_the_systems_run_in_one_order_in_the_fixed_step() {
    fn other() {}
    let expected = [
        "sync_removed_bodies",
        "sync_new_bodies",
        "sync_new_colliders",
        "sync_body_modifiers",
        "sync_collision_groups",
        "sync_changed_transforms",
        "sync_changed_velocities",
        "apply_forces",
        "keep_poses_before_step",
        "physics_step",
        "sync_transforms_to_ecs",
        "record_step_poses",
        "sync_velocities_from_rapier",
    ];
    for with_config in [false, true] {
        let mut app = App::new();
        // Another system of the phase, added first, does not change the order.
        app.add_system_in(Phase::FixedStep, other);
        if with_config {
            app.add_plugin(PhysicsPluginWithConfig::new(PhysicsConfig::default()));
        } else {
            app.add_plugin(PhysicsPlugin);
        }
        let names = names_of_the_fixed_step(&mut app);
        let places: Vec<usize> = expected
            .iter()
            .map(|name| {
                let found = names.iter().position(|listed| listed.ends_with(name));
                found.unwrap_or_else(|| panic!("{name} is not in {names:?}"))
            })
            .collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
    }
}

#[test]
fn req_phys_002_a_constant_force_gives_a_constant_acceleration() {
    let mut app = App::new();
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vec3::ZERO),
    ));
    // A cube of 1 m with density 1 has a mass of 1 kg.
    let cube = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5).with_density(1.0),
        Velocity::default(),
        ExternalForce::new(Vec3::X, Vec3::ZERO),
    ));

    steps(&mut app, 60);
    let after_a_second = speed(&app, cube).x;
    assert!((after_a_second - 1.0).abs() < 0.01, "{after_a_second} m/s");

    // Without the component the body keeps its speed and gains none.
    app.world_mut().remove::<ExternalForce>(cube);
    steps(&mut app, 60);
    assert!((speed(&app, cube).x - after_a_second).abs() < 0.001);
}

#[test]
fn req_phys_002_a_body_with_a_force_of_zero_can_sleep() {
    let mut app = App::new();
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vec3::ZERO),
    ));
    let cube = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
        ExternalForce::default(),
    ));

    steps(&mut app, 300);

    let physics = app.world().resource::<PhysicsWorld>();
    let handle = physics.body_handle(cube).expect("the entity has a body");
    assert!(physics.bodies()[handle].is_sleeping());
}

#[test]
fn req_phys_003_a_body_falls_the_same_distance_at_any_frame_rate() {
    let mut fallen = Vec::new();
    for frames_per_second in [30_u32, 60, 144] {
        let mut app = App::new();
        app.add_plugin(PhysicsPlugin);
        let ball = ball(&mut app, 100.0);
        frames(&mut app, frames_per_second, SECOND / frames_per_second);
        // Half a step more, so that the rounding of the last frame does not decide
        // whether the sixtieth step has run.
        let half = app.world().resource::<FixedTime>().step() / 2;
        frames(&mut app, 1, half);
        fallen.push(100.0 - height(&app, ball));
    }
    for distance in &fallen {
        let part = distance / fallen[1];
        assert!((0.98..1.02).contains(&part), "{fallen:?}");
    }
    assert!(fallen[1] > 4.7, "{fallen:?}");
}

#[test]
fn req_phys_003_a_pause_stops_the_steps_and_no_time_is_kept_for_later() {
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    let ball = ball(&mut app, 100.0);
    steps(&mut app, 2);
    let before = height(&app, ball);

    app.world_mut().resource_mut::<PhysicsConfig>().paused = true;
    steps(&mut app, 60);
    assert_eq!(height(&app, ball), before);

    // One step after the pause moves the body by one step, not by the second it missed.
    app.world_mut().resource_mut::<PhysicsConfig>().paused = false;
    steps(&mut app, 1);
    let moved = before - height(&app, ball);
    assert!(moved > 0.0 && moved < 0.02, "moved {moved} m");
}

#[test]
fn req_phys_013_an_explicit_configuration_wins_in_any_order() {
    let strong = Vec3::new(0.0, -20.0, 0.0);
    let with_config =
        || PhysicsPluginWithConfig::new(PhysicsConfig::default().with_gravity(strong));

    let mut app = App::new();
    app.add_plugin(PhysicsPlugin).add_plugin(with_config());
    assert_eq!(gravity(&app), strong);

    let mut app = App::new();
    app.add_plugin(with_config()).add_plugin(PhysicsPlugin);
    assert_eq!(gravity(&app), strong);

    let mut app = App::new();
    app.insert_resource(PhysicsConfig::default().with_gravity(strong));
    app.add_plugin(PhysicsPlugin);
    assert_eq!(gravity(&app), strong);

    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    assert_eq!(gravity(&app), PhysicsConfig::default().gravity);

    // Of two explicit ones, the last.
    let mut app = App::new();
    app.add_plugin(with_config());
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vec3::NEG_Y),
    ));
    assert_eq!(gravity(&app), Vec3::NEG_Y);
}

#[test]
fn req_phys_013_a_physics_world_that_is_there_is_kept() {
    for with_config in [false, true] {
        let mut physics = PhysicsWorld::new();
        physics
            .bodies_mut()
            .insert(RigidBodyBuilder::dynamic().build());
        let mut app = App::new();
        app.insert_resource(physics);
        if with_config {
            app.add_plugin(PhysicsPluginWithConfig::new(PhysicsConfig::default()));
        } else {
            app.add_plugin(PhysicsPlugin);
        }
        assert_eq!(app.world().resource::<PhysicsWorld>().bodies().len(), 1);
    }
}

#[test]
fn req_phys_013_two_plugins_do_not_step_twice() {
    let fall = |both: bool| {
        let mut app = App::new();
        app.add_plugin(PhysicsPlugin);
        if both {
            app.add_plugin(PhysicsPluginWithConfig::new(PhysicsConfig::default()));
        }
        let ball = ball(&mut app, 100.0);
        steps(&mut app, 10);
        height(&app, ball)
    };
    assert_eq!(fall(true), fall(false));
}

#[test]
fn req_phys_015_a_step_advances_by_the_fixed_step_of_the_engine() {
    for steps_per_second in [60_u32, 120] {
        let mut app = App::new();
        app.add_plugin(PhysicsPlugin);
        app.world_mut()
            .resource_mut::<FixedTime>()
            .set_step(SECOND / steps_per_second);
        let ball = ball(&mut app, 100.0);

        steps(&mut app, steps_per_second);

        let falling = speed(&app, ball).y;
        assert!((falling + 9.81).abs() < 0.0981, "{falling} m/s");
    }
}

struct Body;
vibe_core::component!(Body);

/// Where a system after `Derive` saw the body in the world, in the last frame.
#[derive(Default)]
struct Seen(Vec3);
resource!(Seen);

fn see(bodies: Query<&GlobalTransform, With<Body>>, mut seen: ResMut<Seen>) {
    if let Some(global) = bodies.single() {
        seen.0 = global.position();
    }
}

#[test]
fn req_core_001_a_body_that_physics_moved_has_its_world_transform_in_the_same_frame() {
    let mut app = App::new();
    app.add_plugin(CorePlugin).add_plugin(PhysicsPlugin);
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Collect, see);
    let ball = ball(&mut app, 100.0);
    app.world_mut().insert(ball, Body);

    steps(&mut app, 30);

    let seen = app.world().resource::<Seen>().0;
    assert!(seen.y < 99.0, "{seen}");
    assert_eq!(seen.y, height(&app, ball));
}
