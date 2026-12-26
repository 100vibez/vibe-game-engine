//! A character walks at the wanted velocity, slides along walls, and climbs steps and
//! slopes up to its limits (REQ-PHYS-020, REQ-PHYS-021).

mod character;
mod common;

use std::time::Duration;

use character::*;
use common::*;
use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{App, FixedTime, StepPoses, Transform};
use vibe_physics::prelude::*;

// --- REQ-PHYS-020 ---

#[test]
fn req_phys_020_a_character_walks_on_flat_ground_at_the_wanted_velocity() {
    let (mut app, character) = standing();
    let start = place(&app, character);
    walk(&mut app, character, Vec3::new(4.0, 0.0, 0.0));

    let path = track(&mut app, character, 60);

    let moved = path[59] - start;
    assert!((moved.x - 4.0).abs() < 0.04, "{moved}");
    assert!(moved.z.abs() < 1.0e-3, "{moved}");
    for at in &path {
        assert!((at.y - STANDING).abs() < 0.01, "{at}");
    }
    let state = state(&app, character);
    assert!(state.grounded);
    assert!(
        state.velocity.abs_diff_eq(Vec3::new(4.0, 0.0, 0.0), 0.01),
        "{state:?}"
    );
}

#[test]
fn req_phys_020_the_vertical_part_of_the_wanted_velocity_is_not_used() {
    let (mut app, character) = standing();
    walk(&mut app, character, Vec3::new(0.0, 5.0, 0.0));

    let path = track(&mut app, character, 30);

    for at in &path {
        assert!(at.abs_diff_eq(Vec3::new(0.0, STANDING, 0.0), 0.01), "{at}");
    }
}

/// A wall whose face towards the origin is at x = 2.
fn wall(app: &mut vibe_core::App) {
    block(app, Vec3::new(2.5, 2.0, 0.0), Vec3::new(0.5, 2.0, 20.0));
}

#[test]
fn req_phys_020_a_wall_stops_a_character_at_its_skin() {
    let (mut app, character) = standing();
    wall(&mut app);
    walk(&mut app, character, Vec3::new(4.0, 0.0, 0.0));

    let path = track(&mut app, character, 120);

    let stop = 2.0 - RADIUS - 0.02;
    for at in &path {
        assert!(at.x <= stop + 1.0e-3, "{at}");
    }
    let last = path[119];
    assert!((last.x - stop).abs() < 0.01, "{last}");
    assert!((last.y - STANDING).abs() < 0.01, "{last}");
}

/// Criterion 9: a character that walks into a wall of 100 m at a slant keeps its skin to it, to
/// a millimetre, all along it. The wall is a box, and a mesh of two triangles.
#[test]
fn req_phys_020_a_character_keeps_its_skin_along_a_wall_of_100_metres() {
    let corners = [(-1.0, -50.0), (99.0, -50.0), (99.0, 50.0), (-1.0, 50.0)];
    let vertices = corners.map(|(y, z)| Vec3::new(2.0, y, z)).to_vec();
    let indices = vec![[0, 2, 1], [0, 3, 2]];
    let mesh = Collider::new(ColliderShape::TriMesh { vertices, indices });
    let slab = Collider::cuboid(0.5, 50.0, 50.0);
    for (name, at, wall) in [
        ("box", Vec3::new(2.5, 49.0, 0.0), slab),
        ("mesh", Vec3::ZERO, mesh),
    ] {
        let mut app = app();
        block(&mut app, Vec3::NEG_Y * 0.5, Vec3::new(50.0, 0.5, 50.0));
        collider_at(&mut app, at, wall);
        let character = character(&mut app, Vec3::new(1.5, STANDING, -45.0));
        walk(&mut app, character, Vec3::new(2.0, 0.0, 6.0));

        let path = track(&mut app, character, 840);

        let stop = 2.0 - RADIUS - SKIN;
        let along = &path[60..];
        let most = along.iter().map(|at| at.x).fold(f32::MIN, f32::max);
        let least = along.iter().map(|at| at.x).fold(f32::MAX, f32::min);
        println!(
            "{name}: from {} to {} of the skin",
            least - stop,
            most - stop
        );
        assert!(most <= stop + 1.0e-3, "{name}: {} m too far", most - stop);
        assert!(least >= stop - 1.0e-2, "{name}: {} m away", stop - least);
        assert!(path[839].z > 35.0, "{name}: it slides on, {}", path[839]);
    }
}

