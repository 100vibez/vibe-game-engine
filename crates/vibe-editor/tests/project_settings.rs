//! The Project Settings window, with no window of the system (REQ-EDITOR-096).

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_engine::read_render_choices;
use vibe_engine::renderer::{Quality, RenderChoices};

use crate::support::*;

/// A session with an open project, made by the editor.
fn session_with_project(dir: &TempDir) -> EditorSession {
    let root = project(dir, "game", "Game");
    let mut session = session(dir);
    session.open_project(&root).expect("the project opens");
    session.new_scene();
    session
}

/// Clicks the control of a row, which has the name of the row.
fn click_control(harness: &mut Shell, name: &str) {
    let control = harness.get_all_by_label(name).last().expect("a control");
    control.click();
    harness.run();
}

/// Criterion 1: the item needs a project.
#[test]
fn req_editor_096_project_settings_need_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let mut blank = session(&dir);
    blank.new_scene();
    let (mut harness, _) = shell_with_picker(blank);
    harness.get_by_label("Edit").click();
    harness.run();
    assert!(is_disabled(&harness, "Project Settings..."));

    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    assert!(harness.query_by_label("Project Settings").is_some());
    assert!(harness
        .query_by_label_contains("Config/Rendering.json")
        .is_some());
}

/// Criteria 2 and 3: a control for each choice, and a change is written at once.
#[test]
fn req_editor_096_a_change_in_the_window_is_written_to_the_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    for name in [
        "Surface",
        "Sun shadows",
        "Lamp shadows",
        "Indirect light",
        "Ambient occlusion",
        "Contact shadows",
        "Reflections",
        "Transparent objects",
        "Smoothing",
        "Exposure",
        "Bloom",
        "Tone mapping",
    ] {
        // The name of the row, and the control with the same name.
        let named = harness.query_all_by_label(name).count();
        assert_eq!(named, 2, "{name}");
    }

    click_control(&mut harness, "Ambient occlusion");
    click(&mut harness, "Ultra");
    click_control(&mut harness, "Bloom");

    let file = harness.state().session.rendering_file().expect("a file");
    let written = read_render_choices(&file).expect("readable");
    let expected = RenderChoices {
        ambient_occlusion: Quality::Ultra,
        bloom: false,
        ..RenderChoices::for_new_project()
    };
    assert_eq!(written, Some(expected.clone()));
    assert_eq!(harness.state().session.render_choices(), &expected);
}
