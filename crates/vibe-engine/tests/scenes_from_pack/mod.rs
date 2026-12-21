//! A game loads its scenes from a pack by the same names (REQ-SCENE-031).
//!
//! The tests of REQ-SCENE-025 are run again with a pack that the test builds first: the
//! same scenes, the same plans and the same frames, and the game names a scene by a path
//! in place of carrying its text.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentRegistry, SceneError, SceneSources};
use vibe_engine::{
    build_scene_pack, build_scene_pack_files, component, component_registry, InitialSceneError,
    PackedSceneError, ScenePackSettings,
};

use super::{
    collect_the_log, game, lines_with, names, run, state, temp_scene, text, Health, Step, LEVEL,
    MENU,
};

const MENU_NAME: &str = "scenes/menu.vscene";
const LEVEL_NAME: &str = "scenes/level.vscene";
const LIT_NAME: &str = "scenes/lit.vscene";

/// A scene whose entity carries a setting of the scene.
const LIT: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000e0",
    "name": "Lit",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-0000000000e1",
            "name": "Sky",
            "components": { "AmbientLight": { "intensity": 0.25 } }
        }
    ]
}"#;

/// Another type under the name of `Health`, with one more field.
#[derive(Serialize, Deserialize)]
struct Armored {
    points: u32,
    #[serde(default)]
    armor: u32,
}
component!(Armored);

/// The registry of the games of these tests.
fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Health>("Health");
    registry
}

/// The text scenes that the packs are built from, by their names. None of them is a file.
fn sources() -> SceneSources {
    let texts: HashMap<&str, &str> =
        [(MENU_NAME, MENU), (LEVEL_NAME, LEVEL), (LIT_NAME, LIT)].into();
    SceneSources::new(move |name| match texts.get(name) {
        Some(text) => SceneDocument::from_json(text),
        None => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    })
}

/// Builds the pack of the three scenes in memory: the pack and its index.
fn pack_for(registry: &ComponentRegistry) -> (Vec<u8>, Vec<u8>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let settings = ScenePackSettings::default();
    let names = [MENU_NAME, LEVEL_NAME, LIT_NAME];
    let built = build_scene_pack(
        &names,
        &sources(),
        registry,
        settings,
        &mut pack,
        &mut index,
    );
    built.expect("the pack is built");
    (pack.into_inner(), index)
}

/// A game that was given the pack of the three scenes.
fn with_pack() -> Game {
    let (pack, index) = pack_for(&registry());
    Game::new().scene_pack_bytes(pack, index)
}

fn file(name: impl Into<PathBuf>) -> SceneSource {
    SceneSource::File(name.into())
}

/// The error of a request that failed.
fn failure(app: &App, index: usize) -> Arc<SceneError> {
    match state(app, index) {
        SceneState::Failed(error) => error,
        other => panic!("the request {index} is {other:?}"),
    }
}

/// What the reader of the pack said, for an error that names a scene and a pack.
fn from_pack<'a>(error: &'a SceneError, scene: &str, pack: &str) -> &'a PackedSceneError {
    let SceneError::FromPack {
        scene: named,
        pack: of,
        error: why,
    } = error
    else {
        panic!("not an error of the pack: {error:?}");
    };
    assert_eq!((named.as_str(), of.as_str()), (scene, pack));
    let text = error.to_string();
    assert!(text.contains(scene) && text.contains(pack), "{text}");
    why.downcast_ref()
        .expect("the error of the reader of the pack")
}

