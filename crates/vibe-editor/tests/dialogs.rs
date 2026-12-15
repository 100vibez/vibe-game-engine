//! Tests of the project dialogs with no window (REQ-EDITOR-031, REQ-EDITOR-032 and
//! REQ-EDITOR-192). The welcome window and the look and keys of the browser are in
//! `project_browser.rs`.
//!
//! The native file dialogs are replaced by a [`Picker`] that answers with prepared paths and
//! records what it was asked. Projects are created in temporary directories.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, ToastLevel, ToastLink};
use vibe_editor::shell::{install_theme, EditorShell, FileRequest};

use crate::support::*;

/// What the Assets pane shows while no project is open.
const NO_PROJECT: &str = "No project is open";

// REQ-EDITOR-031: the project browser.

/// A session that has opened the projects Alpha and Beta, so that both are recent.
fn session_with_recent_projects(dir: &TempDir) -> (EditorSession, PathBuf, PathBuf) {
    let alpha = project(dir, "alpha", "Alpha");
    let beta = project(dir, "beta", "Beta");
    let mut earlier = session(dir);
    earlier.open_project(&alpha).expect("Alpha opens");
    earlier.open_project(&beta).expect("Beta opens");
    (session(dir), alpha, beta)
}

#[test]
fn req_editor_031_the_browser_lists_recent_projects_and_opens_the_selected_one() {
    let dir = TempDir::new().expect("temp dir");
    let (session, alpha, _) = session_with_recent_projects(&dir);
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    let mut harness = harness_of(shell);

    harness.get_by_label("Recent Projects");
    harness.get_by_label("Beta");
    assert!(
        !is_disabled(&harness, "Open"),
        "the first is selected (REQ-EDITOR-201)"
    );

    click(&mut harness, "Alpha");
    assert!(!is_disabled(&harness, "Open"));
    click(&mut harness, "Open");

    assert_eq!(project_name(&harness).as_deref(), Some("Alpha"));
    let session = &harness.state().session;
    assert_eq!(session.preferences.project.last_project_path, Some(alpha));
    assert!(
        harness.query_by_label("Recent Projects").is_none(),
        "closed"
    );
    assert!(harness.query_by_label(NO_PROJECT).is_none());
}

#[test]
fn req_editor_031_each_recent_project_shows_its_folder_and_when_it_was_opened() {
    let dir = TempDir::new().expect("temp dir");
    let (session, alpha, beta) = session_with_recent_projects(&dir);
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    let harness = harness_of(shell);

    let inside = |name: &str, text: &str| {
        let row = harness.get_by_label(name).rect();
        let line = harness.get_by_label(text).rect();
        row.contains_rect(line)
    };
    for (name, folder) in [("Alpha", &alpha), ("Beta", &beta)] {
        assert!(inside(name, &folder.display().to_string()), "{name}");
    }
    // Both were opened a moment ago.
    assert_eq!(harness.query_all_by_label("Just now").count(), 2);
}

#[test]
fn req_editor_031_a_double_click_opens_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _, _) = session_with_recent_projects(&dir);
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    // Each queued event takes a frame: with short frames, two clicks fall within egui's
    // double-click time.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_step_dt(0.05)
        .with_context_setup(install_theme)
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    harness.run();

    harness.get_by_label("Beta").click();
    harness.step();
    harness.get_by_label("Beta").click();
    harness.run();

    assert_eq!(project_name(&harness).as_deref(), Some("Beta"));
    assert!(harness.query_by_label("Recent Projects").is_none());
}

#[test]
fn req_editor_031_a_project_that_cannot_open_is_reported_in_the_browser() {
    let dir = TempDir::new().expect("temp dir");
    let (session, alpha, _) = session_with_recent_projects(&dir);
    std::fs::write(alpha.join("Alpha.vproject"), "not = [valid").expect("broken file");
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    let mut harness = harness_of(shell);

    click(&mut harness, "Alpha");
    click(&mut harness, "Open");

    assert_eq!(project_name(&harness), None);
    harness.get_by_label("Recent Projects");
    harness.get_by_label_contains("Could not open");
    click(&mut harness, "Cancel");
    assert!(console_has(&mut harness, "[ERROR] Failed to open project"));
}

