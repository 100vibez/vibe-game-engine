//! The same step on every machine (REQ-PHYS-044, issue #1597).
//!
//! Each test runs a scene and makes one number from every bit of every place and turn after
//! every step. The number is compared with the one that was stored when the test was
//! written, on a machine with an x86-64 processor. A machine that rounds one digit of one
//! step another way gives another number.
//!
//! The scenes are set up with numbers that are written out. A sine of the machine's own
//! library in the set-up would already differ between two machines.
#![cfg(feature = "same-on-every-machine")]

mod character;
mod common;
mod kart;

use common::{app as new_app, steps};
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// What the three scenes leave behind, with the feature, on every machine.
const HEAP: u64 = 0x2fde_f78c_5d7e_955c;
const CHARACTER: u64 = 0xb4a2_8be6_0ed2_cbee;
const KART: u64 = 0xb521_4b73_e182_fa12;

/// A number made from every bit of the places and turns of entities, step after step.
struct Digest(u64);

impl Digest {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Takes in the places and turns that the entities have now, in their order.
    fn take(&mut self, app: &App, entities: &[Entity]) {
        for &entity in entities {
            let place = app.world().get::<Transform>(entity);
            let place = place.expect("the entity has a transform");
            let numbers = place.position.to_array();
            for number in numbers.into_iter().chain(place.rotation.to_array()) {
                self.0 = (self.0 ^ u64::from(number.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }

    /// Runs steps, and takes the entities in after each.
    fn run(&mut self, app: &mut App, entities: &[Entity], count: u32) {
        for _ in 0..count {
            steps(app, 1);
            self.take(app, entities);
        }
    }

    /// Fails when the number is not the stored one, and says the number that it is.
    fn is(&self, stored: u64, what: &str) {
        assert_eq!(self.0, stored, "{what}: the number is {:#018x}", self.0);
    }
}

/// One body of a heap: its shape, its turn and its spin go by its number.
fn body(app: &mut App, number: u16, place: Vec3) -> Entity {
    let part = f32::from(number % 7) / 7.0;
    let collider = match number % 4 {
        0 => Collider::cuboid(0.2, 0.15 + 0.1 * part, 0.2),
        1 => Collider::sphere(0.18 + 0.05 * part),
        2 => Collider::capsule(0.15, 0.12 + 0.05 * part),
        _ => Collider::cylinder(0.15, 0.15 + 0.05 * part),
    };
    let turn = Quat::from_xyzw(part - 0.4, 0.3, 0.5 - part, 1.0).normalize();
    let spin = Vec3::new(1.0 - part, 2.0 * part, part - 0.5) * 3.0;
    let transform = Transform::from_position(place).with_rotation(turn);
    let velocity = Velocity::new(Vec3::ZERO, spin);
    app.world_mut()
        .spawn((transform, RigidBodyType::Dynamic, collider, velocity))
}

// REQ-PHYS-044, criterion 1
#[test]
fn req_phys_044_a_heap_of_bodies_falls_the_same_on_every_machine() {
    let mut app = new_app();
    character::floor(&mut app);
    let mut bodies = Vec::new();
    for number in 0..96_u16 {
        let (x, y, z) = (number % 4, number / 16, number / 4 % 4);
        let aside = f32::from(y % 3) * 0.07;
        let place = Vec3::new(
            f32::from(x) * 0.6 + aside,
            f32::from(y) * 0.7 + 0.5,
            f32::from(z) * 0.6,
        );
        bodies.push(body(&mut app, number, place));
    }
    let mut digest = Digest::new();
    digest.run(&mut app, &bodies, 300);
    // They fell and lie in a heap on the floor.
    let height = |&body: &Entity| app.world().get::<Transform>(body).map(|at| at.position.y);
    let heights: Vec<f32> = bodies.iter().filter_map(height).collect();
    let highest = heights.iter().copied().fold(0.0, f32::max);
    assert!(heights.iter().all(|&height| height > 0.1), "{heights:?}");
    assert!(highest < 2.5, "the highest is at {highest}");
    digest.is(HEAP, "the heap in 5 s");
}

// REQ-PHYS-044, criterion 2
#[test]
fn req_phys_044_a_character_walks_the_same_on_every_machine() {
    let mut app = new_app();
    character::floor(&mut app);
    // A slope of about 23 degrees that rises towards +X, and a block to walk against.
    let slope = Quat::from_xyzw(0.0, 0.0, 0.2, 1.0).normalize();
    let ramp = Transform::from_xyz(5.0, 1.44, 0.0).with_rotation(slope);
    app.world_mut()
        .spawn((ramp, RigidBodyType::Static, Collider::cuboid(4.0, 0.1, 3.0)));
    character::block(
        &mut app,
        Vec3::new(-3.0, 0.5, 1.0),
        Vec3::new(0.5, 0.5, 0.5),
    );
    let walker = character::character(&mut app, Vec3::new(0.0, character::STANDING, 0.0));
    steps(&mut app, 10);
    let mut digest = Digest::new();
    // Up the slope, a jump on it, back down and against the block.
    character::walk(&mut app, walker, Vec3::new(3.0, 0.0, 0.4));
    digest.run(&mut app, &[walker], 90);
    let on_slope = character::place(&app, walker);
    assert!(
        on_slope.y > character::STANDING + 1.0,
        "it is at {on_slope}"
    );
    character::jump(&mut app, walker);
    digest.run(&mut app, &[walker], 50);
    character::walk(&mut app, walker, Vec3::new(-4.0, 0.0, 0.3));
    digest.run(&mut app, &[walker], 150);
    // Back on the floor, past the block that it slid along.
    let end = character::place(&app, walker);
    assert!(
        end.x < -2.0 && (end.y - character::STANDING).abs() < 0.01,
        "it is at {end}"
    );
    digest.is(CHARACTER, "the character in 5 s");
}

// REQ-PHYS-044, criterion 3
#[test]
fn req_phys_044_a_kart_drives_the_same_on_every_machine() {
    let mut app = new_app();
    kart::road(&mut app, Vec3::ZERO);
    let driven = kart::kart(&mut app, Vec3::new(0.0, 0.02, 0.0));
    let wheel = |steer: f32, drive: f32, brake: f32| WheelDrive {
        steer,
        drive,
        brake,
        grip: 1.0,
    };
    // Away from rest, a bend to the left, a bend to the right with the brake.
    kart::ask(
        &mut app,
        driven,
        wheel(0.0, 0.0, 0.0),
        wheel(0.0, 665.0, 0.0),
    );
    let mut digest = Digest::new();
    digest.run(&mut app, &[driven], 120);
    kart::ask(
        &mut app,
        driven,
        wheel(0.21, 0.0, 0.0),
        wheel(0.0, 400.0, 0.0),
    );
    digest.run(&mut app, &[driven], 100);
    kart::ask(
        &mut app,
        driven,
        wheel(-0.33, 0.0, 300.0),
        wheel(0.0, 0.0, 300.0),
    );
    digest.run(&mut app, &[driven], 80);
    // It drove away, slid through two bends and is on its wheels.
    let at = app
        .world()
        .get::<Transform>(driven)
        .expect("the kart is there");
    let level = Vec3::new(at.position.x, 0.0, at.position.z).length();
    assert!(
        level > 25.0 && at.position.y.abs() < 0.1,
        "it is at {}",
        at.position
    );
    assert!(
        (at.rotation * Vec3::Y).y > 0.9,
        "it leans: {}",
        at.rotation * Vec3::Y
    );
    digest.is(KART, "the kart in 5 s");
}
