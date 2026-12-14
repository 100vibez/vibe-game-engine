//! What physics moves is drawn between its last two steps (REQ-PHYS-003, criterion 2).
//!
//! The tests run an app with frames of a given length and read what the renderer would draw.

use std::time::Duration;

use glam::Quat;
use vibe_core::ecs::{OrderedSystems, Query, Res, SystemOrder};
use vibe_core::{App, Clock, CorePlugin, Phase, Time};
use vibe_physics::prelude::*;
use vibe_renderer::{Camera, DirectionalLight, Material, Mesh, PointLight};

use super::super::{extract_scene_data, ExtractedSceneData};
use super::*;

mod cases;
mod pictures;

/// A frame of a display with 144 pictures in a second. The fixed step is 1/60 s.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 144);
/// Metres in a second.
const SPEED: f32 = 6.0;

/// An app with physics in which nothing falls.
fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vec3::ZERO),
    ));
    app
}

/// Runs one frame and gives what the renderer reads of it.
fn frame(app: &mut App, length: Duration) -> ExtractedSceneData {
    app.world_mut().resource_mut::<Clock>().set_frame(length);
    app.update();
    extract_scene_data(app.world_mut(), (1, 1))
}

/// Runs frames until `count` fixed steps have run in all of them, and one frame more, which
/// ends between two steps.
fn run_steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..count {
        frame(app, step);
    }
    frame(app, step / 4);
}

/// The world matrix that an entity with a mesh is drawn with.
fn drawn(scene: &ExtractedSceneData, entity: Entity) -> Mat4 {
    let found = scene.entities.iter().find(|drawn| drawn.entity == entity);
    found.expect("the entity is drawn").transform
}

fn position(matrix: Mat4) -> Vec3 {
    matrix.w_axis.truncate()
}

/// Where an entity is drawn on X in each of the next frames of 1/144 s.
fn drawn_x(app: &mut App, entity: Entity, frames: u32) -> Vec<f32> {
    let x = |app: &mut App| position(drawn(&frame(app, FRAME), entity)).x;
    (0..frames).map(|_| x(app)).collect()
}

/// How far a thing went from each frame to the next.
fn advances(places: &[f32]) -> Vec<f32> {
    places.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// Checks that each frame moved by what `speed` gives for 1/144 s.
fn assert_even(advances: &[f32], speed: f32) {
    let wanted = speed * FRAME.as_secs_f32();
    for advance in advances {
        let off = (advance - wanted).abs();
        assert!(off < 1e-3 * speed, "{wanted} in each frame: {advances:?}");
    }
}

fn transform(app: &App, entity: Entity) -> Transform {
    *app.world().get(entity).expect("the entity has a transform")
}

fn global(app: &App, entity: Entity) -> Mat4 {
    let global = app.world().get::<GlobalTransform>(entity);
    global.expect("the entity has a world transform").matrix()
}

/// What an entity needs to be drawn.
fn picture() -> (Mesh, Material) {
    (Mesh::cube(), Material::default())
}

/// A body that is drawn and goes along X.
fn mover(app: &mut App, kind: RigidBodyType) -> Entity {
    app.world_mut().spawn((
        Transform::default(),
        kind,
        Collider::sphere(0.5),
        Velocity::linear(Vec3::X * SPEED),
        picture(),
    ))
}

#[test]
fn req_phys_003_a_body_goes_the_same_way_in_each_frame_of_a_fast_display() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 2);

    let (mut drawn_places, mut simulated) = (Vec::new(), Vec::new());
    for _ in 0..145 {
        let scene = frame(&mut app, FRAME);
        drawn_places.push(position(drawn(&scene, body)).x);
        simulated.push(transform(&app, body).position.x);
    }

    assert_even(&advances(&drawn_places), SPEED);
    // The pose of the simulation, which was drawn before, stands still in most frames and
    // goes a whole step in the others.
    let step = SPEED / 60.0;
    let simulated = advances(&simulated);
    let still = simulated.iter().filter(|way| **way == 0.0).count();
    let whole = simulated.iter().filter(|way| (*way - step).abs() < 1e-3);
    assert_eq!(still + whole.count(), 144);
    assert!((83..=85).contains(&still), "{still} frames without a step");
    // What is drawn is behind the simulation, by one step at most.
    let last = drawn_places.last().expect("frames were drawn");
    let behind = transform(&app, body).position.x - last;
    assert!((0.0..=step + 1e-4).contains(&behind), "{behind} m behind");
}

