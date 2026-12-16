//! Tests of the scan of the content folder, with no interface (REQ-EDITOR-016, -017, -020).

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::kind::{AssetKind, KindFilter};
use super::scan;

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
    let all = tree.search("", KindFilter::All);
    assert!(all.iter().all(|entry| !entry.name.starts_with('.')));
    assert_eq!(all.len(), 6);
}

#[test]
fn req_editor_016_kinds_follow_the_extension() {
    let kind = |name: &str| AssetKind::of_file(Path::new(name));
    assert_eq!(kind("a.gltf"), AssetKind::Model);
    assert_eq!(kind("a.GLB"), AssetKind::Model);
    assert_eq!(kind("a.png"), AssetKind::Texture);
    assert_eq!(kind("a.jpeg"), AssetKind::Texture);
    assert_eq!(kind("a.vscene"), AssetKind::Scene);
    assert_eq!(kind("a.wav"), AssetKind::Sound);
    assert_eq!(kind("a.OGG"), AssetKind::Sound);
    // REQ-AUDIO-011, criterion 6
    assert_eq!(kind("jump.vsound"), AssetKind::Sound);
    assert_eq!(kind("a.hdr"), AssetKind::Sky);
    assert_eq!(kind("a.exr"), AssetKind::Sky);
    assert_eq!(kind("a.txt"), AssetKind::Other);
    assert_eq!(kind("Makefile"), AssetKind::Other);
}

#[test]
fn req_editor_017_search_matches_the_path_in_any_case() {
    let dir = content();
    let tree = scan::scan(dir.path());

    assert_eq!(names(&tree.search("ROBOT", KindFilter::All)), ["Robot.glb"]);
    assert_eq!(
        names(&tree.search("textures/", KindFilter::All)),
        ["sky.png", "wall.jpg"]
    );
    assert!(tree.search("missing", KindFilter::All).is_empty());
}

#[test]
fn req_editor_017_filters_keep_one_kind_of_file() {
    let dir = content();
    let tree = scan::scan(dir.path());
    let found = |filter| names(&tree.search("", filter));

    assert_eq!(
        found(KindFilter::Only(AssetKind::Model)),
        ["crate.GLTF", "Robot.glb"]
    );
    assert_eq!(
        found(KindFilter::Only(AssetKind::Texture)),
        ["sky.png", "wall.jpg"]
    );
    assert_eq!(found(KindFilter::Only(AssetKind::Scene)), ["level.vscene"]);
    assert_eq!(found(KindFilter::Only(AssetKind::Other)), ["readme.txt"]);
    assert_eq!(
        names(&tree.search("sky", KindFilter::Only(AssetKind::Model))),
        Vec::<String>::new()
    );
}

#[test]
fn req_editor_017_filters_of_sounds_and_skies() {
    let dir = content();
    fs::write(dir.path().join("door.ogg"), b"").expect("sound");
    fs::write(dir.path().join("Textures/sky_2k.hdr"), b"").expect("sky");
    let tree = scan::scan(dir.path());
    let found = |filter| names(&tree.search("", filter));

    assert_eq!(found(KindFilter::Only(AssetKind::Sound)), ["door.ogg"]);
    assert_eq!(found(KindFilter::Only(AssetKind::Sky)), ["sky_2k.hdr"]);
}

/// A folder with a glTF model, its buffer, a buffer of no model and an embedded model.
fn models() -> TempDir {
    let dir = TempDir::new().expect("temp dir");
    let json = r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"crate%20big.bin"}],
        "images":[{"uri":"textures/crate_diff.jpg"}]}"#;
    fs::write(dir.path().join("crate.gltf"), json).expect("gltf");
    fs::write(dir.path().join("crate big.bin"), b"").expect("buffer");
    fs::write(dir.path().join("orphan.bin"), b"").expect("other buffer");
    let embedded = r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:,"}]}"#;
    fs::write(dir.path().join("embedded.gltf"), embedded).expect("gltf");
    fs::create_dir(dir.path().join("textures")).expect("folder");
    fs::write(dir.path().join("textures/crate_diff.jpg"), b"").expect("texture");
    dir
}

#[test]
fn req_editor_130_the_buffer_of_a_gltf_model_is_not_listed() {
    let dir = models();
    let tree = scan::scan(dir.path());

    assert_eq!(
        names(&tree.contents()),
        ["textures", "crate.gltf", "embedded.gltf", "orphan.bin"]
    );
    // The model's images are assets of their own and stay listed.
    let all = names(&tree.search("", KindFilter::All));
    assert!(all.contains(&"crate_diff.jpg".to_string()));
    assert!(!all.contains(&"crate big.bin".to_string()));
}

#[test]
fn req_editor_131_known_kinds_are_named_without_their_extension() {
    let dir = models();
    fs::write(dir.path().join("notes.txt"), b"").expect("notes");
    let tree = scan::scan(dir.path());
    let shown: Vec<&str> = tree.contents().iter().map(|e| e.display_name()).collect();

    assert_eq!(
        shown,
        ["textures", "crate", "embedded", "notes.txt", "orphan.bin"]
    );
}

#[test]
fn req_editor_131_the_kind_of_a_file_of_no_known_kind_is_its_extension() {
    use super::kind::describe;
    let kind = |name: &str| {
        let path = Path::new(name);
        describe(path, AssetKind::of_file(path))
    };
    assert_eq!(kind("a.txt"), "TXT file");
    assert_eq!(kind("Makefile"), "File");
    assert_eq!(kind("a.png"), "Texture");
    assert_eq!(kind("a.glb"), "Model");
}

#[test]
fn req_editor_020_file_manager_opens_the_folder_of_a_file() {
    let file = PathBuf::from("/project/Content/Textures/sky.png");
    let folder = PathBuf::from("/project/Content/Textures");

    assert_eq!(scan::file_manager_folder(&file, AssetKind::Texture), folder);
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
