//! REQ-AUDIO-001: the sound of an `AudioSource` is played from a WAV or Ogg Vorbis file,
//! once or in a loop, and starts and stops when the game asks.

mod common;

use common::*;
use vibe_audio::AudioSource;

#[test]
fn req_audio_001_a_wav_sound_plays_once_and_ends() {
    let mut app = app(&[("sounds/step.wav", level_wav(0.5, 0.1))]);
    let step = spawn(&mut app, AudioSource::new("sounds/step.wav"));
    app.update();
    assert!(output(&app).is_playing(step));

    let frames = render(&mut app, 0.3);
    app.update();

    // 0.1 s is 4,800 frames; the mixer may start one span of 512 frames late.
    let heard = heard_frames(&frames);
    assert!(
        (4_800..=4_800 + 512).contains(&heard),
        "{heard} frames heard"
    );
    assert!(near(mean_level(&frames, 0), 0.5, 1e-3));
    assert!(near(mean_level(&frames, 1), 0.5, 1e-3));
    assert!(frames[frames.len() - 100..]
        .iter()
        .all(|f| *f == [0.0, 0.0]));
    assert!(!output(&app).is_playing(step));
    assert_eq!(output(&app).voices(), 0);
}

#[test]
fn req_audio_001_a_looped_sound_plays_past_its_end() {
    let mut app = app(&[("sounds/hum.wav", level_wav(0.5, 0.05))]);
    let hum = spawn(&mut app, AudioSource::new("sounds/hum.wav").looping());
    app.update();

    render(&mut app, 0.02);
    let frames = render(&mut app, 0.3);
    app.update();

    assert_eq!(heard_frames(&frames), frames.len());
    assert!(output(&app).is_playing(hum));
}

#[test]
fn req_audio_001_an_ogg_vorbis_file_plays_decoded_at_once_and_streamed() {
    for streamed in [false, true] {
        let mut app = app(&[("music/tone.ogg", TONE_OGG.to_vec())]);
        let mut source = AudioSource::new("music/tone.ogg");
        source.streamed = streamed;
        spawn(&mut app, source);
        app.update();

        let frames = render(&mut app, 0.5);

        // 0.25 s at the 48 kHz of the output is 12,000 frames. The decoder gives the last
        // block of the Vorbis stream whole, up to 1,024 frames of the file (2,229 at 48 kHz),
        // so a quiet tail may follow.
        let heard = heard_frames(&frames);
        assert!(
            (11_400..=14_300).contains(&heard),
            "{heard} frames, streamed {streamed}"
        );
        let peak = peak(&frames, 0);
        assert!(near(peak, 0.5, 0.05), "peak {peak}, streamed {streamed}");
    }
}

#[test]
fn req_audio_001_a_looped_stream_plays_past_its_end() {
    let mut app = app(&[("music/tone.ogg", TONE_OGG.to_vec())]);
    let music = spawn(
        &mut app,
        AudioSource::new("music/tone.ogg").streaming().looping(),
    );
    app.update();

    let frames = render(&mut app, 0.6);
    app.update();

    // A sine is near zero now and then, so the loop is told by the sound in the last part.
    assert!(peak(&frames[frames.len() - 4_800..], 0) > 0.4);
    assert!(output(&app).is_playing(music));
}

#[test]
fn req_audio_001_the_format_is_told_by_the_content_and_not_the_name() {
    let mut app = app(&[
        ("a.ogg", level_wav(0.5, 0.05)),
        ("b.wav", TONE_OGG.to_vec()),
    ]);
    let a = spawn(&mut app, AudioSource::new("a.ogg"));
    let b = spawn(&mut app, AudioSource::new("b.wav"));
    app.update();

    assert!(output(&app).is_playing(a));
    assert!(output(&app).is_playing(b));
}

#[test]
fn req_audio_001_a_file_that_is_missing_or_not_a_sound_plays_nothing() {
    let mut app = app(&[
        ("text.wav", b"this is not a sound".to_vec()),
        ("good.wav", level_wav(0.5, 0.05)),
    ]);
    let text = spawn(&mut app, AudioSource::new("text.wav"));
    let missing = spawn(&mut app, AudioSource::new("missing.wav"));
    let good = spawn(&mut app, AudioSource::new("good.wav"));
    app.update();
    app.update();

    assert!(!output(&app).is_playing(text));
    assert!(!output(&app).is_playing(missing));
    assert!(output(&app).is_playing(good));
    assert_eq!(output(&app).voices(), 1);
}

#[test]
fn req_audio_001_a_sound_waits_for_play_and_stops_when_asked() {
    let mut app = app(&[("door.wav", level_wav(0.5, 1.0))]);
    let door = spawn(&mut app, AudioSource::new("door.wav").without_autoplay());
    app.update();
    assert!(!output(&app).is_playing(door));
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);

    let world = app.world_mut();
    world.get_mut::<AudioSource>(door).expect("a source").play();
    app.update();
    assert!(output(&app).is_playing(door));
    assert!(heard_frames(&render(&mut app, 0.05)) > 0);

    let world = app.world_mut();
    world.get_mut::<AudioSource>(door).expect("a source").stop();
    app.update();
    render(&mut app, 0.02);
    assert!(!output(&app).is_playing(door));
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);
}

#[test]
fn req_audio_001_a_paused_sound_goes_on_where_it_was() {
    let mut app = app(&[("lever.wav", level_wav(0.5, 0.1))]);
    let lever = spawn(&mut app, AudioSource::new("lever.wav"));
    app.update();
    let before = heard_frames(&render(&mut app, 0.05));

    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(lever)
        .expect("a source")
        .pause();
    app.update();
    render(&mut app, 0.01);
    assert!(!output(&app).is_playing(lever));
    assert_eq!(heard_frames(&render(&mut app, 0.1)), 0);

    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(lever)
        .expect("a source")
        .resume();
    app.update();
    let after = heard_frames(&render(&mut app, 0.2));

    // The pause takes effect within 5 ms of the mix (240 frames).
    let total = before + after;
    assert!(
        (4_800..=4_800 + 1_000).contains(&total),
        "{total} frames heard"
    );
}

#[test]
fn req_audio_001_a_sound_stops_when_its_entity_is_gone() {
    let mut app = app(&[("hum.wav", level_wav(0.5, 0.05))]);
    let hum = spawn(&mut app, AudioSource::new("hum.wav").looping());
    app.update();
    assert!(heard_frames(&render(&mut app, 0.02)) > 0);

    app.world_mut().despawn(hum);
    app.update();
    render(&mut app, 0.02);

    assert_eq!(output(&app).voices(), 0);
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);
}
