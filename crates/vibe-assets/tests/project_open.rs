//! A game opens a project (REQ-ASSET-019) and finds its start scene (REQ-ASSET-020).

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vibe_assets::project::{start_scene_file, Project, ResolvedPaths};
use vibe_assets::{AssetRoot, ProjectDescriptor, ProjectError};

/// Writes a project named `name` into `folder`, as `<name>.vproject`, with this start scene
/// and these content folders.
fn write_project(folder: &Path, name: &str, scene: Option<&str>, content: &[&str]) -> PathBuf {
    fs::create_dir_all(folder).expect("the folder is made");
    let mut project = ProjectDescriptor::new(name);
    project.startup.default_scene = scene.map(str::to_owned);
    project.paths.content_roots = content.iter().map(|root| (*root).to_owned()).collect();
    let file = folder.join(format!("{name}.vproject"));
    project.save(&file).expect("the project file is saved");
    file
}

/// The names of the files and folders in a folder and under it.
fn everything_in(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("the folder is read") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(everything_in(&path));
        }
        found.push(path);
    }
    found.sort();
    found
}

/// Criteria 1 and 2: a project opens from its folder and from its project file, with the
/// same name, file and folders.
#[test]
fn req_asset_019_a_project_opens_from_its_folder_or_its_file() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    let file = write_project(&root, "Game", None, &["Content", "Extra"]);

    let from_folder = Project::open(&root).expect("the folder opens");
    let from_file = Project::open(&file).expect("the file opens");

    for project in [&from_folder, &from_file] {
        assert_eq!(project.name(), "Game");
        assert_eq!(project.root(), root);
        assert_eq!(project.file(), file);
        assert_eq!(
            project.paths().content_dirs,
            [root.join("Content"), root.join("Extra")]
        );
        assert_eq!(project.asset_root(), AssetRoot::new(&root));
    }
}

/// Criterion 3: a folder without a project file, a missing path, a file that is not a
/// project file and a folder with two project files are errors.
#[test]
fn req_asset_019_what_is_not_one_project_is_an_error() {
    let dir = TempDir::new().expect("temp dir");
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).expect("a folder");
    let other = dir.path().join("notes.txt");
    fs::write(&other, "not a project").expect("a file");
    for path in [empty.clone(), dir.path().join("missing"), other] {
        let opened = Project::open(&path);
        assert!(
            matches!(&opened, Err(ProjectError::NotFound(named)) if *named == path),
            "{path:?}: {opened:?}"
        );
    }

    write_project(&empty, "One", None, &["Content"]);
    write_project(&empty, "Two", None, &["Content"]);
    let opened = Project::open(&empty);
    assert!(
        matches!(opened, Err(ProjectError::SeveralProjectFiles { .. })),
        "{opened:?}"
    );
}

/// Criterion 4: opening a project writes nothing into its folder.
#[test]
fn req_asset_019_opening_a_project_writes_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    write_project(&root, "Game", Some("Scenes/Main.vscene"), &["Content"]);
    let before = everything_in(&root);
    let file = root.join("Game.vproject");
    let text = fs::read(&file).expect("the project file is read");

    let _project = Project::open(&root).expect("the project opens");

    assert_eq!(everything_in(&root), before);
    assert_eq!(fs::read(&file).expect("the project file is read"), text);
}

/// Criterion 5: the folder of a project is absolute, also when the path that opened it
/// has `..` in it.
#[test]
fn req_asset_019_the_folder_of_a_project_is_absolute() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    write_project(&root, "Game", None, &["Content"]);
    let roundabout = root.join("Content").join("..");
    fs::create_dir_all(root.join("Content")).expect("a folder");

    let project = Project::open(&roundabout).expect("the project opens");

    assert!(project.root().is_absolute());
    assert!(project.file().is_absolute());
    assert_eq!(project.file().file_name(), Some("Game.vproject".as_ref()));
}

/// Criterion 1: the start scene is `startup.default_scene` in the first content folder.
#[test]
fn req_asset_020_the_start_scene_is_in_the_first_content_folder() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    let scene = Some("Scenes/Main.vscene");
    write_project(&root, "Game", scene, &["Levels", "Content"]);

    let project = Project::open(&root).expect("the project opens");

    let expected = root.join("Levels").join("Scenes/Main.vscene");
    assert_eq!(project.start_scene(), Some(expected.clone()));
    assert_eq!(
        start_scene_file(project.descriptor(), project.paths()),
        Some(expected)
    );
    assert_eq!(
        project.scene_file("Scenes/Two.vscene"),
        Some(root.join("Levels").join("Scenes/Two.vscene"))
    );
}

/// Criteria 2 and 3: no start scene without its name or without a content folder, and an
/// absolute path is given as it is.
#[test]
fn req_asset_020_a_start_scene_needs_a_name_and_a_content_folder() {
    let root = Path::new("/games/demo");
    let mut descriptor = ProjectDescriptor::new("Demo");
    let paths = ResolvedPaths::from_project(root, &descriptor.paths);
    assert_eq!(start_scene_file(&descriptor, &paths), None, "no name");

    let absolute = std::env::temp_dir().join("elsewhere.vscene");
    descriptor.startup.default_scene = Some(absolute.to_string_lossy().into_owned());
    assert_eq!(start_scene_file(&descriptor, &paths), Some(absolute));

    descriptor.paths.content_roots.clear();
    let paths = ResolvedPaths::from_project(root, &descriptor.paths);
    assert_eq!(start_scene_file(&descriptor, &paths), None, "no content");
}
