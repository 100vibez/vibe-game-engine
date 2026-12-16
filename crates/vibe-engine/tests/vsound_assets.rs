//! The `.vsound` file that an `AudioSource` names as an asset: loading, waiting, playing,
//! failing, holding, packs and scene files (REQ-AUDIO-011).
//!
//! The tests run an app without a window and with an offline sound output, so they need no
//! sound device. The files are in memory.

mod asset_files;

use std::io::Cursor;

use asset_files::*;
use serde_json::json;
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetRoot};
use vibe_engine::assets_of_scenes;
use vibe_engine::audio::{AudioOutputKind, SoundDescription};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument, SceneSources};

const JUMP: &str = "sounds/jump.vsound";
const TEXT: &str = include_str!("../../../assets/sounds/jump.vsound");
const RATE: u32 = 48_000;

fn sound_files() -> Files {
    let files = Files::default();
    files.write(JUMP, TEXT.as_bytes().to_vec());
    files
}

/// A game with an offline output, reading `files`.
fn game(files: &Files) -> Game {
    let output = AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        ..AudioSettings::default()
    };
    Game::new().resource(files.reader()).resource(output)
}

fn description_state(app: &App, name: &str) -> LoadState {
    let descriptions = app.world().resource::<Assets<SoundDescription>>();
    descriptions.load_state(&handle(app, name))
}

fn output(app: &App) -> &AudioOutput {
    app.world().resource::<AudioOutput>()
}

/// The left channel of the next `frames` frames of the output, from its first sound.
fn heard(app: &mut App, frames: usize) -> Vec<f32> {
    let mut output = app.world_mut().resource_mut::<AudioOutput>();
    let mixed = output.render(frames).expect("an offline output");
    let first = mixed.iter().position(|frame| frame[0] != 0.0);
    let first = first.unwrap_or(mixed.len());
    mixed[first..].iter().map(|frame| frame[0]).collect()
}

// REQ-AUDIO-011, criteria 1 and 2
#[test]
fn req_audio_011_a_source_waits_for_its_vsound_file_and_plays_it() {
    let files = sound_files();
    files.close();
    let mut app = game(&files).into_app();
    let source = AudioSource::new(JUMP)
        .with_seed(4)
        .streaming()
        .not_spatial();
    let entity = app.world_mut().spawn(source);
    app.update();
    assert_eq!(description_state(&app, JUMP), LoadState::Loading);
    assert!(has::<WaitingForAssets>(&app, entity));
    assert!(output(&app).is_waiting(entity));
    let handles = app.world().get::<AudioSourceAssets>(entity).copied();
    let handles = handles.expect("the handles of the source");
    assert_eq!(handles.description(), Some(handle(&app, JUMP)));
    assert_eq!((handles.sound(), handles.stream()), (None, None));

    files.open();
    settle(&mut app);
    app.update();

    assert_eq!(description_state(&app, JUMP), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity) && !has::<FailedAssets>(&app, entity));
    let jump = SoundDescription::parse(TEXT).expect("the jump");
    let descriptions = app.world().resource::<Assets<SoundDescription>>();
    assert_eq!(
        descriptions.get(&handles.description().expect("a handle")),
        Some(&jump)
    );
    assert!(output(&app).is_playing(entity));
    let samples = jump.render(4, RATE);
    let heard = heard(&mut app, RATE as usize / 2);
    assert!(heard.len() >= samples.len() - 1);
    for (heard, sample) in heard.iter().zip(&samples[1..]) {
        assert!((heard - sample).abs() < 1e-6, "{heard} for {sample}");
    }
    assert_eq!(files.reads_of(JUMP), 1);
}

// REQ-AUDIO-011, criterion 1
#[test]
fn req_audio_011_a_vsound_file_that_is_wrong_fails_once_with_the_line() {
    let wrong = "sounds/wrong.vsound";
    let files = sound_files();
    files.write(wrong, b"wave = 'square'\npitch = 'high'\n".to_vec());
    let mut app = game(&files).into_app();
    let reasons = [
        (wrong, "line 2: invalid type"),
        ("sounds/missing.vsound", "no such file"),
    ];
    let entities = reasons.map(|(name, _)| app.world_mut().spawn(AudioSource::new(name)));
    settle(&mut app);
    for ((name, reason), entity) in reasons.into_iter().zip(entities) {
        let LoadState::Failed(found) = description_state(&app, name) else {
            panic!("{name} did not fail");
        };
        assert!(found.contains(reason), "{name}: {found}");
        assert!(has::<FailedAssets>(&app, entity), "{name}");
        app.update();
        assert!(!output(&app).is_playing(entity) && !output(&app).is_waiting(entity));
        assert_eq!(files.reads_of(name), 1);
    }
}

// REQ-AUDIO-011, criterion 5
#[test]
fn req_audio_011_a_game_holds_a_vsound_file_without_an_entity() {
    let files = sound_files();
    let mut app = app(&files);
    let held: Handle<SoundDescription> = {
        let world = app.world_mut();
        let mut names = world.remove_resource::<AssetNames>().expect("the names");
        let mut holds = world.resource_mut::<AssetHolds>();
        let held = holds.hold(&mut names, JUMP);
        world.insert_resource(names);
        held
    };
    settle(&mut app);
    let descriptions = app.world().resource::<Assets<SoundDescription>>();
    assert!(descriptions.get(&held).is_some());
}

fn level() -> SceneDocument {
    let mut scene = SceneDocument::new("Level");
    let source = ComponentData::from(json!({ "sound": JUMP, "seed": 7, "autoplay": false }));
    let hero = EntityData::with_id(Uuid::from_u128(1), "Hero");
    scene.entities = vec![hero.with_component("AudioSource", source)];
    scene
}

// REQ-AUDIO-011, criterion 5
#[test]
fn req_audio_011_the_vsound_file_of_a_source_goes_into_the_pack_of_a_scene() {
    let files = sound_files();
    let root = AssetRoot::default();
    let sources = SceneSources::new(move |_| Ok(level()));
    let found = assets_of_scenes(&["a.vscene"], &sources, &root, &files.reader());
    let found = found.expect("the assets are found");
    let names: Vec<&str> = found.names().collect();
    assert_eq!(names, [JUMP]);

    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&root, &files.reader(), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let mut app = Game::new()
        .scene_document(level())
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut app);
    app.update();
    assert_eq!(description_state(&app, JUMP), LoadState::Loaded);
}

// REQ-AUDIO-011, criterion 3
#[test]
fn req_audio_011_a_scene_file_gives_a_source_its_seed() {
    let mut app = Game::new().scene_document(level()).into_app();
    app.update();
    let world = app.world_mut();
    let mut sources = world.query::<&AudioSource>();
    let expected = AudioSource::new(JUMP).with_seed(7).without_autoplay();
    assert_eq!(sources.iter(world).collect::<Vec<_>>(), [&expected]);
}
