//! The load of a wheel fades before the steepest ground, and with it all that the wheel
//! does there (REQ-PHYS-042, criterion 19; issue #1712).

mod common;
mod kart;
mod walls;

use common::*;
use glam::{Quat, Vec3};
use kart::*;
use vibe_core::{App, FixedTime, Transform};
use vibe_physics::prelude::*;
use walls::*;

/// The steepest ground of the kart, and where its fade begins, in degrees.
const STEEPEST: f32 = 60.0;
const WHOLE: f32 = 57.0;

/// What part of its load a wheel has on ground of `degrees`, for the kart.
fn part(degrees: f32) -> f32 {
    let cosine = |degrees: f32| degrees.to_radians().cos();
    let part = (cosine(degrees) - cosine(STEEPEST)) / (cosine(WHOLE) - cosine(STEEPEST));
    part.clamp(0.0, 1.0)
}

/// The length of a fixed step, in s.
fn step(app: &App) -> f32 {
    app.world().resource::<FixedTime>().step().as_secs_f32()
}

/// The largest load of a wheel in the first step of a kart with `tune` whose wheels on the
/// right touch ground that is tilted by `degrees` against the kart, at their place of rest.
fn load_on_a_tilt(degrees: f32, tune: Vehicle) -> f32 {
    let mut app = app();
    let turn = degrees.to_radians();
    // The face goes through the point of the ball that is nearest to it.
    let normal = Vec3::new(-turn.sin(), turn.cos(), 0.0);
    let touched = Vec3::new(0.61, 0.3, 0.0) - normal * 0.3;
    tilted_road(&mut app, touched, Quat::from_rotation_z(turn));
    steps(&mut app, 1);
    let entity = kart_with(&mut app, Transform::IDENTITY, tune);
    steps(&mut app, 1);
    let wheels = &state(&app, entity).wheels;
    wheels.iter().fold(0.0, |most, wheel| most.max(wheel.load))
}

#[test]
fn req_phys_042_the_load_of_a_wheel_fades_before_the_steepest_ground() {
    // The steepest ground of the kart is 60 degrees. Up to 57 a wheel has its whole load.
    let whole = load_on_a_tilt(57.0, tune());
    assert!(whole > REST_LOAD, "at 57 degrees {whole} N");
    let before = load_on_a_tilt(56.0, tune());
    assert!(
        (before - whole).abs() < 0.03 * whole,
        "{before} N and {whole} N"
    );
    // Half way through the last three degrees it has about half of it.
    let half = load_on_a_tilt(58.5, tune());
    assert!(
        (half - 0.5 * whole).abs() < 0.1 * whole,
        "{half} N of {whole}"
    );
    // Just under the limit and just over it there is next to nothing either way: a face
    // that rounding takes in one step and refuses in the next does not shake the kart.
    for degrees in [59.9, 59.99, 60.0, 60.01, 60.1] {
        let load = load_on_a_tilt(degrees, tune());
        assert!(
            load < 0.05 * whole,
            "at {degrees} degrees {load} N of {whole}"
        );
    }
}

#[test]
fn req_phys_042_the_fade_follows_the_steepest_ground_of_the_tune() {
    // A tune whose steepest ground is 30 degrees: whole to 27, half at 28.5, nothing at 30.
    let tuned = || Vehicle {
        steepest_ground: 30.0,
        ..tune()
    };
    let whole = load_on_a_tilt(27.0, tuned());
    assert!(whole > REST_LOAD, "at 27 degrees {whole} N");
    let half = load_on_a_tilt(28.5, tuned());
    assert!(
        (half - 0.5 * whole).abs() < 0.1 * whole,
        "{half} N of {whole}"
    );
    for degrees in [29.9, 29.99, 30.0, 30.01, 31.0] {
        let load = load_on_a_tilt(degrees, tuned());
        assert!(
            load < 0.05 * whole,
            "at {degrees} degrees {load} N of {whole}"
        );
    }
}

