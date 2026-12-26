//! REQ-PHYS-033. Compare displacements at completed fixed steps, including steps
//! that share a frame. The game writes only the deck target and the player's input.

mod character;
mod common;
#[path = "character_platform/landing.rs"]
mod landing;
#[path = "character_platform/route.rs"]
mod route;

use character::*;
use common::*;
use glam::Vec3;
use std::time::Duration;
use vibe_core::ecs::{Entity, Query, Res, ResMut, SystemOrder};
use vibe_core::{App, Clock, FixedTime, Phase, PhysicsSystems, Transform};
use vibe_physics::prelude::*;

const ORIGIN: Vec3 = Vec3::new(0.0, 3.0, 0.0);
const HEIGHT: f32 = 0.1 + STANDING;
const EPS: f32 = 0.0001;
const AXES: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Z,
    Vec3::NEG_Z,
    Vec3::Y,
    Vec3::NEG_Y,
];

struct Ride {
    app: App,
    deck: Entity,
    rider: Entity,
    dt: f32,
}

fn ride(hz: usize, half: f32, start: f32) -> Ride {
    setup(hz, half, start, RigidBodyType::KinematicPositionBased)
}

fn setup(hz: usize, half: f32, start: f32, kind: RigidBodyType) -> Ride {
    let mut rig = spawn(hz, half, start, kind);
    steps(&mut rig.app, 30);
    rig
}

fn spawn(hz: usize, half: f32, start: f32, kind: RigidBodyType) -> Ride {
    let mut app = app();
    let step = Duration::from_secs_f64(1.0 / hz as f64);
    app.world_mut().resource_mut::<FixedTime>().set_step(step);
    let deck = app.world_mut().spawn((
        Transform::from_position(ORIGIN),
        kind,
        Collider::cuboid(half, 0.1, half),
    ));
    let rider = character(&mut app, ORIGIN + Vec3::new(start, HEIGHT, 0.0));

    Ride {
        app,
        deck,
        rider,
        dt: step.as_secs_f32(),
    }
}

fn on_deck(state: CharacterState, deck: Entity, relative: Vec3) {
    assert!(state.grounded && !state.sliding, "{state:?} {relative}");
    assert_eq!(state.ground, Some(deck));
    assert_eq!(state.vertical_speed, 0.0);
    assert!((relative.y - HEIGHT).abs() <= 0.001, "{relative}");
}

fn velocity(state: CharacterState, moved: Vec3, dt: f32) {
    assert!(
        (state.velocity - moved / dt).length() <= 0.01,
        "{state:?} {moved}"
    );
}

impl Ride {
    fn at(&self) -> Vec3 {
        collider_position(&self.app, self.rider)
    }

    fn deck_at(&self) -> Vec3 {
        collider_position(&self.app, self.deck)
    }

    fn state(&self) -> CharacterState {
        state(&self.app, self.rider)
    }

    fn step(&mut self, speed: Vec3) -> Vec3 {
        let start = self.at();
        let target = self.deck_at() + speed * self.dt;
        self.app
            .world_mut()
            .get_mut::<Transform>(self.deck)
            .expect("deck")
            .position = target;
        steps(&mut self.app, 1);
        assert!(self.deck_at().distance(target) <= EPS);
        for id in [self.rider, self.deck] {
            let at = body_position(&self.app, id);
            assert!(place(&self.app, id).distance(at) <= EPS);
            assert!(collider_position(&self.app, id).distance(at) <= EPS);
        }
        let moved = self.at() - start;
        velocity(self.state(), moved, self.dt);
        moved
    }

    fn check_walk(&mut self, speed: Vec3, input: Vec3) {
        walk(&mut self.app, self.rider, input);
        let before = self.deck_at();
        let moved = self.step(speed);
        let relative = moved - (self.deck_at() - before);
        let wanted = input.with_y(0.0) * self.dt;
        assert!(relative.y.abs() <= EPS, "{relative}");
        assert!(
            relative.with_y(0.0).distance(wanted) <= 0.05 * wanted.length(),
            "walk {wanted}, deck speed {speed}, relative {relative}"
        );
        on_deck(self.state(), self.deck, self.at() - self.deck_at());
    }
}

