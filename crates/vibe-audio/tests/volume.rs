//! REQ-AUDIO-002: the volume and the pitch of a source, and the volumes of the groups that a
//! game turns up and down.

mod common;

use common::*;
use vibe_audio::{AudioGroup, AudioSource, AudioVolumes};

#[test]
fn req_audio_002_the_volume_of_a_source_scales_its_amplitude() {
    let mut app = app(&[("a.wav", level_wav(0.5, 0.1))]);
    spawn(&mut app, AudioSource::new("a.wav").with_volume(0.5));
    app.update();

    let frames = render(&mut app, 0.05);

    assert!(near(mean_level(&frames, 0), 0.25, 1e-3));
    assert!(near(mean_level(&frames, 1), 0.25, 1e-3));
}

/// The frames in which a sound of 0.2 s is heard at a pitch.
fn frames_heard_at(pitch: f32) -> usize {
    let mut app = app(&[("a.wav", level_wav(0.5, 0.2))]);
    spawn(&mut app, AudioSource::new("a.wav").with_pitch(pitch));
    app.update();
    heard_frames(&render(&mut app, 0.6))
}

#[test]
fn req_audio_002_a_pitch_of_two_plays_in_half_the_time() {
    let fast = frames_heard_at(2.0);
    let slow = frames_heard_at(0.5);

    // 0.2 s is 9,600 frames: 4,800 at twice the speed, 19,200 at half of it.
    assert!((4_700..=5_400).contains(&fast), "{fast} frames at pitch 2");
    assert!(
        (19_100..=19_800).contains(&slow),
        "{slow} frames at pitch 0.5"
    );
}

#[test]
fn req_audio_002_a_group_that_is_turned_down_is_silent_and_the_other_is_not() {
    let mut app = app(&[
        ("music.wav", level_wav(0.5, 0.2)),
        ("step.wav", level_wav(0.25, 0.2)),
    ]);
    app.world_mut().resource_mut::<AudioVolumes>().music = 0.0;
    spawn(
        &mut app,
        AudioSource::new("music.wav").in_group(AudioGroup::Music),
    );
    app.update();
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);

    spawn(&mut app, AudioSource::new("step.wav"));
    app.update();
    let frames = render(&mut app, 0.05);
    assert!(near(mean_level(&frames, 0), 0.25, 1e-3));
}

#[test]
fn req_audio_002_the_master_volume_applies_to_every_group() {
    let mut app = app(&[
        ("music.wav", level_wav(0.5, 0.2)),
        ("step.wav", level_wav(0.5, 0.2)),
    ]);
    let mut volumes = app.world_mut().resource_mut::<AudioVolumes>();
    volumes.master = 0.5;
    volumes.effects = 0.5;
    spawn(
        &mut app,
        AudioSource::new("music.wav").in_group(AudioGroup::Music),
    );
    spawn(&mut app, AudioSource::new("step.wav"));
    app.update();

    let frames = render(&mut app, 0.05);

    // Music: 0.5 × 0.5 = 0.25. Effects: 0.5 × 0.5 × 0.5 = 0.125.
    assert!(near(mean_level(&frames, 0), 0.375, 1e-3));
}

#[test]
fn req_audio_002_a_change_reaches_a_playing_sound_in_the_next_frame() {
    let mut app = app(&[
        ("hum.wav", level_wav(0.5, 1.0)),
        ("music.wav", level_wav(0.5, 1.0)),
    ]);
    let hum = spawn(&mut app, AudioSource::new("hum.wav"));
    spawn(
        &mut app,
        AudioSource::new("music.wav").in_group(AudioGroup::Music),
    );
    app.update();
    let frames = render(&mut app, 0.05);
    assert!(near(mean_level(&frames, 0), 1.0, 1e-3));

    let world = app.world_mut();
    world.get_mut::<AudioSource>(hum).expect("a source").volume = 0.5;
    world.resource_mut::<AudioVolumes>().music = 0.0;
    app.update();
    // The gains move to the new values within a few milliseconds.
    render(&mut app, 0.05);
    let frames = render(&mut app, 0.05);

    assert!(near(mean_level(&frames, 0), 0.25, 1e-3));
}

#[test]
fn req_audio_002_a_change_of_pitch_reaches_a_playing_sound() {
    let mut app = app(&[("a.wav", level_wav(0.5, 1.0))]);
    let a = spawn(&mut app, AudioSource::new("a.wav"));
    app.update();
    let before = heard_frames(&render(&mut app, 0.1));

    app.world_mut()
        .get_mut::<AudioSource>(a)
        .expect("a source")
        .pitch = 2.0;
    app.update();
    let after = heard_frames(&render(&mut app, 1.0));

    // 0.1 s at the speed of the file, and the other 0.9 s in 0.45 s: 26,400 frames. The new
    // speed is taken at the end of a span of the voice, within 512 frames of the file.
    let total = before + after;
    assert!((26_300..=26_800).contains(&total), "{total} frames heard");
}