#[test]
fn req_phys_020_a_character_slides_along_a_wall_with_the_part_along_it() {
    let (mut app, character) = standing();
    wall(&mut app);
    walk(&mut app, character, Vec3::new(3.0, 0.0, 3.0));

    let path = track(&mut app, character, 120);

    // After the first second it touches the wall, and goes on along it.
    let along = path[119].z - path[59].z;
    assert!((along - 3.0).abs() < 0.15, "{along}");
    assert!(path[119].x <= 2.0 - RADIUS, "{}", path[119]);
}

#[test]
fn req_phys_020_a_walking_character_is_drawn_between_two_steps() {
    let (mut app, character) = standing();
    walk(&mut app, character, Vec3::new(3.0, 0.0, 0.0));
    steps(&mut app, 2);
    let before = place(&app, character);
    steps(&mut app, 1);

    let world = app.world();
    let transform = *world.get::<Transform>(character).expect("a transform");
    let poses = world.resource::<StepPoses>();
    let halfway = poses.drawn(character, &transform, 0.5);

    let step = world.resource::<FixedTime>().step().as_secs_f32();
    let expected = before + Vec3::new(1.5 * step, 0.0, 0.0);
    let halfway = halfway.expect("the character is drawn between its poses");
    assert!(
        halfway.position.abs_diff_eq(expected, 1.0e-4),
        "{halfway:?}"
    );
}

// --- REQ-PHYS-021 ---

/// How high a character that walks 2 m/s for two seconds towards a step of this height,
/// 1 m away, ends up over the floor, and how far it got.
fn after_a_step_of(height: f32) -> Vec3 {
    let (mut app, character) = standing();
    block(
        &mut app,
        Vec3::new(1.0 + 2.5, height / 2.0, 0.0),
        Vec3::new(2.5, height / 2.0, 5.0),
    );
    walk(&mut app, character, Vec3::new(2.0, 0.0, 0.0));
    steps(&mut app, 120);
    place(&app, character) - Vec3::new(0.0, STANDING, 0.0)
}

#[test]
fn req_phys_021_a_character_climbs_a_step_lower_than_its_limit() {
    for height in [0.1, 0.2, 0.28] {
        let end = after_a_step_of(height);
        assert!((end.y - height).abs() < 0.01, "{height}: {end}");
        assert!(end.x > 3.5, "{height}: {end}");
    }
}

/// As [`standing`], in a world with `rate` steps in a second.
fn standing_at(rate: f32) -> (App, Entity) {
    let mut app = common::app();
    let step = Duration::from_secs_f32(1.0 / rate);
    app.world_mut().resource_mut::<FixedTime>().set_step(step);
    character::floor(&mut app);
    let character = character::character(&mut app, Vec3::new(0.0, STANDING, 0.0));
    steps(&mut app, 10);
    (app, character)
}

/// How far a character that walks at `speed` has risen, after its middle is over the rim of a
/// step of this height. The world makes `rate` steps in a second.
fn slowly_up_a_step_of(height: f32, speed: f32, rate: f32) -> f32 {
    let (mut app, character) = standing_at(rate);
    let near = RADIUS + 0.025 + 2.5;
    block(
        &mut app,
        Vec3::new(near, height / 2.0, 0.0),
        Vec3::new(2.5, height / 2.0, 5.0),
    );
    walk(&mut app, character, Vec3::new(speed, 0.0, 0.0));
    // Over its rim it has to go on by its radius.
    steps(&mut app, (0.35 / speed * rate) as u32);
    place(&app, character).y - STANDING
}

// The way in one step of the simulation decides: 0.02 mm at the least of these.
#[test]
fn req_phys_021_a_character_that_walks_slowly_climbs_a_step() {
    for (speed, rate) in [(0.002, 60.0), (0.005, 60.0), (0.03, 60.0), (0.005, 240.0)] {
        for height in [0.1, 0.28] {
            let up = slowly_up_a_step_of(height, speed, rate);
            assert!(
                (up - height).abs() < 0.01,
                "{speed} m/s, {rate} steps, {height} m: {up}"
            );
        }
    }
}

#[test]
fn req_phys_021_a_character_that_walks_slowly_is_stopped_by_a_higher_step() {
    for (speed, rate) in [(0.002, 60.0), (0.005, 60.0), (0.03, 60.0), (0.005, 240.0)] {
        for height in [0.32, 2.5] {
            let up = slowly_up_a_step_of(height, speed, rate);
            assert!(
                up.abs() < 0.01,
                "{speed} m/s, {rate} steps, {height} m: {up}"
            );
        }
    }
}

#[test]
fn req_phys_021_a_character_does_not_climb_a_step_higher_than_its_limit() {
    for height in [0.32, 0.5] {
        let end = after_a_step_of(height);
        assert!(end.y.abs() < 0.01, "{height}: {end}");
        assert!(end.x < 1.0 - RADIUS, "{height}: {end}");
    }
}

