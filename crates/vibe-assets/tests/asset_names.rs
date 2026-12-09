//! The asset root and the one spelling of a path (REQ-ASSET-001, REQ-ASSET-002).

use vibe_assets::{AssetPath, AssetRoot};

const SPELLINGS: [&str; 5] = [
    "./a/b.glb",
    "a//b.glb",
    "a/./b.glb",
    "a/c/../b.glb",
    "a\\b.glb",
];

/// REQ-ASSET-001, criterion 2: a path is read under the root, whatever the working directory.
#[test]
fn req_asset_001_a_path_is_read_under_the_root() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(folder.path().join("models")).expect("a folder for models");
    std::fs::write(folder.path().join("models/hero.glb"), b"hero").expect("a file");
    let root = AssetRoot::new(folder.path());

    let file = root.file_of("models/hero.glb");

    assert_eq!(
        std::path::Path::new(&file),
        folder.path().join("models/hero.glb")
    );
    let working_directory = std::env::current_dir().expect("a working directory");
    assert!(!working_directory.starts_with(folder.path()));
    assert_eq!(
        std::fs::read(&file).expect("the file under the root"),
        b"hero"
    );
}

/// REQ-ASSET-001, criterion 3: without a root, a path is read against the working directory.
#[test]
fn req_asset_001_no_root_is_the_working_directory() {
    let root = AssetRoot::default();

    assert_eq!(root.file_of("models/hero.glb"), "models/hero.glb");
    assert!(root.folder().as_os_str().is_empty());
}

/// REQ-ASSET-001, criterion 5: an absolute path is read as it is.
#[test]
fn req_asset_001_an_absolute_path_is_read_as_it_is() {
    let root = AssetRoot::new("/games/chess");

    assert_eq!(root.file_of("/shared/sky.hdr"), "/shared/sky.hdr");
    assert_eq!(
        AssetRoot::default().file_of("/shared/sky.hdr"),
        "/shared/sky.hdr"
    );
}

/// REQ-ASSET-001 with REQ-ASSET-002: every spelling of a path names the same file.
#[test]
fn req_asset_001_every_spelling_names_one_file() {
    let root = AssetRoot::new("/games/chess");

    for spelling in SPELLINGS {
        assert_eq!(root.file_of(spelling), "/games/chess/a/b.glb", "{spelling}");
    }
}

/// REQ-ASSET-002, criterion 1.
#[test]
fn req_asset_002_spellings_give_one_name() {
    for spelling in SPELLINGS {
        assert_eq!(AssetPath::new(spelling).as_str(), "a/b.glb", "{spelling}");
        assert_eq!(AssetPath::new(spelling), AssetPath::new("a/b.glb"));
    }
}

/// REQ-ASSET-002, criterion 2.
#[test]
fn req_asset_002_the_case_of_letters_is_kept() {
    assert_eq!(AssetPath::new("a/B.glb").as_str(), "a/B.glb");
    assert_ne!(AssetPath::new("a/B.glb"), AssetPath::new("a/b.glb"));
}

/// REQ-ASSET-002, criterion 3: the name of a file that does not exist.
#[test]
fn req_asset_002_the_file_system_is_not_asked() {
    let path = AssetPath::new("no/such/folder/../file.glb");

    assert_eq!(path.as_str(), "no/such/file.glb");
}

/// REQ-ASSET-002, criterion 4.
#[test]
fn req_asset_002_a_step_out_of_the_start_is_kept() {
    assert_eq!(AssetPath::new("../a.png").as_str(), "../a.png");
    assert_eq!(AssetPath::new("../../a.png").as_str(), "../../a.png");
    assert_eq!(AssetPath::new("b/../../a.png").as_str(), "../a.png");
    assert_eq!(AssetPath::new("/../a.png").as_str(), "/a.png");
}

/// REQ-ASSET-002, criterion 5.
#[test]
fn req_asset_002_the_name_of_a_name_is_the_same() {
    for text in ["a/b.glb", "../a.png", "/shared/sky.hdr", "", "a\\..\\..\\b"] {
        let once = AssetPath::new(text);
        assert_eq!(AssetPath::new(once.as_str()), once, "{text}");
    }
}
