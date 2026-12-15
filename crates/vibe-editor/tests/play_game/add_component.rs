//! Update Game Components under Add Component of the Inspector (REQ-EDITOR-081): it runs the
//! program of the game to write the types of its components.

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::shell::EditorShell;

use super::{session_playing_with, step_until, GAME_TYPE};
use crate::support::{harness_of, is_disabled, Shell};

/// Opens Add Component of the selected entity, which the fixture's Cube is.
pub(crate) fn open_add_component(harness: &mut Shell) {
    let session = &mut harness.state_mut().session;
    let cube = session.active_document().expect("a scene").entities[0].id;
    session.set_selection(vec![cube]);
    harness.run();
    harness.get_by_label("Add Component").click();
    harness.run();
}

/// Clicks Update Game Components under the list of Add Component (REQ-EDITOR-081).
pub(crate) fn click_update_game_components(harness: &mut Shell) {
    open_add_component(harness);
    harness.get_by_label("Update Game Components").click();
    harness.step();
    // The Inspector is drawn after the play controls: they show the run a frame later.
    harness.step();
}

#[test]
fn req_editor_081_add_component_updates_the_types() {
    let dir = TempDir::new().expect("temp dir");
    let without = session_playing_with(&dir, None);
    let mut harness = harness_of(EditorShell::new(without));
    open_add_component(&mut harness);
    assert!(
        is_disabled(&harness, "Update Game Components"),
        "no program"
    );

    let other = TempDir::new().expect("temp dir");
    let session = session_playing_with(&other, Some("program_that_plays"));
    let mut harness = harness_of(EditorShell::new(session));
    click_update_game_components(&mut harness);
    assert!(harness.state().session.game_running());
    step_until(&mut harness, |shell| !shell.session.game_running());
    assert!(harness.state().session.component_type(GAME_TYPE).is_some());
}
