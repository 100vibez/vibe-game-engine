//! REQ-SCENE-015: the scene files of the repository use the format that the spawner reads.
//!
//! The tests find every file of the workspace whose name ends in `.vscene` and spawn it with
//! the registry of the engine, as a `Game` does, with the components of the physics in 2D,
//! as a 2D game adds them. A scene file with a component or a field that the engine does not
//! read makes them fail.
//!
//! The components of the physics in 2D need the feature `physics-2d`, which the manifest asks
//! for to build these tests (ADR-0112).
//!
//! They read files of the repository, which Miri does not allow, so they are not built under
//! Miri.

#![cfg(not(miri))]

use std::path::{Path, PathBuf};

use vibe_engine::core::World;
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{
    AmbientGround, AmbientLight, Material, Mesh, MeshSource, PrimitiveType, SceneBloom,
    SceneBouncedLight, SceneFilm, SceneGrade, SceneSmoothing,
};
use vibe_engine::scene::{read_setting, EntityIdMap, SceneDocument, SceneSpawner};
use vibe_engine::{component_registry, register_physics_2d};

/// A world whose spawner has the registry of the engine, with the physics in 2D.
fn world() -> World {
    let mut registry = component_registry();
    register_physics_2d(&mut registry);
    let mut world = World::new();
    world.insert_resource(registry);
    world
}

/// The root of the workspace: two folders above this crate.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("the workspace root exists")
}

/// Every scene file below `dir`. Build output and hidden folders are left out.
fn scene_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the folder can be read") {
        let path = entry.expect("the entry can be read").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if path.is_dir() {
            // The scenes of these games name components of the game, which the engine does not
            // know. `demo/game/tests/start.rs` and `examples/sprite-game/tests/play.rs` spawn
            // them with the registry of the game.
            let root = workspace_root();
            let of_a_game = ["demo", "examples/sprite-game"].map(|game| root.join(game));
            if name != "target" && !name.starts_with('.') && !of_a_game.contains(&path) {
                scene_files(&path, found);
            }
        } else if name.ends_with(".vscene") {
            found.push(path);
        }
    }
}

fn repository_scenes() -> Vec<PathBuf> {
    let mut found = Vec::new();
    scene_files(&workspace_root(), &mut found);
    found.sort();
    found
}

#[test]
fn req_scene_015_the_scene_files_of_the_repository_spawn_as_written() {
    let scenes = repository_scenes();
    let names: Vec<_> = scenes
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .collect();
    assert!(names.contains(&"main.vscene"), "found {names:?}");
    assert!(names.contains(&"test.vscene"), "found {names:?}");

    for path in &scenes {
        let document = SceneDocument::load(path)
            .unwrap_or_else(|e| panic!("{} does not load: {e}", path.display()));
        let mut world = world();
        let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &document)
            .unwrap_or_else(|e| panic!("{} does not spawn: {e}", path.display()));
        let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();
        assert!(
            warnings.is_empty(),
            "{} has fields that the engine does not read: {warnings:#?}",
            path.display()
        );
    }
}

/// REQ-RND-032: the settings of the scene (`SCENE_SETTINGS`) of every entity of a scene file
/// read without a warning, as the loader of a game reads them.
#[test]
fn req_rnd_032_the_settings_of_the_repository_scenes_read_without_a_warning() {
    for path in &repository_scenes() {
        let document = SceneDocument::load(path)
            .unwrap_or_else(|e| panic!("{} does not load: {e}", path.display()));
        let mut warnings = Vec::new();
        for entity in &document.entities {
            let _ambient = read_setting::<AmbientLight>(entity, "AmbientLight", &mut warnings);
            let _ground = read_setting::<AmbientGround>(entity, "AmbientGround", &mut warnings);
            let _fog = read_setting::<FogSettings>(entity, "FogSettings", &mut warnings);
            let _bloom = read_setting::<SceneBloom>(entity, "SceneBloom", &mut warnings);
            let _grade = read_setting::<SceneGrade>(entity, "SceneGrade", &mut warnings);
            let _film = read_setting::<SceneFilm>(entity, "SceneFilm", &mut warnings);
            let _bounced =
                read_setting::<SceneBouncedLight>(entity, "SceneBouncedLight", &mut warnings);
            let _smoothing =
                read_setting::<SceneSmoothing>(entity, "SceneSmoothing", &mut warnings);
        }
        let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();
        assert!(
            warnings.is_empty(),
            "{} has settings that do not read as written: {warnings:#?}",
            path.display()
        );
    }
}

#[test]
fn req_scene_014_the_example_scene_spawns_without_a_warning() {
    let path = workspace_root().join("examples/game-from-scene/assets/main.vscene");
    let document = SceneDocument::load(&path).expect("the example scene loads");
    let mut world = world();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &document).expect("the example scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    assert_eq!(ids.len(), document.entities.len());
}

#[test]
fn req_scene_015_the_red_cube_of_the_test_scene_is_a_red_cube() {
    let path = workspace_root().join("assets/scenes/test.vscene");
    let document = SceneDocument::load(&path).expect("the test scene loads");
    let mut world = world();
    SceneSpawner::spawn(&mut world, &document).expect("the test scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    let red_cube = document
        .entities
        .iter()
        .find(|entity| entity.name == "Red Cube")
        .expect("the scene has a Red Cube");
    let entity = ids
        .get_entity(red_cube.id)
        .expect("the Red Cube is spawned");
    let material = world.get::<Material>(entity).expect("a Material");
    assert_eq!(material.base_color.to_array(), [1.0, 0.2, 0.2, 1.0]);
    let mesh = world.get::<Mesh>(entity).expect("a Mesh");
    assert!(matches!(
        mesh.source,
        MeshSource::Primitive(PrimitiveType::Cube)
    ));
}
