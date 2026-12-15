//! Saving a scene by its tab (REQ-EDITOR-034), switching and creating projects
//! (REQ-EDITOR-031, REQ-EDITOR-032), their recent projects and templates (REQ-EDITOR-202,
//! REQ-EDITOR-203), and the project file (REQ-ASSET-015).

use std::path::Path;
use std::time::Instant;

use tempfile::TempDir;
use vibe_assets::project::ProjectDescriptor;
use vibe_editor::project::{ProjectError, ProjectState};
use vibe_editor::session::{
    open_scenes_file, EditorSession, NoticeLevel, ProjectTemplate, SaveOutcome,
    NEW_PROJECT_START_SCENE,
};

use super::{entity_names, session};

#[test]
fn req_editor_034_unsaved_scenes_leave_out_blank_untitled_scenes() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert!(
        session.is_active_scene_dirty(),
        "a new scene counts as changed"
    );
    assert!(
        session.unsaved_scenes().is_empty(),
        "but closing it loses nothing"
    );

    session.create_entity("Cube");
    let file = dir.path().join("first.vscene");
    session.save_active_scene_as(&file, Instant::now());
    assert!(session.unsaved_scenes().is_empty(), "saved");

    session.create_entity("Sphere");
    session.new_scene();
    session.create_entity("Cone");
    let unsaved = session.unsaved_scenes();
    let names: Vec<_> = unsaved.iter().map(|scene| scene.name.as_str()).collect();
    assert_eq!(names, ["first", "Untitled Scene 2"]);
    assert!(unsaved[0].has_file);
    assert!(!unsaved[1].has_file);
}

/// REQ-EDITOR-034, criterion 2, and REQ-EDITOR-097: a scene that New Scene made with its
/// sun, sky and camera loses nothing when it is closed unchanged.
#[test]
fn req_editor_034_a_new_scene_in_daylight_is_asked_about_only_once_changed() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_daylight_scene();
    assert!(session.unsaved_scenes().is_empty(), "unchanged");

    session.create_entity("Cube");
    assert_eq!(session.unsaved_scenes().len(), 1, "a new entity");
    session.undo();
    assert!(session.unsaved_scenes().is_empty(), "as it was made again");

    let sun = session.active_document().expect("open").entities[0].id;
    session.set_selection(vec![sun]);
    session.delete_selected();
    assert_eq!(session.unsaved_scenes().len(), 1, "the sun is gone");
}

#[test]
fn req_editor_034_a_scene_is_saved_by_its_tab_whether_active_or_not() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let file = dir.path().join("first.vscene");
    session.new_scene();
    session.save_active_scene_as(&file, Instant::now());
    session.create_entity("Cube");
    session.new_scene();
    session.create_entity("Cone");
    let [first, second] =
        [0, 1].map(|index| session.scenes.get(index).expect("scene is open").tab_id());

    assert_eq!(
        session.save_scene(first, Instant::now()),
        SaveOutcome::Saved
    );
    let unsaved = session.unsaved_scenes();
    assert_eq!(unsaved.len(), 1, "the first scene is saved, not the active");
    assert_eq!(unsaved[0].name, "Untitled Scene 2");
    assert_eq!(
        session.save_scene(second, Instant::now()),
        SaveOutcome::NeedsPath
    );

    let missing = dir.path().join("missing").join("second.vscene");
    assert_eq!(
        session.save_scene_as(second, &missing, Instant::now()),
        SaveOutcome::Failed
    );
    let notice = session.latest_notice().expect("the failure is reported");
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.message.starts_with("Failed to save scene"));

    let second_file = dir.path().join("second.vscene");
    assert_eq!(
        session.save_scene_as(second, &second_file, Instant::now()),
        SaveOutcome::Saved
    );
    assert!(session.unsaved_scenes().is_empty());
    assert_eq!(
        session.save_scene(9_999_999, Instant::now()),
        SaveOutcome::NoScene
    );
}