#[test]
fn req_phys_042_a_tune_for_level_ground_alone_takes_no_wall() {
    // With a steepest ground of nothing, or of so little that its cosine is one, the fade
    // has no width. Level ground still carries the kart, and nothing else does: not the top
    // edge of a low wall beside the wheels, and not a slope of 30 degrees.
    for steepest_ground in [0.0, 0.01] {
        let tuned = |tune: Vehicle| Vehicle {
            steepest_ground,
            ..tune
        };
        let seen = beside_a_wall(strip(0.0, 0.12, true), tuned(wide()), 3.0, 60);
        let told = format!("steepest ground {steepest_ground}: {seen:?}");
        assert_eq!(seen.on_the_road, 60, "{told}");
        assert!(seen.most < 1.5 * REST_LOAD, "{told}");
        assert!(seen.height.0 < 2.0e-3, "{told}");
        let load = load_on_a_tilt(30.0, tuned(tune()));
        assert!(load == 0.0, "steepest ground {steepest_ground}: {load} N");
    }
}

/// What a bank of `degrees` gives the kart in its first step, when the kart comes down at
/// `speed` with a wheel at the end of its bump, 5 mm in the bank, and no road: the force on
/// the body, in N, and the loads that the front and the rear wheel on the right report. The
/// bank begins at `start` along z: from 0 only the front one is over it, from 10 both.
fn at_the_end_of_the_bump(start: f32, degrees: f32, speed: f32) -> (f32, [f32; 2]) {
    turning_at_the_end_of_the_bump(start, degrees, speed, 0.0)
}

/// The same for a kart whose nose goes up at `turning` rad/s.
fn turning_at_the_end_of_the_bump(
    start: f32,
    degrees: f32,
    speed: f32,
    turning: f32,
) -> (f32, [f32; 2]) {
    let mut app = app();
    let through = nearest_to_the_tyre(degrees, 0.365, 0.295);
    app.world_mut()
        .spawn((Transform::IDENTITY, bank_from(start, degrees, through)));
    steps(&mut app, 1);
    let entity = kart(&mut app, Vec3::ZERO);
    let falling = Vec3::NEG_Y * speed;
    let mut velocity = Velocity::linear(falling);
    velocity.angular = Vec3::X * turning;
    app.world_mut().insert(entity, velocity);
    steps(&mut app, 1);
    let step = step(&app);
    let alone = falling + Vec3::NEG_Y * G * step;
    let force = (body(&app, entity).linvel() - alone).length() * MASS / step;
    let wheels = &state(&app, entity).wheels;
    (force, [wheels[1].load, wheels[3].load])
}

#[test]
fn req_phys_042_the_end_of_the_bump_fades_with_the_load() {
    // The stop at the end of the bump is a part of what a wheel carries. Coming down at
    // 3 m/s onto a bank, and at rest on it, the whole of what the bank gives the body fades
    // as the load of the spring does: the stop, and the tyre along the bank.
    for speed in [3.0, 0.0] {
        let (whole, [load, _]) = at_the_end_of_the_bump(0.0, 57.0, speed);
        assert!(load > 4.0 * REST_LOAD, "at {speed} m/s: {load} N at 57");
        let (half, [half_load, _]) = at_the_end_of_the_bump(0.0, 58.5, speed);
        let told = format!("at {speed} m/s and 58.5 degrees: {half} N of {whole}");
        assert!((half - 0.5 * whole).abs() < 0.1 * whole, "{told}");
        assert!((half_load - 0.5 * load).abs() < 0.1 * load, "{told}");
        for degrees in [59.9, 59.99, 60.0, 60.001, 60.1] {
            let (force, [reported, _]) = at_the_end_of_the_bump(0.0, degrees, speed);
            let told = format!("at {speed} m/s and {degrees} degrees: {force} N of {whole}");
            assert!(force < 0.05 * whole, "{told}");
            assert!(
                reported < 0.05 * load,
                "{told}: the wheel reports {reported}"
            );
        }
    }
}

