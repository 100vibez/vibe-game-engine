//! Tests of the project browser with no window: the welcome window (REQ-EDITOR-200), the
//! rows and keys of the recent projects (REQ-EDITOR-201), missing projects (REQ-EDITOR-202)
//! and templates (REQ-EDITOR-203).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::*;

/// A session that has opened Alpha, Beta and Gamma in that order: Gamma is the first recent
/// project.
fn session_with_three_projects(dir: &TempDir) -> (EditorSession, [PathBuf; 3]) {
    let alpha = project(dir, "alpha", "Alpha");
    let beta = project(dir, "beta", "Beta");
    let gamma = project(dir, "gamma", "Gamma");
    let mut earlier = session(dir);
    for path in [&alpha, &beta, &gamma] {
        earlier.open_project(path).expect("opens");
    }
    (session(dir), [alpha, beta, gamma])
}

/// The shell after [`EditorShell::start`], as the window starts it.
fn started(session: EditorSession) -> (Shell, Picker) {
    let mut shell = EditorShell::new(session);
    let picker = Picker::install(&mut shell);
    shell.start();
    (harness_of(shell), picker)
}

fn press(harness: &mut Shell, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn type_text(harness: &mut Shell, text: &str) {
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
}

fn recent_paths(harness: &Shell) -> Vec<PathBuf> {
    let recent = harness.state().session.recent_projects.projects();
    recent.iter().map(|project| project.path.clone()).collect()
}

// REQ-EDITOR-200: the welcome window.

#[test]
fn req_editor_200_start_without_a_project_shows_the_welcome_window() {
    let dir = TempDir::new().expect("temp dir");
    let (harness, _) = started(session(&dir));

    assert!(is_selected(&harness, "Recent Projects"));
    harness.get_by_label("No recent projects");
    assert!(harness.state().session.scenes.is_empty(), "no scene");
    for absent in ["File", "Hierarchy", "Cancel"] {
        assert!(harness.query_by_label(absent).is_none(), "{absent}");
    }
}

#[test]
fn req_editor_200_the_window_takes_the_size_of_the_welcome_card() {
    let dir = TempDir::new().expect("temp dir");
    let (session, [_, _, gamma]) = session_with_three_projects(&dir);
    let (mut harness, _) = started(session);
    let card = egui::vec2(960.0, 620.0);
    assert_eq!(harness.state().window_size_wanted(), Some(card));

    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(recent_paths(&harness)[0], gamma);
    assert_eq!(
        harness.state().window_size_wanted(),
        None,
        "the editor takes its own size"
    );
}

#[test]
fn req_editor_200_start_reopens_the_last_project_when_the_preferences_ask() {
    let dir = TempDir::new().expect("temp dir");
    let zeta = project(&dir, "zeta", "Zeta");
    let mut earlier = session(&dir);
    earlier.open_project(&zeta).expect("Zeta opens");
    earlier.preferences.project.auto_load_last_project = true;
    earlier.save_preferences().expect("preferences are saved");

    let (harness, _) = started(session(&dir));
    assert_eq!(project_name(&harness).as_deref(), Some("Zeta"));
    assert!(harness.query_by_label("Recent Projects").is_none());
    assert_eq!(harness.state().session.scenes.len(), 1);

    std::fs::remove_dir_all(&zeta).expect("project is removed");
    let (harness, _) = started(session(&dir));
    assert_eq!(project_name(&harness), None);
    assert!(harness.state().session.scenes.is_empty());
    harness.get_by_label("Recent Projects");
    harness.get_by_label_contains("Could not open");
    assert!(
        harness.query_by_label("File").is_none(),
        "the welcome window"
    );
}

#[test]
fn req_editor_200_enter_in_the_welcome_window_opens_the_editor() {
    let dir = TempDir::new().expect("temp dir");
    let (session, [_, _, gamma]) = session_with_three_projects(&dir);
    let (mut harness, _) = started(session);

    press(&mut harness, Modifiers::NONE, Key::Enter);

    assert_eq!(project_name(&harness).as_deref(), Some("Gamma"));
    assert_eq!(recent_paths(&harness)[0], gamma);
    harness.get_by_label("File");
    assert!(
        harness.query_by_label("Recent Projects").is_none(),
        "closed"
    );
}

#[test]
fn req_editor_200_a_project_created_in_the_welcome_window_opens_the_editor() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = started(session(&dir));
    click(&mut harness, "New Project...");
    assert!(is_selected(&harness, "New Project"));
    let location = dir.path().display().to_string();
    harness
        .get_by_label("Project location")
        .set_text_value_accesskit(&location);
    harness.run();
    click(&mut harness, "Create");

    assert_eq!(project_name(&harness).as_deref(), Some("My Project"));
    harness.get_by_label("File");
}

#[test]
fn req_editor_200_escape_on_the_new_project_page_goes_back() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = started(session(&dir));
    click(&mut harness, "New Project");
    assert!(
        harness.query_by_label("Cancel").is_none(),
        "nothing to cancel"
    );

    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(is_selected(&harness, "Recent Projects"));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    harness.get_by_label("No recent projects");
}

// REQ-EDITOR-201: the rows and the keys of the recent projects.

#[test]
fn req_editor_201_the_keys_choose_and_open_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let (session, [alpha, ..]) = session_with_three_projects(&dir);
    let (mut harness, _) = started(session);
    assert!(is_selected(&harness, "Gamma"), "the first is selected");

    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(is_selected(&harness, "Beta"));
    press(&mut harness, Modifiers::NONE, Key::End);
    assert!(is_selected(&harness, "Alpha"));
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(is_selected(&harness, "Alpha"), "the last stays");
    press(&mut harness, Modifiers::NONE, Key::Home);
    assert!(is_selected(&harness, "Gamma"));
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    assert!(is_selected(&harness, "Gamma"), "the first stays");

    press(&mut harness, Modifiers::NONE, Key::End);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(project_name(&harness).as_deref(), Some("Alpha"));
    assert_eq!(recent_paths(&harness)[0], alpha);
}

