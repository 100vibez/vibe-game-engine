//! REQ-EDITOR-113 and REQ-EDITOR-114: the eye and the lock of a row.

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::{click, id, parent_name, shell, undo_steps};

#[test]
fn req_editor_113_the_eye_hides_and_shows_an_entity_in_the_viewport() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let sphere = id(&harness.state().session, "Sphere");

    click(&mut harness, "Hide Sphere");
    let session = &harness.state().session;
    assert!(session.is_hidden(sphere));
    assert!(!session.is_shown_in_viewport(sphere));
    let drawn = session.viewport_document().expect("scene");
    assert!(!drawn.get_entity(sphere).expect("sphere").enabled);
    let scene = session.active_document().expect("scene");
    assert!(
        scene.get_entity(sphere).expect("sphere").enabled,
        "the scene keeps it"
    );

    click(&mut harness, "Show Sphere");
    assert!(harness.state().session.is_shown_in_viewport(sphere));
}

#[test]
fn req_editor_113_what_is_under_a_hidden_entity_is_hidden_too() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let wheel = id(&harness.state().session, "Wheel");

    click(&mut harness, "Hide Cube");

    let session = &harness.state().session;
    assert!(!session.is_hidden(wheel));
    assert!(!session.is_shown_in_viewport(wheel));
    // The row of the child can still be selected.
    click(&mut harness, "Wheel");
    assert_eq!(harness.state().session.selection(), [wheel]);
}

#[test]
fn req_editor_113_the_eye_of_a_selected_row_hides_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Sphere");
    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();

    click(&mut harness, "Hide Light");

    let session = &harness.state().session;
    let hidden = |name: &str| session.is_hidden(id(session, name));
    assert!(hidden("Sphere") && hidden("Light") && !hidden("Cube"));
}

#[test]
fn req_editor_113_hiding_is_no_step_of_undo_and_no_change_of_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let path = dir.path().join("Saved.vscene");
    let now = std::time::Instant::now();
    harness.state_mut().session.save_active_scene_as(&path, now);
    harness.state_mut().session.save_active_scene(now);
    let saved = std::fs::read_to_string(&path).expect("the scene is saved");
    let steps = undo_steps(&harness);

    click(&mut harness, "Hide Sphere");
    click(&mut harness, "Lock Light");

    let session = &harness.state().session;
    assert!(!session.is_active_scene_dirty());
    assert_eq!(undo_steps(&harness), steps);
    harness.state_mut().session.save_active_scene(now);
    assert_eq!(std::fs::read_to_string(&path).expect("scene"), saved);
    // The last step of undo is still the last step of the set-up.
    harness.state_mut().session.undo();
    assert_eq!(parent_name(&harness, "Wheel"), None);
}

#[test]
fn req_editor_114_the_lock_locks_and_unlocks_an_entity_and_what_is_under_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let session = &harness.state().session;
    let (cube, wheel) = (id(session, "Cube"), id(session, "Wheel"));

    click(&mut harness, "Lock Cube");
    let session = &harness.state().session;
    assert!(session.is_locked(cube));
    assert!(!session.is_selectable_in_viewport(wheel));
    harness.get_by_label("Unlock Cube");

    click(&mut harness, "Unlock Cube");
    assert!(harness.state().session.is_selectable_in_viewport(wheel));
}
