//! The registry of the editor and the identities of the engine know the same assets
//! (REQ-ASSET-014, criterion 14).

use std::collections::BTreeSet;

use super::*;
use crate::{load_or_create_vmeta, vmeta_path_for, AssetIdentities, AssetRegistry, AssetTypeId};

/// Writes an asset, with its `.vmeta` or without.
fn write(root: &Path, name: &str, with_metadata: bool) {
    let file = root.join(name);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    fs::write(&file, name).expect("written");
    if with_metadata {
        load_or_create_vmeta(&file, AssetTypeId::Texture2D).expect("its metadata");
    }
}

/// The names that the registry gives the assets under `folder`, after it made the metadata that
/// is missing, and what it found wrong.
fn in_registry(folder: &Path) -> (BTreeSet<String>, Vec<String>) {
    let mut registry = AssetRegistry::new();
    let problems = registry.scan_folders(folder, &[folder.to_owned()]);
    let names = registry.iter().map(|entry| entry.source_path.clone());
    (
        names.collect(),
        problems.iter().map(ToString::to_string).collect(),
    )
}

/// The names that the engine finds by the identities under `folder`.
fn by_identity(folder: &Path) -> BTreeSet<String> {
    let table = AssetIdentities::scan(folder).expect("the folder is read");
    let table = String::from_utf8(table.to_table()).expect("text");
    let names = table.lines().filter_map(|line| line.split_once(' '));
    names.map(|(_, name)| name.to_owned()).collect()
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn req_asset_014_the_registry_and_the_engine_leave_out_the_same_folders() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path();
    write(root, "wood.png", false);
    write(root, "inner/stone.png", true);
    for name in [".hidden/a.png", "inner/.b.png", "target/c.png"] {
        write(root, name, true);
    }
    fs::write(root.join("target").join(CACHE), "").expect("written");

    assert_eq!(
        in_registry(root),
        (names(&["inner/stone.png", "wood.png"]), vec![])
    );
    assert_eq!(by_identity(root), names(&["inner/stone.png", "wood.png"]));
}

/// Two content folders of a project have a file at the same place. Each has the name that the
/// engine gives it.
#[test]
fn req_asset_014_the_registry_names_assets_against_the_folder_of_the_project() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path();
    let files = ["Content/Art/wood.png", "More/Art/wood.png"];
    for file in files {
        write(root, file, false);
    }
    let mut registry = AssetRegistry::new();
    let problems = registry.scan_folders(root, &["Content", "More"].map(|name| root.join(name)));
    assert!(problems.is_empty(), "{problems:?}");
    for file in files {
        let entry = registry.get_by_path(file).expect("an entry");
        assert_eq!(entry.source_path, file);
    }
    assert_eq!(by_identity(root), names(&files));
}

/// A content folder that is a cache as a whole has no asset. The registry says why.
#[test]
fn req_asset_014_a_scanned_folder_that_is_a_cache_is_a_problem() {
    let folder = tempfile::tempdir().expect("a folder");
    write(folder.path(), "wood.png", false);
    fs::write(folder.path().join(CACHE), "").expect("written");
    let (found, problems) = in_registry(folder.path());
    assert!(found.is_empty());
    assert!(
        problems.len() == 1 && problems[0].contains(CACHE),
        "{problems:?}"
    );
    assert!(!vmeta_path_for(folder.path().join("wood.png")).exists());
}

#[cfg(unix)]
mod links {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn req_asset_014_the_registry_and_the_engine_follow_the_same_links() {
        let (folder, elsewhere) = (tempfile::tempdir(), tempfile::tempdir());
        let (folder, elsewhere) = (folder.expect("a folder"), elsewhere.expect("a folder"));
        let (root, elsewhere) = (folder.path(), elsewhere.path());
        write(elsewhere, "shared/king.png", false);
        write(root, "real/stone.png", false);
        write(root, "wood.png", false);
        let link = |to: &Path, at: &str| symlink(to, root.join(at)).expect("linked");
        link(&elsewhere.join("shared"), "library");
        // By its own path, though the name of the link comes first.
        link(&root.join("real"), "a link");
        link(&root.join("wood.png"), "oak.png");
        link(root, "real/circle");
        link(&root.join("nothing.png"), "gone.png");

        let expected = names(&["library/king.png", "oak.png", "real/stone.png", "wood.png"]);
        assert_eq!(in_registry(root), (expected.clone(), vec![]));
        assert_eq!(by_identity(root), expected);
        assert!(!vmeta_path_for(root.join("gone.png")).exists());
    }

    /// The registry writes a `.vmeta` beside each asset, so it must not leave the project upwards.
    #[test]
    fn req_asset_014_a_link_to_a_folder_above_is_not_followed() {
        let folder = tempfile::tempdir().expect("a folder");
        let project = folder.path().join("project");
        write(folder.path(), "photo.png", false);
        write(&project, "wood.png", false);
        symlink(folder.path(), project.join("up")).expect("linked");

        assert_eq!(in_registry(&project), (names(&["wood.png"]), vec![]));
        assert_eq!(by_identity(&project), names(&["wood.png"]));
        assert!(!vmeta_path_for(folder.path().join("photo.png")).exists());
    }

    /// Two content folders that reach one folder have its assets once, and no GUID twice.
    #[test]
    fn req_asset_014_content_folders_that_share_a_folder_have_its_assets_once() {
        let folder = tempfile::tempdir().expect("a folder");
        let (first, second) = (folder.path().join("a"), folder.path().join("b"));
        write(&second, "wood.png", false);
        fs::create_dir_all(&first).expect("made");
        symlink(&second, first.join("link")).expect("linked");
        let mut registry = AssetRegistry::new();
        let problems = registry.scan_folders(folder.path(), &[first, second]);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(registry.iter().count(), 1);
    }
}
