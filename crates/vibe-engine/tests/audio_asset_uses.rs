//! REQ-AUDIO-006, criteria 6 and 7, and REQ-AUDIO-007, criteria 6 and 7: a sound that no
//! source uses is removed, a hold keeps one, the sounds of scenes go into a pack and play
//! from it, and a source whose sound is loaded already plays in its first frame.
//!
//! The tests run an app without a window and with an offline sound output, so they need no
//! sound device.

mod asset_files;

use std::collections::HashMap;
use std::io::Cursor;
use std::time::Duration;

use asset_files::*;
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetRoot};
use vibe_engine::assets_of_scenes;
use vibe_engine::audio::AudioOutputKind;
use vibe_engine::ecs::{Entity, With};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument, SceneError, SceneSources};

const STEP: &str = "sounds/step.wav";
const MUSIC: &str = "music/theme.wav";

/// A mono WAV file of 0.1 s of a constant level, 16-bit at 48 kHz.
fn wav() -> Vec<u8> {
    let frames: u32 = 4_800;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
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

fn sound_files() -> Files {
    let files = Files::default();
    files.write(STEP, wav());
    files.write(MUSIC, wav());
    files
}

fn offline() -> AudioSettings {
    AudioSettings {
        output: AudioOutputKind::Offline {
            sample_rate: 48_000,
        },
        ..AudioSettings::default()
    }
}

/// An app with an offline output that removes an unused asset in the frame in which its
/// last use ended.
fn sound_app(files: &Files) -> App {
    Game::new()
        .resource(files.reader())
        .resource(offline())
        .resource(AssetRemovalWait(Duration::ZERO))
        .into_app()
}

fn output(app: &App) -> &AudioOutput {
    app.world().resource::<AudioOutput>()
}

fn sound_state(app: &App, name: &str) -> LoadState {
    let sounds = app.world().resource::<Assets<Sound>>();
    sounds.load_state(&handle(app, name))
}

/// Criterion 6 of REQ-AUDIO-006: a sound that no source names leaves its store, and a
/// source that names it later reads it again and plays it.
#[test]
fn req_audio_006_a_sound_that_no_source_uses_is_removed_and_read_again() {
    let files = sound_files();
    let mut app = sound_app(&files);
    let first = app.world_mut().spawn(AudioSource::new(STEP).not_spatial());
    let second = app.world_mut().spawn(AudioSource::new(STEP).not_spatial());
    settle(&mut app);
    assert_eq!(sound_state(&app, STEP), LoadState::Loaded);

    app.world_mut().despawn(first);
    app.update();
    assert_eq!(
        sound_state(&app, STEP),
        LoadState::Loaded,
        "one source is left"
    );

    app.world_mut().despawn(second);
    app.update();
    assert_eq!(sound_state(&app, STEP), LoadState::NotLoaded);
    assert!(app.world().resource::<Assets<Sound>>().is_empty());
    assert_eq!(files.reads_of(STEP), 1);

    let again = app.world_mut().spawn(AudioSource::new(STEP).not_spatial());
    settle(&mut app);
    assert_eq!(sound_state(&app, STEP), LoadState::Loaded);
    assert!(output(&app).is_playing(again));
    assert_eq!(files.reads_of(STEP), 2);
}

/// Criterion 6 of REQ-AUDIO-006 and criterion 6 of REQ-AUDIO-007: a held sound is loaded
/// without a source and stays when its sources are gone; a source of a sound that is
/// loaded already plays in the frame in which it appears.
#[test]
fn req_audio_006_a_held_sound_stays_and_plays_at_once() {
    let files = sound_files();
    let mut app = sound_app(&files);
    let world = app.world_mut();
    let mut names = world.remove_resource::<AssetNames>().expect("the names");
    let held: Handle<Sound> = world.resource_mut::<AssetHolds>().hold(&mut names, STEP);
    world.insert_resource(names);
    settle(&mut app);
    assert_eq!(sound_state(&app, STEP), LoadState::Loaded);

    let step = app.world_mut().spawn(AudioSource::new(STEP).not_spatial());
    app.update();
    assert!(output(&app).is_playing(step));
    app.world_mut().despawn(step);
    app.update();
    assert_eq!(
        sound_state(&app, STEP),
        LoadState::Loaded,
        "the hold keeps it"
    );

    app.world_mut().resource_mut::<AssetHolds>().end(held);
    app.update();
    assert_eq!(sound_state(&app, STEP), LoadState::NotLoaded);
    assert_eq!(files.reads_of(STEP), 1);
}

/// A level whose entities name a sound and streamed music.
fn level() -> SceneDocument {
    let source = |id: u128, name: &str, source: &AudioSource| {
        let data = ComponentData::from_value(source).expect("the component is written");
        EntityData::with_id(Uuid::from_u128(id), name).with_component("AudioSource", data)
    };
    let mut scene = SceneDocument::new("Level");
    scene.entities = vec![
        source(1, "Step", &AudioSource::new(STEP).not_spatial()),
        source(
            2,
            "Music",
            &AudioSource::new(MUSIC).streaming().not_spatial(),
        ),
        source(3, "Silent", &AudioSource::default()),
    ];
    scene
}

/// Criterion 7 of REQ-AUDIO-006 and criterion 7 of REQ-AUDIO-007: the build step finds the
/// sounds that the scenes name, and a game that is given the pack plays them from it,
/// streamed or not, without a file of the root.
#[test]
fn req_audio_006_the_sounds_of_scenes_go_into_a_pack_and_play_from_it() {
    let files = sound_files();
    let scenes: HashMap<String, SceneDocument> = [("level.vscene".to_owned(), level())].into();
    let sources = SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    });
    let root = AssetRoot::default();
    let found = assets_of_scenes(&["level.vscene"], &sources, &root, &files.reader())
        .expect("the assets of the scene");
    let names: Vec<&str> = found.names().collect();
    assert_eq!(names, [MUSIC, STEP]);

    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&root, &files.reader(), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let mut app = Game::new()
        .scene_document(level())
        .resource(offline())
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut app);

    let sounds = app.world().resource::<Assets<Sound>>();
    assert_eq!(sounds.len(), 1);
    let streams = app.world().resource::<Assets<StreamedSound>>();
    assert_eq!(streams.len(), 1);
    let entities: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<AudioSource>>();
        query.iter(world).collect()
    };
    let playing = entities
        .iter()
        .filter(|entity| output(&app).is_playing(**entity));
    assert_eq!(playing.count(), 2);
}

