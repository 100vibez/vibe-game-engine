//! REQ-AUDIO-025, criteria 1 to 5: the cadence of a walk, what counts, the feet, the force,
//! and no step in the air.

use glam::{Quat, Vec2, Vec3};
use vibe_engine::physics::{Collider, RigidBodyType};
use vibe_engine::prelude::*;
use vibe_engine::{Foot, Footstep, Footsteps};

use crate::common::*;

/// A character that stands on a plain floor, after the controller settled it.
fn on_a_floor(stride: f32) -> (App, Entity) {
    let mut app = world();
    floor(&mut app, None);
    let character = standing(&mut app, 0.0);
    app.world_mut()
        .insert(character, Footsteps::with_stride(stride));
    load(&mut app);
    run(&mut app, 10);
    (app, character)
}

/// The steps of a walk at `speed` m/s along x for `seconds`, each with the place of the
/// character after its fixed step and the horizontal speed that it moved in that step.
fn walked(stride: f32, speed: f32, seconds: f32) -> (Vec<(Footstep, f32, f32)>, f32) {
    let (mut app, character) = on_a_floor(stride);
    let start = place(&app, character).x;
    walk(&mut app, character, Vec3::X * speed);
    let mut steps = Vec::new();
    for _ in 0..(seconds / STEP).round() as u32 {
        let before = taken_by(&app, character).len();
        let was = place(&app, character);
        run(&mut app, 1);
        let now = place(&app, character);
        let moved = Vec2::new(now.x - was.x, now.z - was.z).length() / STEP;
        let x = now.x - start;
        let new = taken_by(&app, character)[before..].to_vec();
        steps.extend(new.into_iter().map(|step| (step, x, moved)));
    }
    (steps, start)
}

/// Criterion 1: 20 steps in 10 s at 1.4 m/s, 40 at 2.8, the first after half a stride and
/// each later one a stride after the one before; a stride of 1.4 m gives 10.
#[test]
fn req_audio_025_steps_come_at_the_cadence_of_the_speed() {
    for (stride, speed, count) in [(0.7, 1.4, 20), (0.7, 2.8, 40), (1.4, 1.4, 10)] {
        let (steps, _) = walked(stride, speed, 10.0);
        assert_eq!(steps.len(), count, "{stride} m at {speed} m/s");
        let within = speed * STEP + 1e-3;
        assert!(
            (steps[0].1 - stride / 2.0).abs() <= within,
            "{}",
            steps[0].1
        );
        for pair in steps.windows(2) {
            assert!((pair[1].1 - pair[0].1 - stride).abs() <= within, "{pair:?}");
        }
    }
}

/// Runs `count` fixed steps, one a frame, and gives for each whether the character stood on
/// the ground after it and the steps taken in it.
fn steps_with_state(app: &mut App, character: Entity, count: u32) -> Vec<(bool, Vec<Footstep>)> {
    (0..count)
        .map(|_| {
            let before = taken_by(app, character).len();
            run(app, 1);
            let state = state(app, character);
            let on_ground = state.grounded && !state.sliding;
            (on_ground, taken_by(app, character)[before..].to_vec())
        })
        .collect()
}

/// A static ramp, 10 m long along x and 10 m wide, that rises towards +x by `degrees`, its top
/// at height zero at x = 1.
fn ramp(app: &mut App, degrees: f32) {
    let angle = degrees.to_radians();
    let centre = Vec3::new(
        1.0 + 5.0 * angle.cos() + 0.1 * angle.sin(),
        5.0 * angle.sin() - 0.1 * angle.cos(),
        0.0,
    );
    let transform = Transform::from_position(centre).with_rotation(Quat::from_rotation_z(angle));
    app.world_mut().spawn((
        transform,
        RigidBodyType::Static,
        Collider::cuboid(5.0, 0.1, 5.0),
    ));
}

/// Where the centre of a character is that stands `along` metres up a ramp of `degrees`.
fn on_ramp(degrees: f32, along: f32) -> Vec3 {
    let angle = degrees.to_radians();
    let on = Vec3::new(1.0 + along * angle.cos(), along * angle.sin(), 0.0);
    on + Vec3::new(-angle.sin(), angle.cos(), 0.0) * (RADIUS + 0.02) + Vec3::Y * HALF_HEIGHT
}

/// Criterion 2: standing still and walking into a wall take no step; down a slope of 30° the
/// horizontal distance moved counts.
#[test]
fn req_audio_025_only_the_distance_moved_counts() {
    let (mut app, character) = on_a_floor(0.7);
    run(&mut app, 600);
    assert!(taken_by(&app, character).is_empty(), "standing still");

    let (mut app, character) = on_a_floor(0.7);
    let wall = Vec3::new(RADIUS + 0.52, 1.0, 0.0);
    app.world_mut().spawn((
        Transform::from_position(wall),
        RigidBodyType::Static,
        Collider::cuboid(0.5, 1.0, 5.0),
    ));
    run(&mut app, 10);
    let start = place(&app, character).x;
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 600);
    assert!((place(&app, character).x - start).abs() < 0.05);
    assert!(taken_by(&app, character).is_empty(), "against a wall");

    let mut app = world();
    ramp(&mut app, 30.0);
    let character = crate::common::character(&mut app, on_ramp(30.0, 8.0));
    load(&mut app);
    run(&mut app, 10);
    let start = place(&app, character);
    walk(&mut app, character, Vec3::NEG_X * 1.4);
    let walked = steps_with_state(&mut app, character, 180);
    assert!(
        walked.iter().all(|(on_ground, _)| *on_ground),
        "it stays on the ramp"
    );
    let moved = Vec2::new(
        place(&app, character).x - start.x,
        place(&app, character).z - start.z,
    );
    let expected = ((moved.length() - 0.35) / 0.7).floor() as usize + 1;
    assert_eq!(
        taken_by(&app, character).len(),
        expected,
        "{} m",
        moved.length()
    );
}

