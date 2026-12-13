//! Ray casts with a normal and a filter, and shape casts (REQ-PHYS-016 to REQ-PHYS-019).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::ecs::{Entity, Res, ResMut};
use vibe_core::{resource, App, Phase, Transform};
use vibe_physics::prelude::*;

/// How close a computed length or coordinate must be to the expected one.
const CLOSE: f32 = 1e-3;

fn close(a: Vec3, b: Vec3) -> bool {
    a.abs_diff_eq(b, CLOSE)
}

/// A box of half size 1 at a place, turned by a rotation, with no body.
fn cube(app: &mut App, at: Vec3, rotation: Quat) -> Entity {
    let transform = Transform::from_xyz(at.x, at.y, at.z).with_rotation(rotation);
    app.world_mut()
        .spawn((transform, Collider::cuboid(1.0, 1.0, 1.0)))
}

/// An app with no gravity and the colliders that `build` makes, after one step.
fn stepped(build: impl FnOnce(&mut App) -> Vec<Entity>) -> (App, Vec<Entity>) {
    let mut app = app_without_gravity();
    let entities = build(&mut app);
    steps(&mut app, 1);
    (app, entities)
}

// REQ-PHYS-016: the entity, the point, the distance and the normal of a ray hit.

#[test]
fn req_phys_016_a_ray_on_a_face_of_a_box_gives_the_normal_of_the_face() {
    let (app, boxes) = stepped(|app| vec![cube(app, Vec3::ZERO, Quat::IDENTITY)]);
    let from = Vec3::new(5.0, 0.2, -0.3);
    let hit = physics(&app).ray_cast(from, Vec3::NEG_X, 100.0, true);
    let hit = hit.expect("the ray hits the box");
    assert_eq!(hit.entity, boxes[0]);
    assert!((hit.distance - 4.0).abs() < CLOSE, "{}", hit.distance);
    assert!(close(hit.point, Vec3::new(1.0, 0.2, -0.3)), "{}", hit.point);
    assert!(close(hit.normal, Vec3::X), "{}", hit.normal);
}

#[test]
fn req_phys_016_the_normal_of_a_turned_box_is_turned_with_it() {
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
    let (app, _) = stepped(|app| vec![cube(app, Vec3::ZERO, turn)]);
    let hit = physics(&app).ray_cast(Vec3::new(5.0, 0.0, 0.0), Vec3::NEG_X, 100.0, true);
    let hit = hit.expect("the ray hits the box");
    // The ray meets the edge between two faces at x = √2. Off the edge, on the side of +z,
    // it meets the face that was the face of +z before the turn.
    assert!(
        (hit.distance - (5.0 - 2f32.sqrt())).abs() < CLOSE,
        "{}",
        hit.distance
    );
    let off_edge = Vec3::new(5.0, 0.0, 0.5);
    let hit = physics(&app).ray_cast(off_edge, Vec3::NEG_X, 100.0, true);
    let normal = hit.expect("the ray hits the box").normal;
    let face = turn * Vec3::Z;
    assert!(close(normal, face), "{normal} {face}");
}

#[test]
fn req_phys_016_a_ray_on_a_sphere_gives_the_normal_from_its_centre() {
    let centre = Vec3::new(2.0, 1.0, 0.0);
    let (app, spheres) = stepped(|app| vec![collider_at(app, centre, Collider::sphere(1.0))]);
    let from = Vec3::new(2.5, 10.0, 0.0);
    let hit = physics(&app).ray_cast(from, Vec3::NEG_Y, 100.0, true);
    let hit = hit.expect("the ray hits the sphere");
    let point = Vec3::new(2.5, 1.0 + 0.75f32.sqrt(), 0.0);
    assert_eq!(hit.entity, spheres[0]);
    assert!(close(hit.point, point), "{}", hit.point);
    assert!((hit.distance - (10.0 - point.y)).abs() < CLOSE);
    assert!(
        close(hit.normal, (point - centre).normalize()),
        "{}",
        hit.normal
    );
}

