//! REQ-AUDIO-006 and REQ-AUDIO-007: the file of a sound is an asset of the stores, read and
//! decoded on the loading threads, and a source plays once its sound is loaded.
//!
//! The tests run an app without a window and with an offline sound output, so they need no
//! sound device. The files are in memory, behind a reader that can wait until the test lets
//! it go.

mod asset_files;

use std::time::Duration;

use asset_files::*;
use vibe_engine::audio::AudioOutputKind;
use vibe_engine::ecs::{Entity, EventReader, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::resource;

const STEP: &str = "sounds/step.wav";
const MUSIC: &str = "music/theme.wav";
const NOISE: &str = "sounds/noise.wav";

/// A mono WAV file of 0.1 s of a constant level, 16-bit at 48 kHz.
fn wav() -> Vec<u8> {
    let frames: u32 = 4_800;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    // The size of the format; PCM and one channel; the rate; bytes per second; bytes per
    // frame and bits per sample.
    for value in [16u32, 1 | (1 << 16), 48_000, 96_000, 2 | (16 << 16)] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(frames * 2).to_le_bytes());
    for _ in 0..frames {
        bytes.extend_from_slice(&8_000i16.to_le_bytes());
    }
    bytes
}

/// The sounds of the tests, and a file that is not a sound.
fn sound_files() -> Files {
    let files = Files::default();
    files.write(STEP, wav());
    files.write(MUSIC, wav());
    files.write(NOISE, b"this is not a sound".to_vec());
    files
}

/// A game with an offline output, reading `files`.
fn game(files: &Files) -> Game {
    let output = AudioSettings {
        output: AudioOutputKind::Offline {
            sample_rate: 48_000,
        },
        ..AudioSettings::default()
    };
    Game::new().resource(files.reader()).resource(output)
}

fn sound_app(files: &Files) -> App {
    game(files).into_app()
}

fn output(app: &App) -> &AudioOutput {
    app.world().resource::<AudioOutput>()
}

fn sound_state(app: &App, name: &str) -> LoadState {
    let sounds = app.world().resource::<Assets<Sound>>();
    sounds.load_state(&handle(app, name))
}

fn stream_state(app: &App, name: &str) -> LoadState {
    let streams = app.world().resource::<Assets<StreamedSound>>();
    streams.load_state(&handle(app, name))
}

/// The first frames of the offline output, as the left channel.
fn heard(app: &mut App, frames: usize) -> Vec<f32> {
    let mut output = app.world_mut().resource_mut::<AudioOutput>();
    let mixed = output.render(frames).expect("an offline output");
    mixed.iter().map(|frame| frame[0]).collect()
}

/// Criterion 1 of REQ-AUDIO-006: a source gets the handle of its sound, of the kind that
/// fits whether it is streamed. A source without a file gets none.
#[test]
fn req_audio_006_a_source_gets_the_handle_of_its_sound() {
    let files = sound_files();
    let mut app = sound_app(&files);
    let world = app.world_mut();
    let step = world.spawn(AudioSource::new(STEP));
    let music = world.spawn(AudioSource::new(MUSIC).streaming().not_spatial());
    let empty = world.spawn(AudioSource::default());
    app.update();

    let assets = |entity: Entity| app.world().get::<AudioSourceAssets>(entity).copied();
    let step = assets(step).expect("the handle of the step");
    assert_eq!(step.sound(), Some(handle::<Sound>(&app, STEP)));
    assert_eq!(step.stream(), None);
    let music = assets(music).expect("the handle of the music");
    assert_eq!(music.stream(), Some(handle::<StreamedSound>(&app, MUSIC)));
    assert_eq!(music.sound(), None);
    assert!(assets(empty).is_none());
}

/// What a system saw of the events.
#[derive(Default)]
struct Events(Vec<String>);
resource!(Events);

fn note_events(
    mut loaded: EventReader<AssetLoaded>,
    mut failed: EventReader<AssetFailed>,
    mut events: ResMut<Events>,
) {
    for event in loaded.read() {
        let name = event.name.as_ref().map(|name| name.as_str().to_owned());
        events
            .0
            .push(format!("loaded {}", name.unwrap_or_default()));
    }
    for event in failed.read() {
        let name = event.name.as_ref().map(|name| name.as_str().to_owned());
        events
            .0
            .push(format!("failed {}", name.unwrap_or_default()));
    }
}

