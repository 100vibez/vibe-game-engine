//! Tests of the initial scene of a `Game` (REQ-SCENE-002 and REQ-SCENE-008).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run with
//! `App::update`.

use std::path::PathBuf;

use vibe_engine::core::{App, Name, Plugin};
use vibe_engine::ecs::*;
use vibe_engine::scene::{EntityIdMap, SceneDocument, SceneError};
use vibe_engine::{Game, InitialSceneError};

/// The names in the scene of [`document`], sorted.
const NAMES: [&str; 2] = ["Floor", "Player"];

const EMBEDDED: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Embedded",
    "entities": [
        { "id": "00000000-0000-0000-0000-000000000002", "name": "Player" },
        { "id": "00000000-0000-0000-0000-000000000003", "name": "Floor" }
    ]
}"#;

const DANGLING_PARENT: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Broken",
    "entities": [
        { "id": "00000000-0000-0000-0000-000000000002", "name": "Floor" },
        {
            "id": "00000000-0000-0000-0000-000000000003",
            "name": "Orphan",
            "parent": "00000000-0000-0000-0000-000000000009"
        }
    ]
}"#;

fn document() -> SceneDocument {
    SceneDocument::from_json(EMBEDDED).expect("the scene is read")
}

/// A path in the temporary folder that no other test uses.
fn temp_scene(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("vibe-{}-{name}.vscene", std::process::id()))
}

/// What a system of the game found in the world on one run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    names: Vec<String>,
    document: bool,
    id_map: bool,
    failure: bool,
}

/// What the startup system found, and what the frame system found on each of its runs.
#[derive(Default)]
struct Record {
    startup: Vec<Seen>,
    frames: Vec<Seen>,
}
vibe_engine::resource!(Record);

fn look(world: &mut World) -> Seen {
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.as_str().to_string())
        .collect();
    names.sort();
    Seen {
        names,
        document: world.contains_resource::<SceneDocument>(),
        id_map: world.contains_resource::<EntityIdMap>(),
        failure: world.contains_resource::<InitialSceneError>(),
    }
}

fn record_startup(world: &mut World) {
    let seen = look(world);
    world.resource_mut::<Record>().startup.push(seen);
}

fn record_frame(world: &mut World) {
    let seen = look(world);
    world.resource_mut::<Record>().frames.push(seen);
}

/// The plugin of a game: one startup system and one system of every frame.
struct Recorder;

impl Plugin for Recorder {
    fn build(&self, app: &mut App) {
        app.insert_resource(Record::default());
        app.add_startup_system(record_startup);
        app.add_system(record_frame);
    }
}

fn record(app: &App) -> &Record {
    app.world().get_resource::<Record>().expect("the record")
}

fn loaded() -> Seen {
    Seen {
        names: NAMES.map(String::from).to_vec(),
        document: true,
        id_map: true,
        failure: false,
    }
}

fn failed() -> Seen {
    Seen {
        names: Vec::new(),
        document: false,
        id_map: false,
        failure: true,
    }
}

/// Runs one frame and checks that the startup system and the frame system saw the scene.
fn assert_scene_on_first_run(game: Game) {
    let mut app = game.into_app();

    app.update();

    let record = record(&app);
    assert_eq!(record.frames, [loaded()]);
    assert_eq!(record.startup, [loaded()]);
}

// --- REQ-SCENE-008 ---

#[test]
fn req_scene_008_an_embedded_scene_is_there_on_the_first_run() {
    assert_scene_on_first_run(Game::new().plugin(Recorder).scene_embedded(EMBEDDED));
}

#[test]
fn req_scene_008_a_scene_document_is_there_on_the_first_run() {
    assert_scene_on_first_run(Game::new().plugin(Recorder).scene_document(document()));
}

#[test]
fn req_scene_008_a_scene_file_is_there_on_the_first_run() {
    let path = temp_scene("file");
    document().save(&path).expect("the scene is written");

    assert_scene_on_first_run(Game::new().plugin(Recorder).scene(&path));

    std::fs::remove_file(&path).expect("the scene file is removed");
}

#[test]
fn req_scene_008_the_order_of_plugin_and_scene_does_not_matter() {
    assert_scene_on_first_run(Game::new().scene_embedded(EMBEDDED).plugin(Recorder));
    assert_scene_on_first_run(Game::new().scene_document(document()).plugin(Recorder));
}

#[test]
fn req_scene_008_after_a_failed_load_the_systems_run_and_find_the_failure() {
    let game = Game::new().plugin(Recorder).scene_embedded(DANGLING_PARENT);
    let mut app = game.into_app();

    app.update();

    let record = record(&app);
    assert_eq!(record.startup, [failed()]);
    assert_eq!(record.frames, [failed()]);
}

// --- REQ-SCENE-002 ---

#[test]
fn req_scene_002_a_missing_file_is_tried_once() {
    let path = temp_scene("missing");
    let _ = std::fs::remove_file(&path);
    let mut app = Game::new().plugin(Recorder).scene(&path).into_app();

    app.update();
    // A second attempt would now find the file and spawn its two entities.
    document().save(&path).expect("the scene is written");
    for _ in 0..3 {
        app.update();
    }
    std::fs::remove_file(&path).expect("the scene file is removed");

    assert_eq!(record(&app).frames, vec![failed(); 4]);
    let failure = app
        .world()
        .get_resource::<InitialSceneError>()
        .expect("the failure");
    assert!(matches!(*failure.error, SceneError::Io(_)));
}

#[test]
fn req_scene_002_a_scene_that_is_not_valid_adds_no_entity_in_any_frame() {
    let mut app = Game::new().scene_embedded(DANGLING_PARENT).into_app();
    let mut counts = Vec::new();

    for _ in 0..4 {
        app.update();
        counts.push(app.world().entity_count());
    }

    assert_eq!(counts, vec![counts[0]; 4]);
    let mut names = app.world_mut().query::<&Name>();
    assert_eq!(names.iter(app.world()).count(), 0);
}

#[test]
fn req_scene_002_the_failure_is_a_value_that_names_the_entity() {
    let mut app = Game::new().scene_embedded(DANGLING_PARENT).into_app();

    app.update();

    let failure = app
        .world()
        .get_resource::<InitialSceneError>()
        .expect("the failure");
    let SceneError::DanglingParent { name, .. } = &*failure.error else {
        panic!("expected a dangling parent, got {:?}", failure.error);
    };
    assert_eq!(name, "Orphan");
}

#[test]
fn req_scene_002_a_scene_that_loads_leaves_no_failure() {
    let mut app = Game::new().scene_embedded(EMBEDDED).into_app();

    app.update();

    assert!(!app.world().contains_resource::<InitialSceneError>());
}

#[test]
fn req_scene_002_text_that_is_not_a_scene_is_a_failure() {
    let mut app = Game::new().scene_embedded("{ not json").into_app();

    app.update();
    app.update();

    let failure = app
        .world()
        .get_resource::<InitialSceneError>()
        .expect("the failure");
    assert!(matches!(*failure.error, SceneError::Json(_)));
}
