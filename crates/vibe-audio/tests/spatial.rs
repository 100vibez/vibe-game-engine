//! REQ-AUDIO-003: a sound placed in the world is heard from the listener, quieter with
//! distance and from its side, and follows the world transforms of each frame.

mod common;

use std::f32::consts::FRAC_PI_2;

use common::*;
use glam::{Quat, Vec3};
use vibe_audio::{
    channel_gains, distance_gain, heard, pan_of, AudioListener, AudioSource, Heard, Rolloff,
};
use vibe_core::{GlobalTransform, Transform};

const EPSILON: f32 = 1e-6;

#[test]
fn req_audio_003_full_loudness_within_the_min_distance() {
    for rolloff in [Rolloff::Inverse, Rolloff::Linear] {
        assert_eq!(distance_gain(rolloff, 2.0, 100.0, 0.0), 1.0);
        assert_eq!(distance_gain(rolloff, 2.0, 100.0, 2.0), 1.0);
    }
}

#[test]
fn req_audio_003_the_inverse_rolloff_halves_the_amplitude_when_the_distance_doubles() {
    let gain = |distance| distance_gain(Rolloff::Inverse, 1.0, 500.0, distance);
    assert!((gain(2.0) - 0.5).abs() < EPSILON);
    assert!((gain(4.0) - 0.25).abs() < EPSILON);
    assert!((gain(100.0) - 0.01).abs() < EPSILON);
    assert!((distance_gain(Rolloff::Inverse, 3.0, 500.0, 6.0) - 0.5).abs() < EPSILON);
}

#[test]
fn req_audio_003_the_linear_rolloff_is_a_straight_line_to_the_max_distance() {
    let gain = |distance| distance_gain(Rolloff::Linear, 2.0, 12.0, distance);
    assert!((gain(7.0) - 0.5).abs() < EPSILON);
    assert!((gain(9.5) - 0.25).abs() < EPSILON);
}

#[test]
fn req_audio_003_silent_from_the_max_distance_on() {
    for rolloff in [Rolloff::Inverse, Rolloff::Linear] {
        assert_eq!(distance_gain(rolloff, 1.0, 50.0, 50.0), 0.0);
        assert_eq!(distance_gain(rolloff, 1.0, 50.0, 1_000.0), 0.0);
        assert_eq!(distance_gain(rolloff, 1.0, 50.0, f32::NAN), 0.0);
    }
    // A max below the min is the min.
    assert_eq!(distance_gain(Rolloff::Inverse, 5.0, 1.0, 4.0), 1.0);
    assert_eq!(distance_gain(Rolloff::Inverse, 5.0, 1.0, 5.0), 0.0);
    // A min of zero counts as 0.01 m, so the gain stays finite.
    assert!((distance_gain(Rolloff::Inverse, 0.0, 500.0, 1.0) - 0.01).abs() < EPSILON);
}

#[test]
fn req_audio_003_a_sound_on_the_right_is_on_the_right() {
    let ear = Vec3::new(10.0, 1.0, 5.0);
    let right = pan_of(ear, Quat::IDENTITY, ear + Vec3::X * 3.0);
    let left = pan_of(ear, Quat::IDENTITY, ear - Vec3::X * 3.0);
    let ahead = pan_of(ear, Quat::IDENTITY, ear - Vec3::Z * 3.0);
    let above = pan_of(ear, Quat::IDENTITY, ear + Vec3::Y * 3.0);
    let diagonal = pan_of(ear, Quat::IDENTITY, ear + Vec3::new(1.0, 7.0, -1.0));

    assert!((right - 1.0).abs() < EPSILON);
    assert!((left + 1.0).abs() < EPSILON);
    assert!(ahead.abs() < EPSILON);
    assert_eq!(above, 0.0);
    assert!((diagonal - std::f32::consts::FRAC_1_SQRT_2).abs() < EPSILON);
}

#[test]
fn req_audio_003_the_side_turns_with_the_listener() {
    // Turned a quarter to the left, the listener has on its right what was ahead of it.
    let turned = Quat::from_rotation_y(FRAC_PI_2);
    let pan = pan_of(Vec3::ZERO, turned, Vec3::new(0.0, 0.0, -5.0));
    assert!((pan - 1.0).abs() < 1e-5);
}

