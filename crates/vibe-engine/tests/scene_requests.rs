//! A running game loads, removes and changes scenes (REQ-SCENE-025).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run frame
//! by frame with `App::update`. A system of the game asks for scenes, and another one
//! writes down the names of the entities that it sees in each frame.

use std::path::PathBuf;
use std::sync::{Mutex, Once};

use serde::{Deserialize, Serialize};
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::{component, resource, Query, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneError;
use vibe_engine::InitialSceneError;

mod scenes_from_pack;

const MENU: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000a0",
    "name": "Menu",
    "entities": [
        { "id": "00000000-0000-0000-0000-0000000000a1", "name": "Button" }
    ]
}"#;

const LEVEL: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000b0",
    "name": "Level",
    "entities": [
        { "id": "00000000-0000-0000-0000-0000000000b1", "name": "Floor" },
        {
            "id": "00000000-0000-0000-0000-0000000000b2",
            "name": "Player",
            "parent": "00000000-0000-0000-0000-0000000000b1",
            "components": { "Health": { "points": 7 } }
        }
    ]
}"#;

const BROKEN: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000c0",
    "name": "Broken",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-0000000000c1",
            "name": "Orphan",
            "parent": "00000000-0000-0000-0000-0000000000c9"
        }
    ]
}"#;

/// A scene that fails, with names that no other scene of this file has, so that its line in
/// the log is found among the lines that other tests write at the same time.
const LOGGED: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000d0",
    "name": "Logged",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-0000000000d1",
            "name": "Logged orphan",
            "parent": "00000000-0000-0000-0000-0000000000d9"
        }
    ]
}"#;

/// Every line that was written to the log, with its level.
static LINES: Mutex<Vec<(log::Level, String)>> = Mutex::new(Vec::new());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let mut lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
        lines.push((record.level(), record.args().to_string()));
    }

    fn flush(&self) {}
}

/// Sends the log of this test program to `LINES`.
fn collect_the_log() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Collect).expect("no other logger in this test program");
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// The lines of the log that name `what`, with their level.
fn lines_with(what: &str) -> Vec<(log::Level, String)> {
    let lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
    lines
        .iter()
        .filter(|(_, line)| line.contains(what))
        .cloned()
        .collect()
}

#[derive(Serialize, Deserialize)]
struct Health {
    points: u32,
}
component!(Health);

/// What the system of the game asks for, one entry for each frame, and what it got.
#[derive(Default)]
struct Plan {
    steps: Vec<Step>,
    requests: Vec<SceneRequest>,
    /// The names that the system saw in each frame, sorted.
    seen: Vec<Vec<String>>,
}
resource!(Plan);

enum Step {
    Nothing,
    Load(SceneSource),
    Change(SceneSource),
    /// Removes the scene of the request with this index.
    Remove(usize),
    RemoveInitial,
}

/// The system of the game: it looks at the world, and then asks for what the plan says.
fn play(mut plan: ResMut<Plan>, mut scenes: ResMut<Scenes>, names: Query<&Name>) {
    let mut seen: Vec<String> = names.iter().map(|name| name.as_str().to_owned()).collect();
    seen.sort();
    plan.seen.push(seen);
    if plan.steps.is_empty() {
        return;
    }
    match plan.steps.remove(0) {
        Step::Nothing => {}
        Step::Load(scene) => {
            let request = scenes.load(scene);
            plan.requests.push(request);
        }
        Step::Change(scene) => {
            let request = scenes.change_to(scene);
            plan.requests.push(request);
        }
        Step::Remove(index) => scenes.remove(plan.requests[index]),
        Step::RemoveInitial => {
            let initial = scenes.initial().expect("an initial scene");
            scenes.remove(initial);
        }
    }
}

/// A game that follows the plan, with an entity that it made in code.
fn game(game: Game, steps: Vec<Step>) -> App {
    let mut app = game.register_component::<Health>("Health").into_app();
    app.insert_resource(Plan {
        steps,
        ..Default::default()
    });
    app.add_system(play);
    app.world_mut().spawn(Name::new("Made in code"));
    app
}

