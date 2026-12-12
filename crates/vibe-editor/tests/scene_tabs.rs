//! Tests of the tabs of the open scenes and of closing a scene, with no window
//! (REQ-EDITOR-036 and REQ-EDITOR-039).

use std::time::Instant;

use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell, FileRequest};

use crate::support::*;

/// A session with two untitled scenes; the second is the active one.
fn two_scenes(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    session.new_scene();
    session.new_scene();
    session
}

fn is_selected(harness: &Shell, label: &str) -> bool {
    let node = harness.get_by_label(label);
    node.accesskit_node().toggled() == Some(Toggled::True)
}

fn scene_names(harness: &Shell) -> Vec<String> {
    let scenes = harness.state().session.scenes.iter();
    scenes
        .map(|scene| scene.display_name().to_string())
        .collect()
}

fn active_scene(harness: &Shell) -> Option<String> {
    let active = harness.state().session.scenes.active_scene();
    active.map(|scene| scene.display_name().to_string())
}

// REQ-EDITOR-036: the open scenes are shown as tabs.

#[test]
fn req_editor_036_every_open_scene_has_a_tab_and_a_click_makes_it_active() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(two_scenes(&dir));
    assert!(!is_selected(&harness, "Scene Untitled Scene"));
    assert!(is_selected(&harness, "Scene Untitled Scene 2"));

    harness.state_mut().session.create_entity("Cube");
    harness.run();
    assert!(harness.query_by_label("Cube").is_some());

    click(&mut harness, "Scene Untitled Scene");
    assert_eq!(active_scene(&harness).as_deref(), Some("Untitled Scene"));
    assert!(is_selected(&harness, "Scene Untitled Scene"));
    assert!(
        harness.query_by_label("Cube").is_none(),
        "the Hierarchy shows the scene that is active now"
    );
}

#[test]
fn req_editor_036_a_tab_is_marked_while_closing_the_scene_would_lose_changes() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(two_scenes(&dir));
    assert!(
        harness.query_by_label("Scene Untitled Scene 2").is_some(),
        "an untitled scene that holds nothing is not marked"
    );

    harness.state_mut().session.create_entity("Cube");
    harness.run();
    assert!(harness
        .query_by_label("Scene Untitled Scene 2, unsaved changes")
        .is_some());
    assert!(harness.query_by_label("Scene Untitled Scene").is_some());

    let file = dir.path().join("level.vscene");
    let session = &mut harness.state_mut().session;
    session.save_active_scene_as(&file, Instant::now());
    harness.run();
    assert!(harness.query_by_label("Scene level").is_some());
}

#[test]
fn req_editor_036_the_active_scene_stays_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = two_scenes(&dir);
    let first = session.scenes.get(0).expect("scene").tab_id();
    assert!(session.play());
    assert!(!session.activate_scene(first));
    assert!(!session.close_scene(first));
    let (mut harness, _) = shell_with_picker(session);

    assert!(is_disabled(&harness, "Scene Untitled Scene"));
    assert!(is_disabled(&harness, "Close Untitled Scene"));
    harness.get_by_label("File").click();
    harness.run();
    for item in ["New Scene", "Open Scene...", "Close Scene"] {
        assert!(is_disabled(&harness, item), "{item}");
    }

    let session = &mut harness.state_mut().session;
    assert!(session.stop());
    assert!(session.activate_scene(first));
    assert!(!session.activate_scene(9_999_999), "no such scene");
}

#[test]
fn req_editor_036_open_recent_scene_is_disabled_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.save_active_scene_as(&dir.path().join("level.vscene"), Instant::now());
    let (mut harness, _) = shell_with_picker(session);
    harness.get_by_label("File").click();
    harness.run();
    assert!(!is_disabled(&harness, "Open Recent Scene"), "while editing");
    harness.key_press(egui::Key::Escape);
    harness.run();

    assert!(harness.state_mut().session.play());
    harness.run();
    harness.get_by_label("File").click();
    harness.run();
    assert!(is_disabled(&harness, "Open Recent Scene"));
}