/// Criterion 3: walking steps alternate; a landing puts down the next foot, then the other,
/// and the next walking step is on the foot after the landing's second.
#[test]
fn req_audio_025_the_feet_alternate() {
    let (mut app, character) = on_a_floor(0.7);
    walk(&mut app, character, Vec3::X * 1.4);
    run_until(&mut app, (300, 1), |app| {
        taken_by(app, character).len() >= 3
    });
    jump(&mut app, character);
    run_until(&mut app, (300, 1), |app| {
        taken_by(app, character).iter().any(|step| step.landing)
    });
    run_until(&mut app, (300, 1), |app| {
        taken_by(app, character).len() >= 6
    });
    let steps = taken_by(&app, character);
    let kinds: Vec<(bool, Foot)> = steps.iter().map(|step| (step.landing, step.foot)).collect();
    let (first, second) = (Foot::First, Foot::Second);
    assert_eq!(
        kinds[..6],
        [
            (false, first),
            (false, second),
            (false, first),
            (true, second),
            (true, first),
            (false, second),
        ],
    );
}

/// Criterion 4: the base force of a walk is its speed over 1.4 m/s, from 0.5 to 2.
#[test]
fn req_audio_025_the_force_grows_with_the_speed() {
    for (speed, base) in [(0.7, 0.5), (1.4, 1.0), (2.8, 2.0), (4.2, 2.0)] {
        let (steps, _) = walked(0.7, speed, 3.0);
        assert!(!steps.is_empty(), "{speed} m/s");
        // The force follows the speed that the character moved in the fixed step of the step,
        // which the controller now and then makes a little less than it was asked.
        for (step, _, moved) in &steps {
            let expected = (moved / 1.4).clamp(0.5, 2.0);
            assert!(
                (step.base_force - expected).abs() < 1e-3,
                "{moved} m/s: {step:?}"
            );
        }
        let forces = steps.iter().map(|(step, ..)| step.base_force).collect();
        assert!((median(forces) - base).abs() < 1e-3, "{speed} m/s");
    }
}

/// The fixed steps in the air of `walked`: from the first off the ground to the first on
/// the ground after it.
fn in_the_air(walked: &[(bool, Vec<Footstep>)]) -> std::ops::Range<usize> {
    let off = |(on_ground, _): &&(bool, Vec<Footstep>)| !on_ground;
    let left = walked
        .iter()
        .position(|step| off(&step))
        .expect("it leaves the ground");
    let after = walked[left..].iter().position(|step| !off(&step));
    left..left + after.expect("it lands")
}

/// Criterion 5: no walking step in a jump, in a slide down a slope too steep, or in a fall
/// off a ledge; the landing is the only step of a jump.
#[test]
fn req_audio_025_no_step_in_the_air() {
    let (mut app, character) = on_a_floor(0.7);
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 30);
    jump(&mut app, character);
    let flight = steps_with_state(&mut app, character, 120);
    let air = in_the_air(&flight);
    assert!(flight[air.clone()]
        .iter()
        .all(|(_, steps)| steps.is_empty()));
    let landing = &flight[air.end].1;
    assert_eq!(landing.len(), 2);
    assert!(landing.iter().all(|step| step.landing), "{landing:?}");

    let mut app = world();
    ramp(&mut app, 60.0);
    let character = crate::common::character(&mut app, on_ramp(60.0, 6.0));
    load(&mut app);
    let slid = steps_with_state(&mut app, character, 60);
    assert!(slid.iter().all(|(_, steps)| steps.is_empty()), "sliding");
    assert!(state(&app, character).sliding);

    let mut app = world();
    floor_between(&mut app, (-50.0, 1.0), None);
    app.world_mut().spawn((
        Transform::from_xyz(25.5, -3.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(24.5, 0.5, 50.0),
    ));
    let character = standing(&mut app, 0.0);
    load(&mut app);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::X * 1.4);
    let walked = steps_with_state(&mut app, character, 180);
    let air = in_the_air(&walked);
    assert!(
        walked[air.clone()]
            .iter()
            .all(|(_, steps)| steps.is_empty()),
        "falling"
    );
    assert!(walked[air.end].1.iter().all(|step| step.landing));
}

/// A suspended character keeps the state that the controller wrote last, and takes no step
/// until it is active again (REQ-CORE-028).
#[test]
fn a_suspended_character_takes_no_step() {
    let (mut app, character) = on_a_floor(0.7);
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 60);
    let walked = taken_by(&app, character).len();
    app.world_mut().set_active(character, false);
    run(&mut app, 60);
    assert_eq!(taken_by(&app, character).len(), walked, "suspended");
    app.world_mut().set_active(character, true);
    run(&mut app, 60);
    assert_eq!(taken_by(&app, character).len(), walked + 2, "active again");
}