#[test]
fn req_editor_201_the_search_filters_the_rows() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_three_projects(&dir);
    let (mut harness, _) = started(session);

    press(&mut harness, Modifiers::COMMAND, Key::F);
    type_text(&mut harness, "BET");
    assert!(harness.query_by_label("Gamma").is_none());
    assert!(is_selected(&harness, "Beta"), "the first shown is selected");

    type_text(&mut harness, "zz");
    harness.get_by_label("No project matches \u{201c}BETzz\u{201d}");
    assert!(is_disabled(&harness, "Open"));

    click(&mut harness, "Clear the search");
    assert!(harness.query_by_label("Gamma").is_some());
    harness.get_by_label("Search projects").focus();
    harness.run();
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        project_name(&harness).as_deref(),
        Some("Beta"),
        "keys in the search"
    );
}

// REQ-EDITOR-202: a missing project, and removing a project from the list.

#[test]
fn req_editor_202_a_missing_project_is_shown_and_not_opened() {
    let dir = TempDir::new().expect("temp dir");
    let (session, [_, _, gamma]) = session_with_three_projects(&dir);
    std::fs::remove_dir_all(&gamma).expect("removed");
    let (mut harness, _) = started(session);

    harness.get_by_label("Missing");
    assert!(is_selected(&harness, "Gamma"));
    assert!(is_disabled(&harness, "Open"));
    press(&mut harness, Modifiers::NONE, Key::Enter);
    harness.get_by_label_contains("No project is in");
    assert_eq!(project_name(&harness), None);
}

#[test]
fn req_editor_202_delete_and_the_remove_button_take_a_project_off_the_list() {
    let dir = TempDir::new().expect("temp dir");
    let (shown, [alpha, beta, gamma]) = session_with_three_projects(&dir);
    std::fs::remove_dir_all(&gamma).expect("removed");
    let (mut harness, _) = started(shown);

    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert_eq!(recent_paths(&harness), [beta.clone(), alpha.clone()]);
    assert!(is_selected(&harness, "Beta"), "the next is selected");

    click(&mut harness, "Remove Beta from the list");
    assert_eq!(recent_paths(&harness), std::slice::from_ref(&alpha));
    assert!(beta.is_dir(), "the folder stays");
    let saved = session(&dir);
    let saved: Vec<&Path> = saved
        .recent_projects
        .iter()
        .map(|p| p.path.as_path())
        .collect();
    assert_eq!(saved, [alpha.as_path()], "saved at once");
}

// REQ-EDITOR-203: templates.

#[test]
fn req_editor_203_the_empty_template_makes_an_empty_scene() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "File", "New Project...");
    assert!(is_selected(&harness, "Sun and Sky"), "chosen at first");
    click(&mut harness, "Empty");
    assert!(is_selected(&harness, "Empty"));
    let location = dir.path().display().to_string();
    harness
        .get_by_label("Project location")
        .set_text_value_accesskit(&location);
    harness.run();
    click(&mut harness, "Create");

    assert_eq!(project_name(&harness).as_deref(), Some("My Project"));
    let document = harness.state().session.active_document().expect("a scene");
    assert!(document.entities.is_empty());
}

// The look, by snapshots.

/// The recent projects of the snapshot: fixed folders that do not exist, so that the picture
/// is the same on every machine; each is shown as missing.
fn write_fixed_recent_projects(dir: &TempDir) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let ago = |hours: u64| {
        let then = now.checked_sub(Duration::from_secs(hours * 3600));
        then.unwrap_or(Duration::ZERO).as_millis()
    };
    let long = "/Volumes/Archive/Clients/Northwind Interactive/Prototypes/2026 Autumn \
                Milestone/Space Courtyard";
    let projects = serde_json::json!({
        "projects": [
            {"name": "Space Courtyard", "path": long, "last_opened": ago(2)},
            {"name": "Forest Trail", "path": "/Users/someone/Games/Forest Trail", "last_opened": ago(30)},
            {"name": "Lighting Tests", "path": "/Users/someone/Games/Lighting Tests", "last_opened": ago(24 * 23)},
        ],
        "max_projects": 10,
    });
    let config = dir.path().join("config");
    std::fs::create_dir_all(&config).expect("config folder");
    let text = serde_json::to_string(&projects).expect("json");
    std::fs::write(config.join("recent_projects.json"), text).expect("written");
}

fn picture_of(shell: EditorShell) -> Shell {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness
}

#[test]
fn req_editor_201_the_welcome_window_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = EditorShell::new(session(&dir));
    shell.start();
    picture_of(shell).snapshot("project_browser_welcome");
}

#[test]
fn req_editor_201_the_recent_projects_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    write_fixed_recent_projects(&dir);
    let mut shell = EditorShell::new(session(&dir));
    shell.start();
    picture_of(shell).snapshot("project_browser_recent");
}

#[test]
fn req_editor_203_the_page_of_a_new_project_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_daylight_scene();
    let mut shell = EditorShell::new(session);
    shell.show_create_project();
    let mut harness = picture_of(shell);
    harness
        .get_by_label("Project location")
        .set_text_value_accesskit("/Users/someone/Games");
    harness.run();
    harness.snapshot("project_browser_new_project");
}
