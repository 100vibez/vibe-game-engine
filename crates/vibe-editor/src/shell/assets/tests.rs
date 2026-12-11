//! Tests of the scan of the content folder, with no interface (REQ-EDITOR-016, -017, -020).

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::scan::{self, AssetKind, TypeFilter};

/// A content folder with files of every kind, a hidden file and a registry file.
fn content() -> TempDir {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path();
    for folder in ["Scenes", "models", "Textures/Bricks", ".git"] {
        fs::create_dir_all(root.join(folder)).expect("folder");
    }
    for file in [
        "readme.txt",
        "Scenes/level.vscene",
        "Scenes/level.json.vmeta",
        "models/Robot.glb",
        "models/crate.GLTF",
        "Textures/sky.png",
        "Textures/Bricks/wall.jpg",
        ".hidden.png",
        ".git/config",
    ] {
        fs::write(root.join(file), b"").expect("file");
    }
    dir
}

fn names(entries: &[&scan::Entry]) -> Vec<String> {
    entries.iter().map(|entry| entry.name.clone()).collect()
}

#[test]
fn req_editor_016_scan_lists_folders_then_files_by_name() {
    let dir = content();
    let tree = scan::scan(dir.path());

    assert_eq!(
        names(&tree.contents()),
        ["models", "Scenes", "Textures", "readme.txt"]
    );
    let models = tree
        .find(&dir.path().join("models"))
        .expect("models folder");
    assert_eq!(names(&models.contents()), ["crate.GLTF", "Robot.glb"]);
    assert!(models
        .files
        .iter()
        .all(|file| file.kind == AssetKind::Model));
}

#[test]
fn req_editor_016_scan_leaves_out_hidden_and_registry_files() {
    let dir = content();
    let tree = scan::scan(dir.path());

    let scenes = tree
        .find(&dir.path().join("Scenes"))
        .expect("Scenes folder");
    assert_eq!(names(&scenes.contents()), ["level.vscene"]);
    assert!(tree.find(&dir.path().join(".git")).is_none());
    let all = tree.search("", TypeFilter::All);
    assert!(all.iter().all(|entry| !entry.name.starts_with('.')));
    assert_eq!(all.len(), 6);
}

#[test]
fn req_editor_016_kinds_follow_the_extension() {
    let kind = |name: &str| AssetKind::of_file(Path::new(name));
    assert_eq!(kind("a.gltf"), AssetKind::Model);
    assert_eq!(kind("a.GLB"), AssetKind::Model);
    assert_eq!(kind("a.png"), AssetKind::Image);
    assert_eq!(kind("a.jpeg"), AssetKind::Image);
    assert_eq!(kind("a.vscene"), AssetKind::Scene);
    assert_eq!(kind("a.wav"), AssetKind::Other);
    assert_eq!(kind("Makefile"), AssetKind::Other);
}

#[test]
fn req_editor_017_search_matches_the_path_in_any_case() {
    let dir = content();
    let tree = scan::scan(dir.path());

    assert_eq!(names(&tree.search("ROBOT", TypeFilter::All)), ["Robot.glb"]);
    assert_eq!(
        names(&tree.search("textures/", TypeFilter::All)),
        ["sky.png", "wall.jpg"]
    );
    assert!(tree.search("missing", TypeFilter::All).is_empty());
}

#[test]
fn req_editor_017_filters_keep_one_kind_of_file() {
    let dir = content();
    let tree = scan::scan(dir.path());
    let found = |filter| names(&tree.search("", filter));

    assert_eq!(found(TypeFilter::Meshes), ["crate.GLTF", "Robot.glb"]);
    assert_eq!(found(TypeFilter::Textures), ["sky.png", "wall.jpg"]);
    assert_eq!(found(TypeFilter::Scenes), ["level.vscene"]);
    assert_eq!(found(TypeFilter::Other), ["readme.txt"]);
    assert_eq!(
        names(&tree.search("sky", TypeFilter::Meshes)),
        Vec::<String>::new()
    );
}

#[test]
fn req_editor_020_file_manager_opens_the_folder_of_a_file() {
    let file = PathBuf::from("/project/Content/Textures/sky.png");
    let folder = PathBuf::from("/project/Content/Textures");

    assert_eq!(scan::file_manager_folder(&file, AssetKind::Image), folder);
    assert_eq!(
        scan::file_manager_folder(&folder, AssetKind::Folder),
        folder
    );
}

#[test]
fn req_editor_060_only_names_that_end_in_vscene_are_scenes() {
    let kind = |name: &str| AssetKind::of_file(Path::new(name));
    assert_eq!(kind("level.vscene"), AssetKind::Scene);
    assert_eq!(kind("LEVEL.VSCENE"), AssetKind::Scene);
    assert_eq!(kind("data.json"), AssetKind::Other);
    assert_eq!(kind("level.vibe"), AssetKind::Other);
    assert_eq!(kind("level.vscene.bak"), AssetKind::Other);
    assert_eq!(kind("level.scene.json"), AssetKind::Other);
}
