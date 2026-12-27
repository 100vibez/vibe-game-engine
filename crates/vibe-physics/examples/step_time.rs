//! How long a step of the physics takes, and what it leaves behind.
//!
//! A heap of 640 boxes, balls, capsules and cylinders falls on a floor for ten seconds. The
//! program prints the time of a step, and a number made from every bit of every place and
//! turn after 1, 2, 5 and 10 seconds: two machines that print the same numbers took the
//! same steps.
//!
//! ```bash
//! cargo run --release -p vibe-physics --example step_time
//! cargo run --release -p vibe-physics --example step_time --features same-on-every-machine
//! ```

use std::time::Instant;

use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, CorePlugin, FixedTime, Transform};
use vibe_physics::prelude::*;

/// The bodies of the heap along each axis.
const HEAP: (u16, u16, u16) = (8, 10, 8);

/// One body of the heap: its shape goes by its number.
fn body(app: &mut App, number: u16, place: Vec3) -> Entity {
    let part = f32::from(number % 7) / 7.0;
    let collider = match number % 4 {
        0 => Collider::cuboid(0.2, 0.15 + 0.1 * part, 0.2),
        1 => Collider::sphere(0.18 + 0.05 * part),
        2 => Collider::capsule(0.15, 0.12 + 0.05 * part),
        _ => Collider::cylinder(0.15, 0.15 + 0.05 * part),
    };
    // A turn from numbers that every machine divides alike, with no sine in it.
    let turn = Quat::from_xyzw(part - 0.4, 0.3, 0.5 - part, 1.0).normalize();
    let spin = Vec3::new(1.0 - part, 2.0 * part, part - 0.5) * 3.0;
    let transform = Transform::from_position(place).with_rotation(turn);
    let velocity = Velocity::new(Vec3::ZERO, spin);
    app.world_mut()
        .spawn((transform, RigidBodyType::Dynamic, collider, velocity))
}

/// A number made from every bit of every place and turn, in the order of `bodies`.
fn digest(app: &App, bodies: &[Entity]) -> u64 {
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    for &entity in bodies {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the body has a transform");
        let numbers = place
            .position
            .to_array()
            .into_iter()
            .chain(place.rotation.to_array());
        for number in numbers {
            digest = (digest ^ u64::from(number.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    digest
}

fn main() {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(60.0, 0.5, 60.0),
    ));
    let mut bodies = Vec::new();
    let (wide, high, deep) = HEAP;
    for number in 0..wide * high * deep {
        let (x, y, z) = (number % wide, number / (wide * deep), number / wide % deep);
        // Each layer stands a little aside of the one below, so the heap falls apart.
        let aside = f32::from(y % 3) * 0.07;
        let place = Vec3::new(
            f32::from(x) * 0.6 + aside,
            f32::from(y) * 0.7 + 0.5,
            f32::from(z) * 0.6,
        );
        bodies.push(body(&mut app, number, place));
    }
    let step = app.world().resource::<FixedTime>().step();
    let mut times = Vec::new();
    for count in 1..=600_u32 {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        let start = Instant::now();
        app.update();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        if [60, 120, 300, 600].contains(&count) {
            println!("after {:2} s: {:#018x}", count / 60, digest(&app, &bodies));
        }
    }
    let middle = |times: &[f64]| {
        let mut times = times.to_vec();
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let sum: f64 = times.iter().sum();
    println!(
        "a step: {:.3} ms in the middle of the first 5 s, {:.3} ms in the middle of all, {:.1} ms for all 600",
        middle(&times[..300]),
        middle(&times),
        sum
    );
}
