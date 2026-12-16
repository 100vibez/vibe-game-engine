//! REQ-AUDIO-007: a source plays once its sound is loaded.
//!
//! The state of a sound is set by hand here, so that it stays loading until the test gives
//! its data; the system of the test that loads sounds leaves a sound alone that is not
//! `NotLoaded`. The tests of `vibe-engine` check the same with the loading threads.

mod common;

use common::*;
use vibe_assets::{AssetNames, Assets, Handle, LoadState};
use vibe_audio::{
    AudioOutputKind, AudioPlugin, AudioSettings, AudioSource, Sound, SoundDescription,
    StreamedSound,
};
use vibe_core::{App, CorePlugin};

const LATE: &str = "sounds/late.wav";

/// Sets the sound of a name to loading.
fn loading(app: &mut App, name: &str) -> Handle<Sound> {
    let handle = app.world_mut().resource_mut::<AssetNames>().handle(name);
    let mut sounds = app.world_mut().resource_mut::<Assets<Sound>>();
    sounds.set_load_state(&handle, LoadState::Loading);
    handle
}

/// Gives a sound that was loading its data: 0.1 s at the level 0.5.
fn arrive(app: &mut App, handle: Handle<Sound>) {
    let sound = Sound::decode(level_wav(0.5, 0.1)).expect("a sound");
    let mut sounds = app.world_mut().resource_mut::<Assets<Sound>>();
    sounds.insert_with_id(handle.id(), sound);
}

/// Criterion 1: a source that starts by itself waits while its sound is loading, and plays
/// from its first sample in the frame in which the sound is loaded.
#[test]
fn req_audio_007_a_source_waits_for_its_sound_and_starts_from_its_beginning() {
    let mut app = app(&[]);
    let late = loading(&mut app, LATE);
    let source = spawn(&mut app, AudioSource::new(LATE));
    for _ in 0..3 {
        app.update();
        assert!(output(&app).is_waiting(source));
        assert!(!output(&app).is_playing(source));
    }
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);

    arrive(&mut app, late);
    app.update();

    assert!(output(&app).is_playing(source));
    assert!(!output(&app).is_waiting(source));
    let frames = render(&mut app, 0.3);
    // All of the 4,800 frames of the file; the mixer may start one span of 512 frames late.
    let heard = heard_frames(&frames);
    assert!(
        (4_800..=4_800 + 512).contains(&heard),
        "{heard} frames heard"
    );
    assert!(near(mean_level(&frames, 0), 0.5, 1e-3));
}

/// Criteria 2 and 3: `play` waits for the sound in the same way, and `stop` before the
/// sound is loaded means that it does not play.
#[test]
fn req_audio_007_play_waits_and_stop_cancels() {
    let mut app = app(&[]);
    let late = loading(&mut app, LATE);
    let source = spawn(&mut app, AudioSource::new(LATE).without_autoplay());
    app.update();
    assert!(!output(&app).is_waiting(source));

    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(source)
        .expect("a source")
        .play();
    app.update();
    assert!(output(&app).is_waiting(source));

    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(source)
        .expect("a source")
        .stop();
    app.update();
    assert!(!output(&app).is_waiting(source));

    arrive(&mut app, late);
    app.update();
    assert!(!output(&app).is_playing(source));
    assert_eq!(output(&app).voices(), 0);
}

/// Criterion 4: a source whose entity is despawned, or that loses its `AudioSource`, while
/// it waits never plays.
#[test]
fn req_audio_007_a_source_that_is_gone_does_not_play_later() {
    let mut app = app(&[]);
    let late = loading(&mut app, LATE);
    let despawned = spawn(&mut app, AudioSource::new(LATE));
    let removed = spawn(&mut app, AudioSource::new(LATE));
    app.update();

    app.world_mut().despawn(despawned);
    app.world_mut().remove::<AudioSource>(removed);
    app.update();
    arrive(&mut app, late);
    app.update();

    assert!(!output(&app).is_waiting(despawned) && !output(&app).is_waiting(removed));
    assert_eq!(output(&app).voices(), 0);
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);
}

/// Criterion 5: a source whose sound fails does not play and no longer waits.
#[test]
fn req_audio_007_a_source_whose_sound_fails_does_not_play() {
    let mut app = app(&[]);
    let late = loading(&mut app, LATE);
    let source = spawn(&mut app, AudioSource::new(LATE));
    app.update();
    assert!(output(&app).is_waiting(source));

    let mut sounds = app.world_mut().resource_mut::<Assets<Sound>>();
    sounds.set_load_state(&late, LoadState::Failed("not a sound".into()));
    app.update();

    assert!(!output(&app).is_waiting(source));
    assert!(!output(&app).is_playing(source));
}

/// Criterion 8: without an output nothing waits.
#[test]
fn req_audio_007_without_an_output_nothing_waits() {
    let mut app = app(&[]);
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Off,
        ..AudioSettings::default()
    });
    loading(&mut app, LATE);
    let source = spawn(&mut app, AudioSource::new(LATE));
    app.update();

    assert!(!output(&app).is_waiting(source));
    assert_eq!(output(&app).voices(), 0);
}

/// Criterion 5: a source that names no file, or a file that nothing loads, cannot be played.
/// It does not wait, nothing plays, and the log says so once for each name.
#[test]
fn req_audio_007_a_sound_that_nothing_can_load_does_not_wait() {
    let mut app = app(&[]);
    let blank = spawn(&mut app, AudioSource::new("  "));
    let empty = spawn(&mut app, AudioSource::default());
    app.update();

    for source in [blank, empty] {
        assert!(!output(&app).is_waiting(source));
        assert!(!output(&app).is_playing(source));
    }
    assert_eq!(output(&app).voices(), 0);
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);
}

/// Criterion 5: in a world with the stores and no system of the assets, a name has no
/// handle, so nothing ever loads it: the source does not wait and nothing plays.
#[test]
fn req_audio_007_a_name_that_nothing_loads_does_not_wait() {
    let mut app = App::new();
    let world = app.world_mut();
    world.insert_resource(AssetNames::default());
    world.insert_resource(Assets::<Sound>::default());
    world.insert_resource(Assets::<StreamedSound>::default());
    world.insert_resource(Assets::<SoundDescription>::default());
    world.insert_resource(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        ..AudioSettings::default()
    });
    app.add_plugin(CorePlugin);
    app.add_plugin(AudioPlugin);
    let source = spawn(&mut app, AudioSource::new("sounds/unknown.wav"));
    app.update();

    assert!(!output(&app).is_waiting(source));
    assert_eq!(output(&app).voices(), 0);
}

/// Notes: a source that the game pauses while it waits starts paused when its sound is
/// loaded, and `resume` plays it from its beginning.
#[test]
fn req_audio_007_a_source_paused_while_it_waits_starts_paused() {
    let mut app = app(&[]);
    let late = loading(&mut app, LATE);
    let source = spawn(&mut app, AudioSource::new(LATE));
    app.update();
    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(source)
        .expect("a source")
        .pause();
    app.update();
    assert!(output(&app).is_waiting(source));

    arrive(&mut app, late);
    app.update();
    assert!(!output(&app).is_waiting(source));
    assert!(!output(&app).is_playing(source));
    assert_eq!(output(&app).voices(), 1);
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);

    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(source)
        .expect("a source")
        .resume();
    app.update();
    assert!(output(&app).is_playing(source));
    let heard = heard_frames(&render(&mut app, 0.3));
    assert!(
        (4_800..=4_800 + 512).contains(&heard),
        "{heard} frames heard"
    );
}
