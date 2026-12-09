//! Collision groups decide which colliders touch (REQ-PHYS-009).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::Vec3;
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{resource, App, Phase, Transform};
use vibe_physics::prelude::*;

/// A ground whose top is at height 0.
fn ground(app: &mut App, groups: Option<CollisionGroups>, with_body: bool) -> Entity {
    let world = app.world_mut();
    let ground = world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(5.0, 0.5, 5.0),
    ));
    if with_body {
        world.insert(ground, RigidBodyType::Static);
    }
    if let Some(groups) = groups {
        world.insert(ground, groups);
    }
    ground
}

/// A ball that starts just over the ground.
fn ball(app: &mut App, groups: Option<CollisionGroups>) -> Entity {
    let world = app.world_mut();
    let ball = world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    if let Some(groups) = groups {
        world.insert(ball, groups);
    }
    ball
}

/// The height of the ball after a second and a half: 0.5 when it rests on the ground.
fn height_after_the_fall(app: &mut App, ball: Entity) -> f32 {
    steps(app, 90);
    body_position(app, ball).y
}

fn rests(height: f32) -> bool {
    (height - 0.5).abs() < 0.05
}

/// The height with the given groups, on a ground with a static body.
fn fall(of_ball: Option<CollisionGroups>, of_ground: Option<CollisionGroups>) -> f32 {
    let mut app = app();
    ground(&mut app, of_ground, true);
    let ball = ball(&mut app, of_ball);
    height_after_the_fall(&mut app, ball)
}

fn groups(memberships: u32, filters: u32) -> Option<CollisionGroups> {
    Some(CollisionGroups::new(memberships, filters))
}

#[test]
fn req_phys_009_colliders_that_name_each_other_touch() {
    assert!(rests(fall(groups(0b01, 0b10), groups(0b10, 0b01))));
}

#[test]
fn req_phys_009_a_filter_of_either_side_that_misses_the_other_lets_them_pass() {
    // The filter of the ground does not have the group of the ball.
    let height = fall(groups(0b01, 0b10), groups(0b10, 0b10));
    assert!(height < -3.0, "{height}");
    // The filter of the ball does not have the group of the ground.
    let height = fall(groups(0b01, 0b01), groups(0b10, 0b01));
    assert!(height < -3.0, "{height}");
}

#[test]
fn req_phys_009_an_entity_without_the_component_touches_every_filter_but_zero() {
    assert!(rests(fall(None, None)));
    assert!(rests(fall(None, groups(0b10, 0b01))));
    assert!(rests(fall(groups(0b100, 0b100), None)));
    let height = fall(None, groups(0b10, 0));
    assert!(height < -3.0, "{height}");
}

#[test]
fn req_phys_009_the_groups_count_for_a_collider_without_a_body() {
    for (of_ground, touches) in [(groups(0b10, 0b01), true), (groups(0b10, 0b10), false)] {
        let mut app = app();
        ground(&mut app, of_ground, false);
        let ball = ball(&mut app, groups(0b01, 0b10));
        let height = height_after_the_fall(&mut app, ball);
        assert_eq!(rests(height), touches, "{height}");
    }
}

/// How many collision events were sent.
#[derive(Default)]
struct Heard(usize);
resource!(Heard);

fn hear(
    mut started: EventReader<CollisionStarted>,
    mut stopped: EventReader<CollisionStopped>,
    mut heard: ResMut<Heard>,
) {
    heard.0 += started.read().count() + stopped.read().count();
}

#[test]
fn req_phys_009_a_pair_that_does_not_touch_sends_no_event() {
    for (of_ground, events) in [(groups(0b10, 0b01), 1), (groups(0b10, 0b10), 0)] {
        let mut app = app();
        app.insert_resource(Heard::default());
        app.add_system_in(Phase::Update, hear);
        ground(&mut app, of_ground, true);
        let ball = ball(&mut app, groups(0b01, 0b10));

        height_after_the_fall(&mut app, ball);

        assert_eq!(app.world().resource::<Heard>().0, events);
    }
}

#[test]
fn req_phys_009_groups_added_changed_and_removed_later_count_from_the_next_step() {
    let mut app = app();
    let ground = ground(&mut app, None, true);
    let ball = ball(&mut app, None);
    // Long enough for the library to put the ball to sleep.
    steps(&mut app, 600);
    assert!(rests(body_position(&app, ball).y));
    assert!(body(&app, ball).is_sleeping());

    // Added to the ground, with a filter that has no group: the ball falls through.
    app.world_mut()
        .insert(ground, CollisionGroups::new(0b10, 0));
    steps(&mut app, 60);
    let fell_to = body_position(&app, ball).y;
    assert!(fell_to < -1.0, "{fell_to}");

    // Changed on the ground and added to the ball, so that they name each other.
    app.world_mut()
        .insert(ground, CollisionGroups::new(0b10, 0b01));
    app.world_mut().insert(
        ball,
        (
            Transform::from_xyz(0.0, 1.0, 0.0),
            Velocity::default(),
            CollisionGroups::new(0b01, 0b10),
        ),
    );
    assert!(rests(height_after_the_fall(&mut app, ball)));

    // Changed on the ball: its filter misses the ground, and it falls through again.
    app.world_mut()
        .insert(ball, CollisionGroups::new(0b01, 0b01));
    steps(&mut app, 60);
    let fell_to = body_position(&app, ball).y;
    assert!(fell_to < -1.0, "{fell_to}");

    // Removed from the ground alone: the filter of the ball still misses nothing of it,
    // because the ground is in every group again.
    app.world_mut().remove::<CollisionGroups>(ground);
    app.world_mut().insert(
        ball,
        (Transform::from_xyz(0.0, 1.0, 0.0), Velocity::default()),
    );
    assert!(rests(height_after_the_fall(&mut app, ball)));
}

#[test]
fn req_phys_009_queries_do_not_look_at_the_groups() {
    let mut app = app();
    let ground = ground(&mut app, groups(0b10, 0), true);
    steps(&mut app, 1);

    let below = Vec3::new(1.0, -0.5, 1.0);
    assert_eq!(hit_from_above(&app, below), Some(ground));
    assert_eq!(physics(&app).point_intersections(below), vec![ground]);
}