#[test]
fn req_editor_031_open_other_opens_the_folder_chosen_in_a_file_dialog() {
    let dir = TempDir::new().expect("temp dir");
    let gamma = project(&dir, "gamma", "Gamma");
    let (mut harness, picker) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "File", "Open Project...");
    harness.get_by_label("No recent projects");

    picker.answer(None);
    click(&mut harness, "Open Other...");
    assert_eq!(
        project_name(&harness),
        None,
        "the file dialog was cancelled"
    );
    harness.get_by_label("Recent Projects");

    picker.answer(Some(&gamma));
    click(&mut harness, "Open Other...");
    assert_eq!(project_name(&harness).as_deref(), Some("Gamma"));
    assert!(matches!(
        picker.requests()[0],
        FileRequest::ProjectFolder { .. }
    ));
    let recent = harness.state().session.recent_projects.projects();
    assert_eq!(recent[0].path, gamma);
}

#[test]
fn req_editor_031_opening_a_project_replaces_the_open_scenes() {
    let dir = TempDir::new().expect("temp dir");
    let delta = project(&dir, "delta", "Delta");
    let mut session = session(&dir);
    session.new_scene();
    session.new_scene();
    let (mut harness, picker) = shell_with_picker(session);

    click_menu(&mut harness, "File", "Open Project...");
    picker.answer(Some(&delta));
    click(&mut harness, "Open Other...");

    let scenes = &harness.state().session.scenes;
    assert_eq!(
        scenes.len(),
        1,
        "the blank scenes are closed, a new one is open"
    );
    assert_eq!(project_name(&harness).as_deref(), Some("Delta"));
}

#[test]
fn req_editor_031_a_scene_saved_in_a_new_project_opens_with_the_project() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let root = session.create_project(dir.path(), "Game").expect("created");
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);
    let file = root.join("Content").join("Scenes").join("Main.vscene");
    picker.answer(Some(&file));
    click_menu(&mut harness, "File", "Save Scene As...");
    drop(harness);

    let mut reopened = self::session(&dir);
    reopened.switch_project(&root).expect("opens");
    assert_eq!(reopened.scenes.len(), 1);
    let active = reopened.scenes.active_scene().expect("a scene is active");
    assert_eq!(active.path(), Some(file.as_path()));
}

#[test]
fn req_editor_031_cancel_and_escape_close_the_browser() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "File", "Open Project...");
    click(&mut harness, "Cancel");
    assert!(harness.query_by_label("Recent Projects").is_none());

    click_menu(&mut harness, "File", "Open Project...");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Recent Projects").is_none());
}

// REQ-EDITOR-032: the New Project dialog.

/// Sets the text of the field named `label`.
fn set_field(harness: &mut Shell, label: &str, text: &str) {
    harness.get_by_label(label).set_text_value_accesskit(text);
    harness.run();
}

#[test]
fn req_editor_032_enter_creates_and_opens_the_project() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "File", "New Project...");
    harness.get_by_label("New Project");
    let name = harness.get_by_label("Project name").value();
    assert_eq!(name.as_deref(), Some("My Project"));

    set_field(&mut harness, "Project name", "  Space Game ");
    set_field(
        &mut harness,
        "Project location",
        &dir.path().display().to_string(),
    );
    harness.get_by_label("Project location").focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    let root = dir.path().join("Space Game");
    assert!(root.join("Space Game.vproject").is_file());
    assert!(root.join("Content").join("Scenes").is_dir());
    assert!(root.join("Config").is_dir());
    for generated in ["AssetDb", "Cache", "Built", "Logs", "Thumbnails", "Saved"] {
        assert!(root.join(".vibe").join(generated).is_dir(), "{generated}");
    }
    assert_eq!(project_name(&harness).as_deref(), Some("Space Game"));
    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1, "a new scene is open");
    assert_eq!(session.recent_projects.projects()[0].path, root);
    assert!(harness.query_by_label("New Project").is_none(), "closed");
}

#[test]
fn req_editor_032_the_dialog_says_why_a_project_cannot_be_created() {
    let dir = TempDir::new().expect("temp dir");
    project(&dir, "Taken", "Taken");
    let location = dir.path().display().to_string();
    let missing = dir.path().join("missing").display().to_string();
    let (mut harness, _) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "File", "New Project...");
    set_field(&mut harness, "Project location", &location);

    let cases = [
        ("", location.as_str(), "The project needs a name."),
        ("a/b", location.as_str(), "A project name cannot contain"),
        ("Game", missing.as_str(), "The location is not a folder"),
        ("Taken", location.as_str(), "A project exists already in"),
    ];
    for (name, location, reason) in cases {
        set_field(&mut harness, "Project name", name);
        set_field(&mut harness, "Project location", location);
        click(&mut harness, "Create");
        harness.get_by_label_contains(reason);
        assert_eq!(project_name(&harness), None, "{name:?} in {location}");
    }
    click(&mut harness, "Cancel");
    assert!(harness.query_by_label("New Project").is_none());

    click_menu(&mut harness, "File", "New Project...");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("New Project").is_none());
}

