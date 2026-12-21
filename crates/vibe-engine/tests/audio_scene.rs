//! REQ-AUDIO-004: the sound components are read from a scene, and the default plugins play
//! them. No test needs a sound device: the output is offline.

use std::io;

use serde_json::json;
use vibe_engine::assets::AssetReader;
use vibe_engine::audio::{
    AudioGroup, AudioListener, AudioOutput, AudioOutputKind, AudioSettings, AudioSource,
    OutputStatus, Rolloff,
};
use vibe_engine::core::World;
use vibe_engine::prelude::AssetQueue;
use vibe_engine::scene::{EncodedComponent, EntityIdMap, SceneDocument, SceneSpawner};
use vibe_engine::{component_registry, Game};

/// A room with a camera that hears, a machine that hums, and music.
const ROOM: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Room",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Camera",
            "components": { "AudioListener": {} }
        },
        {
            "id": "00000000-0000-0000-0000-000000000003",
            "name": "Machine",
            "transform": { "position": [2.0, 0.0, 0.0] },
            "components": {
                "AudioSource": { "sound": "sounds/hum.wav", "looped": true, "min_distance": 2.0 }
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000004",
            "name": "Music",
            "components": {
                "AudioSource": {
                    "sound": "music/menu.wav",
                    "group": "Music",
                    "streamed": true,
                    "spatial": false,
                    "autoplay": false
                }
            }
        }
    ]
}"#;

fn entity(world: &World, scene: &SceneDocument, index: usize) -> vibe_engine::ecs::Entity {
    let ids = world.resource::<EntityIdMap>();
    ids.get_entity(scene.entities[index].id).expect("spawned")
}

#[test]
fn req_audio_004_the_sound_components_of_a_scene_file_are_spawned_with_defaults() {
    let scene = SceneDocument::from_json(ROOM).expect("the scene is read");
    let mut world = World::new();
    world.insert_resource(component_registry());

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    assert_eq!(warnings, []);
    let camera = entity(&world, &scene, 0);
    assert_eq!(world.get::<AudioListener>(camera), Some(&AudioListener {}));
    let machine = world
        .get::<AudioSource>(entity(&world, &scene, 1))
        .expect("a source");
    let expected = AudioSource::new("sounds/hum.wav")
        .looping()
        .with_distances(2.0, 500.0);
    assert_eq!(machine, &expected);
    let music = world
        .get::<AudioSource>(entity(&world, &scene, 2))
        .expect("a source");
    assert_eq!(music.group, AudioGroup::Music);
    assert!(music.streamed && !music.spatial && !music.autoplay);
    assert_eq!(music.rolloff, Rolloff::Inverse);
    assert_eq!((music.volume, music.pitch), (1.0, 1.0));
}

#[test]
fn req_audio_004_the_sound_components_go_through_the_encoding() {
    let registry = component_registry();
    let source = json!({ "sound": "a.ogg", "group": "Music", "pitch": 1.5 });
    let listener = json!({});
    let mut world = World::new();
    let (from_text, from_bytes) = (world.spawn_empty(), world.spawn_empty());

    for (name, data) in [("AudioSource", &source), ("AudioListener", &listener)] {
        assert_eq!(
            registry.spawn(name, &mut world, from_text, data),
            Ok(()),
            "{name}"
        );
        let encoded = registry.encode(name, data).expect("the data is encoded");
        assert!(
            matches!(encoded.data, EncodedComponent::Binary(_)),
            "{name}"
        );
        let spawned = registry.spawn_encoded(name, &mut world, from_bytes, &encoded.data);
        assert_eq!(spawned, Ok(Vec::new()), "{name}");
    }

    assert_eq!(
        world.get::<AudioSource>(from_bytes),
        world.get::<AudioSource>(from_text)
    );
    assert_eq!(
        world.get::<AudioSource>(from_bytes).map(|s| s.pitch),
        Some(1.5)
    );
    assert!(world.get::<AudioListener>(from_bytes).is_some());
}

/// REQ-AUDIO-013, criterion 4: a scene that leaves the setting out keeps the entity, and
/// the setting goes through the text and the binary encoding.
#[test]
fn req_audio_013_the_despawn_setting_goes_through_the_encoding() {
    let registry = component_registry();
    let mut world = World::new();
    for (data, despawn) in [
        (json!({ "sound": "a.ogg" }), false),
        (
            json!({ "sound": "a.ogg", "despawned_when_ended": true }),
            true,
        ),
    ] {
        let (from_text, from_bytes) = (world.spawn_empty(), world.spawn_empty());
        let spawned = registry.spawn("AudioSource", &mut world, from_text, &data);
        assert_eq!(spawned, Ok(()));
        let encoded = registry
            .encode("AudioSource", &data)
            .expect("the data is encoded");
        let spawned = registry.spawn_encoded("AudioSource", &mut world, from_bytes, &encoded.data);
        assert_eq!(spawned, Ok(Vec::new()));
        for entity in [from_text, from_bytes] {
            let source = world.get::<AudioSource>(entity).expect("a source");
            assert_eq!(source.despawned_when_ended, despawn, "{data}");
        }
    }
}

/// A WAV file of 0.1 s of a constant level: mono, 16-bit, 48 kHz.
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

#[test]
fn req_audio_004_the_default_plugins_play_the_sources_of_a_scene() {
    let reader = AssetReader::new(|path| match path.to_str() {
        Some("sounds/hum.wav" | "music/menu.wav") => Ok(wav()),
        _ => Err(io::Error::new(io::ErrorKind::NotFound, "no such file")),
    });
    let scene = SceneDocument::from_json(ROOM).expect("the scene is read");
    let output = AudioSettings {
        output: AudioOutputKind::Offline {
            sample_rate: 48_000,
        },
        ..AudioSettings::default()
    };
    let mut app = Game::new()
        .scene_document(scene.clone())
        .resource(reader)
        .resource(output)
        .into_app();

    // The sounds are read on the loading threads; a source plays from the frame in which its
    // sound is loaded (REQ-AUDIO-007).
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    let machine = entity(app.world(), &scene, 1);
    let music = entity(app.world(), &scene, 2);
    let output = app.world().resource::<AudioOutput>();
    assert_eq!(output.status(), OutputStatus::Offline);
    assert!(output.is_playing(machine));
    assert!(!output.is_playing(music));
}