/// Criteria 2 and 5 of REQ-AUDIO-006: the stores answer with the state of a sound, with its
/// data when it is loaded; the events and the marks follow it. A file that is missing or not
/// a sound fails once and is not read again, and its source does not play.
#[test]
fn req_audio_006_the_stores_answer_with_the_state_and_the_data_of_a_sound() {
    let files = sound_files();
    // No file is read before the test has seen the sound loading.
    files.close();
    let mut app = game(&files).resource(Events::default()).into_app();
    app.add_system_in(Phase::Collect, note_events);
    let world = app.world_mut();
    let step = world.spawn(AudioSource::new(STEP).not_spatial());
    let music = world.spawn(AudioSource::new(MUSIC).streaming().not_spatial());
    let noise = world.spawn(AudioSource::new(NOISE).not_spatial());
    let missing = world.spawn(AudioSource::new("sounds/missing.wav").not_spatial());
    app.update();
    assert_eq!(sound_state(&app, STEP), LoadState::Loading);
    assert!(has::<WaitingForAssets>(&app, step));

    files.open();
    settle(&mut app);
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(sound_state(&app, STEP), LoadState::Loaded);
    let sounds = app.world().resource::<Assets<Sound>>();
    let sound = sounds.get(&handle(&app, STEP)).expect("the decoded sound");
    assert_eq!((sound.channels(), sound.sample_rate()), (1, 48_000));
    assert_eq!(sound.duration(), Duration::from_millis(100));
    let streams = app.world().resource::<Assets<StreamedSound>>();
    let stream = streams.get(&handle(&app, MUSIC)).expect("the file");
    assert_eq!(stream.len(), wav().len());
    assert!(!has::<WaitingForAssets>(&app, step) && !has::<FailedAssets>(&app, step));

    for (entity, name) in [(noise, NOISE), (missing, "sounds/missing.wav")] {
        let state = sound_state(&app, name);
        assert!(state.error().is_some_and(|reason| !reason.is_empty()));
        assert!(has::<FailedAssets>(&app, entity));
        assert!(!output(&app).is_playing(entity) && !output(&app).is_waiting(entity));
        assert_eq!(files.reads_of(name), 1, "{name}");
    }
    let mut events = app.world().resource::<Events>().0.clone();
    events.sort();
    let expected = [
        "failed sounds/missing.wav",
        "failed sounds/noise.wav",
        "loaded music/theme.wav",
        "loaded sounds/step.wav",
    ];
    assert_eq!(events, expected);
    assert!(output(&app).is_playing(step) && output(&app).is_playing(music));
}

/// Criterion 3 of REQ-AUDIO-006 and criterion 1 of REQ-AUDIO-007: while the file is read,
/// frames go on, the sound is loading and its source waits; in the frame in which the sound
/// becomes loaded, the source plays from its first sample.
#[test]
fn req_audio_006_frames_go_on_while_a_sound_is_read() {
    let files = sound_files();
    files.close();
    let mut app = sound_app(&files);
    let step = app.world_mut().spawn(AudioSource::new(STEP).not_spatial());

    for _ in 0..5 {
        app.update();
        assert_eq!(sound_state(&app, STEP), LoadState::Loading);
        assert!(output(&app).is_waiting(step));
        assert!(!output(&app).is_playing(step));
    }
    assert_eq!(app.world().resource::<AssetQueue>().reading(), 1);
    assert!(heard(&mut app, 512).iter().all(|sample| *sample == 0.0));

    files.open();
    wait_for_finished(&mut app, 1);
    app.update();
    assert_eq!(sound_state(&app, STEP), LoadState::Loaded);
    assert!(output(&app).is_playing(step));
    let first = heard(&mut app, 4_800 + 512);
    let level = 8_000.0 / f32::from(i16::MAX);
    let start = first.iter().position(|sample| *sample != 0.0);
    // The mixer takes the new sound at the start of its next span of 512 frames.
    assert!(start.is_some_and(|start| start <= 512), "{start:?}");
    let played = first
        .iter()
        .filter(|sample| (**sample - level).abs() < 1e-3);
    assert!(played.count() >= 4_700);
}

/// Criterion 3 of REQ-AUDIO-006: with a budget of zero, finished sounds become loaded one
/// in each frame.
#[test]
fn req_audio_006_a_budget_of_zero_takes_one_sound_in_each_frame() {
    let files = Files::default();
    let mut app = game(&files)
        .resource(AssetBudget(Duration::ZERO))
        .into_app();
    files.close();
    for index in 0..3 {
        let name = format!("sounds/{index}.wav");
        files.write(&name, wav());
        app.world_mut().spawn(AudioSource::new(name));
    }
    app.update();

    files.open();
    wait_for_finished(&mut app, 3);
    for frame in 1..=3 {
        app.update();
        assert_eq!(app.world().resource::<Assets<Sound>>().len(), frame);
    }
}

/// Criterion 4 of REQ-AUDIO-006: sources that name one file, in any spelling, share one
/// asset, and the file is read once. A file named both as streamed and not streamed is two
/// assets, one in each store.
#[test]
fn req_audio_006_sources_that_name_one_file_share_one_sound() {
    let files = sound_files();
    let mut app = sound_app(&files);
    let world = app.world_mut();
    let sources: Vec<Entity> = [STEP, "./sounds//step.wav", STEP]
        .into_iter()
        .map(|name| world.spawn(AudioSource::new(name).not_spatial()))
        .collect();
    let streamed = world.spawn(AudioSource::new(STEP).streaming().not_spatial());
    settle(&mut app);

    let assets = |entity: Entity| app.world().get::<AudioSourceAssets>(entity).copied();
    let first = assets(sources[0]).and_then(|assets| assets.sound());
    for source in &sources {
        assert_eq!(assets(*source).and_then(|assets| assets.sound()), first);
        assert!(output(&app).is_playing(*source));
    }
    assert!(output(&app).is_playing(streamed));
    assert_eq!(app.world().resource::<Assets<Sound>>().len(), 1);
    assert_eq!(app.world().resource::<Assets<StreamedSound>>().len(), 1);
    assert_eq!(stream_state(&app, STEP), LoadState::Loaded);
    // Once for the decoded sound, and once for the streamed one.
    assert_eq!(files.reads_of(STEP), 2);
}