#[test]
fn req_editor_031_switching_project_replaces_the_scenes_unless_it_fails() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.new_scene();
    session.take_notices();

    assert!(session.switch_project(&dir.path().join("missing")).is_err());
    assert_eq!(session.scenes.len(), 2, "nothing is closed");
    let notice = session.latest_notice().expect("the failure is reported");
    assert!(notice.message.starts_with("Failed to open project"));

    session.switch_project(&root).expect("project opens");
    assert_eq!(session.scenes.len(), 1, "replaced by a new scene");
    assert_eq!(
        entity_names(&session),
        ["Sun", "Sky", "Camera", "Floor"],
        "REQ-EDITOR-097"
    );
    assert_eq!(
        session.preferences.project.last_project_path,
        Some(root.clone())
    );
    assert_eq!(session.recent_projects.projects()[0].path, root);

    let mut project = ProjectState::load(&root).expect("project loads");
    project.descriptor.startup.default_scene = Some("Scenes/main.vscene".to_string());
    project.save().expect("project is saved");
    let main = root.join("Content").join("Scenes").join("main.vscene");
    session.save_active_scene_as(&main, Instant::now());
    session.new_scene();
    session.switch_project(&root).expect("project opens again");
    let active = session.scenes.active_scene().expect("a scene is active");
    assert_eq!(active.path(), Some(main.as_path()), "the default scene");
    assert_eq!(session.scenes.len(), 1);
    assert_eq!(
        session.scene_folder(),
        Some(root.join("Content").join("Scenes")),
        "file dialogs for scenes start in the project's Scenes folder"
    );
}

#[test]
fn req_editor_032_create_project_checks_the_name_and_the_location() {
    let dir = TempDir::new().expect("temp dir");
    let location = dir.path();
    std::fs::write(location.join("file"), b"").expect("file");
    ProjectState::create(&location.join("Taken"), "Taken").expect("project is created");
    let check = |name: &str, location: &Path| EditorSession::new_project_folder(location, name);

    for name in [" ", "a/b", "a\\b", ".", ".."] {
        assert!(check(name, location).is_err(), "{name}");
    }
    assert!(check("Game", &location.join("missing")).is_err());
    assert!(check("Game", Path::new("")).is_err());
    assert!(check("file", location).is_err(), "a file is in the way");
    assert!(check("Taken", location).is_err(), "a project is there");
    assert_eq!(check(" Game ", location), Ok(location.join("Game")));

    let mut session = session(&dir);
    assert!(session.create_project(location, "Taken").is_err());
    assert!(session.project.is_none());
    let root = session.create_project(location, "Game").expect("created");
    assert_eq!(root, location.join("Game"));
    assert!(root.join("Game.vproject").is_file());
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Game")
    );
    assert_eq!(session.scenes.len(), 1);
}

/// The names of the files of a folder, without its folders.
fn files_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder is read");
    let files = entries.filter_map(|entry| {
        let path = entry.expect("an entry").path();
        let name = path.file_name()?.to_str()?.to_owned();
        path.is_file().then_some(name)
    });
    let mut files: Vec<String> = files.collect();
    files.sort();
    files
}

/// Criterion 1: the file of a new project is `<name>.vproject`, with the name in a form
/// that is safe for a file. The file keeps its name when the project gets another one.
#[test]
fn req_asset_015_a_new_project_has_a_project_file_with_its_name() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);

    let root = session.create_project(dir.path(), "Space: Game");

    let root = root.expect("the project is created");
    assert_eq!(files_in(&root), ["Space_ Game.vproject"]);
    let project = session.project.as_mut().expect("the project is open");
    assert_eq!(project.file, root.join("Space_ Game.vproject"));
    project.descriptor.project.name = "Moon".to_owned();
    assert!(session.save_project());
    assert_eq!(files_in(&root), ["Space_ Game.vproject"]);
    let saved = ProjectState::load(&root).expect("the project is loaded");
    assert_eq!(saved.name(), "Moon");
}

/// Criterion 3: a folder that has only the file with the old name is not opened, and a
/// new project can be made in it.
#[test]
fn req_asset_015_a_folder_with_only_the_old_file_is_not_opened() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("Old");
    std::fs::create_dir(&root).expect("a folder");
    let old = ProjectDescriptor::new("Old").save(&root.join("vibe.project.toml"));
    old.expect("the old file is written");
    let mut session = session(&dir);

    let opened = session.open_project(&root);

    assert!(
        matches!(&opened, Err(ProjectError::NotFound(path)) if *path == root),
        "{opened:?}"
    );
    assert!(session.project.is_none());
    let folder = EditorSession::new_project_folder(dir.path(), "Old");
    assert_eq!(folder, Ok(root));
}

