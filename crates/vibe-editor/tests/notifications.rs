//! Long work in the status bar, toasts and the bell, through the shell (REQ-EDITOR-150 to
//! REQ-EDITOR-156). Play and Build report into the same parts: `play_game/progress.rs`.

use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::cargo_output::FirstError;
use vibe_editor::session::{EditorSession, Toast, ToastLevel, ToastLink, Units, TOAST_LIFE};
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::{harness_of, session, Shell};

/// A session with an open scene of a few entities, one of them selected.
fn scene(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    session.new_scene();
    for name in ["Floor", "Crate", "Lamp"] {
        session.create_entity(name);
    }
    session.take_notices();
    session
}

/// A shell drawn with the editor's own painter, for the pictures.
fn pictured(session: EditorSession) -> Shell {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

fn units(done: u32, planned: u32) -> Option<Units> {
    Some(Units { done, planned })
}

/// The toasts of the pictures: a success with a link, a warning, and a failure with its
/// first error.
fn three_toasts(session: &mut EditorSession) {
    let built = Toast::new(
        ToastLevel::Success,
        "Build complete",
        "Built into Build/ in 1:12",
    )
    .with_link(ToastLink::Folder(std::env::temp_dir()));
    session.post_toast(built);
    let line = "3 of 40 textures are larger than 4096 pixels";
    session.post_toast(Toast::new(
        ToastLevel::Warning,
        "Import finished with warnings",
        line,
    ));
    let reason = "The game did not compile: Cargo ended with exit status: 101";
    let mut failed =
        Toast::new(ToastLevel::Error, "Play failed", reason).with_link(ToastLink::Console(None));
    failed.error = Some(FirstError {
        line: "error[E0425]: cannot find value `speed` in this scope".into(),
        message: "error[E0425]: cannot find value `speed` in this scope".into(),
        location: Some("src/player.rs:42:9".into()),
    });
    session.post_toast(failed);
}

// --- REQ-EDITOR-150 and REQ-EDITOR-151: long work in the status bar ------------------------

#[test]
fn req_editor_150_long_work_shows_its_stage_units_bar_time_and_cancel() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let id = session.start_background_task("Import models", "Copying the files", true);
    session.update_background_task(id, None, units(3, 8));
    let mut harness = harness_of(EditorShell::new(session));
    for label in ["Copying the files", "3 / 8", "0:00", "Cancel Import models"] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    // The panes take input while it runs: nothing modal is open.
    harness.get_by_label("Crate").click();
    harness.run();
    assert_eq!(harness.state().session.selection().len(), 1);

    harness.get_by_label("Cancel Import models").click();
    harness.run();
    let session = &harness.state().session;
    assert!(!session.task_runs(id));
    assert!(harness.query_by_label("Copying the files").is_none());
    assert!(harness.query_by_label("Import models cancelled").is_some());
}

#[test]
fn req_editor_150_work_that_cannot_be_cancelled_has_no_cancel() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    session.start_background_task("Thumbnails", "Drawing the pictures", false);
    let harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("Drawing the pictures").is_some());
    assert!(harness.query_by_label("Cancel Thumbnails").is_none());
}

#[test]
fn req_editor_151_several_tasks_show_the_first_and_a_count_and_a_click_lists_all() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let first = session.start_background_task("Import models", "Copying the files", true);
    session.update_background_task(first, None, units(3, 8));
    let second = session.start_background_task("Thumbnails", "Drawing the pictures", false);
    session.update_background_task(second, None, units(12, 40));
    let mut harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("2 tasks").is_some());
    assert!(
        harness.query_by_label("Drawing the pictures").is_none(),
        "only the first"
    );

    harness.get_by_label("2 tasks").click();
    harness.run();
    for label in [
        "Tasks",
        "2 running",
        "3 / 8  ·  37%",
        "Drawing the pictures",
    ] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    assert!(harness.query_by_label("12 / 40  ·  30%").is_some());
    // Each task that can be cancelled has its button in the list too.
    assert_eq!(
        harness.query_all_by_label("Cancel Import models").count(),
        2
    );
    assert!(harness.query_by_label("Cancel Thumbnails").is_none());
}

#[test]
fn req_editor_150_the_status_bar_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let id = session.start_background_task("Play", "Compiling the game", true);
    session.update_background_task(id, None, units(112, 240));
    // What the first task works on stands beside its stage (REQ-EDITOR-284).
    session.report_background_detail(id, Some("vibe-renderer, naga"), None);
    session.start_background_task("Thumbnails", "Drawing the pictures", false);
    session.post_toast(Toast::new(
        ToastLevel::Warning,
        "Slow import",
        "It took long",
    ));
    let mut harness = pictured(session);
    harness.remove_cursor();
    harness.run();
    harness.snapshot("notifications_status_bar");
}

#[test]
fn req_editor_151_the_list_of_tasks_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let id = session.start_background_task("Play", "Compiling the game", true);
    session.update_background_task(id, None, units(112, 240));
    let id = session.start_background_task("Thumbnails", "Drawing the pictures", false);
    session.update_background_task(id, None, units(12, 40));
    let mut harness = pictured(session);
    harness.get_by_label("2 tasks").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("notifications_task_list");
}

// --- REQ-EDITOR-152 and REQ-EDITOR-153: toasts ----------------------------------------------

