//! Tests of the menu bar, the keyboard shortcuts and the keys of the viewport, with no
//! window (REQ-EDITOR-040 to REQ-EDITOR-043).

use std::time::Instant;

use egui::accesskit::Toggled;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions};
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, GizmoMode};
use vibe_editor::shell::{install_theme, EditorShell, FileRequest};

use crate::support::*;

/// A session with one scene that holds the entities Cube and Sphere; Cube is selected.
fn session_with_entities(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    session.create_entity("Sphere");
    let cube = session.active_document().expect("scene").entities[0].id;
    session.set_selection(vec![cube]);
    session
}

fn entity_names(harness: &Shell) -> Vec<String> {
    let document = harness.state().session.active_document();
    let entities = document.expect("a scene is open").entities.iter();
    entities.map(|entity| entity.name.clone()).collect()
}

fn press(harness: &mut Shell, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn open_menu(harness: &mut Shell, menu: &str) {
    harness.get_by_label(menu).click();
    harness.run();
}

// REQ-EDITOR-040: the menus.

#[test]
fn req_editor_040_an_item_is_disabled_while_it_can_do_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut blank = session(&dir);
    blank.new_scene();
    let (mut harness, _) = shell_with_picker(blank);
    open_menu(&mut harness, "Edit");
    for item in ["Undo", "Redo", "Copy", "Paste", "Duplicate", "Delete"] {
        assert!(is_disabled(&harness, item), "{item}");
    }
    assert!(!is_disabled(&harness, "Select All"));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    open_menu(&mut harness, "File");
    assert!(is_disabled(&harness, "Save Project"), "no project is open");
    assert!(is_disabled(&harness, "Open Recent Scene"), "none yet");

    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    open_menu(&mut harness, "Edit");
    for item in ["Undo Create entity 'Sphere'", "Copy", "Duplicate", "Delete"] {
        assert!(!is_disabled(&harness, item), "{item}");
    }
    assert!(is_disabled(&harness, "Paste"), "nothing is copied");

    let (mut harness, _) = shell_with_picker(session(&dir));
    open_menu(&mut harness, "File");
    for item in ["Save Scene", "Save Scene As...", "Close Scene"] {
        assert!(is_disabled(&harness, item), "{item}");
    }
}

#[test]
fn req_editor_040_the_edit_menu_changes_the_selected_entities() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));

    click_menu(&mut harness, "Edit", "Copy");
    click_menu(&mut harness, "Edit", "Paste");
    assert_eq!(entity_names(&harness), ["Cube", "Sphere", "Cube (Copy)"]);
    click_menu(&mut harness, "Edit", "Undo Paste 1 entity");
    assert_eq!(entity_names(&harness), ["Cube", "Sphere"]);
    click_menu(&mut harness, "Edit", "Redo Paste 1 entity");
    assert_eq!(entity_names(&harness).len(), 3);

    click_menu(&mut harness, "Edit", "Select All");
    assert_eq!(harness.state().session.selection().len(), 3);
    click_menu(&mut harness, "Edit", "Delete");
    assert!(entity_names(&harness).is_empty());

    click_menu(&mut harness, "Entity", "Create Empty");
    assert_eq!(entity_names(&harness), ["Empty"]);
    click(&mut harness, "Empty");
    click_menu(&mut harness, "Edit", "Duplicate");
    assert_eq!(entity_names(&harness), ["Empty", "Empty (Copy)"]);
}

#[test]
fn req_editor_040_a_recent_scene_is_opened_from_the_file_menu() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    let file = dir.path().join("level.vscene");
    session.save_active_scene_as(&file, Instant::now());
    let tab_id = session.scenes.active_scene().expect("scene").tab_id();
    assert!(session.close_scene(tab_id));
    let (mut harness, _) = shell_with_picker(session);
    assert!(harness.state().session.scenes.is_empty());

    open_menu(&mut harness, "File");
    harness.get_by_label("Open Recent Scene").click();
    harness.run();
    click(&mut harness, "level.vscene");
    assert_eq!(entity_names(&harness), ["Cube", "Sphere"]);
}

#[test]
fn req_editor_040_save_project_and_about_report_in_the_console() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "demo", "Demo");
    let mut session = session(&dir);
    session.open_project(&root).expect("project opens");
    let (mut harness, _) = shell_with_picker(session);

    click_menu(&mut harness, "File", "Save Project");
    click_menu(&mut harness, "Help", "About Vibe Editor");
    assert!(console_has(&mut harness, "Vibe Editor "));
    assert!(harness
        .query_by_label_contains("Project 'Demo' saved")
        .is_some());
}

