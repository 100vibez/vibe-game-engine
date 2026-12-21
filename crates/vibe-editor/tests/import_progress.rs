//! What the status bar and the list of tasks show of an import: the file in work beside the
//! stage, and the share by bytes beside the units by files (REQ-EDITOR-284).

use std::time::Duration;

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, Share, TaskId, Units};
use vibe_editor::shell::EditorShell;

use crate::support::{harness_of, session, Shell};

/// The widest that the status bar shows the file in work, in points, with the point it
/// adds so that a name that fits is not cut (`shell/notifications/tasks.rs`).
const DETAIL_WIDTH: f32 = 220.0;

/// A name longer than the status bar has room for.
const LONG: &str = "cliff_face_with_moss_and_wet_rock_layers_albedo_roughness_packed_8k_final.png";

/// An import that copies `detail`, with 3 of 8 files done.
fn importing(session: &mut EditorSession, detail: Option<&str>) -> TaskId {
    let id = session.start_background_task("Import", "Copying the files", true);
    session.update_background_task(
        id,
        None,
        Some(Units {
            done: 3,
            planned: 8,
        }),
    );
    session.report_background_detail(id, detail, None);
    id
}

/// Lets the tooltip of the pointer appear.
fn wait_for_tooltip(harness: &mut Shell) {
    harness.run();
    std::thread::sleep(Duration::from_millis(600));
    harness.run();
}

#[test]
fn req_editor_284_the_status_bar_names_the_file_in_work() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    importing(&mut session, Some("rocks_4k.png"));
    let harness = harness_of(EditorShell::new(session));
    for label in ["Copying the files", "rocks_4k.png", "3 / 8", "0:00"] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
}

#[test]
fn req_editor_284_a_long_name_is_cut_and_the_rest_stays() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    importing(&mut session, Some(LONG));
    let mut harness = harness_of(EditorShell::new(session));
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    for label in ["3 / 8", "0:00", "Cancel Import", "Copying the files"] {
        let rect = harness.get_by_label(label).rect();
        assert!(window.contains_rect(rect), "{label} at {rect:?}");
    }
    let name = harness.get_by_label(LONG).rect();
    assert!(name.width() <= DETAIL_WIDTH + 1.0, "{name:?}");
    let stage = harness.get_by_label("Copying the files").rect();
    let units = harness.get_by_label("3 / 8").rect();
    assert!(stage.right() <= name.left() + 0.5 && name.right() <= units.left() + 0.5);

    let tip = format!("Import: Copying the files, {LONG}. Click for more");
    // The summary carries the text for the accessibility tree; the tooltip adds a node.
    let before = harness.query_all_by_label(&tip).count();
    harness.get_by_label("3 / 8").hover();
    wait_for_tooltip(&mut harness);
    assert!(
        harness.query_all_by_label(&tip).count() > before,
        "the tooltip gives it whole"
    );
}

#[test]
fn req_editor_284_a_task_that_reports_nothing_shows_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let first = importing(&mut session, Some("rocks_4k.png"));
    let second = session.start_background_task("Thumbnails", "Drawing the pictures", false);
    session.update_background_task(
        second,
        None,
        Some(Units {
            done: 1,
            planned: 4,
        }),
    );
    let mut harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("rocks_4k.png").is_some());

    harness.state_mut().session.end_background_task(first);
    harness.run();
    assert!(harness.query_by_label("Drawing the pictures").is_some());
    assert!(
        harness.query_by_label("rocks_4k.png").is_none(),
        "nothing of the first task stays"
    );
    assert!(harness.query_by_label("1 / 4").is_some());
}

#[test]
fn req_editor_284_the_list_shows_the_files_and_the_share_by_bytes() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let id = session.start_background_task("Import", "Copying the files", true);
    session.update_background_task(
        id,
        None,
        Some(Units {
            done: 0,
            planned: 4,
        }),
    );
    let share = Share {
        done: 87,
        planned: 100,
    };
    session.report_background_detail(id, Some("rocks_4k.png"), Some(share));
    let fraction = session.tasks()[0].fraction().expect("a share");
    assert!((fraction - 0.87).abs() < 1e-6, "both bars draw this part");
    let mut harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("0 / 4").is_some());
    harness.get_by_label("Copying the files").click();
    harness.run();
    assert!(harness.query_by_label("0 / 4  ·  87%").is_some());
}

#[test]
fn req_editor_284_other_tasks_keep_their_units() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    for (name, units) in [
        ("Save", (1, 3)),
        ("Build", (112, 240)),
        ("Thumbnails", (12, 40)),
    ] {
        let id = session.start_background_task(name, "Working", false);
        let (done, planned) = units;
        session.update_background_task(id, None, Some(Units { done, planned }));
    }
    for task in session.tasks() {
        let units = task.units.expect("units");
        assert_eq!(task.share, None, "{}", task.name);
        assert_eq!(task.fraction(), Some(units.fraction()), "{}", task.name);
    }
}
