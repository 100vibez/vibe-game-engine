//! Tests of the project dialogs with no window (REQ-EDITOR-031, REQ-EDITOR-032,
//! REQ-EDITOR-035 and REQ-EDITOR-192).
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

    harness.get_by_label("Open Project");
    harness.get_by_label("Beta");
    assert!(is_disabled(&harness, "Open"), "nothing is selected yet");

    click(&mut harness, "Alpha");
    assert!(!is_disabled(&harness, "Open"));
    click(&mut harness, "Open");

    assert_eq!(project_name(&harness).as_deref(), Some("Alpha"));
    let session = &harness.state().session;
    assert_eq!(session.preferences.project.last_project_path, Some(alpha));
    assert!(harness.query_by_label("Open Project").is_none(), "closed");
    assert!(harness.query_by_label(NO_PROJECT).is_none());
}

#[test]
fn req_editor_031_each_recent_project_shows_its_folder_and_when_it_was_opened() {
    let dir = TempDir::new().expect("temp dir");
    let (session, alpha, beta) = session_with_recent_projects(&dir);
    let mut shell = EditorShell::new(session);
    shell.show_project_browser();
    let harness = harness_of(shell);

    let below = |name: &str, text: &str| {
        let row = harness.get_by_label(name).rect();
        let line = harness.get_by_label(text).rect();
        line.top() >= row.bottom() - 0.5 && line.top() < row.bottom() + 20.0
    };
    for (name, folder) in [("Alpha", &alpha), ("Beta", &beta)] {
        assert!(below(name, &folder.display().to_string()), "{name}");
    }
    // Both were opened a moment ago.
    assert_eq!(harness.query_all_by_label("· Just now").count(), 2);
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
    assert!(harness.query_by_label("Open Project").is_none());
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
    harness.get_by_label("Open Project");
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
    harness.get_by_label("Open Project");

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
    assert!(harness.query_by_label("Open Project").is_none());

    click_menu(&mut harness, "File", "Open Project...");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Open Project").is_none());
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

#[test]
fn req_editor_032_browse_sets_the_location_and_the_browser_leads_here() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _, _) = session_with_recent_projects(&dir);
    let (mut harness, picker) = shell_with_picker(session);
    click_menu(&mut harness, "File", "Open Project...");
    click(&mut harness, "New Project...");
    assert!(harness.query_by_label("Open Project").is_none());
    harness.get_by_label("New Project");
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

// REQ-EDITOR-035: what the editor shows at start.

#[test]
fn req_editor_035_start_shows_a_new_scene_and_the_project_browser() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = EditorShell::new(session(&dir));
    shell.start();
    let harness = harness_of(shell);

    harness.get_by_label("Open Project");
    assert!(harness.query_by_label_contains("Could not open").is_none());
    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1);
    let document = session.active_document().expect("a scene");
    let names: Vec<&str> = document.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Sun", "Sky", "Camera"], "REQ-EDITOR-097");
    assert!(
        session.unsaved_scenes().is_empty(),
        "the scene is as it was made"
    );
}

#[test]
fn req_editor_035_start_reopens_the_last_project_when_the_preferences_ask() {
    let dir = TempDir::new().expect("temp dir");
    let zeta = project(&dir, "zeta", "Zeta");
    let mut earlier = session(&dir);
    earlier.open_project(&zeta).expect("Zeta opens");
    earlier.preferences.project.auto_load_last_project = true;
    earlier.save_preferences().expect("preferences are saved");

    let mut shell = EditorShell::new(session(&dir));
    shell.start();
    let harness = harness_of(shell);
    assert_eq!(project_name(&harness).as_deref(), Some("Zeta"));
    assert!(harness.query_by_label("Open Project").is_none());
    assert_eq!(harness.state().session.scenes.len(), 1);

    std::fs::remove_dir_all(&zeta).expect("project is removed");
    let mut shell = EditorShell::new(session(&dir));
    shell.start();
    let harness = harness_of(shell);
    assert_eq!(project_name(&harness), None);
    harness.get_by_label("Open Project");
    harness.get_by_label_contains("Could not open");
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
        toast.line.starts_with("TOML parse error at line 1"),
        "{}",
        toast.line
    );
    assert_eq!(
        toast.line.matches("TOML parse error").count(),
        1,
        "said once"
    );
    let reveal = format!("Failed to open project: {}", toast.line);
    assert_eq!(toast.link, Some(ToastLink::Console(Some(reveal))));
    harness.get_by_label("Opening alpha failed");
}