/// Criteria 1 and 6, as the first test of REQ-SCENE-025: a scene that a system asks for by
/// its path is read from the pack. It is waiting in that frame and is there for the systems
/// of the next one, with the components that the game registered. No such file exists.
#[test]
fn req_scene_031_a_scene_that_is_asked_for_by_its_path_comes_from_the_pack() {
    assert!(!Path::new(MENU_NAME).exists() && !Path::new(LEVEL_NAME).exists());
    let steps = vec![Step::Load(file(MENU_NAME)), Step::Load(file(LEVEL_NAME))];
    let mut app = game(with_pack(), steps);

    assert_eq!(run(&mut app, 1), [names(&[])]);
    assert!(matches!(state(&app, 0), SceneState::Waiting));
    assert_eq!(run(&mut app, 1), [names(&["Button"])]);
    assert!(state(&app, 0).is_loaded());
    assert!(matches!(state(&app, 1), SceneState::Waiting));
    let both = names(&["Button", "Floor", "Player"]);
    assert_eq!(run(&mut app, 2), vec![both; 2]);
    assert!(state(&app, 1).is_loaded());

    let world = app.world_mut();
    let mut health = world.query::<&Health>();
    let health: Vec<u32> = health.iter(world).map(|health| health.points).collect();
    assert_eq!(health, [7]);
    assert_eq!(world.resource::<Scenes>().loaded().len(), 2);
    // The text of the scene is not in the program: there is no document of it.
    assert!(!world.contains_resource::<SceneDocument>());
}

/// Criteria 1 and 6, as REQ-SCENE-025: a scene of the pack that a system asks to be
/// removed is gone for the systems of the next frame, and the other one stays.
#[test]
fn req_scene_031_a_scene_of_the_pack_is_removed_in_the_next_frame() {
    let steps = vec![
        Step::Load(file(MENU_NAME)),
        Step::Load(file(LEVEL_NAME)),
        Step::Remove(0),
    ];
    let mut app = game(with_pack(), steps);
    run(&mut app, 2);

    assert_eq!(run(&mut app, 1), [names(&["Button", "Floor", "Player"])]);
    assert_eq!(run(&mut app, 2), vec![names(&["Floor", "Player"]); 2]);
    assert!(matches!(state(&app, 0), SceneState::Removed));
    assert!(state(&app, 1).is_loaded());
}

/// Criteria 1 and 6, as REQ-SCENE-025: the first scene of the game comes from the pack and
/// is there before the first system runs. A change removes every loaded scene and loads
/// the new one from the pack between two frames.
#[test]
fn req_scene_031_the_first_scene_and_a_change_come_from_the_pack() {
    let steps = vec![
        Step::Load(file(MENU_NAME)),
        Step::Change(file(LEVEL_NAME)),
        Step::Change(file("./scenes//level.vscene")),
    ];
    let mut app = game(with_pack().scene(MENU_NAME), steps);
    // The initial scene has the ids of the first request, which is refused.
    assert_eq!(run(&mut app, 2), vec![names(&["Button"]); 2]);
    assert!(matches!(*failure(&app, 0), SceneError::IdInWorld { .. }));
    assert!(!app.world().contains_resource::<InitialSceneError>());

    assert_eq!(run(&mut app, 1), [names(&["Floor", "Player"])]);
    assert!(state(&app, 1).is_loaded());
    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("an initial scene");
    assert!(matches!(scenes.state(initial), SceneState::Removed));

    // A change to the scene that is loaded loads it again, by another spelling of its name.
    assert_eq!(run(&mut app, 2), vec![names(&["Floor", "Player"]); 2]);
    assert!(matches!(state(&app, 1), SceneState::Removed));
    assert!(state(&app, 2).is_loaded());
    assert_eq!(app.world().resource::<Scenes>().loaded().len(), 1);
}

/// What a game sees in six frames when it loads one scene, changes to another and removes
/// it. The code is the same for text files and for a pack: only the setting differs.
fn the_same_game(game_of: Game, menu: &Path, level: &Path) -> Vec<Vec<String>> {
    let steps = vec![
        Step::Load(file(menu)),
        Step::Change(file(level)),
        Step::Remove(1),
    ];
    let mut app = game(game_of, steps);
    let seen = run(&mut app, 6);
    assert!(matches!(state(&app, 0), SceneState::Removed));
    assert!(matches!(state(&app, 1), SceneState::Removed));
    seen
}