/// Criterion 7 of REQ-AUDIO-006: the build step reads an `AudioSource` of a scene file as the
/// spawner does, with the defaults of the fields that the file leaves out, and finds its
/// sound.
#[test]
fn req_audio_006_a_source_with_fields_left_out_is_found_for_the_pack() {
    const ROOM: &str = r#"{
        "format_version": 3,
        "id": "00000000-0000-0000-0000-000000000001",
        "name": "Room",
        "entities": [
            {
                "id": "00000000-0000-0000-0000-000000000002",
                "name": "Machine",
                "components": {
                    "AudioSource": {
                        "sound": "sounds/step.wav", "looped": true, "min_distance": 2.0
                    }
                }
            },
            {
                "id": "00000000-0000-0000-0000-000000000003",
                "name": "Music",
                "components": { "AudioSource": { "sound": "music/theme.wav", "streamed": true } }
            }
        ]
    }"#;
    let scene = SceneDocument::from_json(ROOM).expect("the scene is read");
    let sources = SceneSources::new(move |path| match path {
        "room.vscene" => Ok(scene.clone()),
        _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    });
    let root = AssetRoot::default();
    let found = assets_of_scenes(&["room.vscene"], &sources, &root, &sound_files().reader())
        .expect("the assets of the scene");
    assert_eq!(found.names().collect::<Vec<_>>(), [MUSIC, STEP]);
}
