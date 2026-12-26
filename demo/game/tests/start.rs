//! The demo game starts on its project, without a window, on its title, and directly in a
//! level (REQ-ASSET-021, criterion 6), its
//! scene has the components of the demo (REQ-SCENE-042), and its scenes spawn without a
//! warning (REQ-SCENE-015). It draws with the render settings of its project (REQ-RND-052),
//! in a window with a dark title bar (REQ-CORE-018).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

use vibe_demo::change::FIRST_LEVEL;
use vibe_demo::{game, game_at, project_folder, Destination, TITLE_VIEW};
use vibe_demo::{missing_content, FETCHED_CONTENT, PROJECT_FOLDER};
use vibe_demo::{Door, LevelExit, Pickup, Player, PressurePlate};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::{Name, WindowConfig, WindowTheme};
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::Vec3;
use vibe_engine::render::RenderConfigResource;
use vibe_engine::renderer::RenderChoices;
use vibe_engine::scene::COMPONENT_TYPES_FILE;
use vibe_engine::scene::{ComponentRegistry, ComponentTypes, SceneDocument, SceneSpawner};
use vibe_engine::InitialSceneError;

/// The gameplay entities of the courtyard, and the ground that they stand on. The others are
/// its walls, lamps and other things to see, which the editor adds and names.
const GAMEPLAY: [&str; 9] = [
    "Box", "Camera", "Exit", "Gate", "Ground", "Ledge", "Plate", "Player", "Sun",
];

/// What the title turns off of the Courtyard: the player, with its camera, and the exit.
const LEFT_OUT: [&str; 3] = ["Camera", "Exit", "Player"];

/// The names of the entities of the world, sorted.
fn names_in(world: &mut World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

/// The names of the entities of a scene, sorted.
fn names_of(scene: &SceneDocument) -> Vec<String> {
    let mut written: Vec<String> = scene.entities.iter().map(|e| e.name.clone()).collect();
    written.sort();
    written
}

/// The demo starts on its title, which is the start scene of its project, the Courtyard: its
/// first frame has every entity of the scene and the camera of the title, the player and
/// exit are off, and the folder of the project is the asset root (REQ-ASSET-021, criterion
/// 6; REQ-DEMO-004, criterion 1).
#[test]
fn req_asset_021_the_demo_runs_the_start_scene_of_its_project() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let root = project.root().to_path_buf();
    let mut app = game(project).into_app();

    app.update();

    let world = app.world_mut();
    assert!(!world.contains_resource::<InitialSceneError>());
    let names = names_in(world);
    let scene = world.get_resource::<SceneDocument>().expect("the scene");
    assert_eq!(scene.name, "Courtyard");
    let mut expected = names_of(scene);
    expected.push(TITLE_VIEW.to_owned());
    expected.sort();
    assert_eq!(
        names, expected,
        "the entities of the start scene and the title view"
    );
    let mut on = world.query::<(Entity, &Name)>();
    let on: Vec<(Entity, String)> = on.iter(world).map(|(e, n)| (e, n.0.clone())).collect();
    for (entity, name) in on {
        let left_out = LEFT_OUT.contains(&name.as_str());
        assert_eq!(world.is_active(entity), !left_out, "{name}");
    }
    let asset_root = world.get_resource::<AssetRoot>().expect("the asset root");
    assert_eq!(asset_root.folder(), root);
}

/// Started directly in the Courtyard, the demo has its gameplay entities in the first frame
/// (REQ-ASSET-021, criterion 6, as amended by REQ-DEMO-004).
#[test]
fn req_asset_021_a_direct_start_runs_the_courtyard() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let root = project.root().to_path_buf();
    let courtyard = Destination::of_key(Some(&project), FIRST_LEVEL);
    let mut app = game_at(project, courtyard).into_app();

    app.update();

    let world = app.world_mut();
    assert!(!world.contains_resource::<InitialSceneError>());
    let names = names_in(world);
    let scene = world.get_resource::<SceneDocument>().expect("the scene");
    assert_eq!(scene.name, "Courtyard");
    assert_eq!(names, names_of(scene), "the entities of the Courtyard");
    for name in GAMEPLAY {
        assert!(names.iter().any(|spawned| spawned == name), "{name}");
    }
    let asset_root = world.get_resource::<AssetRoot>().expect("the asset root");
    assert_eq!(asset_root.folder(), root);
}

/// The demo sets nothing in code: it draws with the render settings of its project, which
/// are those of a new project, as the editor's viewport does.
#[test]
fn req_rnd_052_the_demo_draws_with_the_render_settings_of_its_project() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let app = game(project).into_app();

    let config = &app.world().resource::<RenderConfigResource>().0;
    assert_eq!(*config, RenderChoices::for_new_project().config());
}