#[test]
fn req_editor_040_save_project_asks_for_a_file_for_each_new_scene_with_changes() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let root = session.create_project(dir.path(), "Game").expect("created");
    // The project's start scene is saved already (REQ-EDITOR-203): it is not asked about.
    session.new_scene();
    session.create_entity("Cube");
    session.new_scene();
    session.new_scene();
    session.create_entity("Cone");
    let (mut harness, picker) = shell_with_picker(session);

    let scenes = root.join("Content").join("Scenes");
    let file = scenes.join("Untitled Scene.vscene");
    picker.answer(Some(&file));
    picker.answer(None);
    click_menu(&mut harness, "File", "Save Project");

    let names: Vec<_> = picker
        .requests()
        .into_iter()
        .map(|request| match request {
            FileRequest::SaveScene { start, file_name } => {
                assert_eq!(start.as_deref(), Some(scenes.as_path()));
                file_name
            }
            other => panic!("unexpected request: {other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        ["Untitled Scene.vscene", "Untitled Scene 3.vscene"],
        "the blank Untitled Scene 2 is not asked about"
    );
    assert!(file.is_file(), "the first scene is saved where chosen");
    let unsaved = harness.state().session.unsaved_scenes();
    let unsaved: Vec<_> = unsaved.iter().map(|scene| scene.name.as_str()).collect();
    assert_eq!(
        unsaved,
        ["Untitled Scene 3"],
        "cancelled, so kept as it was"
    );
    assert!(console_has(
        &mut harness,
        "Project 'Game' saved, 1 scenes need Save As"
    ));
}

#[test]
fn req_editor_040_select_all_and_create_empty_need_a_scene() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    open_menu(&mut harness, "Edit");
    assert!(is_disabled(&harness, "Select All"));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    open_menu(&mut harness, "Entity");
    assert!(is_disabled(&harness, "Create Empty"));
    press(&mut harness, Modifiers::NONE, Key::Escape);

    harness.state_mut().session.new_scene();
    harness.run();
    open_menu(&mut harness, "Entity");
    assert!(!is_disabled(&harness, "Create Empty"), "a scene is open");
}

#[test]
fn req_editor_040_about_shows_the_console_when_it_is_hidden() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    click_menu(&mut harness, "Window", "Show Console");
    assert!(harness.query_by_label("Console").is_none(), "hidden");

    click_menu(&mut harness, "Help", "About Vibe Editor");
    assert!(console_has(&mut harness, "Vibe Editor "));
}

#[test]
fn req_editor_040_the_file_menu_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session_with_entities(&dir)),
        );
    harness.run();
    open_menu(&mut harness, "File");
    harness.remove_cursor();
    harness.run();
    // The software driver of the CI and the GPU of a Mac shade the edges of letters one step
    // apart; a few of those pixels may pass the threshold.
    let options = SnapshotOptions::new().max_failed_pixels(TEXT_EDGE_PIXELS);
    harness.snapshot_options("file_menu", &options);
}

/// How many pixels along the edges of letters may differ between two GPUs.
const TEXT_EDGE_PIXELS: usize = 16;

// REQ-EDITOR-041: the keyboard shortcuts.

#[test]
fn req_editor_041_shortcuts_do_what_their_menu_items_do() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, picker) = shell_with_picker(session_with_entities(&dir));
    let command = Modifiers::COMMAND;
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;

    press(&mut harness, command, Key::D);
    assert_eq!(entity_names(&harness), ["Cube", "Sphere", "Cube (Copy)"]);
    press(&mut harness, command, Key::Z);
    assert_eq!(entity_names(&harness).len(), 2);
    press(&mut harness, command, Key::Y);
    assert_eq!(entity_names(&harness).len(), 3);
    press(&mut harness, command, Key::Z);
    press(&mut harness, command_shift, Key::Z);
    assert_eq!(entity_names(&harness).len(), 3, "Ctrl+Shift+Z is Redo too");

    press(&mut harness, command, Key::A);
    assert_eq!(harness.state().session.selection().len(), 3);
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert!(entity_names(&harness).is_empty());
    for _ in 0..3 {
        press(&mut harness, command, Key::Z);
    }
    click(&mut harness, "Sphere");
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    assert!(!entity_names(&harness).contains(&"Sphere".to_string()));

    let file = dir.path().join("level.vscene");
    picker.answer(Some(&file));
    press(&mut harness, command, Key::S);
    assert!(file.is_file());
    let other = dir.path().join("other.vscene");
    picker.answer(Some(&other));
    press(&mut harness, command_shift, Key::S);
    assert!(other.is_file(), "Ctrl+Shift+S is Save As, not Save");

    press(&mut harness, command, Key::N);
    assert_eq!(harness.state().session.scenes.len(), 2);
    picker.answer(Some(&file));
    press(&mut harness, command, Key::O);
    assert_eq!(harness.state().session.scenes.len(), 3);
    assert!(matches!(
        picker.requests().last(),
        Some(FileRequest::OpenScene { .. })
    ));
}

