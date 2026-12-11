//! Tests of the Console pane (REQ-EDITOR-021 to REQ-EDITOR-023).
//!
//! The store is tested on its own; the pane is driven with no window, its lines found by
//! their text as a user reads them. The Console shares a tab group with Assets and is not the
//! active tab at start, so every pane test clicks its tab first.

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::time::Instant;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, Notice, NoticeLevel};
use vibe_editor::shell::{install_fonts, ConsoleLog, EditorShell, CONSOLE_LEVELS};

type Shell = Harness<'static, EditorShell>;

const INFO_LINE: &str = "[INFO] Created new scene: Untitled Scene";
const WARN_LINE: &str = "[WARN] No scene to save";
const ERROR_PREFIX: &str = "[ERROR] Failed to open scene: ";

fn notice(level: NoticeLevel, message: &str) -> Notice {
    Notice {
        level,
        message: message.to_string(),
    }
}

/// A store with one line of each level.
fn log_with_each_level() -> ConsoleLog {
    let mut log = ConsoleLog::default();
    log.extend([
        notice(NoticeLevel::Info, "Created new scene: Level One"),
        notice(NoticeLevel::Warn, "No scene to save"),
        notice(NoticeLevel::Error, "Failed to save scene: disk full"),
    ]);
    log
}

fn visible_messages(log: &ConsoleLog) -> Vec<&str> {
    log.visible()
        .into_iter()
        .map(|line| line.message.as_str())
        .collect()
}

/// A session whose preferences live in `dir`, with no scene open.
fn empty_session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("preferences.json"))
}

/// A session that has produced a warning, an error and an information, in that order.
fn session_with_each_level(dir: &TempDir) -> EditorSession {
    let mut session = empty_session(dir);
    session.save_active_scene(Instant::now());
    session.open_scene(&dir.path().join("missing.json"));
    session.new_scene();
    session
}

/// A shell for `session` with its Console tab shown.
fn console(session: EditorSession) -> Shell {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness.get_by_label("Console").click();
    harness.run();
    harness
}

fn is_shown_selected(harness: &Shell, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    toggled == Some(egui::accesskit::Toggled::True)
}

fn shows(harness: &Shell, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

fn scene_line(number: usize) -> String {
    format!("{INFO_LINE} {number}")
}

/// Turns the mouse wheel over the Console's lines; a positive `lines` scrolls up.
fn scroll_console(harness: &mut Shell, over: &str, lines: f32) {
    let centre = harness.get_by_label(over).rect().center();
    harness.hover_at(centre);
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, lines),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    // A wheel scroll is spread over several frames; let it finish, then let the pane settle.
    harness.run_steps(10);
    harness.run();
}

#[test]
fn req_editor_021_keeps_the_most_recent_lines() {
    let mut log = ConsoleLog::default();
    let total = ConsoleLog::MAX_LINES + 5;
    log.extend((0..total).map(|i| notice(NoticeLevel::Info, &format!("Message {i}"))));

    assert_eq!(log.len(), ConsoleLog::MAX_LINES);
    let messages: Vec<&str> = log.lines().map(|line| line.message.as_str()).collect();
    assert_eq!(messages.first(), Some(&"Message 5"));
    assert_eq!(
        messages.last(),
        Some(&format!("Message {}", total - 1).as_str())
    );

    log.extend([notice(NoticeLevel::Warn, "One more")]);
    assert_eq!(log.len(), ConsoleLog::MAX_LINES);
    assert_eq!(
        log.lines().next().map(|line| line.message.as_str()),
        Some("Message 6")
    );
}

#[test]
fn req_editor_021_lists_messages_in_order_with_their_level() {
    let dir = TempDir::new().expect("temp dir");
    let harness = console(session_with_each_level(&dir));

    let warn = harness.get_by_label(WARN_LINE).rect().top();
    let error = harness.get_by_label_contains(ERROR_PREFIX).rect().top();
    let info = harness.get_by_label(INFO_LINE).rect().top();
    assert!(warn < error && error < info, "{warn} < {error} < {info}");
    assert!(!shows(&harness, "No messages"));
}

#[test]
fn req_editor_021_lists_messages_produced_after_it_opened() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = console(empty_session(&dir));
    harness.get_by_label("No messages");

    harness.state_mut().session.new_scene();
    harness.run();
    harness.get_by_label(INFO_LINE);
    assert!(!shows(&harness, "No messages"));
}

#[test]
fn req_editor_021_follows_the_newest_line_until_scrolled_up() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = empty_session(&dir);
    for _ in 0..60 {
        session.new_scene();
    }
    let mut harness = console(session);
    // The newest line is in view, the oldest is not.
    harness.get_by_label(&scene_line(60));
    assert!(!shows(&harness, INFO_LINE));

    // Scrolled up to the oldest line, the view stays there when a line arrives.
    scroll_console(&mut harness, &scene_line(60), 100.0);
    harness.get_by_label(INFO_LINE);
    harness.state_mut().session.new_scene();
    harness.run();
    harness.get_by_label(INFO_LINE);
    assert!(!shows(&harness, &scene_line(61)));

    // Back at the end, it follows the newest line again.
    scroll_console(&mut harness, INFO_LINE, -100.0);
    harness.get_by_label(&scene_line(61));
    harness.state_mut().session.new_scene();
    harness.run();
    harness.get_by_label(&scene_line(62));
    assert!(!shows(&harness, &scene_line(30)));
}

