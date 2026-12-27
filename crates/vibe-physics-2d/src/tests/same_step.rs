//! The same step on every machine, in 2D (REQ-PHYS-044, criterion 4).
//!
//! As `crates/vibe-physics/tests/same_step.rs` for 3D: a scene is run, one number is made
//! from every bit of every place and turn after every step, and it is compared with the number that was
//! stored when the test was written, on a machine with an x86-64 processor.

use glam::{Quat, Vec2, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::character;
use super::{app, steps};
use crate::{Collider, RigidBodyType, Velocity};

/// What the two scenes leave behind, with the feature, on every machine.
const HEAP: u64 = 0x8433_84a4_539c_72dd;
const CHARACTER: u64 = 0xa7fb_891d_ef58_6581;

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
fn body(app: &mut App, number: u16, place: Vec2) -> Entity {
    let part = f32::from(number % 7) / 7.0;
    let collider = match number % 3 {
        0 => Collider::cuboid(0.2, 0.15 + 0.1 * part),
        1 => Collider::circle(0.18 + 0.05 * part),
        _ => Collider::capsule(0.15, 0.12 + 0.05 * part),
    };
    let turn = Quat::from_xyzw(0.0, 0.0, part - 0.4, 1.0).normalize();
    let transform = Transform::from_position(place.extend(0.0)).with_rotation(turn);
    let velocity = Velocity::new(Vec2::ZERO, 3.0 - 6.0 * part);
    app.world_mut()
        .spawn((transform, RigidBodyType::Dynamic, collider, velocity))
}

#[test]
fn req_phys_044_a_heap_in_the_plane_falls_the_same_on_every_machine() {
    let mut app = app();
    character::floor(&mut app);
    let mut bodies = Vec::new();
    for number in 0..60_u16 {
        let (column, row) = (number % 6, number / 6);
        let aside = f32::from(row % 3) * 0.07;
        let place = Vec2::new(f32::from(column) * 0.6 + aside, f32::from(row) * 0.7 + 0.5);
        bodies.push(body(&mut app, number, place));
    }
    let mut digest = Digest::new();
    digest.run(&mut app, &bodies, 300);
    // They fell and lie in a heap on the floor.
    let height = |&body: &Entity| app.world().get::<Transform>(body).map(|at| at.position.y);
    let heights: Vec<f32> = bodies.iter().filter_map(height).collect();
    let highest = heights.iter().copied().fold(0.0, f32::max);
    assert!(heights.iter().all(|&height| height > 0.1), "{heights:?}");
    assert!(highest < 4.0, "the highest is at {highest}");
    digest.is(HEAP, "the heap in 5 s");
}

#[test]
fn req_phys_044_a_character_in_the_plane_walks_the_same_on_every_machine() {
    let mut app = app();
    character::floor(&mut app);
    // A slope of about 23 degrees that rises towards +X.
    let slope = Quat::from_xyzw(0.0, 0.0, 0.2, 1.0).normalize();
    let ramp = Transform::from_position(Vec3::new(5.0, 1.44, 0.0)).with_rotation(slope);
    app.world_mut()
        .spawn((ramp, RigidBodyType::Static, Collider::cuboid(4.0, 0.1)));
    let walker = character::character(&mut app, Vec2::new(0.0, character::STANDING));
    steps(&mut app, 10);
    let mut digest = Digest::new();
    // Up the slope, a jump on it, and back down.
    character::walk(&mut app, walker, Vec2::new(3.0, 0.0));
    digest.run(&mut app, &[walker], 90);
    let on_slope = character::place(&app, walker);
    assert!(
        on_slope.y > character::STANDING + 1.0,
        "it is at {on_slope}"
    );
    character::jump(&mut app, walker);
    digest.run(&mut app, &[walker], 50);
    character::walk(&mut app, walker, Vec2::new(-4.0, 0.0));
    digest.run(&mut app, &[walker], 150);
    let end = character::place(&app, walker);
    assert!(
        end.x < -2.0 && (end.y - character::STANDING).abs() < 0.01,
        "it is at {end}"
    );
    digest.is(CHARACTER, "the character in 5 s");
}