#[test]
fn req_editor_041_shift_makes_the_project_shortcuts_of_n_and_o() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, picker) = shell_with_picker(session_with_entities(&dir));
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;

    press(&mut harness, command_shift, Key::N);
    harness.get_by_label("New Project");
    assert_eq!(harness.state().session.scenes.len(), 1, "no new scene");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(harness.query_by_label("New Project").is_none());

    press(&mut harness, command_shift, Key::O);
    harness.get_by_label("Recent Projects");
    assert!(picker.requests().is_empty(), "no file dialog for a scene");
}

#[test]
fn req_editor_041_copy_and_paste_arrive_as_clipboard_events() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));

    harness.event(egui::Event::Paste("text".to_string()));
    harness.run();
    assert_eq!(entity_names(&harness).len(), 2, "nothing is copied yet");

    harness.event(egui::Event::Copy);
    harness.run();
    harness.event(egui::Event::Paste("Cube".to_string()));
    harness.run();
    assert_eq!(entity_names(&harness), ["Cube", "Sphere", "Cube (Copy)"]);
}

#[test]
fn req_editor_041_copy_puts_the_names_on_the_system_clipboard() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));

    open_menu(&mut harness, "Edit");
    harness.get_by_label("Copy").click();
    harness.step();
    assert_eq!(copied_text(&harness).as_deref(), Some("Cube"));

    press(&mut harness, Modifiers::COMMAND, Key::A);
    harness.event(egui::Event::Copy);
    harness.step();
    assert_eq!(copied_text(&harness).as_deref(), Some("Cube\nSphere"));
}

#[test]
fn req_editor_041_no_shortcut_works_while_a_dialog_is_open() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    harness.state_mut().show_project_browser();
    harness.run();

    press(&mut harness, Modifiers::COMMAND, Key::N);
    press(&mut harness, Modifiers::NONE, Key::Delete);
    press(&mut harness, Modifiers::COMMAND, Key::D);
    assert_eq!(harness.state().session.scenes.len(), 1);
    assert_eq!(entity_names(&harness), ["Cube", "Sphere"]);
}

#[test]
fn req_editor_041_typing_in_a_text_field_keeps_its_keys() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, picker) = shell_with_picker(session_with_entities(&dir));
    // The name field of the Inspector.
    harness.get_by_label("Name").focus();
    harness.run();

    press(&mut harness, Modifiers::NONE, Key::Delete);
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    press(&mut harness, Modifiers::COMMAND, Key::D);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    press(&mut harness, Modifiers::NONE, Key::Backtick);
    harness.event(egui::Event::Copy);
    harness.run();
    assert_eq!(entity_names(&harness), ["Cube", "Sphere"]);
    assert!(harness.state().session.clipboard().is_empty());
    assert!(harness.query_by_label("Console").is_some());

    let file = dir.path().join("level.vscene");
    picker.answer(Some(&file));
    press(&mut harness, Modifiers::COMMAND, Key::S);
    assert!(file.is_file(), "the scene file shortcuts still work");
}

// REQ-EDITOR-042: the Window menu shows and hides the panes.