/// Criterion 2: a game without the setting reads its text files, and the same game with
/// the setting reads the pack, under the same names. Both see the same in every frame. The
/// text files are gone when the game with the pack runs.
#[test]
fn req_scene_031_the_same_game_runs_from_text_files_and_from_a_pack() {
    let (menu, level) = (temp_scene("pack-menu"), temp_scene("pack-level"));
    std::fs::write(&menu, MENU).expect("the scene file is written");
    std::fs::write(&level, LEVEL).expect("the scene file is written");
    let from_text = the_same_game(Game::new(), &menu, &level);
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let names_of_files = [menu.to_str().expect("text"), level.to_str().expect("text")];
    let settings = ScenePackSettings::default();
    let files = SceneSources::files();
    build_scene_pack(
        &names_of_files,
        &files,
        &registry(),
        settings,
        &mut pack,
        &mut index,
    )
    .expect("the pack is built");
    std::fs::remove_file(&menu).expect("the scene file is removed");
    std::fs::remove_file(&level).expect("the scene file is removed");

    let with_pack = Game::new().scene_pack_bytes(pack.into_inner(), index);
    let from_pack = the_same_game(with_pack, &menu, &level);

    assert_eq!(from_pack, from_text);
    let level_only = names(&["Floor", "Player"]);
    assert_eq!(from_text[..3], [names(&[]), names(&["Button"]), level_only]);
    assert_eq!(from_text[3..], vec![names(&[]); 3]);
}

/// Criterion 3: a name that the pack does not have makes the request fail, with an error
/// that names the scene and the pack. The text file of that name is there and is a valid
/// scene, and it is not read. A change that fails removes nothing. The failure is written
/// to the log once.
#[test]
fn req_scene_031_a_scene_that_the_pack_does_not_have_fails_and_its_file_is_not_read() {
    collect_the_log();
    let on_disk = temp_scene("pack-not-in-the-pack");
    std::fs::write(&on_disk, LEVEL).expect("the scene file is written");
    let steps = vec![
        Step::Load(file(MENU_NAME)),
        Step::Load(file(&on_disk)),
        Step::Change(file(&on_disk)),
    ];
    let mut app = game(with_pack(), steps);

    assert_eq!(run(&mut app, 7)[1..], vec![names(&["Button"]); 6]);
    std::fs::remove_file(&on_disk).expect("the scene file is removed");

    assert!(state(&app, 0).is_loaded());
    let name = on_disk.to_str().expect("text");
    for request in [1, 2] {
        let error = failure(&app, request);
        let PackedSceneError::Read { error: why, .. } = from_pack(&error, name, "in memory") else {
            panic!("the pack was read: {error:?}");
        };
        assert_eq!(why.kind(), std::io::ErrorKind::NotFound);
    }
    let lines = lines_with(name);
    let errors = lines
        .iter()
        .filter(|(level, _)| *level == log::Level::Error);
    let errors: Vec<&String> = errors.map(|(_, line)| line).collect();
    assert_eq!(errors.len(), 2, "each failure is written once: {errors:?}");
    assert!(errors[0].contains("is not loaded"), "{}", errors[0]);
}