#[test]
fn req_phys_042_two_wheels_that_come_straight_down_fade_together() {
    // Both wheels on the right meet the bank, and the kart comes straight down or is at
    // rest. Each stop gives way by itself, and the two stop one body: so each gives a
    // little more of what it gives on whole ground than one alone would, and here never
    // more than two that share one stop can, which for the part p that the ground carries
    // is 2p / (1 + p). It falls with every tenth of a degree, to next to nothing on both
    // sides of the limit. That bound is of this landing: a kart that comes down turning
    // gives one of the wheels more of it.
    let tenths = (571..600).map(|tenth| tenth as f32 / 10.0);
    let angles: Vec<f32> = tenths.chain([59.99, 60.0, 60.001]).collect();
    for speed in [3.0, 0.0] {
        let (whole, loads) = at_the_end_of_the_bump(10.0, 57.0, speed);
        let mut before = (whole, loads);
        for &degrees in &angles {
            let (force, reported) = at_the_end_of_the_bump(10.0, degrees, speed);
            let told = format!(
                "at {speed} m/s and {degrees} degrees: {force} N of {whole}, the wheels \
                 report {reported:?} of {loads:?}"
            );
            let most = 2.0 * part(degrees) / (1.0 + part(degrees)) + 0.01;
            assert!(force <= before.0 && force <= most * whole, "{told}");
            for wheel in 0..2 {
                let (now, last) = (reported[wheel], before.1[wheel]);
                assert!(now <= last && now <= most * loads[wheel], "{told}");
            }
            assert!(degrees < 59.95 || force < 0.01 * whole, "{told}");
            before = (force, reported);
        }
    }
}

#[test]
fn req_phys_042_a_landing_that_turns_loads_one_wheel_more_and_fades_as_well() {
    // The nose goes up at 1 rad/s while the kart comes down at 3 m/s on both wheels of a
    // side. The front wheel then has three quarters of its load at 58.5 degrees, more than
    // the bound of a straight landing. What the body gets still falls to nothing, and so
    // does the load of each wheel.
    let landing = |degrees| turning_at_the_end_of_the_bump(10.0, degrees, 3.0, 1.0);
    let (whole, loads) = landing(57.0);
    let front = landing(58.5).1[0] / loads[0];
    assert!((front - 0.75).abs() < 0.02, "at 58.5 degrees: {front}");
    let mut before = whole;
    for degrees in [57.5, 58.0, 58.5, 59.0, 59.5, 59.9, 59.99, 60.0, 60.001] {
        let (force, reported) = landing(degrees);
        let told = format!("at {degrees} degrees: {force} N of {whole}, {reported:?} of {loads:?}");
        assert!(force <= before, "{told}");
        if degrees > 59.95 {
            assert!(force < 0.01 * whole, "{told}");
            assert!(
                reported[0] < 0.02 * loads[0] && reported[1] < 0.02 * loads[1],
                "{told}"
            );
        }
        before = force;
    }
}

/// The same on a bank that can move: a plate of 1000 kg that does not fall by itself and
/// cannot turn, its top where the bank was, under the front wheel on the right alone.
/// Returns what the kart got and what the plate got in the first step, in N·s.
fn on_a_bank_that_moves(degrees: f32) -> (Vec3, Vec3) {
    let mut app = app();
    let turn = degrees.to_radians();
    let (x, y) = nearest_to_the_tyre(degrees, 0.365, 0.295);
    let (along, out) = (
        Vec3::new(turn.cos(), turn.sin(), 0.0),
        Vec3::new(-turn.sin(), turn.cos(), 0.0),
    );
    // The top is 0.6 m wide and begins 0.02 m before the nearest point, clear of the shell.
    let centre = Vec3::new(x, y, -5.25) + along * 0.28 - out * 0.05;
    let plate = app.world_mut().spawn((
        Transform::from_position(centre).with_rotation(Quat::from_rotation_z(turn)),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.3, 0.05, 5.1),
        BodyMass::new(1000.0, Vec3::splat(1000.0)),
        GravityScale(0.0),
        LockedAxes::rotation_locked(),
    ));
    steps(&mut app, 1);
    let entity = kart(&mut app, Vec3::ZERO);
    let falling = Vec3::NEG_Y * 3.0;
    app.world_mut().insert(entity, Velocity::linear(falling));
    steps(&mut app, 1);
    let alone = falling + Vec3::NEG_Y * G * step(&app);
    let kart = (body(&app, entity).linvel() - alone) * MASS;
    (kart, body(&app, plate).linvel() * 1000.0)
}

