//! The editor and a game find the same start scene of a project (REQ-ASSET-020), and the
//! editor opens the project of the demo game.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vibe_assets::project::Project;
use vibe_editor::project::ProjectState;
use vibe_scene::SceneDocument;

use super::{entity_names, session};

/// The project of the demo game in this repository.
fn demo_project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project")
}

/// Copies a folder with what is in it, without what the editor makes (`.vibe`) and the
/// folder of what a script fetches (`Content/Fetched`), of which a clone has only the `.vmeta`.
fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("the folder is made");
    for entry in fs::read_dir(from).expect("the folder is read") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().expect("a name");
        if name == ".vibe" || name == "Fetched" {
            continue;
        }
        if path.is_dir() {
            copy_folder(&path, &to.join(name));
        } else {
            fs::copy(&path, to.join(name)).expect("the file is copied");
        }
    }
}

/// Criterion 4: the editor and a game read the start scene of a project as the same file.
#[test]
fn req_asset_020_the_editor_and_a_game_find_the_same_start_scene() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    let mut created = ProjectState::create(&root, "Game").expect("the project is made");
    created.descriptor.paths.content_roots = vec!["Levels".into(), "Content".into()];
    created.descriptor.startup.default_scene = Some("Scenes/Main.vscene".into());
    created.save().expect("the project is saved");

    let editor = ProjectState::load(&root).expect("the editor opens it");
    let game = Project::open(&root).expect("a game opens it");

    let scene = root.join("Levels").join("Scenes/Main.vscene");
    assert_eq!(editor.default_scene_path(), Some(scene.clone()));
    assert_eq!(game.start_scene(), Some(scene));
}

/// Criterion 5: the editor opens the project of the demo game with its start scene.
#[test]
fn req_asset_020_the_editor_opens_the_demo_with_its_start_scene() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    copy_folder(&demo_project(), &root);
    let mut session = session(&dir);

    session.open_project(&root).expect("the demo opens");

    let project = session.project.as_ref().expect("the project is open");
    assert_eq!(project.name(), "Demo");
    let start = Project::open(&root).expect("a game opens it").start_scene();
    let active = session.scenes.active_scene().expect("a scene is open");
    assert_eq!(active.path().map(Path::to_path_buf), start);
    // The open scene holds the entities of the start scene's file, whatever the demo puts in it.
    let file = SceneDocument::load(start.expect("the demo names a start scene"));
    let mut written: Vec<String> = file
        .expect("the start scene is read")
        .entities
        .into_iter()
        .map(|entity| entity.name)
        .collect();
    let mut names = entity_names(&session);
    assert!(
        !names.is_empty(),
        "the start scene of the demo has entities"
    );
    names.sort();
    written.sort();
    assert_eq!(names, written);
}