/// Criterion 5: a folder with two project files is not opened, and the error names them.
#[test]
fn req_asset_015_a_folder_with_two_project_files_is_not_opened() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let root = session.create_project(dir.path(), "Game").expect("created");
    std::fs::copy(root.join("Game.vproject"), root.join("Copy.vproject")).expect("a copy");

    let opened = ProjectState::load(&root);

    let error = opened.expect_err("two project files").to_string();
    assert!(
        error.contains("Game.vproject") && error.contains("Copy.vproject"),
        "{error}"
    );
    let taken = EditorSession::new_project_folder(dir.path(), "Game");
    assert!(taken.is_err(), "a project is there");
}

/// Criterion 6: the list of recent projects keeps a folder that has a project file,
/// whatever the name of the file, and opens the project by that file. A folder with only
/// the old file stays on the list, as missing (REQ-EDITOR-202), and does not open.
#[test]
fn req_asset_015_the_recent_projects_open_a_project_by_its_project_file() {
    let dir = TempDir::new().expect("temp dir");
    let mut earlier = session(&dir);
    let old = earlier.create_project(dir.path(), "Old").expect("created");
    let game = earlier.create_project(dir.path(), "Game").expect("created");
    let renamed = game.join("renamed.vproject");
    std::fs::rename(game.join("Game.vproject"), &renamed).expect("renamed");
    std::fs::rename(old.join("Old.vproject"), old.join("vibe.project.toml")).expect("renamed");

    let mut later = session(&dir);

    let recent: Vec<_> = later.recent_projects.iter().collect();
    let recent: Vec<&Path> = recent
        .iter()
        .map(|project| project.path.as_path())
        .collect();
    assert_eq!(recent, [game.as_path(), old.as_path()]);
    assert!(later.open_project(&old).is_err(), "no project file");
    later.open_project(&game).expect("the project opens");
    let open = later.project.as_ref().expect("the project is open");
    assert_eq!((open.name(), &open.file), ("Game", &renamed));
}

/// The names of the open scenes of `session`, and the name of the active one.
fn open_scene_names(session: &EditorSession) -> (Vec<String>, Option<String>) {
    let names = session
        .scenes
        .iter()
        .map(|scene| scene.display_name().to_string());
    let active = session.scenes.active_scene();
    (
        names.collect(),
        active.map(|scene| scene.display_name().to_string()),
    )
}

/// Creates the project `Game` in `dir` with the scene files Main and Second open, Main
/// active, and a blank untitled scene. Returns the project folder and the two files.
fn project_with_two_scenes(dir: &TempDir) -> (std::path::PathBuf, [std::path::PathBuf; 2]) {
    let mut session = session(dir);
    let root = session.create_project(dir.path(), "Game").expect("created");
    let scenes = root.join("Content").join("Scenes");
    let files = [scenes.join("Main.vscene"), scenes.join("Second.vscene")];
    session.create_entity("Cube");
    session.save_active_scene_as(&files[0], Instant::now());
    let main = session.scenes.active_scene().expect("open").tab_id();
    session.new_scene();
    session.create_entity("Cone");
    session.save_active_scene_as(&files[1], Instant::now());
    session.new_scene();
    session.activate_scene(main);
    session.remember_open_scenes();
    (root, files)
}

#[test]
fn req_editor_031_a_project_opens_with_the_scenes_that_were_open_in_it() {
    let dir = TempDir::new().expect("temp dir");
    let (root, _) = project_with_two_scenes(&dir);

    let mut session = session(&dir);
    session.switch_project(&root).expect("opens");
    let (names, active) = open_scene_names(&session);
    assert_eq!(names, ["Main", "Second"], "the untitled scene had no file");
    assert_eq!(active.as_deref(), Some("Main"));
    let document = session.active_document().expect("a scene is active");
    let last = document.entities.last().expect("the scene has entities");
    assert_eq!(last.name, "Cube");

    let project = session.project.as_ref().expect("open");
    let file = open_scenes_file(project);
    assert!(file.starts_with(root.join(".vibe").join("Saved")));
    let text = std::fs::read_to_string(&file).expect("written");
    assert!(!text.contains(&*root.to_string_lossy()), "relative: {text}");
}