#[test]
fn req_audio_003_the_pan_law_keeps_the_power() {
    for step in -10..=10 {
        let (left, right) = channel_gains(step as f32 / 10.0);
        assert!((left * left + right * right - 2.0).abs() < 1e-5);
    }
    assert_eq!(channel_gains(0.0), (1.0, 1.0));
    assert_eq!(channel_gains(-1.0).1, 0.0);
}

#[test]
fn req_audio_003_a_sound_that_is_not_placed_is_heard_in_the_middle() {
    let music = AudioSource::new("music.ogg").not_spatial();
    let far = heard(
        &music,
        Vec3::new(900.0, 0.0, 0.0),
        Vec3::ZERO,
        Quat::IDENTITY,
    );
    assert_eq!(far, Heard::MIDDLE);
}

/// An app with a listener at the origin that looks along -Z.
fn app_with_listener() -> (vibe_core::App, vibe_core::ecs::Entity) {
    let mut app = app(&[("hum.wav", level_wav(0.25, 2.0))]);
    let transform = Transform::default();
    let listener = app.world_mut().spawn((
        AudioListener::default(),
        transform,
        GlobalTransform::from(transform),
    ));
    (app, listener)
}

#[test]
fn req_audio_003_a_playing_sound_is_heard_from_its_place_in_the_world() {
    let (mut app, _) = app_with_listener();
    spawn_at(
        &mut app,
        AudioSource::new("hum.wav"),
        Vec3::new(4.0, 0.0, 0.0),
    );
    app.update();

    let frames = render(&mut app, 0.05);

    // 4 m away: a quarter of 0.25. All on the right: 1.41 there and 0 on the left.
    assert!(near(
        mean_level(&frames, 1),
        0.25 * 0.25 * 2f32.sqrt(),
        1e-3
    ));
    assert!(mean_level(&frames, 0) < 1e-4);
}

#[test]
fn req_audio_003_a_sound_follows_the_world_transforms_of_each_frame() {
    let (mut app, listener) = app_with_listener();
    let hum = spawn_at(
        &mut app,
        AudioSource::new("hum.wav"),
        Vec3::new(-2.0, 0.0, 0.0),
    );
    app.update();
    let frames = render(&mut app, 0.05);
    // 2 m away on the left: half of 0.25, times 1.41 on the left and 0 on the right.
    assert!(near(mean_level(&frames, 0), 0.125 * 2f32.sqrt(), 1e-3));
    assert!(mean_level(&frames, 1) < 1e-4);

    // The source moves in front of the listener, 2 m away; the gains move within 5 ms.
    let world = app.world_mut();
    *world.get_mut::<Transform>(hum).expect("a place") =
        Transform::from_position(Vec3::new(0.0, 0.0, -2.0));
    app.update();
    render(&mut app, 0.05);
    let frames = render(&mut app, 0.05);
    assert!(near(mean_level(&frames, 0), 0.125, 1e-3));
    assert!(near(mean_level(&frames, 1), 0.125, 1e-3));

    // The listener turns a quarter to the left: the source is on its right.
    let world = app.world_mut();
    *world.get_mut::<Transform>(listener).expect("a place") =
        Transform::default().with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    app.update();
    render(&mut app, 0.05);
    let frames = render(&mut app, 0.05);
    assert!(mean_level(&frames, 0) < 1e-3);
    assert!(near(mean_level(&frames, 1), 0.125 * 2f32.sqrt(), 1e-3));
}

#[test]
fn req_audio_003_without_a_listener_a_placed_sound_is_silent() {
    let mut app = app(&[("hum.wav", level_wav(0.25, 1.0))]);
    let hum = spawn_at(
        &mut app,
        AudioSource::new("hum.wav"),
        Vec3::new(1.0, 0.0, 0.0),
    );
    spawn(&mut app, AudioSource::new("hum.wav"));
    app.update();

    let frames = render(&mut app, 0.05);

    // Only the sound that is not placed is heard.
    assert!(output(&app).is_playing(hum));
    assert!(near(mean_level(&frames, 0), 0.25, 1e-3));
}
