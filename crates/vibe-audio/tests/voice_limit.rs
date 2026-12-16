//! REQ-AUDIO-012: the output plays at most `AudioSettings::max_voices` sounds at once. When
//! it is full, the weakest sound gives way and fades out without a click: the lowest
//! priority, then the quietest as heard, then the oldest; music never gives way, and a new
//! sound that would be the weakest does not start.

mod common;

use common::*;
use glam::Vec3;
use vibe_audio::{AudioGroup, AudioListener, AudioSettings, AudioSource, DEFAULT_MAX_VOICES};
use vibe_core::ecs::Entity;
use vibe_core::{App, GlobalTransform, Transform};

const HUM: &str = "hum.wav";
const SILENCE: &str = "silence.wav";
const JUMP: &str = "sounds/jump.vsound";
const JUMP_TEXT: &str = include_str!("../../../assets/sounds/jump.vsound");

/// An app whose output has `max` voices, with a listener at the origin, a constant hum of
/// 0.25 for 2 s, 2 s of silence and the jump of `assets/sounds/`.
fn limited(max: usize) -> App {
    let mut app = app(&[
        (HUM, level_wav(0.25, 2.0)),
        (SILENCE, level_wav(0.0, 2.0)),
        (JUMP, JUMP_TEXT.as_bytes().to_vec()),
    ]);
    let world = app.world_mut();
    let offline = *world.resource::<AudioSettings>();
    world.insert_resource(AudioSettings {
        max_voices: max,
        ..offline
    });
    let transform = Transform::default();
    world.spawn((
        AudioListener::default(),
        transform,
        GlobalTransform::from(transform),
    ));
    app
}

/// Whether the sound of an entity neither plays nor waits.
fn refused(app: &App, entity: Entity) -> bool {
    !output(app).is_playing(entity) && !output(app).is_waiting(entity)
}

/// The largest change of a channel from one frame to the next.
fn largest_step(frames: &[[f32; 2]]) -> f32 {
    frames
        .windows(2)
        .map(|pair| {
            (pair[1][0] - pair[0][0])
                .abs()
                .max((pair[1][1] - pair[0][1]).abs())
        })
        .fold(0.0, f32::max)
}

#[test]
fn req_audio_012_the_default_limit_is_in_the_settings() {
    assert_eq!(AudioSettings::default().max_voices, DEFAULT_MAX_VOICES);
    assert_eq!(AudioSource::default().priority, 0);
}

// REQ-AUDIO-012, criterion 1
#[test]
fn req_audio_012_the_limit_holds_with_three_times_more_starts_in_one_frame() {
    let mut app = limited(4);
    // Twelve sounds, files and computed ones, each a little louder than the one before.
    let sounds: Vec<Entity> = (0..12)
        .map(|i| {
            let file = if i % 2 == 0 { HUM } else { JUMP };
            let source = AudioSource::new(file).with_volume(0.05 + 0.05 * i as f32);
            spawn(&mut app, source)
        })
        .collect();
    app.update();

    assert_eq!(output(&app).voices(), 4);
    for (i, sound) in sounds.iter().enumerate() {
        if i >= 8 {
            assert!(output(&app).is_playing(*sound), "sound {i} plays");
        } else {
            assert!(refused(&app, *sound), "sound {i} does not start");
        }
    }
    render(&mut app, 0.1);
    app.update();
    assert!(output(&app).voices() <= 4);
}

// REQ-AUDIO-012, criterion 2
#[test]
fn req_audio_012_music_never_gives_way() {
    let mut app = limited(2);
    let music = spawn(
        &mut app,
        AudioSource::new(HUM)
            .in_group(AudioGroup::Music)
            .with_volume(0.01)
            .looping(),
    );
    app.update();
    let effects: Vec<Entity> = (0..6)
        .map(|_| spawn(&mut app, AudioSource::new(HUM).with_priority(100)))
        .collect();
    app.update();
    render(&mut app, 0.05);
    app.update();

    assert!(output(&app).is_playing(music));
    assert_eq!(output(&app).voices(), 2);
    let playing = effects.iter().filter(|e| output(&app).is_playing(**e));
    assert_eq!(playing.count(), 1);
}