#[test]
fn req_phys_021_a_character_walks_up_and_down_stairs() {
    // Ten steps 0.18 m high and 0.28 m deep, as in a building, then a landing.
    let (mut app, character) = standing();
    for step in 0..10 {
        let height = 0.18 * (step + 1) as f32;
        let x = 1.0 + 0.28 * step as f32 + 2.5;
        block(
            &mut app,
            Vec3::new(x, height / 2.0, 0.0),
            Vec3::new(2.5, height / 2.0, 5.0),
        );
    }
    walk(&mut app, character, Vec3::new(1.5, 0.0, 0.0));

    let up = track(&mut app, character, 180);

    let top = up[179];
    assert!((top.y - STANDING - 1.8).abs() < 0.01, "{top}");
    assert!(top.x > 4.0, "{top}");

    // Down again: the snap keeps it on each step, so it does not fall from one to the next.
    walk(&mut app, character, Vec3::new(-1.5, 0.0, 0.0));
    let mut grounded = Vec::new();
    for _ in 0..180 {
        steps(&mut app, 1);
        grounded.push(state(&app, character).grounded);
    }
    assert!((place(&app, character).y - STANDING).abs() < 0.01);
    assert!(grounded.iter().all(|&on| on), "{grounded:?}");
}

/// How high a character that walks 3 m/s up a ramp for three seconds gets.
fn rise_on_a_ramp_of(degrees: f32) -> f32 {
    let (mut app, character) = standing();
    ramp(&mut app, degrees);
    walk(&mut app, character, Vec3::new(3.0, 0.0, 0.0));
    steps(&mut app, 180);
    place(&app, character).y - STANDING
}

#[test]
fn req_phys_021_a_character_walks_up_a_slope_below_its_limit() {
    for degrees in [20.0, 40.0] {
        let rise = rise_on_a_ramp_of(degrees);
        assert!(rise > 2.0, "{degrees}: {rise}");
    }
}

#[test]
fn req_phys_021_a_character_does_not_walk_up_a_slope_above_its_limit() {
    for degrees in [50.0, 60.0] {
        let rise = rise_on_a_ramp_of(degrees);
        assert!(rise < 0.15, "{degrees}: {rise}");
    }
}

/// A character put onto a ramp, 3 m along it, and left alone for half a second: how far
/// it went down in that time, and its state.
fn left_on_a_ramp_of(degrees: f32) -> (f32, CharacterState) {
    let mut app = app();
    floor(&mut app);
    ramp(&mut app, degrees);
    let character = character(&mut app, on_ramp(degrees, 3.0));
    steps(&mut app, 10);
    let start = place(&app, character).y;
    steps(&mut app, 30);
    (place(&app, character).y - start, state(&app, character))
}

#[test]
fn req_phys_021_a_character_stands_on_a_slope_below_its_limit() {
    let (fall, state) = left_on_a_ramp_of(30.0);
    assert!(fall.abs() < 0.01, "{fall}");
    assert!(state.grounded && !state.sliding, "{state:?}");
}

#[test]
fn req_phys_021_a_character_slides_down_a_slope_above_its_limit() {
    let (fall, state) = left_on_a_ramp_of(60.0);
    assert!(fall < -0.5, "{fall}");
    assert!(!state.grounded && state.sliding, "{state:?}");
}

#[test]
fn req_phys_020_a_character_is_given_its_motion_and_its_state() {
    let mut app = app();
    floor(&mut app);
    let character = app.world_mut().spawn((
        Transform::from_xyz(0.0, STANDING, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        CharacterController::default(),
    ));

    steps(&mut app, 2);

    let motion = app.world().get::<CharacterMotion>(character).copied();
    assert_eq!(motion, Some(CharacterMotion::default()));
    assert!(state(&app, character).grounded);
}

#[test]
fn req_phys_020_a_controller_without_a_body_kinematic_by_position_moves_nothing() {
    let mut app = app_without_gravity();
    floor(&mut app);
    let at = Vec3::new(0.0, STANDING, 0.0);
    let dynamic = app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::Dynamic,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        CharacterController::default(),
        CharacterMotion::walking(Vec3::X),
    ));
    let without_collider = app.world_mut().spawn((
        Transform::from_position(at + Vec3::Z * 3.0),
        RigidBodyType::KinematicPositionBased,
        CharacterController::default(),
        CharacterMotion::walking(Vec3::X),
    ));

    steps(&mut app, 30);

    for entity in [dynamic, without_collider] {
        assert!(app.world().get::<CharacterState>(entity).is_none());
        assert_eq!(place(&app, entity).x, 0.0);
    }
}
