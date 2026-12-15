//! The File menu as the system's menus are (REQ-EDITOR-255): Quit and its key, the key of
//! Save Project, Open Recent Project, and no internal steps.

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::*;

fn press(harness: &mut Shell, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn open_menu(harness: &mut Shell, menu: &str) {
    harness.get_by_label(menu).click();
    harness.run();
}

/// A session with one scene that holds the entity Cube.
fn session_with_a_scene(dir: &TempDir) -> vibe_editor::session::EditorSession {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    session
}

#[test]
fn req_editor_255_quit_has_the_key_of_the_system() {
    // Elsewhere: Exit, with no key of its own (the tests' egui is told of no macOS).
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    open_menu(&mut harness, "File");
    harness.get_by_label("Exit");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    press(&mut harness, Modifiers::COMMAND, Key::Q);
    assert!(!harness.state().exit_requested());

    // On macOS: Quit Vibe Editor, with Cmd+Q.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_os(egui::os::OperatingSystem::Mac)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session(&dir)),
        );
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Quit Vibe Editor");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    press(&mut harness, Modifiers::COMMAND, Key::Q);
    assert!(harness.state().exit_requested(), "Cmd+Q quits");
}

#[test]
fn req_editor_255_save_project_has_a_key() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "demo", "Demo");
    let mut session = session(&dir);
    session.open_project(&root).expect("project opens");
    let (mut harness, _) = shell_with_picker(session);
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::S);
    assert!(console_has(&mut harness, "Project 'Demo' saved"));
}

#[test]
fn req_editor_255_open_recent_project_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let alpha = project(&dir, "alpha", "Alpha");
    let beta = project(&dir, "beta", "Beta");
    let gone = project(&dir, "gone", "Gone");
    let mut session = session(&dir);
    for root in [&gone, &alpha, &beta] {
        session.open_project(root).expect("the project opens");
    }
    std::fs::remove_dir_all(&gone).expect("the folder is removed");
    let (mut harness, _) = shell_with_picker(session);

    open_menu(&mut harness, "File");
    harness.get_by_label("Open Recent Project").click();
    harness.run();
    assert!(is_disabled(&harness, "Gone"), "its folder is gone");
    click(&mut harness, "Alpha");
    assert_eq!(project_name(&harness).as_deref(), Some("Alpha"));
    let last = &harness
        .state()
        .session
        .preferences
        .project
        .last_project_path;
    assert_eq!(last.as_deref(), Some(alpha.as_path()));
}

#[test]
fn req_editor_255_the_file_menu_has_no_internal_steps() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_a_scene(&dir));
    open_menu(&mut harness, "File");
    assert!(harness.query_by_label("Write Component Types").is_none());
    assert!(is_disabled(&harness, "Open Recent Project"), "none yet");
}