#[test]
fn req_phys_033_walking_on_a_stopped_deck_matches_static_ground() {
    for hz in [60, 120] {
        for speed in [0.4, 1.0] {
            let start = -speed / 2.0;
            let mut deck = ride(hz, 1.0, start);
            let mut fixed = setup(hz, 1.0, start, RigidBodyType::Static);
            walk(&mut fixed.app, fixed.rider, Vec3::X * speed);
            for _ in 0..hz {
                deck.check_walk(Vec3::ZERO, Vec3::X * speed);
                let control = fixed.step(Vec3::ZERO);
                assert!(
                    control.with_y(0.0).distance(Vec3::X * speed * fixed.dt)
                        <= 0.05 * speed * fixed.dt
                );
                on_deck(fixed.state(), fixed.deck, fixed.at() - fixed.deck_at());
                assert!(deck.at().distance(fixed.at()) < 0.001);
            }
        }
    }
}

fn walk_along_each_axis(hz: usize, speed: f32) {
    for axis in AXES {
        let mut rig = ride(hz, speed.max(1.0), -speed / 2.0);
        for _ in 0..hz {
            rig.check_walk(axis, Vec3::new(speed, 5.0, 0.0));
        }
    }
}

#[test]
fn req_phys_033_walking_is_relative_even_at_reversal_or_zero_world_speed() {
    for hz in [60, 120] {
        for speed in [0.4, 1.0, 4.0] {
            walk_along_each_axis(hz, speed);
        }
        let mut rig = ride(hz, 5.0, -1.5);
        for axis in [Vec3::X, Vec3::ZERO, Vec3::NEG_X] {
            for _ in 0..hz {
                rig.check_walk(axis, Vec3::X);
            }
        }
    }
}

fn jump_path(hz: usize, speed: Vec3, input: Vec3, ceiling: bool) -> Vec<Vec3> {
    let mut rig = ride(hz, 4.0, 0.0);
    if ceiling {
        let centre = rig.at() + Vec3::Y * 1.5;
        block(&mut rig.app, centre, Vec3::new(4.0, 0.1, 4.0));
    }
    rig.step(speed);
    let start = rig.at();
    walk(&mut rig.app, rig.rider, input);
    let mut flight = Vec::new();
    for i in 0..2 * hz {
        if i == 0 || (i == 5 && speed != Vec3::ZERO) {
            jump(&mut rig.app, rig.rider);
        }
        let moved = rig.step(speed);
        assert!(
            !rig.app
                .world()
                .get::<CharacterMotion>(rig.rider)
                .expect("motion")
                .jump
        );
        if rig.state().grounded {
            assert!(i > 5);
            on_deck(rig.state(), rig.deck, rig.at() - rig.deck_at());
            walk(&mut rig.app, rig.rider, Vec3::ZERO);
            assert!(rig.step(-speed).distance(-speed * rig.dt) <= EPS);
            return flight;
        }
        assert_eq!(rig.state().ground, None);
        // The slide can nudge a blocked capsule along the contact normal.
        if ceiling {
            assert!((rig.at() - start).with_y(0.0).length() <= 0.001);
        } else {
            assert!(moved.with_y(0.0).distance(input * rig.dt) <= EPS, "{moved}");
        }
        flight.push(rig.at() - start);
    }
    panic!("missed the deck")
}

#[test]
fn req_phys_033_jump_detaches_before_carry_and_lands_at_the_new_height() {
    for hz in [60, 120] {
        for input in [Vec3::ZERO, Vec3::X] {
            let fixed = jump_path(hz, Vec3::ZERO, input, false);
            for speed in [Vec3::X, Vec3::Y, Vec3::NEG_Y] {
                let flight = jump_path(hz, speed, input, false);
                let peak = flight.iter().map(|p| p.y).fold(0.0, f32::max);
                assert!((peak - 1.0).abs() <= 0.01, "{peak}");
                assert!(
                    flight
                        .iter()
                        .zip(&fixed)
                        .all(|(a, b)| a.distance(*b) <= EPS),
                    "{speed}"
                );
            }
        }
    }
}