#[test]
fn req_editor_032_without_a_last_project_the_location_is_the_documents_or_home_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    assert_eq!(
        harness
            .state()
            .session
            .preferences
            .project
            .last_project_path,
        None
    );

    click_menu(&mut harness, "File", "New Project...");

    let expected = dirs_next::document_dir()
        .or_else(dirs_next::home_dir)
        .expect("the user has a documents or home folder");
    let location = harness.get_by_label("Project location").value();
    assert_eq!(location, Some(expected.display().to_string()));
}

/// The location that File > New Project suggests in `session`.
fn suggested_location(session: EditorSession) -> Option<String> {
    let (mut harness, _) = shell_with_picker(session);
    click_menu(&mut harness, "File", "New Project...");
    harness.get_by_label("Project location").value()
}

#[test]
fn req_editor_032_the_location_is_the_folder_of_projects() {
    let dir = TempDir::new().expect("temp dir");
    let documents = dirs_next::document_dir()
        .or_else(dirs_next::home_dir)
        .expect("the user has a documents or home folder");

    // A project inside a repository of source code: its folder is not a folder of projects.
    std::fs::create_dir_all(dir.path().join("repo/.git")).expect("a repository");
    let in_repository = project(&dir, "repo/demo/project", "Demo");
    let mut session = session(&dir);
    session.open_project(&in_repository).expect("Demo opens");
    let location = suggested_location(session);
    assert_eq!(location, Some(documents.display().to_string()));

    // A project in a folder of projects: that folder.
    let game = project(&dir, "projects/game", "Game");
    let mut session = self::session(&dir);
    session.open_project(&game).expect("Game opens");
    let location = suggested_location(session);
    let projects = dir.path().join("projects");
    assert_eq!(location, Some(projects.display().to_string()));

    // The folder in which the last project was created comes first.
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("a folder");
    let mut session = self::session(&dir);
    session.create_project(&elsewhere, "New").expect("created");
    session.open_project(&in_repository).expect("Demo opens");
    let location = suggested_location(session);
    assert_eq!(location, Some(elsewhere.display().to_string()));
}

#[test]
fn req_editor_032_browse_sets_the_location_and_the_browser_leads_here() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _, _) = session_with_recent_projects(&dir);
    let (mut harness, picker) = shell_with_picker(session);
    click_menu(&mut harness, "File", "Open Project...");
    click(&mut harness, "New Project");
    assert!(
        is_selected(&harness, "New Project"),
        "the page of a new project"
    );
    let location = harness.get_by_label("Project location").value();
    let parent_of_last_project = dir.path().display().to_string();
    assert_eq!(location.as_deref(), Some(parent_of_last_project.as_str()));

    let chosen = dir.path().join("chosen");
    std::fs::create_dir_all(&chosen).expect("folder");
    picker.answer(Some(&chosen));
    click(&mut harness, "Browse...");
    let value = harness.get_by_label("Project location").value();
    assert_eq!(
        value.as_deref(),
        Some(chosen.display().to_string().as_str())
    );
    assert!(matches!(
        picker.requests()[0],
        FileRequest::ProjectLocation { .. }
    ));
}

// REQ-EDITOR-192: the opening of a project as a task, and its failure as a toast.

#[test]
fn req_editor_192_a_project_that_reads_at_once_opens_before_the_next_frame() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, alpha, _) = session_with_recent_projects(&dir);
    session.switch_project(&alpha).expect("Alpha opens");
    assert_eq!(
        session.project.as_ref().map(|p| p.name().to_owned()),
        Some("Alpha".to_owned())
    );
    assert!(!session.opening_project());
    assert!(session.tasks().is_empty(), "no task was shown");
    assert!(session.toasts().is_empty());
}

#[test]
fn req_editor_192_a_project_that_cannot_open_is_a_toast() {
    let dir = TempDir::new().expect("temp dir");
    let (session, alpha, _) = session_with_recent_projects(&dir);
    std::fs::write(alpha.join("Alpha.vproject"), "not = [valid").expect("broken file");
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    let mut harness = harness_of(shell);

    click(&mut harness, "Alpha");
    click(&mut harness, "Open");

    let toast = &harness.state().session.toasts()[0].toast;
    assert_eq!(toast.level, ToastLevel::Error);
    assert_eq!(toast.title, "Opening alpha failed");
    assert!(
        toast.line.starts_with("Project descriptor error"),
        "{}",
        toast.line
    );
    let reveal = format!("Failed to open project: {}", toast.line);
    assert_eq!(toast.link, Some(ToastLink::Console(Some(reveal))));
    harness.get_by_label("Opening alpha failed");
}