#[test]
fn req_editor_152_a_toast_has_a_title_a_line_a_link_and_a_close_button() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let toast = Toast::new(ToastLevel::Error, "Play failed", "The game did not compile")
        .with_link(ToastLink::Console(None));
    session.post_toast(toast);
    let mut harness = harness_of(EditorShell::new(session));
    harness.get_by_label("Assets").click();
    harness.run();
    for label in ["Play failed", "The game did not compile", "Show in Console"] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    harness.get_by_label("Show in Console").click();
    harness.run();
    assert!(
        harness.query_by_label("Clear").is_some(),
        "the Console is in front"
    );
    harness.get_by_label("Close Play failed").click();
    harness.run();
    assert!(harness.query_by_label("The game did not compile").is_none());
}

#[test]
fn req_editor_153_success_closes_after_its_time_and_an_error_stays() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    session.post_toast(Toast::new(ToastLevel::Success, "Build complete", "In 0:12"));
    session.post_toast(Toast::new(ToastLevel::Error, "Build failed", "No game"));
    let mut harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("Build complete").is_some());
    let later = Instant::now() + TOAST_LIFE + Duration::from_secs(1);
    harness.state_mut().session.expire_toasts(later);
    harness.run();
    assert!(harness.query_by_label("Build complete").is_none());
    assert!(harness.query_by_label("Build failed").is_some());
}

#[test]
fn req_editor_152_the_toasts_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    three_toasts(&mut session);
    let mut harness = pictured(session);
    harness.remove_cursor();
    harness.run();
    harness.snapshot("notifications_toasts");
}

// --- REQ-EDITOR-193 and REQ-EDITOR-194: two rows, and the slide from the right -------------

#[test]
fn req_editor_193_a_long_line_takes_two_rows() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    let short = "Courtyard.vscene: The disk is read-only";
    let long = "Failed to load project: TOML parse error at line 1, column 5, \
        invalid array, expected `]`, and the line goes on for longer than two rows of a toast";
    session.post_toast(Toast::new(ToastLevel::Error, "Save failed", short));
    session.post_toast(Toast::new(ToastLevel::Error, "Opening Game failed", long));
    let harness = harness_of(EditorShell::new(session));
    let height = |text: &str| harness.get_by_label_contains(text).rect().height();
    let row = height("Courtyard.vscene");
    let rows = height("Failed to load project");
    assert!(
        rows > 1.8 * row && rows < 2.2 * row,
        "two rows: {rows} for a row of {row}"
    );
}

#[test]
fn req_editor_194_a_new_toast_starts_at_the_edge_and_reaches_its_place() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(scene(&dir)));
    let toast = Toast::new(ToastLevel::Success, "Import complete", "1 item copied");
    harness.state_mut().session.post_toast(toast);
    let right_edge = 1280.0;
    let mut first = None;
    for _ in 0..3 {
        harness.step();
        if let Some(node) = harness.query_by_label("Import complete") {
            first = Some(node.rect().left());
            break;
        }
    }
    let first = first.expect("the toast is drawn");
    assert!(first >= right_edge, "it starts at the edge: {first}");
    harness.run();
    let placed = harness.get_by_label("Import complete").rect().left();
    assert!(
        placed < right_edge - 250.0,
        "it reached its place: {placed}"
    );
    harness.run();
    let still = harness.get_by_label("Import complete").rect().left();
    assert_eq!(placed, still, "it does not move after that");
}

// --- REQ-EDITOR-154: the bell ---------------------------------------------------------------

#[test]
fn req_editor_154_the_bell_lists_the_toasts_of_the_session() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    assert_eq!(session.unseen_level(), None);
    three_toasts(&mut session);
    let mut harness = harness_of(EditorShell::new(session));
    harness.get_by_label("Close Play failed").click();
    harness.run();
    assert!(harness.query_by_label("Play failed").is_none(), "closed");

    harness.get_by_label("Notifications (3)").click();
    harness.run();
    assert!(
        harness.query_by_label("Play failed").is_some(),
        "the bell keeps it"
    );
    assert_eq!(harness.state().session.unseen_level(), None, "seen");
    harness.get_by_label("Clear").click();
    harness.run();
    assert!(harness.query_by_label("No notifications yet").is_some());
    assert!(harness.state().session.toasts().is_empty());
}

#[test]
fn req_editor_154_the_list_of_the_bell_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    three_toasts(&mut session);
    let ids: Vec<_> = session.open_toasts().map(|toast| toast.id).collect();
    for id in ids {
        session.close_toast(id);
    }
    let mut harness = pictured(session);
    harness.get_by_label("Notifications (3)").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("notifications_bell");
}

// --- REQ-EDITOR-156: the last message -------------------------------------------------------

#[test]
fn req_editor_156_the_last_message_is_at_the_left_and_shows_the_console() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = scene(&dir);
    session.post_toast(Toast::new(
        ToastLevel::Warning,
        "Slow import",
        "It took long",
    ));
    let mut harness = harness_of(EditorShell::new(session));
    harness.get_by_label("Assets").click();
    harness.run();
    let message = harness.get_by_label("Last message");
    let value = message.accesskit_node().value();
    assert_eq!(value.as_deref(), Some("Slow import: It took long"));
    message.click();
    harness.run();
    assert!(
        harness.query_by_label("Clear").is_some(),
        "the Console is in front"
    );
}
