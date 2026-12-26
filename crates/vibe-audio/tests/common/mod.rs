//! What the tests of sound share: an app with an offline output, files in memory, and
//! measures of the mixed samples. No test needs a sound device.
//!
//! The engine loads sounds on its loading threads (the `AssetPlugin` of `vibe-engine`), and
//! its tests check that loading (REQ-AUDIO-006). These tests are about playing: a system of
//! the test puts the sound of each new source into the stores before the systems of sound
//! run, so a sound is loaded in the frame in which its source appears.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;
use vibe_assets::{AssetNames, Assets, LoadState};
use vibe_audio::{
    AudioOutput, AudioOutputKind, AudioPlugin, AudioSettings, AudioSource, AudioSystems, Sound,
    SoundDescription, StreamedSound,
};
use vibe_core::ecs::{Changed, Entity, Query, Res, ResMut, SystemOrder};
use vibe_core::{App, CorePlugin, GlobalTransform, Phase, Transform};

/// The samples per second of the offline output, and of the WAV files of the tests, so that
/// the mixer does not convert them.
pub const RATE: u32 = 48_000;

/// The Ogg Vorbis file of the tests: 0.25 s of a 440 Hz sine with an amplitude of 0.5, mono,
/// 22,050 samples per second. See `files/README.md`.
pub const TONE_OGG: &[u8] = include_bytes!("../files/tone.ogg");

/// A mono WAV file of 16-bit samples.
pub fn wav(rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // one channel
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// A WAV file of `seconds` of the constant `level`, at [`RATE`]. A constant makes the gain of
/// every frame easy to read.
pub fn level_wav(level: f32, seconds: f32) -> Vec<u8> {
    let frames = (RATE as f32 * seconds) as usize;
    wav(RATE, &vec![level; frames])
}

/// The files of a test, by name.
#[derive(Default)]
pub struct TestFiles(HashMap<String, Arc<Vec<u8>>>);
vibe_core::resource!(TestFiles);

/// Reads the `.vsound` file of a source into its store, as the engine does on its loading
/// threads. A file that is missing or wrong fails.
fn load_description(
    bytes: Result<Vec<u8>, String>,
    handle: vibe_assets::Handle<SoundDescription>,
    descriptions: &mut Assets<SoundDescription>,
) {
    if !descriptions.load_state(&handle).is_not_loaded() {
        return;
    }
    let text = bytes.and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()));
    match text.and_then(|text| SoundDescription::parse(&text).map_err(|e| e.to_string())) {
        Ok(description) => drop(descriptions.insert_with_id(handle.id(), description)),
        Err(reason) => descriptions.set_load_state(&handle, LoadState::Failed(reason)),
    }
}

/// Puts the sound of each source that changed into its store, decoded, for streaming or a
/// description, as the engine does on its loading threads. A file that is missing or not a
/// sound fails.
fn load_sounds(
    files: Res<TestFiles>,
    sources: Query<&AudioSource, Changed<AudioSource>>,
    mut names: ResMut<AssetNames>,
    (mut sounds, mut streams): (ResMut<Assets<Sound>>, ResMut<Assets<StreamedSound>>),
    mut descriptions: ResMut<Assets<SoundDescription>>,
) {
    for source in &sources {
        let bytes = files
            .0
            .get(&source.sound)
            .map(|bytes| bytes.as_ref().clone());
        let bytes = bytes.ok_or_else(|| "no such file".to_owned());
        if vibe_audio::is_computed_file(&source.sound) {
            let handle = names.handle(&source.sound);
            load_description(bytes, handle, &mut descriptions);
            continue;
        }
        if source.streamed {
            let handle = names.handle(&source.sound);
            if streams.load_state(&handle).is_not_loaded() {
                match bytes.and_then(|bytes| StreamedSound::new(bytes).map_err(|e| e.to_string())) {
                    Ok(sound) => drop(streams.insert_with_id(handle.id(), sound)),
                    Err(reason) => streams.set_load_state(&handle, LoadState::Failed(reason)),
                }
            }
            continue;
        }
        let handle = names.handle(&source.sound);
        if sounds.load_state(&handle).is_not_loaded() {
            match bytes.and_then(|bytes| Sound::decode(bytes).map_err(|e| e.to_string())) {
                Ok(sound) => drop(sounds.insert_with_id(handle.id(), sound)),
                Err(reason) => sounds.set_load_state(&handle, LoadState::Failed(reason)),
            }
        }
    }
}

/// An app with the core plugin, sound to an offline output, and the given files.
pub fn app(files: &[(&str, Vec<u8>)]) -> App {
    let files = files
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), Arc::new(bytes.clone())))
        .collect();
    let mut app = App::new();
    let world = app.world_mut();
    world.insert_resource(TestFiles(files));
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
    app.add_system_in(Phase::Derive, load_sounds.before(AudioSystems));
    app
}

/// Spawns a source at a place.
pub fn spawn_at(app: &mut App, source: AudioSource, place: Vec3) -> Entity {
    let transform = Transform::from_position(place);
    let world = app.world_mut();
    world.spawn((source, transform, GlobalTransform::from(transform)))
}

/// Spawns a source that is not placed in the world.
pub fn spawn(app: &mut App, source: AudioSource) -> Entity {
    spawn_at(app, source.not_spatial(), Vec3::ZERO)
}

/// Mixes the next `seconds` of the offline output.
pub fn render(app: &mut App, seconds: f32) -> Vec<[f32; 2]> {
    let frames = (RATE as f32 * seconds) as usize;
    let output = &mut app.world_mut().resource_mut::<AudioOutput>();
    output.render(frames).expect("an offline output")
}

/// The output of the app.
pub fn output(app: &App) -> &AudioOutput {
    app.world().resource::<AudioOutput>()
}

/// The number of frames that are not silent.
pub fn heard_frames(frames: &[[f32; 2]]) -> usize {
    frames
        .iter()
        .filter(|frame| frame[0].abs() > 1e-4 || frame[1].abs() > 1e-4)
        .count()
}

/// The mean of the absolute values of a channel over the frames that are not silent.
pub fn mean_level(frames: &[[f32; 2]], channel: usize) -> f32 {
    let heard: Vec<f32> = frames
        .iter()
        .filter(|frame| frame[0].abs() > 1e-4 || frame[1].abs() > 1e-4)
        .map(|frame| frame[channel].abs())
        .collect();
    if heard.is_empty() {
        return 0.0;
    }
    heard.iter().sum::<f32>() / heard.len() as f32
}

/// The largest absolute value of a channel.
pub fn peak(frames: &[[f32; 2]], channel: usize) -> f32 {
    frames
        .iter()
        .map(|frame| frame[channel].abs())
        .fold(0.0, f32::max)
}

/// Whether two values are within `tolerance`.
pub fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance
}