#[test]
fn req_phys_016_the_distance_is_in_world_units_whatever_the_length_of_the_direction() {
    let (app, _) = stepped(|app| vec![cube(app, Vec3::ZERO, Quat::IDENTITY)]);
    let from = Vec3::new(0.0, 6.0, 0.0);
    let long = physics(&app).ray_cast(from, Vec3::new(0.0, -10.0, 0.0), 100.0, true);
    assert!((long.expect("the ray hits").distance - 5.0).abs() < CLOSE);
    // The limit is in world units too: 4.9 stops short of the box.
    let short = physics(&app).ray_cast(from, Vec3::new(0.0, -10.0, 0.0), 4.9, true);
    assert_eq!(short, None);
    assert_eq!(physics(&app).ray_cast(from, Vec3::ZERO, 100.0, true), None);
    assert_eq!(physics(&app).ray_cast(from, Vec3::NAN, 100.0, true), None);
}

#[test]
fn req_phys_016_a_ray_from_inside_hits_at_zero_only_when_solid() {
    let (app, _) = stepped(|app| vec![cube(app, Vec3::ZERO, Quat::IDENTITY)]);
    let inside = Vec3::new(0.0, 0.5, 0.0);
    let solid = physics(&app).ray_cast(inside, Vec3::Y, 100.0, true);
    let solid = solid.expect("the ray hits the box it starts in");
    assert_eq!((solid.distance, solid.normal), (0.0, Vec3::ZERO));
    let hollow = physics(&app).ray_cast(inside, Vec3::Y, 100.0, false);
    let hollow = hollow.expect("the ray hits the box on its way out");
    assert!((hollow.distance - 0.5).abs() < CLOSE, "{}", hollow.distance);
    assert!(close(hollow.point, Vec3::Y), "{}", hollow.point);
}

/// What the system of the game saw.
#[derive(Default)]
struct Seen(Option<RayHit>);
resource!(Seen);

fn look_down(physics: Res<PhysicsWorld>, mut seen: ResMut<Seen>) {
    let from = Vec3::new(0.0, 10.0, 0.0);
    let filter = QueryFilter::new().without_sensors();
    seen.0 = physics.ray_cast_filtered(from, Vec3::NEG_Y, 100.0, true, &filter);
}

#[test]
fn req_phys_016_a_system_of_the_game_casts_rays_through_the_resource() {
    let mut app = app_without_gravity();
    app.world_mut().init_resource::<Seen>();
    app.add_system_in(Phase::Update, look_down);
    let target = cube(&mut app, Vec3::ZERO, Quat::IDENTITY);
    steps(&mut app, 2);
    let seen = app.world().resource::<Seen>().0.clone();
    let seen = seen.expect("the system saw the box");
    assert_eq!(seen.entity, target);
    assert!(close(seen.normal, Vec3::Y), "{}", seen.normal);
}

// REQ-PHYS-019: queries find what is in their path, also among many colliders and while the
// simulation is paused.

#[test]
#[cfg_attr(miri, ignore = "builds thousands of colliders")]
fn req_phys_019_many_far_colliders_do_not_change_the_hit() {
    let mut app = app_without_gravity();
    for x in -30..30 {
        for z in -30..30 {
            let at = Vec3::new(x as f32 * 4.0 + 2.0, 0.0, z as f32 * 4.0 + 2.0);
            collider_at(&mut app, at, Collider::sphere(0.5));
        }
    }
    let target = cube(&mut app, Vec3::new(0.0, 3.0, 0.0), Quat::IDENTITY);
    steps(&mut app, 1);
    assert_eq!(counts(&app).1, 3601);

    let hit = physics(&app).ray_cast(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 100.0, true);
    assert_eq!(hit.map(|hit| hit.entity), Some(target));
    let ball = ColliderShape::sphere(0.25);
    let filter = QueryFilter::new();
    let from = Vec3::new(0.0, -5.0, 0.0);
    let hit = physics(&app).shape_cast(&ball, from, Quat::IDENTITY, Vec3::Y, 100.0, &filter);
    assert_eq!(hit.map(|hit| hit.entity), Some(target));
}

