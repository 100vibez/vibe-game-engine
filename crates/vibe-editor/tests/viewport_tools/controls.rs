//! The controls over the picture of the viewport (REQ-EDITOR-140), the view mode
//! (REQ-EDITOR-145) and the statistics (REQ-EDITOR-146).

use std::time::{Duration, Instant};

use vibe_editor::session::ViewMode;

use super::*;

/// Every control of the two groups, by its accessible name.
const LEFT: [&str; 9] = [
    "Select tool",
    "Move tool",
    "Rotate tool",
    "Scale tool",
    "Local axes",
    "Snapping",
    "Snapping steps",
    "Surface alignment: Off",
    "Focus on selection",
];
const RIGHT: [&str; 5] = [
    "View mode",
    "Projection",
    "Camera speed",
    "Show grid",
    "Show statistics",
];

fn rect_of(harness: &Shell, name: &str) -> egui::Rect {
    harness.get_by_label(name).rect()
}

#[test]
fn req_editor_140_the_controls_float_over_the_corners_of_the_picture() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell_with_selected_cube(&dir);
    let pane = harness.state().viewport.rect;
    for name in LEFT.iter().chain(&RIGHT) {
        let rect = rect_of(&harness, name);
        assert!(pane.contains_rect(rect), "{name} is over the picture");
        assert!(rect.top() - pane.top() < 20.0, "{name} is at the top");
    }
    assert!((rect_of(&harness, "Select tool").left() - pane.left()) < 20.0);
    assert!((pane.right() - rect_of(&harness, "Show statistics").right()) < 20.0);
    let left = rect_of(&harness, "Focus on selection");
    let right = rect_of(&harness, "View mode");
    assert!(left.right() < right.left());
    // No row of buttons between the pane's tab and the picture.
    let tab = rect_of(&harness, "Viewport");
    assert!(
        pane.top() - tab.bottom() < 4.0,
        "{pane:?} starts under {tab:?}"
    );
}

#[test]
fn req_editor_140_a_narrow_pane_folds_the_view_into_a_menu() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();
    assert!(harness.query_by_label("Projection").is_none());
    let view = rect_of(&harness, "View");
    assert!(rect_of(&harness, "Focus on selection").right() < view.left());

    click_button(&mut harness, "View");
    harness.get_by_label("Grid").click();
    harness.run();
    assert!(!harness.state().session.show_grid);

    harness.set_size(SIZE);
    harness.run();
    assert!(harness.query_by_label("View").is_none());
    assert!(harness.query_by_label("Projection").is_some());
}

#[test]
fn req_editor_140_a_click_on_a_control_keeps_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    let cube = id(&harness, "Cube");
    for name in ["Show grid", "Local axes", "Snapping"] {
        click_button(&mut harness, name);
        assert_eq!(selection(&harness), [cube], "{name}");
    }
}

#[test]
fn req_editor_140_what_the_picture_leaves_out_is_said_at_the_bottom() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let harness = harness(session);
    let pane = harness.state().viewport.rect;
    let message = harness
        .query_all_by_label("No scene is open")
        .map(|node| node.rect())
        .find(|rect| pane.contains_rect(*rect))
        .expect("the message of the viewport");
    assert!(pane.bottom() - message.bottom() < 24.0);
    assert!((message.center().x - pane.center().x).abs() < 2.0);
}

#[test]
fn req_editor_145_the_view_mode_is_chosen_in_its_menu() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    // Keep even the longer Overdraw pill unfolded alongside surface alignment.
    // The narrow layout is exercised separately by REQ-EDITOR-140.
    harness.set_size(egui::vec2(1440., 720.));
    harness.run();
    assert_eq!(harness.state().session.view_mode, ViewMode::Lit);
    for mode in [
        ViewMode::Depth,
        ViewMode::Overdraw,
        ViewMode::Unlit,
        ViewMode::Wireframe,
        ViewMode::Lit,
    ] {
        click_button(&mut harness, "View mode");
        click_button(&mut harness, mode.name());
        assert_eq!(harness.state().session.view_mode, mode);
        let y = rect_of(&harness, "View mode").center().y;
        for control in RIGHT {
            assert!(
                rect_of(&harness, control).y_range().contains(y),
                "{mode:?} {control}"
            );
        }
    }
}

#[test]
fn req_editor_146_the_statistics_show_what_was_measured() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    assert!(!harness.state().session.show_stats);
    // While they show, the editor draws frame after frame: `step`, not `run`.
    harness.get_by_label("Show statistics").click();
    harness.run_steps(2);
    assert!(harness.state().session.show_stats);
    {
        let stats = &mut harness.state_mut().viewport.stats;
        let start = Instant::now();
        for frame in 0..=50 {
            stats.frame_presented(start + Duration::from_millis(frame * 20));
        }
        stats.draw_calls = 12;
        stats.triangles = 1234;
        stats.adapter = "Test GPU · Metal".to_string();
    }
    harness.step();
    let [width, height] = harness.state().viewport.size_px;
    for line in [
        "50 fps  20.0 ms".to_string(),
        "1 entities  12 draw calls  1,234 triangles".to_string(),
        format!("{width} × {height}  Test GPU · Metal"),
    ] {
        assert!(harness.query_by_label(&line).is_some(), "{line}");
    }
    let lines = rect_of(&harness, "50 fps  20.0 ms");
    let pane = harness.state().viewport.rect;
    assert!(lines.left() - pane.left() < 24.0 && pane.bottom() - lines.bottom() < 70.0);
}