#[test]
fn req_phys_042_a_bank_that_moves_is_pushed_back_with_what_fades() {
    let (whole, back) = on_a_bank_that_moves(57.0);
    assert!(whole.length() > 50.0, "at 57 degrees {whole} N·s");
    assert!((whole + back).length() < 0.01 * whole.length(), "{back}");
    for degrees in [58.5, 59.9, 59.99, 60.0, 60.001] {
        let (kart, plate) = on_a_bank_that_moves(degrees);
        let told = format!("at {degrees} degrees: the kart {kart}, the plate {plate} N·s");
        assert!((kart + plate).length() < 0.01 * whole.length(), "{told}");
        let due = part(degrees) * whole.length();
        assert!(
            (plate.length() - due).abs() < 0.1 * whole.length(),
            "{told}"
        );
        assert!(
            degrees < 59.0 || plate.length() < 0.05 * whole.length(),
            "{told}"
        );
    }
}

/// A kart at rest on a road, with a bank of `degrees` beside it that takes the tyre of the
/// front wheel on the right 10 mm before the road does. Returns what that wheel did in the
/// first step, whether it reports the bank as its ground, and how high the body and how
/// loaded its least loaded wheel are after a second.
fn on_a_bank_over_a_road(degrees: f32) -> (WheelState, bool, f32, f32) {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let through = nearest_to_the_tyre(degrees, 0.31, 0.3);
    let bank = app
        .world_mut()
        .spawn((Transform::IDENTITY, bank(degrees, through)));
    steps(&mut app, 1);
    let entity = kart(&mut app, Vec3::ZERO);
    steps(&mut app, 1);
    let wheel = state(&app, entity).wheels[1];
    steps(&mut app, 59);
    let wheels = &state(&app, entity).wheels;
    let least = wheels
        .iter()
        .fold(f32::MAX, |least, wheel| least.min(wheel.load));
    let height = body_position(&app, entity).y;
    (wheel, wheel.ground == Some(bank), height, least)
}

#[test]
fn req_phys_042_the_road_under_a_fading_bank_carries_the_rest() {
    // On the bank alone the spring is 10 mm shorter than on the road: 586 N. What the bank
    // does not carry, the road under it does: the wheel never stands on next to nothing
    // with a road under it, and what it carries goes from one to the other without a jump.
    let on_the_bank = REST_LOAD + 0.01 * 12_000.0;
    let mut heights = Vec::new();
    for degrees in [
        56.0, 57.0, 58.0, 58.5, 58.6, 59.0, 59.9, 59.99, 60.0, 60.001, 61.0,
    ] {
        let (wheel, on_bank, height, least) = on_a_bank_over_a_road(degrees);
        let from_bank = part(degrees) * on_the_bank;
        let from_road = (1.0 - part(degrees)) * REST_LOAD;
        let (load, due) = (wheel.load, from_bank + from_road);
        let told = format!("at {degrees} degrees: {load} N, due {due}");
        assert!((load - due).abs() < 0.02 * REST_LOAD, "{told}");
        // It names the one that gives it more, in N, and tells of its travel there: at 58.6
        // degrees the bank carries less than half of its load and still more than the road.
        assert_eq!(on_bank, from_bank > from_road, "{told}");
        let travel = if on_bank { 0.01 } else { 0.0 };
        assert!((wheel.travel - travel).abs() < 1.0e-3, "{told}: {wheel:?}");
        assert!(least > 0.8 * REST_LOAD, "{told}: after a second {least} N");
        if degrees > 59.95 {
            heights.push(height);
        }
    }
    // Across the limit the kart stands at the same height.
    let (low, high) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), at| {
            (low.min(*at), high.max(*at))
        });
    assert!(high - low < 2.0e-4, "the kart stands at {heights:?}");
}
