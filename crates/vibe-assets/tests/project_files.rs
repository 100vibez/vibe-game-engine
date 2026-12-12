//! The project file is found by its ending, `.vproject` (REQ-ASSET-015).

use std::fs;
use std::path::Path;

use tempfile::TempDir;
use vibe_assets::{
    has_project_file, project_file_in, project_file_name, ProjectDescriptor, ProjectError,
};

/// The name that the project file had before this requirement.
const OLD_NAME: &str = "vibe.project.toml";

/// Writes the project file of a project with this name into the folder, under a file name.
fn write_project(folder: &Path, file: &str, name: &str) -> ProjectDescriptor {
    fs::create_dir_all(folder).expect("the folder is made");
    let project = ProjectDescriptor::new(name);
    project.save(&folder.join(file)).expect("the file is saved");
    project
}

/// Criteria 2 and 4: a file that is renamed from the old name is read as it is, and the
/// project is found from a folder inside it.
#[test]
fn req_asset_015_a_project_is_found_from_a_folder_inside_it() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("game");
    let written = write_project(&root, OLD_NAME, "My Game");
    let file = root.join(project_file_name("My Game"));
    let content = fs::read(root.join(OLD_NAME)).expect("the file is read");
    fs::rename(root.join(OLD_NAME), &file).expect("the file is renamed");
    let inside = root.join("Content").join("Levels");
    fs::create_dir_all(&inside).expect("folders");

    let found = ProjectDescriptor::find_in_directory(&inside);

    let (path, project) = found.expect("the project is found");
    assert_eq!(path, file);
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("My Game.vproject")
    );
    assert_eq!(project.project.id, written.project.id);
    assert_eq!(project.project.name, "My Game");
    assert_eq!(fs::read(&file).expect("the file is read"), content);
    assert_eq!(
        project_file_in(&root).expect("the folder is read"),
        Some(file)
    );
    assert!(has_project_file(&root));
}

/// Criterion 3: a folder that has only the file with the old name is not a project.
#[test]
fn req_asset_015_a_folder_with_only_the_old_file_is_not_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("old");
    write_project(&root, OLD_NAME, "Old");

    assert_eq!(project_file_in(&root).expect("the folder is read"), None);
    assert!(!has_project_file(&root));
    let found = ProjectDescriptor::find_in_directory(&root);
    assert!(
        matches!(&found, Err(ProjectError::NotFound(start)) if *start == root),
        "{found:?}"
    );
}

/// Criterion 5: a folder with more than one project file is an error that names the files.
/// A folder whose name has the ending is not a project file.
#[test]
fn req_asset_015_two_project_files_in_one_folder_are_an_error_that_names_them() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("two");
    write_project(&root, "beta.vproject", "Beta");
    fs::create_dir(root.join("folder.vproject")).expect("a folder");
    assert_eq!(
        project_file_in(&root).expect("one project file"),
        Some(root.join("beta.vproject"))
    );
    write_project(&root, "alpha.vproject", "Alpha");

    let found = project_file_in(&root);

    let Err(ProjectError::SeveralProjectFiles { folder, files }) = &found else {
        panic!("{found:?}");
    };
    assert_eq!(*folder, root);
    assert_eq!(
        *files,
        [root.join("alpha.vproject"), root.join("beta.vproject")]
    );
    let message = found.expect_err("an error").to_string();
    assert!(message.contains("alpha.vproject") && message.contains("beta.vproject"));
    assert!(
        has_project_file(&root),
        "it is a project that cannot be opened"
    );
    let inside = root.join("Content");
    fs::create_dir(&inside).expect("a folder");
    let from_inside = ProjectDescriptor::find_in_directory(&inside);
    assert!(matches!(
        from_inside,
        Err(ProjectError::SeveralProjectFiles { .. })
    ));
}