#[test]
fn req_phys_003_the_way_is_even_at_every_rate_of_the_display() {
    // More steps than frames, as many, and more frames than steps.
    for rate in [30_u32, 50, 60, 90, 240] {
        let mut app = app();
        let body = mover(&mut app, RigidBodyType::Dynamic);
        run_steps(&mut app, 2);
        let length = Duration::from_secs(1) / rate;
        let places: Vec<f32> = (0..rate)
            .map(|_| position(drawn(&frame(&mut app, length), body)).x)
            .collect();
        let wanted = SPEED / rate as f32;
        for way in advances(&places) {
            assert!((way - wanted).abs() < 1e-3, "{way} of {wanted} at {rate}");
        }
    }
}

#[test]
fn req_phys_003_a_body_turns_by_the_same_angle_in_each_frame() {
    let mut app = app();
    let spin = 5.0;
    let scale = Vec3::new(1.0, 2.0, 3.0);
    let body = app.world_mut().spawn((
        Transform::from_xyz(1000.0, 0.0, 0.0).with_scale(scale),
        RigidBodyType::Dynamic,
        Velocity::new(Vec3::ZERO, Vec3::Y * spin),
        picture(),
    ));
    run_steps(&mut app, 2);

    // More than one turn, so the rotation passes the place where its quaternion changes sign.
    let mut before: Option<Quat> = None;
    for _ in 0..288 {
        let matrix = drawn(&frame(&mut app, FRAME), body);
        let (size, rotation, place) = matrix.to_scale_rotation_translation();
        if let Some(before) = before.replace(rotation) {
            let angle = before.angle_between(rotation);
            let wanted = spin * FRAME.as_secs_f32();
            assert!((angle - wanted).abs() < 3e-3, "{angle} of {wanted}");
        }
        assert_eq!(place, Vec3::new(1000.0, 0.0, 0.0));
        assert!(size.abs_diff_eq(scale, 1e-4), "{size}");
    }
}

#[test]
fn req_phys_003_what_is_under_a_body_goes_with_the_picture_of_the_body() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    app.world_mut()
        .insert(body, Velocity::new(Vec3::X * SPEED, Vec3::Y * 2.0));
    let world = app.world_mut();
    // A group without a transform moves nothing, and what is under it goes along.
    let group = world.spawn(Parent(body));
    let wheel = world.spawn((Transform::from_xyz(0.0, 0.0, 2.0), Parent(group), picture()));
    world.spawn((
        Transform::from_xyz(0.0, 3.0, 0.0),
        Parent(wheel),
        PointLight::new(Vec3::ONE, 5.0),
    ));
    world.spawn((
        Transform::from_xyz(0.0, 1.0, 5.0),
        Parent(body),
        Camera::default(),
    ));
    // A light without a transform keeps its own direction, also here.
    let down = Vec3::new(0.6, -0.8, 0.0);
    let sun = DirectionalLight::new(down, Vec3::ONE);
    app.world_mut().spawn((sun, Parent(body)));
    run_steps(&mut app, 2);

    let mut behind = 0;
    for _ in 0..30 {
        let scene = frame(&mut app, FRAME);
        let place = drawn(&scene, body);
        let at = |x, y, z| place.transform_point3(Vec3::new(x, y, z));
        let close = |a: Vec3, b: Vec3| assert!(a.abs_diff_eq(b, 1e-4), "{a} and {b}");
        close(position(drawn(&scene, wheel)), at(0.0, 0.0, 2.0));
        close(scene.lights.point[0].0, at(0.0, 3.0, 2.0));
        close(scene.camera.position, at(0.0, 1.0, 5.0));
        assert_eq!(scene.lights.directional[0].direction, down);
        // The body stands still in the picture of a camera that is on it.
        let seen = scene.camera.view * place;
        close(position(seen), Vec3::new(0.0, -1.0, -5.0));
        behind += u32::from(place != global(&app, body));
    }
    assert!(behind > 20, "the body was drawn between two steps");
}

