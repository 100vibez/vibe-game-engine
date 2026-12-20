//! REQ-EDITOR-049 (Escape gives up a gizmo drag) and REQ-EDITOR-050 (the keys of the play
//! controls).

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, PlayState};

use super::{drag_in_scene, harness, screen, shell_with_selected_cube, transform, Shell};

fn press(harness: &mut Shell, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn play_state(harness: &Shell) -> PlayState {
    harness.state().session.play_state()
}

#[test]
fn req_editor_049_escape_gives_up_a_gizmo_drag() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    let session = &mut harness.state_mut().session;
    session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();
    let (from, to) = (screen(&harness, Vec3::X), screen(&harness, Vec3::X * 3.0));

    harness.hover_at(from);
    harness.drag_at(from);
    harness.run();
    harness.hover_at(from.lerp(to, 0.5));
    harness.run();
    assert!(
        transform(&harness, "Cube").position.x > 0.5,
        "the drag moves"
    );

    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    assert!(!harness.state().session.is_dragging_transform());

    // The button is still down: moving on and releasing changes nothing.
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    let session = &harness.state().session;
    assert!(
        !session.is_active_scene_dirty(),
        "no undo step is recorded, so the scene counts as unchanged"
    );
    assert_eq!(session.selection().len(), 1, "the selection is kept");

    // The next drag works as usual.
    drag_in_scene(&mut harness, Vec3::X, Vec3::X * 2.0);
    assert!(transform(&harness, "Cube").position.x > 0.5);
    assert!(harness.state().session.is_active_scene_dirty());
}

#[test]
fn req_editor_049_escape_without_a_drag_changes_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    assert_eq!(harness.state().session.selection().len(), 1);
    assert!(!harness.state_mut().session.cancel_transform_drag());
}

#[test]
fn req_editor_050_keys_play_pause_resume_and_stop() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);

    press(&mut harness, Modifiers::NONE, Key::F6);
    press(&mut harness, Modifiers::SHIFT, Key::F5);
    assert_eq!(
        play_state(&harness),
        PlayState::Editing,
        "nothing to pause or stop"
    );

    press(&mut harness, Modifiers::NONE, Key::F5);
    assert_eq!(play_state(&harness), PlayState::Playing);
    press(&mut harness, Modifiers::NONE, Key::F5);
    assert_eq!(play_state(&harness), PlayState::Playing, "F5 does not stop");
    press(&mut harness, Modifiers::NONE, Key::F6);
    assert_eq!(play_state(&harness), PlayState::Paused);
    press(&mut harness, Modifiers::NONE, Key::F6);
    assert_eq!(play_state(&harness), PlayState::Playing);
    press(&mut harness, Modifiers::SHIFT, Key::F5);
    assert_eq!(
        play_state(&harness),
        PlayState::Editing,
        "Shift+F5 stops, not plays"
    );
}

#[test]
fn req_editor_050_the_play_keys_need_a_scene_and_no_dialog() {
    let dir = TempDir::new().expect("temp dir");
    let empty = EditorSession::with_preferences_path(dir.path().join("empty.json"));
    let mut without_scene = harness(empty);
    press(&mut without_scene, Modifiers::NONE, Key::F5);
    assert_eq!(play_state(&without_scene), PlayState::Editing);

    let mut harness = shell_with_selected_cube(&dir);
    harness.state_mut().show_project_browser();
    harness.run();
    press(&mut harness, Modifiers::NONE, Key::F5);
    assert_eq!(play_state(&harness), PlayState::Editing);
}

/// Rests the pointer on the button `label` until its tooltip shows, and gives whether a
/// tooltip that contains `text` is shown: without a project Play's tooltip goes on to say why
/// no game will run (REQ-EDITOR-277).
fn tooltip_of(harness: &mut Shell, label: &str, text: &str) -> bool {
    let centre = harness.get_by_label(label).rect().center();
    harness.hover_at(centre);
    // The tooltip waits half a second; each step is a quarter.
    harness.run_steps(4);
    harness.run();
    harness.query_by_label_contains(text).is_some()
}

#[test]
fn req_editor_050_each_play_button_shows_its_key() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    assert!(
        harness.query_by_label_contains("Play (F5)").is_none(),
        "no tooltip yet"
    );
    assert!(tooltip_of(&mut harness, "Play", "Play (F5)"));

    press(&mut harness, Modifiers::NONE, Key::F5);
    assert!(tooltip_of(&mut harness, "Pause", "Pause (F6)"));
    assert!(tooltip_of(&mut harness, "Stop", "Stop (Shift+F5)"));
}

#[test]
fn req_editor_050_the_play_keys_do_nothing_while_typing() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    // The search field of the Console, which stays enabled in play mode.
    let type_in_the_console = |harness: &mut Shell| {
        harness.get_by_label("Console").click();
        harness.run();
        harness.get_by_label("Search console").focus();
        harness.run();
    };
    type_in_the_console(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    assert_eq!(play_state(&harness), PlayState::Editing);

    harness.state_mut().session.play();
    harness.run();
    type_in_the_console(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::F6);
    press(&mut harness, Modifiers::SHIFT, Key::F5);
    assert_eq!(play_state(&harness), PlayState::Playing);
}