#[test]
fn req_editor_021_console_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session_with_each_level(&dir)),
        );
    harness.run();
    harness.get_by_label("Console").click();
    harness.run();
    // The pointer is not part of the picture.
    harness.remove_cursor();
    harness.run();
    harness.snapshot("console_pane");
}

#[test]
fn req_editor_022_filters_by_level_and_search_together() {
    let mut log = log_with_each_level();
    assert!(CONSOLE_LEVELS.iter().all(|&level| log.is_shown(level)));
    assert_eq!(visible_messages(&log).len(), 3);

    log.set_shown(NoticeLevel::Info, false);
    assert_eq!(
        visible_messages(&log),
        ["No scene to save", "Failed to save scene: disk full"]
    );

    // Case is ignored; the level is on and the text matches.
    *log.search_mut() = "SCENE TO".to_string();
    assert_eq!(visible_messages(&log), ["No scene to save"]);
    // The text matches, but the level is off.
    *log.search_mut() = "level one".to_string();
    assert!(visible_messages(&log).is_empty());
    // The level name is not searched.
    *log.search_mut() = "warn".to_string();
    assert!(visible_messages(&log).is_empty());

    // Nothing was removed.
    log.set_shown(NoticeLevel::Info, true);
    log.search_mut().clear();
    assert_eq!(visible_messages(&log).len(), 3);
}

#[test]
fn req_editor_022_counts_ignore_filters() {
    let mut log = log_with_each_level();
    log.extend([notice(NoticeLevel::Warn, "No project loaded to save")]);
    log.set_shown(NoticeLevel::Warn, false);
    *log.search_mut() = "nothing matches this".to_string();

    assert_eq!(log.count(NoticeLevel::Info), 1);
    assert_eq!(log.count(NoticeLevel::Warn), 2);
    assert_eq!(log.count(NoticeLevel::Error), 1);
}

#[test]
fn req_editor_022_level_buttons_hide_and_show_their_lines() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = console(session_with_each_level(&dir));
    for label in ["Info (1)", "Warn (1)", "Error (1)"] {
        assert!(is_shown_selected(&harness, label), "{label} is on");
    }

    harness.get_by_label("Warn (1)").click();
    harness.run();
    assert!(!is_shown_selected(&harness, "Warn (1)"));
    assert!(!shows(&harness, WARN_LINE));
    harness.get_by_label(INFO_LINE);
    harness.get_by_label_contains(ERROR_PREFIX);

    harness.get_by_label("Info (1)").click();
    harness.get_by_label("Error (1)").click();
    harness.run();
    harness.get_by_label("No message matches the filters");

    harness.get_by_label("Warn (1)").click();
    harness.run();
    assert!(is_shown_selected(&harness, "Warn (1)"));
    harness.get_by_label(WARN_LINE);
}

#[test]
fn req_editor_022_search_ignores_case() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = console(session_with_each_level(&dir));

    harness.get_by_label("Search console").focus();
    harness.run();
    harness.get_by_label("Search console").type_text("CREATED");
    harness.run();
    harness.get_by_label(INFO_LINE);
    assert!(!shows(&harness, WARN_LINE));
    assert!(harness.query_by_label_contains(ERROR_PREFIX).is_none());
    // The counts do not follow the search.
    harness.get_by_label("Warn (1)");

    harness.get_by_label("Search console").type_text(" nothing");
    harness.run();
    harness.get_by_label("No message matches the filters");
}

#[test]
fn req_editor_023_clear_removes_the_lines_only() {
    let mut log = log_with_each_level();
    log.set_shown(NoticeLevel::Error, false);
    *log.search_mut() = "scene".to_string();

    log.clear();
    assert!(log.is_empty());
    assert!(!log.is_shown(NoticeLevel::Error));
    assert_eq!(log.search(), "scene");

    log.extend([notice(NoticeLevel::Info, "Created new scene: Two")]);
    assert_eq!(visible_messages(&log), ["Created new scene: Two"]);
}

#[test]
fn req_editor_023_clear_empties_the_pane_and_keeps_the_filters() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = console(session_with_each_level(&dir));
    harness.get_by_label("Warn (1)").click();
    harness.get_by_label("Search console").focus();
    harness.run();
    harness.get_by_label("Search console").type_text("scene");
    harness.run();

    harness.get_by_label("Clear").click();
    harness.run();
    harness.get_by_label("No messages");
    for label in ["Info (0)", "Warn (0)", "Error (0)"] {
        harness.get_by_label(label);
    }
    assert!(!is_shown_selected(&harness, "Warn (0)"));
    assert!(is_shown_selected(&harness, "Info (0)"));
    let search = harness.get_by_label("Search console").value();
    assert_eq!(search.as_deref(), Some("scene"));
    assert!(harness.get_by_label("Clear").accesskit_node().is_disabled());

    harness.state_mut().session.new_scene();
    harness.run();
    harness.get_by_label(&scene_line(2));
    assert!(!harness.get_by_label("Clear").accesskit_node().is_disabled());
}