#[test]
fn the_project_folder_is_the_argument_or_the_one_of_the_repository() {
    assert_eq!(
        project_folder(std::iter::empty()),
        PathBuf::from(PROJECT_FOLDER)
    );
    let given = [OsString::from("/games/other"), OsString::from("more")];
    assert_eq!(
        project_folder(given.into_iter()),
        PathBuf::from("/games/other")
    );
}

#[test]
fn req_scene_042_the_components_of_the_demo_are_read_from_its_scene() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let courtyard = Destination::of_key(Some(&project), FIRST_LEVEL);
    let mut app = game_at(project, courtyard).into_app();

    app.update();

    let world = app.world_mut();
    let mut named = world.query::<(Entity, &Name)>();
    let entities: HashMap<String, Entity> = named
        .iter(world)
        .map(|(entity, name)| (name.as_str().to_owned(), entity))
        .collect();
    let entity = |name: &str| entities[name];
    assert_eq!(
        world.get::<Player>(entity("Player")),
        Some(&Player::default())
    );
    let pickup = world
        .get::<Pickup>(entity("Box"))
        .expect("the box is a pickup");
    assert_eq!(pickup.hold_distance, 1.6);
    let plate = world
        .get::<PressurePlate>(entity("Plate"))
        .expect("a plate");
    assert_eq!(
        plate.door.entity(),
        entity("Gate"),
        "the plate names the gate"
    );
    let door = world
        .get::<Door>(entity("Gate"))
        .expect("the gate is a door");
    assert_eq!(door.open_offset, Vec3::new(0.0, -3.05, 0.0));
    assert_eq!(door.speed, 2.0);
    let exit = world.get::<LevelExit>(entity("Exit")).expect("an exit");
    let root = world.get_resource::<AssetRoot>().expect("the asset root");
    let next = root.path_of(&exit.scene).expect("the next level");
    assert_eq!(next.as_str(), "Content/Scenes/Archive.vscene");
}

#[test]
fn req_scene_015_the_scenes_of_the_demo_spawn_as_written() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let folder = project.scene_file("Scenes").expect("a content folder");
    let mut app = game(project).into_app();
    let registry = app.world_mut().remove_resource::<ComponentRegistry>();
    let registry = registry.expect("the game has the registry of its scenes");

    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .expect("the folder of the scenes")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "vscene"))
        .collect();
    files.sort();

    assert_eq!(files.len(), 5, "{files:?}");
    for file in &files {
        let scene = SceneDocument::load(file).expect("the scene is read");
        let mut world = World::new();
        let (_, warnings) =
            SceneSpawner::spawn_with(&mut world, &scene, &registry).expect("the scene spawns");
        assert_eq!(warnings, [], "{}", file.display());
    }
}

#[test]
fn a_project_without_the_fetched_content_says_how_to_fetch_it() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo_without_content");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let file = PathBuf::from(PROJECT_FOLDER).join("Demo.vproject");
    std::fs::copy(file, folder.join("Demo.vproject")).expect("the project file is copied");

    let project = Project::open(&folder).expect("the copy opens");
    let missing = missing_content(&project).expect("the content is missing");
    assert!(
        missing.contains("python3 scripts/fetch_demo_content.py"),
        "{missing}"
    );

    // Git keeps the metadata of the content, in the folders of the content.
    let models = folder.join(FETCHED_CONTENT).join("Models");
    std::fs::create_dir_all(&models).expect("the folder is made");
    std::fs::write(models.join("crate.gltf.vmeta"), "{}").expect("the metadata is written");
    assert!(missing_content(&project).is_some());

    std::fs::write(models.join("crate.gltf"), "{}").expect("the model is written");
    assert_eq!(missing_content(&project), None);
}

/// The project keeps the description of the component types that the game writes, which the
/// editor reads (ADR-0028), and it is not out of date (REQ-DEMO-002).
#[test]
fn req_demo_002_the_project_keeps_the_component_types_that_the_game_writes() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let file = project.root().join(COMPONENT_TYPES_FILE);
    ComponentTypes::read(&file).expect("the project has its component types");
    // As texts: a number that is read back can differ from the one written in its last digit.
    let kept = std::fs::read_to_string(&file).expect("the file is read");
    assert_eq!(
        kept.replace("\r\n", "\n"),
        game(project).component_types().to_text(),
        "{} is out of date; write it again with \
         `VIBE_WRITE_COMPONENT_TYPES=$PWD/demo/project/{COMPONENT_TYPES_FILE} cargo run -p vibe-demo`",
        file.display()
    );
}

/// The picture of the demo is dark, and so is the frame of its window, also in the light
/// mode of the system.
#[test]
fn req_core_018_the_window_of_the_demo_has_a_dark_title_bar() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let app = game(project).into_app();
    let window = app
        .world()
        .get_resource::<WindowConfig>()
        .expect("a window");
    assert_eq!(window.theme, WindowTheme::Dark);
    assert_eq!(window.title, "Demo");
}