#[test]
fn req_editor_031_a_scene_file_that_is_gone_is_left_out() {
    let dir = TempDir::new().expect("temp dir");
    let (root, files) = project_with_two_scenes(&dir);

    std::fs::remove_file(&files[0]).expect("removed");
    let mut session = session(&dir);
    session.switch_project(&root).expect("opens");
    assert_eq!(
        open_scene_names(&session),
        (vec!["Second".to_string()], Some("Second".to_string()))
    );

    std::fs::remove_file(&files[1]).expect("removed");
    let mut session = self::session(&dir);
    session.switch_project(&root).expect("opens");
    let (names, _) = open_scene_names(&session);
    assert_eq!(names, ["Untitled Scene"], "nothing left: a new empty scene");
}

#[test]
fn req_editor_202_a_missing_project_stays_in_the_list() {
    let dir = TempDir::new().expect("temp dir");
    let mut earlier = session(&dir);
    let gone = earlier.create_project(dir.path(), "Gone").expect("created");
    let kept = earlier.create_project(dir.path(), "Kept").expect("created");
    std::fs::remove_dir_all(&gone).expect("removed");

    let mut later = session(&dir);
    let recent: Vec<&Path> = later
        .recent_projects
        .iter()
        .map(|p| p.path.as_path())
        .collect();
    assert_eq!(
        recent,
        [kept.as_path(), gone.as_path()],
        "not pruned at start"
    );

    later.forget_recent_project(&gone);
    let again = session(&dir);
    let recent: Vec<&Path> = again
        .recent_projects
        .iter()
        .map(|p| p.path.as_path())
        .collect();
    assert_eq!(recent, [kept.as_path()], "the list is saved at once");
    assert!(kept.is_dir(), "no folder is touched");
}

#[test]
fn req_editor_203_a_project_starts_with_the_saved_scene_of_its_template() {
    let dir = TempDir::new().expect("temp dir");
    starts_with_its_template(&dir, ProjectTemplate::Empty, "Bare", &[]);
    let daylight = ["Sun", "Sky", "Camera", "Floor"];
    starts_with_its_template(&dir, ProjectTemplate::SunAndSky, "Lit", &daylight);
}

/// Creates the project `folder` from `template`, checks that it opens with its start scene
/// saved, with `entities`, and that it does so again when it is reopened.
fn starts_with_its_template(
    dir: &TempDir,
    template: ProjectTemplate,
    folder: &str,
    entities: &[&str],
) {
    let mut session = session(dir);
    let root = session
        .create_project_from(dir.path(), folder, template)
        .expect("created");
    let scene = root.join("Content").join(NEW_PROJECT_START_SCENE);
    assert!(scene.is_file(), "{folder}: the scene is written");
    assert_eq!(session.scenes.len(), 1);
    let active = session.scenes.active_scene().expect("a scene is open");
    assert_eq!(
        active.path(),
        Some(scene.as_path()),
        "{folder}: opened from its file"
    );
    assert!(
        session.unsaved_scenes().is_empty(),
        "{folder}: nothing to save"
    );
    assert_eq!(entity_names(&session), entities, "{folder}");
    let project = session.project.as_ref().expect("open");
    assert_eq!(
        project.default_scene_path(),
        Some(scene.clone()),
        "{folder}"
    );
    drop(session);

    let file = ProjectDescriptor::load(&root.join(format!("{folder}.vproject")))
        .expect("the project file reads");
    let start = file.startup.default_scene.as_deref();
    assert_eq!(
        start,
        Some(NEW_PROJECT_START_SCENE),
        "{folder}: the start scene"
    );
    let mut later = self::session(dir);
    later.switch_project(&root).expect("reopens");
    let active = later.scenes.active_scene().expect("a scene is open");
    assert_eq!(
        active.path(),
        Some(scene.as_path()),
        "{folder}: it opens again"
    );
    assert_eq!(entity_names(&later), entities, "{folder}");
}
