//! What is in the picture when the display draws more pictures than the physics steps
//! (issue #1614).
//!
//! The physics steps 60 times in a second. On a display with 120 or 144 pictures in a second
//! most pictures have no step, or every second one has none. What is drawn of the kart, and
//! the camera behind it, have to move in every picture, and by the same distance: a box that
//! stands still in one picture and jumps in the next shakes before a camera that does not.

use std::time::Duration;

use kart_track::game::Kart;
use kart_track::shown::{self, Shown};
use kart_track::{chase, kart};
use vibe_engine::core::{Clock, CorePlugin};
use vibe_engine::ecs::Commands;
use vibe_engine::physics::{PhysicsPlugin, VehicleDrive, Velocity};
use vibe_engine::prelude::*;

/// How fast the kart goes, in m/s: its top speed.
const SPEED: f32 = 22.0;

fn parts(mut commands: Commands) {
    shown::spawn(&mut commands);
}

/// The kart at its top speed on a flat ground, with what is drawn of it and the camera.
fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    let ground = Transform::from_xyz(0.0, -0.5, -1400.0);
    app.world_mut()
        .spawn((ground, Collider::cuboid(100.0, 0.5, 1500.0)));
    app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        kart::shell(),
        kart::mass(),
        kart::tune(),
        VehicleDrive::default(),
        Velocity::linear(Vec3::NEG_Z * SPEED),
        Kart::default(),
    ));
    app.world_mut()
        .spawn((Transform::default(), Camera::perspective(52.0, 0.1, 2000.0)));
    app.insert_resource(chase::Chase::default());
    app.add_startup_system(parts);
    app.add_system(shown::follow);
    app.add_system(chase::follow);
    app
}

/// Where the box, the first wheel and the camera are after a frame.
fn places(app: &mut App) -> [Vec3; 3] {
    let world = app.world_mut();
    let mut shown = world.query::<(&Shown, &Transform)>();
    let mut place_of = |wanted: Shown| {
        let mut parts = shown.iter(world);
        let part = parts.find(|(part, _)| **part == wanted);
        part.expect("the part is drawn").1.position
    };
    let (body, wheel) = (place_of(Shown::Body), place_of(Shown::Wheel(0)));
    let mut cameras = world.query::<(&Camera, &Transform)>();
    let camera = cameras.iter(world).next().expect("a camera").1.position;
    [body, wheel, camera]
}

/// Runs a second to settle, then a second in which every picture is looked at. Gives the
/// most and the least that the box and a wheel go in one picture, and the most that the box
/// moves against the camera from one picture to the next, all in metres.
fn a_second_of_pictures(rate: u32) -> ([f32; 2], [f32; 2], f32) {
    let mut app = app();
    let frame = Duration::from_secs(1) / rate;
    let picture = |app: &mut App| {
        app.world_mut().resource_mut::<Clock>().set_frame(frame);
        app.update();
        places(app)
    };
    let mut last = [Vec3::ZERO; 3];
    for _ in 0..rate {
        last = picture(&mut app);
    }
    let (mut body, mut wheel) = ([f32::MAX, 0.0_f32], [f32::MAX, 0.0_f32]);
    let mut against = 0.0_f32;
    for _ in 0..rate {
        let now = picture(&mut app);
        let went = |part: usize| (now[part] - last[part]).length();
        body = [body[0].min(went(0)), body[1].max(went(0))];
        wheel = [wheel[0].min(went(1)), wheel[1].max(went(1))];
        let to_camera = |places: &[Vec3; 3]| places[0] - places[2];
        against = against.max((to_camera(&now) - to_camera(&last)).length());
        last = now;
    }
    (body, wheel, against)
}

/// The box and a wheel go the same way in every picture, and the box stands before the
/// camera.
fn the_kart_is_steady_at(rate: u32) {
    let (body, wheel, against) = a_second_of_pictures(rate);
    // The way of one picture at the speed of the kart. It rolls without drive and loses a
    // little speed in two seconds.
    let even = SPEED / rate as f32;
    let near = |went: [f32; 2]| went[0] > 0.9 * even && went[1] < 1.1 * even;
    let seen = format!(
        "at {rate} pictures a second the box goes {body:?} m in a picture and a wheel \
         {wheel:?} m, even is {even} m; the box moves {against} m against the camera"
    );
    assert!(near(body) && near(wheel) && against < 0.001, "{seen}");
    println!("{seen}");
}

#[test]
fn at_120_pictures_a_second_the_kart_moves_in_every_picture() {
    the_kart_is_steady_at(120);
}

#[test]
fn at_144_pictures_a_second_the_kart_moves_in_every_picture() {
    the_kart_is_steady_at(144);
}

#[test]
fn at_60_pictures_a_second_the_kart_moves_in_every_picture() {
    the_kart_is_steady_at(60);
}