// REQ-AUDIO-012, criterion 3
#[test]
fn req_audio_012_the_quietest_as_heard_gives_way_and_a_quieter_new_sound_does_not_start() {
    let mut app = limited(3);
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let near = spawn_at(&mut app, AudioSource::new(HUM).looping(), at(1.0));
    let middle = spawn_at(&mut app, AudioSource::new(HUM).looping(), at(4.0));
    let far = spawn_at(&mut app, AudioSource::new(HUM).looping(), at(16.0));
    app.update();
    assert_eq!(output(&app).voices(), 3);

    // Far away, but louder by its volume than the sound at 16 m.
    let loud_far = AudioSource::new(HUM).looping().with_volume(8.0);
    let new = spawn_at(&mut app, loud_far, at(32.0));
    let quiet = spawn_at(&mut app, AudioSource::new(HUM), at(64.0));
    app.update();

    assert!(output(&app).is_playing(new));
    assert!(!output(&app).is_playing(far));
    assert!(refused(&app, quiet));
    for sound in [near, middle] {
        assert!(output(&app).is_playing(sound));
    }

    // A higher priority keeps its voice against a louder sound.
    let keep = AudioSource::new(HUM).looping().with_priority(1);
    let kept = spawn_at(&mut app, keep, at(400.0));
    app.update();
    let loud = spawn_at(&mut app, AudioSource::new(HUM), at(0.0));
    app.update();
    assert!(output(&app).is_playing(kept));
    assert!(output(&app).is_playing(loud));
    assert_eq!(output(&app).voices(), 3);
}

// REQ-AUDIO-012, criterion 4
#[test]
fn req_audio_012_a_sound_that_gives_way_fades_out_without_a_click() {
    let mut app = limited(1);
    let hum = spawn(&mut app, AudioSource::new(HUM).looping());
    app.update();
    let before = render(&mut app, 0.05);
    assert!(near(mean_level(&before, 0), 0.25, 1e-3));

    // A silent sound of a higher priority takes the voice: only the fade is heard.
    let silent = spawn(&mut app, AudioSource::new(SILENCE).with_priority(1));
    app.update();
    let after = render(&mut app, 0.05);
    app.update();

    assert!(!output(&app).is_playing(hum));
    assert!(output(&app).is_playing(silent));
    let mut frames = before[before.len() - 1..].to_vec();
    frames.extend_from_slice(&after);
    // A fade of 5 ms from 0.25 at 48 kHz is steps of about 0.001; a cut is one of 0.25.
    let step = largest_step(&frames);
    assert!(step < 0.005, "a step of {step}");
    // The fade is over within 5 ms and one span of the mixer.
    let heard = heard_frames(&after);
    assert!((1..=240 + 512).contains(&heard), "{heard} frames heard");
}

// REQ-AUDIO-012, criterion 5
#[test]
fn req_audio_012_a_sound_that_was_refused_or_gave_way_does_not_play_on() {
    let mut app = limited(1);
    let music = spawn(&mut app, AudioSource::new(HUM).in_group(AudioGroup::Music));
    app.update();
    let refused_loop = spawn(&mut app, AudioSource::new(HUM).looping());
    app.update();
    assert!(refused(&app, refused_loop));
    assert_eq!(output(&app).voices(), 1);

    // The music ends: the sound that was refused does not start by itself.
    app.world_mut().despawn(music);
    app.update();
    render(&mut app, 0.05);
    app.update();
    assert!(refused(&app, refused_loop));
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);

    // A looped sound that gives way ends; a game starts it again with `play`.
    let hum = refused_loop;
    app.world_mut()
        .get_mut::<AudioSource>(hum)
        .expect("a source")
        .play();
    app.update();
    assert!(output(&app).is_playing(hum));
    let louder = spawn(&mut app, AudioSource::new(SILENCE).with_volume(2.0));
    app.update();
    render(&mut app, 0.05);
    app.world_mut().despawn(louder);
    app.update();
    assert!(refused(&app, hum));
    assert_eq!(output(&app).voices(), 0);
    assert_eq!(heard_frames(&render(&mut app, 0.1)), 0);
}
