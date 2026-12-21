//! REQ-AUDIO-025, criteria 6 to 9: the variation of each step, a landing, the seeds and the
//! frames, and a character of the 2D physics.

use std::collections::HashSet;

use glam::Vec3;
use vibe_engine::audio::{step_seed, StepDraw};
use vibe_engine::prelude::*;
use vibe_engine::Footstep;

use crate::common::*;

/// A character that falls onto a plain floor from `height` metres, run until it has landed,
/// with the vertical speed that the controller wrote in each fixed step.
fn fall(height: f32) -> (App, Entity, Vec<f32>) {
    let mut app = world();
    floor(&mut app, None);
    let character = character(&mut app, Vec3::new(0.0, STANDING + height, 0.0));
    load(&mut app);
    let mut speeds = Vec::new();
    for _ in 0..600 {
        if taken_by(&app, character).iter().any(|step| step.landing) {
            break;
        }
        run(&mut app, 1);
        speeds.push(state(&app, character).vertical_speed);
    }
    assert!(
        taken_by(&app, character).iter().any(|step| step.landing),
        "it lands"
    );
    (app, character, speeds)
}

/// The factor that a step drew: its force over its base force and the weight of its foot.
fn factor(step: &Footstep) -> f32 {
    step.force / (step.base_force * step.foot.weight())
}

/// Criterion 6: the first 200 steps of a walk draw a delay, a factor and a gap within their
/// ranges, and no two draw the same three.
#[test]
fn req_audio_025_each_step_varies_from_its_seed() {
    // 200 steps are 140 m.
    let mut app = world();
    floor_between(&mut app, (-150.0, 150.0), None);
    let character = standing(&mut app, -100.0);
    load(&mut app);
    walk(&mut app, character, Vec3::X * 1.4);
    run_until(&mut app, (7000, 1), |app| {
        taken_by(app, character).len() >= 200
    });
    let steps = &taken_by(&app, character)[..200];
    let mut drawn = HashSet::new();
    for step in steps {
        assert!((0.0..=0.012).contains(&step.delay), "{step:?}");
        assert!((0.85..=1.1).contains(&factor(step)), "{step:?}");
        assert!((0.085..=0.125).contains(&step.gap), "{step:?}");
        let tuning = StepDraw::of(step.seed).tuning;
        let values = (
            step.delay.to_bits(),
            factor(step).to_bits(),
            step.gap.to_bits(),
        );
        assert!(drawn.insert((values, tuning)), "{step:?}");
    }
}

/// Criterion 7: a fall gives one landing on both feet in the fixed step in which the character
/// lands, the second foot 30 to 60 ms after the first, with a force from the downward speed
/// of the step before; from higher it is harder; the next walk starts half a stride on.
#[test]
fn req_audio_025_a_landing_sounds_both_feet_louder_from_higher() {
    let (mut app, character, speeds) = fall(0.5);
    let landing = taken_by(&app, character);
    assert_eq!(landing.len(), 2, "{landing:?}");
    let (first, second) = (landing[0], landing[1]);
    assert!(first.landing && second.landing);
    assert_eq!(first.step, second.step);
    assert!(state(&app, character).grounded);
    let before = speeds[speeds.len() - 2];
    let base = (-before / 3.0).clamp(0.5, 2.0);
    assert!((first.base_force - base).abs() < 1e-4, "{first:?} {before}");
    assert_eq!(second.base_force, first.base_force);
    assert!((0.0..=0.012).contains(&first.delay));
    assert!(
        (0.03..=0.0601).contains(&(second.delay - first.delay)),
        "{landing:?}"
    );

    let (high, ..) = fall(2.0);
    let higher = taken(&high)[0].base_force;
    assert!(
        higher >= 1.5 * first.base_force,
        "{higher} {}",
        first.base_force
    );

    let start = place(&app, character).x;
    walk(&mut app, character, Vec3::X * 1.4);
    run_until(&mut app, (120, 1), |app| {
        taken_by(app, character).len() >= 3
    });
    let walked = place(&app, character).x - start;
    assert!((walked - 0.35).abs() <= 1.4 * STEP + 1e-3, "{walked}");
}

/// A walk with a jump and its landing, run in frames of `steps` fixed steps.
fn walk_and_jump(steps: u32) -> (Entity, Vec<Footstep>) {
    let mut app = world();
    floor(&mut app, None);
    let character = standing(&mut app, 0.0);
    load(&mut app);
    walk(&mut app, character, Vec3::X * 1.4);
    run_frames(&mut app, 60 / steps, steps);
    jump(&mut app, character);
    run_frames(&mut app, 120 / steps, steps);
    (character, taken_by(&app, character))
}

/// Criterion 8: the seed of a step comes from the character, the fixed step and the index of
/// the step in it; frames of 1/30 s and of 1/60 s take the same steps.
#[test]
fn req_audio_025_the_steps_do_not_depend_on_the_frames() {
    let (character, at_60) = walk_and_jump(1);
    let (_, at_30) = walk_and_jump(2);
    assert!(at_60.iter().any(|step| step.landing), "{at_60:?}");
    assert_eq!(at_60, at_30);
    let mut index = 0;
    for (k, step) in at_60.iter().enumerate() {
        index = if k > 0 && at_60[k - 1].step == step.step {
            index + 1
        } else {
            0
        };
        assert_eq!(
            step.seed,
            step_seed(step.step, character, index),
            "{step:?}"
        );
    }
}

/// Criterion 9: a character of the 2D physics walks 20 steps in 10 s at 1.4 m/s, and a fall
/// of 0.5 m gives one landing.
#[cfg(feature = "physics-2d")]
#[test]
fn req_audio_025_a_2d_character_walks_and_lands() {
    use glam::Vec2;
    use vibe_physics_2d::{CharacterController, CharacterMotion, Collider, RigidBodyType};

    for height in [0.0, 0.5] {
        let mut app = world();
        app.add_plugin(vibe_physics_2d::PhysicsPlugin);
        app.world_mut().spawn((
            Transform::from_xyz(0.0, -0.5, 0.0),
            RigidBodyType::Static,
            Collider::cuboid(50.0, 0.5),
        ));
        let character = app.world_mut().spawn((
            Transform::from_xyz(-20.0, STANDING + height, 0.0),
            RigidBodyType::KinematicPositionBased,
            Collider::capsule(HALF_HEIGHT, RADIUS),
            CharacterController::default(),
            CharacterMotion::default(),
            vibe_engine::Footsteps::default(),
        ));
        load(&mut app);
        run(&mut app, 60);
        let landings = taken_by(&app, character)
            .iter()
            .filter(|step| step.landing)
            .count();
        assert_eq!(landings, if height > 0.0 { 2 } else { 0 }, "{height} m");
        if height > 0.0 {
            continue;
        }
        let mut motion = app.world_mut().get_mut::<CharacterMotion>(character);
        motion.as_mut().expect("a motion").walk = Vec2::X * 1.4;
        run(&mut app, 600);
        assert_eq!(taken_by(&app, character).len(), 20);
    }
}