#[test]
fn req_editor_042_a_pane_is_hidden_and_shown_from_the_window_menu() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    let shown = |harness: &Shell, pane: &str| harness.query_by_label(pane).is_some();
    assert!(shown(&harness, "Inspector") && shown(&harness, "Console"));

    click_menu(&mut harness, "Window", "Show Inspector");
    assert!(!shown(&harness, "Inspector"));
    assert!(shown(&harness, "Hierarchy"));
    open_menu(&mut harness, "Window");
    let item = harness.get_by_label("Show Inspector");
    assert_eq!(item.accesskit_node().toggled(), Some(Toggled::False));
    let item = harness.get_by_label("Show Hierarchy");
    assert_eq!(item.accesskit_node().toggled(), Some(Toggled::True));
    click(&mut harness, "Show Inspector");
    assert!(shown(&harness, "Inspector"));

    press(&mut harness, Modifiers::NONE, Key::Backtick);
    assert!(!shown(&harness, "Console"));
    press(&mut harness, Modifiers::NONE, Key::Backtick);
    assert!(
        harness.query_by_label("Clear").is_some(),
        "the Console is shown in front of the Assets pane"
    );

    click_menu(&mut harness, "Window", "Show Viewport");
    click_menu(&mut harness, "Window", "Reset Layout");
    assert!(shown(&harness, "Viewport"));
}

// REQ-EDITOR-043: the keys of the viewport.

#[test]
fn req_editor_043_keys_choose_the_tool_while_the_pointer_is_over_the_viewport() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    let tool = |harness: &Shell| harness.state().session.gizmo_mode;
    let start = tool(&harness);

    let hierarchy = harness.get_by_label("Sphere").rect().center();
    harness.hover_at(hierarchy);
    harness.run();
    press(&mut harness, Modifiers::NONE, Key::E);
    assert_eq!(tool(&harness), start, "the pointer is over the Hierarchy");

    let viewport = harness.state().viewport.rect.center();
    harness.hover_at(viewport);
    harness.run();
    for (key, expected) in [
        (Key::E, GizmoMode::Rotate),
        (Key::R, GizmoMode::Scale),
        (Key::Q, GizmoMode::Select),
        (Key::W, GizmoMode::Translate),
    ] {
        press(&mut harness, Modifiers::NONE, key);
        assert_eq!(tool(&harness), expected);
    }
    press(&mut harness, Modifiers::COMMAND, Key::W);
    assert_eq!(tool(&harness), GizmoMode::Translate);
    assert!(
        harness.query_by_label("Unsaved Changes").is_some(),
        "Ctrl+W is Close Scene, not the Move tool"
    );
}

#[test]
fn req_editor_043_f_focuses_on_the_selection_and_home_resets_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    let cube = session.selection()[0];
    let document = session.active_document_mut().expect("scene");
    let position = glam::Vec3::new(4.0, 0.0, -2.0);
    document
        .get_entity_mut(cube)
        .expect("entity")
        .transform
        .position = position;
    let (mut harness, _) = shell_with_picker(session);
    let start = harness.state().session.camera.clone();
    let viewport = harness.state().viewport.rect.center();
    harness.hover_at(viewport);
    harness.run();

    press(&mut harness, Modifiers::NONE, Key::F);
    assert_eq!(harness.state().session.camera.target, position);
    press(&mut harness, Modifiers::NONE, Key::Home);
    let camera = &harness.state().session.camera;
    assert_eq!(camera.target, start.target);
    assert_eq!(camera.position(), start.position());
}

/// Presses E, the key of the Rotate tool, with the pointer over the viewport, and gives the
/// tool that is active then.
fn press_e_over_the_viewport(harness: &mut Shell) -> GizmoMode {
    let viewport = harness.state().viewport.rect.center();
    harness.hover_at(viewport);
    harness.run();
    press(harness, Modifiers::NONE, Key::E);
    harness.state().session.gizmo_mode
}

#[test]
fn req_editor_043_the_keys_do_nothing_while_typing_or_in_a_dialog() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    // The name field of the Inspector.
    harness.get_by_label("Name").focus();
    harness.run();
    let tool = press_e_over_the_viewport(&mut harness);
    assert_eq!(tool, GizmoMode::Translate, "a text field has the keyboard");

    let (mut harness, _) = shell_with_picker(session_with_entities(&dir));
    harness.state_mut().show_project_browser();
    harness.run();
    let tool = press_e_over_the_viewport(&mut harness);
    assert_eq!(tool, GizmoMode::Translate, "a dialog is open");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(harness.query_by_label("Recent Projects").is_none());
    let tool = press_e_over_the_viewport(&mut harness);
    assert_eq!(tool, GizmoMode::Rotate, "the dialog is closed");
}