#[test]
fn req_phys_019_a_body_that_moved_is_found_where_it_is_after_the_step() {
    let mut app = app();
    let ball = app.world_mut().spawn((
        Transform::from_xyz(0.0, 20.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 60);
    let y = body_position(&app, ball).y;
    assert!(y < 16.0, "{y}");

    let from = Vec3::new(0.0, 100.0, 0.0);
    let hit = physics(&app).ray_cast(from, Vec3::NEG_Y, 200.0, true);
    let hit = hit.expect("the ray finds the ball");
    assert_eq!(hit.entity, ball);
    assert!((hit.point.y - (y + 0.5)).abs() < CLOSE, "{} {y}", hit.point);
}

fn pause(app: &mut App, paused: bool) {
    app.world_mut().resource_mut::<PhysicsConfig>().paused = paused;
}

#[test]
fn req_phys_019_queries_see_colliders_added_moved_and_removed_while_paused() {
    let mut app = app();
    let moved = cube(&mut app, Vec3::new(5.0, 0.0, 0.0), Quat::IDENTITY);
    let removed = cube(&mut app, Vec3::new(-5.0, 0.0, 0.0), Quat::IDENTITY);
    steps(&mut app, 1);
    pause(&mut app, true);

    let added = cube(&mut app, Vec3::new(0.0, -1.0, 0.0), Quat::IDENTITY);
    app.world_mut()
        .insert(moved, Transform::from_xyz(0.0, 0.0, 5.0));
    app.world_mut().despawn(removed);
    steps(&mut app, 1);

    assert_eq!(hit_from_above(&app, Vec3::ZERO), Some(added));
    assert_eq!(hit_from_above(&app, Vec3::new(0.0, 0.0, 5.0)), Some(moved));
    assert_eq!(hit_from_above(&app, Vec3::new(5.0, 0.0, 0.0)), None);
    assert_eq!(hit_from_above(&app, Vec3::new(-5.0, 0.0, 0.0)), None);
    let inside = Vec3::new(0.0, -0.5, 0.0);
    assert_eq!(physics(&app).point_intersections(inside), vec![added]);
    let ball = ColliderShape::sphere(0.5);
    let filter = QueryFilter::new();
    let from = Vec3::new(0.0, 5.0, 5.0);
    let hit = physics(&app).shape_cast(&ball, from, Quat::IDENTITY, Vec3::NEG_Y, 10.0, &filter);
    assert_eq!(hit.map(|hit| hit.entity), Some(moved));
}

/// Collisions that started, counted by a system of the game.
#[derive(Default)]
struct Started(usize);
resource!(Started);

fn count_started(
    mut events: vibe_core::ecs::EventReader<CollisionStarted>,
    mut started: ResMut<Started>,
) {
    started.0 += events.read().count();
}

#[test]
fn req_phys_019_the_simulation_goes_on_after_a_pause_with_new_colliders() {
    let mut app = app();
    app.world_mut().init_resource::<Started>();
    app.add_system_in(Phase::Update, count_started);
    steps(&mut app, 1);
    pause(&mut app, true);
    let ground = Collider::cuboid(5.0, 0.5, 5.0);
    collider_at(&mut app, Vec3::new(0.0, -0.5, 0.0), ground);
    let ball = app.world_mut().spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 5);
    assert_eq!(body_position(&app, ball).y, 1.0);

    pause(&mut app, false);
    steps(&mut app, 90);
    let y = body_position(&app, ball).y;
    assert!((y - 0.5).abs() < 0.05, "the ball rests on the ground: {y}");
    assert_eq!(app.world().resource::<Started>().0, 1);
}