/// Runs frames, and returns what the system saw in each.
fn run(app: &mut App, frames: usize) -> Vec<Vec<String>> {
    for _ in 0..frames {
        app.update();
    }
    std::mem::take(&mut app.world_mut().resource_mut::<Plan>().seen)
}

fn state(app: &App, index: usize) -> SceneState {
    let request = app.world().resource::<Plan>().requests[index];
    app.world().resource::<Scenes>().state(request)
}

fn text(scene: &'static str) -> SceneSource {
    SceneSource::Embedded(scene)
}

fn names(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    names.push("Made in code".to_owned());
    names.sort();
    names
}

fn temp_scene(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("vibe-{}-{name}.vscene", std::process::id()))
}

/// Criteria 1, 4, 5 and 7: a scene that a system asks for, from text, from a file and from
/// a document, is waiting in that frame and is there for the systems of the next one, with
/// the components that the game registered.
#[test]
fn req_scene_025_a_scene_that_is_asked_for_is_there_in_the_next_frame() {
    let file = temp_scene("requests-menu");
    std::fs::write(&file, MENU).expect("the scene file is written");
    let document = SceneDocument::from_json(LEVEL).expect("the scene is read");
    let steps = vec![
        Step::Load(SceneSource::File(file.clone())),
        Step::Load(SceneSource::Document(document)),
    ];
    let mut app = game(Game::new(), steps);

    assert_eq!(run(&mut app, 1), [names(&[])]);
    assert!(matches!(state(&app, 0), SceneState::Waiting));
    assert_eq!(run(&mut app, 1), [names(&["Button"])]);
    assert!(state(&app, 0).is_loaded());
    assert!(matches!(state(&app, 1), SceneState::Waiting));
    assert_eq!(
        run(&mut app, 2),
        vec![names(&["Button", "Floor", "Player"]); 2]
    );
    assert!(state(&app, 1).is_loaded());
    std::fs::remove_file(&file).expect("the scene file is removed");

    let world = app.world_mut();
    let health: Vec<u32> = world
        .query::<&Health>()
        .iter(world)
        .map(|health| health.points)
        .collect();
    assert_eq!(health, [7]);
    assert_eq!(world.resource::<Scenes>().loaded().len(), 2);
    assert_eq!(world.resource::<Scenes>().initial(), None);
}

/// Criteria 2 and 4: a scene that a system asks to be removed is gone for the systems of
/// the next frame. The other scene and the entity made in code stay.
#[test]
fn req_scene_025_a_scene_that_is_removed_is_gone_in_the_next_frame() {
    let steps = vec![
        Step::Load(text(MENU)),
        Step::Load(text(LEVEL)),
        Step::Remove(0),
    ];
    let mut app = game(Game::new(), steps);
    run(&mut app, 2);

    assert_eq!(run(&mut app, 1), [names(&["Button", "Floor", "Player"])]);
    assert_eq!(run(&mut app, 2), vec![names(&["Floor", "Player"]); 2]);
    assert!(matches!(state(&app, 0), SceneState::Removed));
    assert!(state(&app, 1).is_loaded());
}

/// Criteria 3 and 4: a change removes every loaded scene and loads the new one between two
/// frames. No frame sees both, and no frame sees neither.
#[test]
fn req_scene_025_a_change_removes_every_scene_and_loads_the_new_one_in_one_step() {
    let steps = vec![
        Step::Load(text(MENU)),
        Step::Change(text(LEVEL)),
        Step::Change(text(LEVEL)),
    ];
    let mut app = game(Game::new().scene_embedded(MENU), steps);
    // The initial scene has the ids of the first request, which is refused.
    assert_eq!(run(&mut app, 2), vec![names(&["Button"]); 2]);
    assert!(state(&app, 0).is_failed());

    assert_eq!(run(&mut app, 1), [names(&["Floor", "Player"])]);
    assert!(state(&app, 1).is_loaded());
    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("an initial scene");
    assert!(matches!(scenes.state(initial), SceneState::Removed));

    // A change to the scene that is loaded loads it again.
    assert_eq!(run(&mut app, 2), vec![names(&["Floor", "Player"]); 2]);
    assert!(matches!(state(&app, 1), SceneState::Removed));
    assert!(state(&app, 2).is_loaded());
    assert_eq!(app.world().resource::<Scenes>().loaded().len(), 1);
}

