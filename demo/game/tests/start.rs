//! The demo game starts on its project, without a window (REQ-ASSET-021, criterion 6).

use std::ffi::OsString;
use std::path::PathBuf;

use vibe_demo::{game, project_folder, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::Name;
use vibe_engine::scene::SceneDocument;
use vibe_engine::InitialSceneError;

/// The entities of the grey scene, sorted.
const GREY: [&str; 8] = [
    "Box", "Camera", "Crate", "Floor", "Sky", "Step", "Sun", "Wall",
];

#[test]
fn req_asset_021_the_demo_runs_the_start_scene_of_its_project() {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let root = project.root().to_path_buf();
    let mut app = game(project).into_app();

    app.update();

    let world = app.world_mut();
    assert!(!world.contains_resource::<InitialSceneError>());
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.as_str().to_owned())
        .collect();
    names.sort();
    assert_eq!(names, GREY);
    let scene = world.get_resource::<SceneDocument>().expect("the scene");
    assert_eq!(scene.name, "Grey");
    let asset_root = world.get_resource::<AssetRoot>().expect("the asset root");
    assert_eq!(asset_root.folder(), root);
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