#[test]
fn req_phys_033_ceiling_stops_a_jump_and_the_lift_fits_a_low_gap() {
    for hz in [60, 120] {
        let flight = jump_path(hz, Vec3::X, Vec3::ZERO, true);
        let apex = flight.iter().map(|p| p.y).fold(0.0, f32::max);
        assert!((0.45..=0.50).contains(&apex), "{apex}");
        let mut rig = ride(hz, 1.0, 0.0);
        block(
            &mut rig.app,
            Vec3::new(0.0, 6.05, 0.0),
            Vec3::new(2.0, 0.1, 2.0),
        );
        for _ in 0..hz {
            let moved = rig.step(Vec3::Y);
            assert!((moved.y - rig.dt).abs() <= EPS);
            on_deck(rig.state(), rig.deck, rig.at() - rig.deck_at());
        }
        assert!(rig.step(Vec3::ZERO).length() <= EPS);
        assert!(rig.at().y + 0.9 <= 5.95);
    }
}

#[test]
fn req_phys_033_removing_the_deck_starts_the_fall_at_once() {
    for hz in [60, 120] {
        let mut rig = ride(hz, 1.0, 0.0);
        rig.step(Vec3::X);
        let start = rig.at();
        rig.app.world_mut().despawn(rig.deck);
        steps(&mut rig.app, 1);
        let moved = rig.at() - start;
        assert!(moved.y < 0.0 && moved.x.abs() <= EPS);
        assert!(!rig.state().grounded && rig.state().ground.is_none());
        assert!(rig.state().vertical_speed < 0.0);
        velocity(rig.state(), moved, rig.dt);
    }
}

#[test]
fn req_phys_033_a_moving_sensor_cannot_carry_the_character() {
    for hz in [60, 120] {
        let mut rig = spawn(hz, 1.0, 0.0, RigidBodyType::KinematicPositionBased);
        rig.app
            .world_mut()
            .insert(rig.deck, Collider::cuboid(1.0, 0.1, 1.0).sensor());
        steps(&mut rig.app, 1);
        for _ in 0..hz {
            let moved = rig.step(Vec3::X);
            assert!(moved.y < 0.0 && moved.x.abs() <= EPS);
            assert!(!rig.state().grounded && rig.state().ground.is_none());
        }
    }
}

fn wall(rig: &mut Ride) {
    // Wall starts at x=0.8, above the deck. A sensor before it is ignored.
    block(
        &mut rig.app,
        Vec3::new(0.9, 4.2, 0.0),
        Vec3::new(0.1, 1.0, 5.0),
    );
    rig.app.world_mut().spawn((
        Transform::from_xyz(0.4, 3.8, 0.0),
        Collider::cuboid(0.01, 0.7, 5.0).sensor(),
    ));
}

#[test]
fn req_phys_033_wall_blocks_carry_but_preserves_the_tangent() {
    for hz in [60, 120] {
        for speed in [Vec3::X, Vec3::new(0.8, 0.0, 0.6)] {
            let mut rig = ride(hz, 3.0, 0.0);
            wall(&mut rig);
            let tangent = speed.z * rig.dt;
            let bound = if tangent == 0.0 { EPS } else { 0.05 * tangent };
            for _ in 0..hz {
                let moved = rig.step(speed);
                assert!((moved.z - tangent).abs() <= bound, "{moved}");
                assert!(rig.at().x <= 0.481);
                on_deck(rig.state(), rig.deck, rig.at() - rig.deck_at());
            }
            assert!((rig.at().x - 0.48).abs() <= 0.001);
            assert!(rig.step(-speed).distance(-speed * rig.dt) <= EPS);
        }
    }
}

#[test]
fn req_phys_033_walk_from_a_fixed_landing_to_a_stopped_deck() {
    for hz in [60, 120] {
        let mut rig = spawn(hz, 1.0, -1.5, RigidBodyType::KinematicPositionBased);
        let fixed = block(
            &mut rig.app,
            Vec3::new(-2.0, 3.0, 0.0),
            Vec3::new(1.0, 0.1, 1.0),
        );
        steps(&mut rig.app, 30);
        assert_eq!(rig.state().ground, Some(fixed));
        walk(&mut rig.app, rig.rider, Vec3::X);
        let mut crossed = false;
        for _ in 0..hz {
            let moved = rig.step(Vec3::ZERO);
            assert!(moved.distance(Vec3::X * rig.dt) <= 0.05 * rig.dt, "{moved}");
            assert!(rig.state().grounded);
            if rig.state().ground == Some(rig.deck) {
                crossed = true;
            } else {
                assert!(!crossed && rig.state().ground == Some(fixed));
            }
        }
        assert!(crossed);
        rig.check_walk(Vec3::X, Vec3::X);
    }
}