#[test]
fn req_editor_036_the_tabs_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = two_scenes(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("scene_tabs");
}

// REQ-EDITOR-039: a scene is closed from its tab, the File menu or with Ctrl+W.

#[test]
fn req_editor_039_a_scene_with_nothing_to_lose_closes_at_once() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = two_scenes(&dir);
    session.new_scene();
    let (mut harness, _) = shell_with_picker(session);

    click(&mut harness, "Close Untitled Scene");
    assert_eq!(
        scene_names(&harness),
        ["Untitled Scene 2", "Untitled Scene 3"]
    );
    assert_eq!(active_scene(&harness).as_deref(), Some("Untitled Scene 3"));

    click(&mut harness, "Close Untitled Scene 3");
    assert_eq!(active_scene(&harness).as_deref(), Some("Untitled Scene 2"));

    click_menu(&mut harness, "File", "Close Scene");
    assert!(scene_names(&harness).is_empty());
    assert!(harness.query_all_by_label("No scene is open").count() > 0);
    assert!(console_has(&mut harness, "Closed scene: Untitled Scene 2"));
}

#[test]
fn req_editor_039_closing_a_scene_with_changes_asks_about_that_scene_only() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = two_scenes(&dir);
    session.create_entity("Cone");
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    click(&mut harness, "Close Untitled Scene 2");
    assert!(harness
        .query_by_label("Do you want to save the changes to 'Untitled Scene 2'?")
        .is_some());
    assert!(
        harness.query_by_label_contains("other scene").is_none(),
        "the third scene has changes too, but it is not closed"
    );
    click(&mut harness, "Cancel");
    assert_eq!(scene_names(&harness).len(), 3);

    click(&mut harness, "Close Untitled Scene 2");
    click(&mut harness, "Don't Save");
    assert_eq!(
        scene_names(&harness),
        ["Untitled Scene", "Untitled Scene 3"]
    );
    assert!(harness.query_by_label("Unsaved Changes").is_none());

    let file = dir.path().join("third.vscene");
    picker.answer(None);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::W);
    harness.run();
    click(&mut harness, "Save");
    assert_eq!(scene_names(&harness).len(), 2, "Save As was cancelled");
    picker.answer(Some(&file));
    click(&mut harness, "Save");
    assert_eq!(scene_names(&harness), ["Untitled Scene"]);
    assert!(file.is_file());
    assert!(matches!(
        picker.requests().as_slice(),
        [FileRequest::SaveScene { .. }, FileRequest::SaveScene { .. }]
    ));
}

/// A shell whose only scene, Untitled Scene, has unsaved changes and no file.
fn shell_with_a_changed_scene(dir: &TempDir) -> (Shell, Picker) {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    shell_with_picker(session)
}

#[test]
fn req_editor_039_a_failed_save_keeps_the_scene_and_the_question() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, picker) = shell_with_a_changed_scene(&dir);
    click_menu(&mut harness, "File", "Close Scene");

    picker.answer(Some(&dir.path().join("missing").join("a.vscene")));
    click(&mut harness, "Save");
    assert_eq!(scene_names(&harness), ["Untitled Scene"], "the save failed");
    harness.get_by_label("Do you want to save the changes to 'Untitled Scene'?");
    harness.get_by_label_contains("Failed to save scene");
    assert!(harness.state().session.is_active_scene_dirty());
}

#[test]
fn req_editor_039_escape_leaves_the_scene_open() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_a_changed_scene(&dir);
    click(&mut harness, "Close Untitled Scene");
    harness.get_by_label("Unsaved Changes");

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Unsaved Changes").is_none());
    assert_eq!(scene_names(&harness), ["Untitled Scene"]);
    assert!(harness.state().session.is_active_scene_dirty());
}