/// Criterion 5: a load that fails has the state failed, with the error, and leaves the
/// world as it was. A change that fails removes nothing.
#[test]
fn req_scene_025_a_failed_load_leaves_the_world_as_it_was() {
    let missing = SceneSource::File(temp_scene("requests-no-such-file"));
    let steps = vec![
        Step::Load(text(MENU)),
        Step::Load(text(BROKEN)),
        Step::Change(missing),
        Step::Change(text("this is no scene")),
        Step::Change(text(BROKEN)),
    ];
    let mut app = game(Game::new(), steps);

    assert_eq!(run(&mut app, 8)[1..], vec![names(&["Button"]); 7]);
    assert!(state(&app, 0).is_loaded());
    let error = |index: usize| match state(&app, index) {
        SceneState::Failed(error) => error,
        other => panic!("the request {index} is {other:?}"),
    };
    assert!(matches!(*error(1), SceneError::DanglingParent { .. }));
    assert!(matches!(*error(2), SceneError::Io(_)));
    assert!(matches!(*error(3), SceneError::Json(_)));
    assert!(matches!(*error(4), SceneError::DanglingParent { .. }));
    assert!(!app.world().contains_resource::<InitialSceneError>());
}

/// Criterion 5: a failed load is written to the log once, as an error, and not again in the
/// frames after it.
#[test]
fn req_scene_025_a_failed_load_is_written_to_the_log_once() {
    collect_the_log();
    let steps = vec![Step::Load(text(LOGGED))];
    let mut app = game(Game::new(), steps);

    run(&mut app, 6);
    assert!(matches!(state(&app, 0), SceneState::Failed(_)));
    let lines = lines_with("Logged orphan");
    assert_eq!(lines.len(), 1, "the failure is written once: {lines:?}");
    let (level, line) = &lines[0];
    assert_eq!(*level, log::Level::Error);
    assert!(
        line.contains("is not loaded") && line.contains("0000000000d9"),
        "the line says that the scene is not loaded, and why: {line}"
    );
}

/// Criterion 6: the scene of `Game` is the first request. It is there before the first
/// system runs, and it is removed and changed like any other.
#[test]
fn req_scene_025_the_initial_scene_is_the_first_request() {
    let steps = vec![Step::Nothing, Step::RemoveInitial, Step::RemoveInitial];
    let mut app = game(Game::new().scene_embedded(MENU), steps);

    assert_eq!(run(&mut app, 2), vec![names(&["Button"]); 2]);
    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("an initial scene");
    assert!(scenes.state(initial).is_loaded());
    assert_eq!(scenes.loaded(), [initial]);

    // The removal was asked for in the second frame. The second removal finds no loaded
    // scene, and changes nothing.
    assert_eq!(run(&mut app, 3), vec![names(&[]); 3]);
    let scenes = app.world().resource::<Scenes>();
    assert!(matches!(scenes.state(initial), SceneState::Removed));
}

/// Criterion 6, with REQ-SCENE-002: an initial scene that fails gives the state failed and
/// the resource `InitialSceneError`, with the same error.
#[test]
fn req_scene_025_an_initial_scene_that_fails_has_the_state_failed() {
    let mut app = game(Game::new().scene_embedded(BROKEN), Vec::new());
    assert_eq!(run(&mut app, 2), vec![names(&[]); 2]);

    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("an initial scene");
    let SceneState::Failed(error) = scenes.state(initial) else {
        panic!("the initial scene did not fail");
    };
    let failure = app.world().resource::<InitialSceneError>();
    assert!(std::sync::Arc::ptr_eq(&error, &failure.error));
}