fn drop_to_floor(hz: usize, blocked: bool, fixed: bool) -> f32 {
    let mut rig = if fixed {
        setup(hz, 1.0, 0.0, RigidBodyType::Static)
    } else {
        ride(hz, 1.0, 0.0)
    };
    let floor = block(
        &mut rig.app,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(10.0, 0.1, 10.0),
    );
    let speed = if blocked {
        Vec3::X
    } else if fixed {
        Vec3::ZERO
    } else {
        Vec3::Z
    };
    if blocked {
        wall(&mut rig);
    }
    let walk_speed = if blocked { 0.0 } else { 2.0 };
    walk(&mut rig.app, rig.rider, Vec3::X * walk_speed);
    follow_until_landing(rig, floor, speed, walk_speed, hz)
}

// Independent cast against the actual completed poses. The deck is a box
// with a horizontal top. A hit from above at its rim counts as support.
fn still_over_deck(rig: &Ride) -> bool {
    use vibe_physics::advanced::rapier3d::parry::query::{cast_shapes, ShapeCastOptions};
    let deck = collider(&rig.app, rig.deck);
    let rider = collider(&rig.app, rig.rider);
    let mut lifted = *rider.position();
    lifted.translation.y += 0.02;
    let options = ShapeCastOptions {
        target_distance: 0.02,
        max_time_of_impact: 0.32,
        stop_at_penetration: false,
        ..ShapeCastOptions::default()
    };
    cast_shapes(
        deck.position(),
        Vec3::ZERO,
        deck.shape(),
        &lifted,
        Vec3::NEG_Y,
        rider.shape(),
        options,
    )
    .expect("box and capsule")
    .is_some()
}

fn follow_until_landing(
    mut rig: Ride,
    floor: Entity,
    speed: Vec3,
    walk_speed: f32,
    hz: usize,
) -> f32 {
    let mut lost = None;
    for _ in 0..3 * hz {
        let travel = if lost.is_some() && speed.z != 0.0 {
            -speed
        } else {
            speed
        };
        let moved = rig.step(travel);
        let relative = (rig.at() - rig.deck_at()).x.abs();
        // Where the shape only grazes the side of the deck, the cast can say that it is on it.
        // The contact is as steep as a wall there, and holds no character.
        if (relative - (1.0 + RADIUS + 0.02)).abs() > 0.0005 {
            assert_eq!(
                rig.state().ground == Some(rig.deck),
                still_over_deck(&rig),
                "x={relative}"
            );
        }
        if let Some(edge) = lost {
            assert!(moved.z.abs() <= EPS);
            if walk_speed == 0.0 {
                // Still touching the wall. Bound total drift from the skin.
                assert!((rig.at().x - 0.48).abs() <= 0.001);
            } else {
                assert!((moved.x - walk_speed * rig.dt).abs() <= EPS);
            }
            if rig.state().grounded {
                assert_eq!(rig.state().ground, Some(floor));
                assert!((rig.at().y - 1.0 - HEIGHT).abs() <= 0.001);
                return edge;
            }
            assert!(moved.y < 0.0 && rig.state().ground.is_none());
        } else if rig.state().grounded {
            assert_eq!(rig.state().ground, Some(rig.deck));
            assert!(relative <= 1.0 + RADIUS + 0.021);
        } else {
            assert!(relative > 1.0 + RADIUS && relative < 1.36, "{relative}");
            assert!(rig.state().ground.is_none());
            assert!((moved.z - speed.z * rig.dt).abs() <= EPS);
            lost = Some(relative);
        }
    }
    panic!("did not fall and land")
}

#[test]
fn req_phys_033_a_partial_overhang_supports_until_the_shape_leaves() {
    for hz in [60, 120] {
        let edge = drop_to_floor(hz, false, true);
        let moving = drop_to_floor(hz, false, false);
        assert!((edge - moving).abs() < EPS);
        drop_to_floor(hz, true, false);
    }
}