#[test]
fn req_phys_003_a_camera_and_a_light_that_are_bodies_are_drawn_between_two_steps() {
    let mut app = app();
    let world = app.world_mut();
    let body = (
        Transform::default(),
        RigidBodyType::Dynamic,
        Velocity::linear(Vec3::X * SPEED),
    );
    world.spawn((body.clone(), Camera::default()));
    world.spawn((body, PointLight::new(Vec3::ONE, 5.0)));
    run_steps(&mut app, 2);

    let scenes: Vec<_> = (0..30).map(|_| frame(&mut app, FRAME)).collect();
    let camera: Vec<f32> = scenes.iter().map(|s| s.camera.position.x).collect();
    let light: Vec<f32> = scenes.iter().map(|s| s.lights.point[0].0.x).collect();
    assert_even(&advances(&camera), SPEED);
    assert_even(&advances(&light), SPEED);
}

/// The time that the targets of the tests of kinematic bodies are computed from.
#[derive(Default)]
struct Elapsed(f32);
vibe_core::resource!(Elapsed);

fn drive(
    time: Res<Time>,
    mut elapsed: vibe_core::ecs::ResMut<Elapsed>,
    mut bodies: Query<(&mut Transform, &RigidBodyType)>,
) {
    elapsed.0 += time.delta_secs();
    for (mut transform, kind) in &mut bodies {
        if matches!(kind, RigidBodyType::KinematicPositionBased) {
            transform.position.x = SPEED * elapsed.0;
        }
    }
}

/// An app with a body that `drive` moves in the phase given, and that is drawn.
fn driven(phase: Phase, system: OrderedSystems) -> (App, Entity) {
    let mut app = app();
    app.insert_resource(Elapsed::default());
    app.add_system_in(phase, system);
    let body = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::KinematicPositionBased,
        Collider::sphere(0.5),
        picture(),
    ));
    (app, body)
}

#[test]
fn req_phys_003_a_kinematic_body_moved_in_the_fixed_step_goes_evenly() {
    // Whether the system of the game runs before those of physics or after them.
    let orders: [fn() -> OrderedSystems; 2] = [
        || drive.before(sync_removed_bodies),
        || drive.after(sync_velocities_from_rapier),
    ];
    for order in orders {
        let (mut app, body) = driven(Phase::FixedStep, order());
        run_steps(&mut app, 3);
        assert_even(&advances(&drawn_x(&mut app, body, 60)), SPEED);
    }
}

#[test]
fn req_phys_003_a_kinematic_body_that_starts_to_move_does_not_go_back() {
    // Its `Transform` is ahead of the simulation between the first two steps of the motion.
    let (mut app, body) = driven(Phase::FixedStep, drive.after(sync_velocities_from_rapier));
    let places = drawn_x(&mut app, body, 30);
    assert!(
        advances(&places).iter().all(|way| *way >= 0.0),
        "{places:?}"
    );
    assert!(
        advances(&places).iter().all(|way| *way < 0.06),
        "{places:?}"
    );
}

#[test]
fn req_phys_003_a_body_that_is_moved_in_update_is_drawn_where_it_was_put() {
    let (mut app, body) = driven(Phase::Update, drive.chain());
    for _ in 0..60 {
        let scene = frame(&mut app, FRAME);
        assert_eq!(drawn(&scene, body), global(&app, body));
    }
}
