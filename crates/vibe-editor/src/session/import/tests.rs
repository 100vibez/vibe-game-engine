use std::time::{Duration, Instant};

use super::*;
use crate::project::ProjectState;
use crate::session::PostedToast;

#[test]
fn req_editor_133_a_taken_name_gets_a_number() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let file = dir.path().join("crate.png");
    assert_eq!(free_path(&file).expect("free"), file);
    fs::write(&file, b"").expect("file");
    fs::write(dir.path().join("crate 2.png"), b"").expect("file");
    assert_eq!(
        free_path(&file).expect("free"),
        dir.path().join("crate 3.png")
    );
    let folder = dir.path().join("Models");
    fs::create_dir(&folder).expect("folder");
    assert_eq!(
        free_path(&folder).expect("free"),
        dir.path().join("Models 2")
    );
}

/// A session with a project open in `dir`, and the folder `Content/Textures` of it.
fn project(dir: &Path) -> (EditorSession, PathBuf) {
    let root = dir.join("Game");
    ProjectState::create(&root, "Game").expect("project");
    let folder = root.join("Content/Textures");
    fs::create_dir_all(&folder).expect("folder");
    let mut session = EditorSession::with_preferences_path(dir.join("preferences.json"));
    session.open_project(&root).expect("project opens");
    session.take_notices();
    (session, folder)
}

/// Files to import: `count` files of `size` bytes in a folder `Rocks`.
fn rocks(dir: &Path, count: usize, size: usize) -> PathBuf {
    let rocks = dir.join("downloads/Rocks");
    fs::create_dir_all(&rocks).expect("folder");
    for index in 0..count {
        fs::write(rocks.join(format!("rock_{index}.png")), vec![1; size]).expect("file");
    }
    rocks
}

/// Runs the work in the background until no import runs.
fn finish(session: &mut EditorSession) {
    let start = Instant::now();
    while session.importing() {
        assert!(start.elapsed() < Duration::from_secs(20), "the import ends");
        std::thread::sleep(Duration::from_millis(5));
        session.update_background_work();
    }
}

fn is_vmeta(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "vmeta")
}

fn last_toast(session: &EditorSession) -> &PostedToast {
    session.toasts().last().expect("a toast")
}

fn staging_root(session: &EditorSession) -> PathBuf {
    let project = session.project.as_ref().expect("project");
    project.paths.vibe_dir.join(STAGING_FOLDER)
}

/// What is in the folder, by name.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            let entries = entries.filter_map(Result::ok);
            entries
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn req_editor_190_an_import_runs_in_the_background_and_ends_with_a_toast() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let (mut session, folder) = project(dir.path());
    let rocks = rocks(dir.path(), 3, 10);
    let task = session.import_assets(std::slice::from_ref(&rocks), &folder);
    let task = task.expect("an import starts");
    assert!(session.task_runs(task));
    finish(&mut session);

    let copied = names(&folder.join("Rocks"));
    let pictures = copied.iter().filter(|name| !is_vmeta(name));
    assert_eq!(
        pictures.count(),
        3,
        "the registry adds a .vmeta beside each"
    );
    let toast = &last_toast(&session).toast;
    assert_eq!(toast.level, ToastLevel::Success);
    assert_eq!(toast.title, "Import complete");
    assert_eq!(toast.line, "1 item copied into Content/Textures");
    assert_eq!(toast.link, Some(ToastLink::Folder(folder.clone())));
    let imported = session.take_imported();
    assert_eq!(imported[0].made, [folder.join("Rocks")]);
    assert!(names(&staging_root(&session)).is_empty(), "no copy is left");
}

#[test]
fn req_editor_190_a_cancelled_import_leaves_nothing_in_the_project() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let (mut session, folder) = project(dir.path());
    let rocks = rocks(dir.path(), 8, 4 * 1024 * 1024);
    let task = session.import_assets(&[rocks], &folder).expect("started");
    assert!(session.cancel(task));
    finish(&mut session);

    assert!(names(&folder).is_empty(), "nothing reaches the folder");
    assert!(
        names(&staging_root(&session)).is_empty(),
        "the copies are gone"
    );
    assert_eq!(last_toast(&session).toast.title, "Import cancelled");
    let notices = session.take_notices();
    let said = notices
        .iter()
        .any(|n| n.message.starts_with("Import cancelled"));
    assert!(said, "the Console says so");
    assert!(session.take_imported().is_empty());
}

#[test]
fn req_editor_190_an_editor_that_closes_during_an_import_leaves_nothing() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let (mut session, folder) = project(dir.path());
    let staging = staging_root(&session);
    let rocks = rocks(dir.path(), 8, 4 * 1024 * 1024);
    session.import_assets(&[rocks], &folder).expect("started");
    // The copy runs while the session is dropped, as when the window closes.
    std::thread::sleep(Duration::from_millis(5));
    drop(session);

    assert!(names(&folder).is_empty(), "nothing reaches the folder");
    assert!(names(&staging).is_empty(), "the copies are gone");
}

#[test]
fn req_editor_190_a_source_that_fails_is_a_warning_with_its_reason() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let (mut session, folder) = project(dir.path());
    let rocks = rocks(dir.path(), 1, 10);
    let missing = dir.path().join("downloads/lost.png");
    session.import_assets(&[rocks, missing.clone()], &folder);
    finish(&mut session);

    let toast = &last_toast(&session).toast;
    assert_eq!(toast.level, ToastLevel::Warning);
    assert_eq!(toast.title, "Imported 1 of 2 items");
    assert_eq!(toast.line, "lost.png: It does not exist");
    let reveal = format!("Failed to import {}", missing.display());
    assert_eq!(toast.link, Some(ToastLink::Console(Some(reveal))));

    session.import_assets(&[missing], &folder);
    finish(&mut session);
    let toast = &last_toast(&session).toast;
    assert_eq!(
        (toast.level, toast.title.as_str()),
        (ToastLevel::Error, "Import failed")
    );
}
