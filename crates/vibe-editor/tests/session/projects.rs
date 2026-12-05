//! Saving a scene by its tab (REQ-EDITOR-034), and switching and creating projects
//! (REQ-EDITOR-031, REQ-EDITOR-032).

use std::path::Path;
use std::time::Instant;

use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel, SaveOutcome};

use super::session;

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
    let file = dir.path().join("first.scene.json");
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

#[test]
fn req_editor_034_a_scene_is_saved_by_its_tab_whether_active_or_not() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let file = dir.path().join("first.scene.json");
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

    let missing = dir.path().join("missing").join("second.scene.json");
    assert_eq!(
        session.save_scene_as(second, &missing, Instant::now()),
        SaveOutcome::Failed
    );
    let notice = session.latest_notice().expect("the failure is reported");
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.message.starts_with("Failed to save scene"));

    let second_file = dir.path().join("second.scene.json");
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
    assert_eq!(session.active_document().map(|d| d.entities.len()), Some(0));
    assert_eq!(
        session.preferences.project.last_project_path,
        Some(root.clone())
    );
    assert_eq!(session.recent_projects.projects()[0].path, root);

    let mut project = ProjectState::load(&root).expect("project loads");
    project.descriptor.startup.default_scene = Some("Scenes/main.scene.json".to_string());
    project.save().expect("project is saved");
    let main = root.join("Content").join("Scenes").join("main.scene.json");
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
    assert!(root.join("vibe.project.toml").is_file());
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Game")
    );
    assert_eq!(session.scenes.len(), 1);
}
