//! A game that starts on a project (REQ-ASSET-021).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run with
//! `App::update`.

use std::fs;
use std::path::{Path, PathBuf};

use vibe_engine::assets::project::Project;
use vibe_engine::assets::{AssetRoot, ProjectDescriptor};
use vibe_engine::core::{App, Name, Plugin, WindowConfig};
use vibe_engine::ecs::*;
use vibe_engine::scene::{SceneDocument, SceneError};
use vibe_engine::{Game, InitialSceneError};

const SCENE: &str = r#"{
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Start",
    "entities": [
        { "id": "00000000-0000-0000-0000-000000000002", "name": "Floor" },
        { "id": "00000000-0000-0000-0000-000000000003", "name": "Crate" }
    ]
}"#;

/// A project folder in the temporary folder that no other test uses. It is removed when
/// the value is dropped.
struct TempProject(PathBuf);

impl TempProject {
    /// A project named `Game` whose start scene is `scene`, in the content folder
    /// `Content`, with the scene file [`SCENE`] at `Content/Scenes/Start.vscene`.
    fn new(test: &str, scene: Option<&str>) -> Self {
        let name = format!("vibe-project-{}-{test}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let scenes = root.join("Content").join("Scenes");
        fs::create_dir_all(&scenes).expect("the folders are made");
        fs::write(scenes.join("Start.vscene"), SCENE).expect("the scene is written");
        let mut project = ProjectDescriptor::new("Game");
        project.startup.default_scene = scene.map(str::to_owned);
        project
            .save(&root.join("Game.vproject"))
            .expect("the project file is written");
        Self(root)
    }

    fn open(&self) -> Project {
        Project::open(&self.0).expect("the project opens")
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The names that a startup system found.
#[derive(Default)]
struct AtStartup(Vec<String>);
vibe_engine::resource!(AtStartup);

fn names(world: &mut World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

fn record_startup(world: &mut World) {
    let names = names(world);
    world.insert_resource(AtStartup(names));
}

struct Recorder;

impl Plugin for Recorder {
    fn build(&self, app: &mut App) {
        app.add_startup_system(record_startup);
    }
}

fn first_frame(game: Game) -> App {
    let mut app = game.into_app();
    app.update();
    app
}

/// Criterion 1: the start scene of the project is there when the startup systems run.
#[test]
fn req_asset_021_the_start_scene_is_there_on_the_first_run() {
    let folder = TempProject::new("start", Some("Scenes/Start.vscene"));

    let app = first_frame(Game::new().plugin(Recorder).project(folder.open()));

    let seen = app.world().get_resource::<AtStartup>().expect("recorded");
    assert_eq!(seen.0, ["Crate", "Floor"]);
    assert!(!app.world().contains_resource::<InitialSceneError>());
    let scene = app.world().get_resource::<SceneDocument>().expect("scene");
    assert_eq!(scene.name, "Start");
}

/// Criterion 2: the asset root is the folder of the project, an absolute path.
#[test]
fn req_asset_021_the_asset_root_is_the_folder_of_the_project() {
    let folder = TempProject::new("root", Some("Scenes/Start.vscene"));
    let project = folder.open();
    let root = project.root().to_path_buf();

    let app = first_frame(Game::new().project(project));

    let asset_root = app.world().get_resource::<AssetRoot>().expect("a root");
    assert_eq!(asset_root.folder(), root);
    assert!(asset_root.folder().is_absolute());
    assert_eq!(
        asset_root.file_of("Content/Models/box.glb"),
        root.join("Content/Models/box.glb").to_string_lossy()
    );
}

/// Criterion 3: the title of the window is the name of the project, until the game names
/// another; and the project is a resource.
#[test]
fn req_asset_021_the_window_has_the_name_and_the_world_has_the_project() {
    let folder = TempProject::new("title", None);

    let app = Game::new().project(folder.open()).into_app();
    let renamed = Game::new().project(folder.open()).title("Other").into_app();

    let title = |app: &App| app.world().resource::<WindowConfig>().title.clone();
    assert_eq!(title(&app), "Game");
    assert_eq!(title(&renamed), "Other");
    let project = app.world().get_resource::<Project>().expect("the project");
    assert_eq!(project.root(), Path::new(&folder.0));
}

/// Criterion 4: a project without a start scene leaves the initial scene as it was.
#[test]
fn req_asset_021_a_project_without_a_start_scene_leaves_the_initial_scene() {
    let folder = TempProject::new("none", None);

    let empty = first_frame(Game::new().plugin(Recorder).project(folder.open()));
    let embedded = Game::new().plugin(Recorder).scene_embedded(SCENE);
    let embedded = first_frame(embedded.project(folder.open()));

    let seen = |app: &App| app.world().resource::<AtStartup>().0.clone();
    assert!(seen(&empty).is_empty());
    assert!(!empty.world().contains_resource::<InitialSceneError>());
    assert_eq!(seen(&embedded), ["Crate", "Floor"]);
}

/// Criterion 5: a start scene that is not there is the failure of the initial scene.
#[test]
fn req_asset_021_a_missing_start_scene_is_a_failure_of_the_initial_scene() {
    let folder = TempProject::new("missing", Some("Scenes/Missing.vscene"));

    let app = first_frame(Game::new().project(folder.open()));

    let failure = app.world().get_resource::<InitialSceneError>();
    let failure = failure.expect("the failure");
    assert!(matches!(*failure.error, SceneError::Io(_)), "{failure:?}");
}