/// Criterion 4: a pack that was built for other component types is refused. Every scene
/// with a path then fails with the reason of REQ-SCENE-029, and the first scene gives
/// `InitialSceneError`. The refusal is written to the log once. A scene that the game
/// carries as text is loaded as before.
#[test]
fn req_scene_031_a_pack_that_is_refused_fails_every_scene_and_the_first_one() {
    collect_the_log();
    let mut other = component_registry();
    other.register::<Armored>("Health");
    let (pack, index) = pack_for(&other);
    let steps = vec![Step::Load(file(LEVEL_NAME)), Step::Load(text(MENU))];
    let with_pack = Game::new().scene_pack_bytes(pack, index);

    let mut app = game(with_pack.scene(MENU_NAME), steps);

    assert_eq!(run(&mut app, 2), vec![names(&[]); 2]);
    assert_eq!(run(&mut app, 2), vec![names(&["Button"]); 2]);
    assert!(state(&app, 1).is_loaded());
    let scenes = app.world().resource::<Scenes>();
    let SceneState::Failed(first) = scenes.state(scenes.initial().expect("an initial scene"))
    else {
        panic!("the initial scene did not fail");
    };
    let initial = app.world().resource::<InitialSceneError>();
    assert!(Arc::ptr_eq(&first, &initial.error));
    let differs = "the component 'Health' has the field 'armor' in the scenes and not in this \
                   program";
    for (error, name) in [(first, MENU_NAME), (failure(&app, 0), LEVEL_NAME)] {
        let PackedSceneError::Refused(SceneError::Stamp(why)) =
            from_pack(&error, name, "in memory")
        else {
            panic!("the pack is not refused: {error:?}");
        };
        assert_eq!(why, differs);
        assert!(
            error.to_string().ends_with("Build the scenes again"),
            "{error}"
        );
    }
    let refusals = lines_with("No scene of the pack of scenes");
    let refusals = refusals.iter().filter(|(_, line)| line.contains(differs));
    assert_eq!(refusals.count(), 1);
}

/// Criterion 5: the pack is given as two files. A pack file that is not there makes every
/// scene with a path fail, with an error that names the file.
#[test]
fn req_scene_031_the_pack_is_given_as_files() {
    let folder = std::env::temp_dir().join(format!("vibe-{}-scene-pack", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let (pack, index) = (folder.join("scenes.vpack"), folder.join("scenes.vidx"));
    let settings = ScenePackSettings::default();
    let names_of_scenes = [MENU_NAME, LEVEL_NAME];
    build_scene_pack_files(
        &names_of_scenes,
        &sources(),
        &registry(),
        settings,
        &pack,
        &index,
    )
    .expect("the pack is built");
    let steps = vec![Step::Change(file(LEVEL_NAME))];

    let mut app = game(
        Game::new().scene_pack(&pack, &index).scene(MENU_NAME),
        steps,
    );
    let seen = run(&mut app, 3);
    let nowhere = folder.join("nowhere.vpack");
    let mut without = game(
        Game::new().scene_pack(&nowhere, &index).scene(MENU_NAME),
        vec![],
    );
    let seen_without = run(&mut without, 2);
    std::fs::remove_dir_all(&folder).expect("the folder is removed");

    let level = names(&["Floor", "Player"]);
    assert_eq!(seen, [names(&["Button"]), level.clone(), level]);
    assert_eq!(seen_without, vec![names(&[]); 2]);
    let failed = without.world().resource::<InitialSceneError>();
    let label = nowhere.display().to_string();
    let why = from_pack(&failed.error, MENU_NAME, &label);
    assert!(matches!(why, PackedSceneError::Pack(_)), "{why:?}");
}

/// Criterion 1, with REQ-RND-032: the settings of a scene of the pack become resources of
/// the world, as those of a text scene do.
#[test]
fn req_scene_031_the_settings_of_a_scene_of_the_pack_become_resources() {
    let mut from_pack = game(with_pack().scene(LIT_NAME), Vec::new());
    let mut from_text = game(Game::new().scene_embedded(LIT), Vec::new());

    assert_eq!(run(&mut from_pack, 1), [names(&["Sky"])]);
    assert_eq!(run(&mut from_text, 1), [names(&["Sky"])]);

    let light = |app: &App| {
        let light = app.world().get_resource::<AmbientLight>();
        let light = light.expect("the ambient light of the scene");
        (light.color, light.intensity)
    };
    assert_eq!(light(&from_pack), light(&from_text));
    assert!((light(&from_pack).1 - 0.25).abs() < f32::EPSILON);
}
