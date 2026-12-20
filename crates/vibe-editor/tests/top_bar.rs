//! The top bar: the menus, the play controls, the project, Build and Settings, and the frame
//! of play mode around the Viewport (REQ-EDITOR-100 to REQ-EDITOR-104).

use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, PlayState};
use vibe_editor::shell::{install_theme, EditorShell};

use crate::build_game::{game_of, session_building};
use crate::support::{harness_of, is_disabled, project, Shell};

/// The height of the top bar, in points (`docs/editor/design.md`).
const BAR_HEIGHT: f32 = 36.0;
/// The width of the window of the tests, in points.
const WIDTH: f32 = 1280.0;
/// The accessible name of the Build button of the top bar.
const BUILD: &str = "Build the game";

/// A session whose preferences live in `dir`, with an open scene.
fn session_with_scene(dir: &TempDir) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    session
}

/// The rectangle of the top bar: the width of the window, 36 points from its top. The
/// harness draws the window with a margin of 8 points, which the menus' row shows.
fn bar_of(harness: &Shell) -> egui::Rect {
    let file = rect_of(harness, "File");
    let top = file.center().y - BAR_HEIGHT / 2.0;
    let margin = top;
    egui::Rect::from_min_max(
        egui::pos2(margin, top),
        egui::pos2(WIDTH - margin, top + BAR_HEIGHT),
    )
}

fn rect_of(harness: &Shell, label: &str) -> egui::Rect {
    harness.get_by_label(label).rect()
}

fn is_on(harness: &Shell, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

fn click(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// Rests the pointer on `label` until its tooltip shows, and gives whether a tooltip with
/// `text` is shown.
fn tooltip_says(harness: &mut Shell, label: &str, text: &str) -> bool {
    let centre = rect_of(harness, label).center();
    harness.hover_at(centre);
    // The tooltip waits half a second; each step is a quarter.
    harness.run_steps(4);
    harness.run();
    let shown = harness.query_by_label_contains(text).is_some();
    harness.remove_cursor();
    harness.run();
    shown
}

// --- REQ-EDITOR-100: the bar ----------------------------------------------------------------

#[test]
fn req_editor_100_the_bar_holds_the_menus_the_play_controls_and_the_right_side() {
    let dir = TempDir::new().expect("temp dir");
    let harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    let bar = bar_of(&harness);
    let in_bar = |rect: egui::Rect| {
        let centred = (rect.center().y - bar.center().y).abs() <= 0.5;
        centred && bar.contains_rect(rect)
    };

    let mut right_of_menus = bar.left();
    for menu in ["File", "Edit", "Entity", "Window", "Help"] {
        let rect = rect_of(&harness, menu);
        assert!(in_bar(rect), "{menu} is in the bar: {rect:?}");
        assert!((rect.height() - 24.0).abs() < 0.5, "{menu}: {rect:?}");
        assert!(
            rect.left() >= right_of_menus,
            "{menu} follows the menu before it"
        );
        right_of_menus = rect.right();
    }

    let play = rect_of(&harness, "Play");
    let stop = rect_of(&harness, "Stop");
    // The last of the group (REQ-EDITOR-268).
    let restart = rect_of(&harness, "Restart Scene");
    assert_eq!(restart.left(), stop.right(), "Restart Scene follows Stop");
    let middle = f32::midpoint(play.left(), restart.right());
    assert!((middle - bar.center().x).abs() <= 1.0, "centred: {middle}");
    assert!(play.left() > right_of_menus);

    let project = rect_of(&harness, "No project");
    let build = rect_of(&harness, BUILD);
    let settings = rect_of(&harness, "Settings");
    for rect in [play, stop, restart, project, build, settings] {
        assert!(in_bar(rect), "{rect:?} is in the bar {bar:?}");
    }
    assert!(
        restart.right() < project.left(),
        "the project follows the play controls"
    );
    assert!(project.right() <= build.left(), "Build follows the project");
    assert!(build.right() <= settings.left(), "Settings is last");
}

#[test]
fn req_editor_100_the_bar_names_the_open_project() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "Meadow", "Meadow");
    let mut session = session_with_scene(&dir);
    session.open_project(&root).expect("the project opens");
    let harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label("Meadow").is_some());
    assert!(harness.query_by_label("No project").is_none());
}

// --- REQ-EDITOR-101: the play controls ------------------------------------------------------

#[test]
fn req_editor_101_play_pause_resume_and_stop() {
    let dir = TempDir::new().expect("temp dir");
    let empty = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let without_scene = harness_of(EditorShell::new(empty));
    for label in ["Play", "Pause", "Stop", "Restart Scene"] {
        assert!(is_disabled(&without_scene, label), "{label}");
        let rect = rect_of(&without_scene, label);
        assert_eq!(rect.size(), egui::vec2(30.0, 24.0), "{label}");
    }

    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(!is_disabled(&harness, "Play") && !is_on(&harness, "Play"));
    assert!(is_disabled(&harness, "Pause") && is_disabled(&harness, "Stop"));

    click(&mut harness, "Play");
    assert_eq!(harness.state().session.play_state(), PlayState::Playing);
    assert!(
        is_disabled(&harness, "Play"),
        "Play cannot be pressed twice"
    );
    assert!(is_on(&harness, "Play"), "Play shows that the game runs");
    assert!(!is_disabled(&harness, "Pause") && !is_disabled(&harness, "Stop"));
    assert!(!is_on(&harness, "Pause"));

    click(&mut harness, "Pause");
    assert_eq!(harness.state().session.play_state(), PlayState::Paused);
    assert!(
        is_on(&harness, "Pause"),
        "Pause shows that the game is paused"
    );
    click(&mut harness, "Pause");
    assert_eq!(harness.state().session.play_state(), PlayState::Playing);
    assert!(!is_on(&harness, "Pause"));

    click(&mut harness, "Stop");
    assert_eq!(harness.state().session.play_state(), PlayState::Editing);
    assert!(!is_on(&harness, "Play") && !is_disabled(&harness, "Play"));
}

#[test]
fn req_editor_101_the_tooltips_give_the_name_the_key_and_why() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(tooltip_says(&mut harness, "Play", "Play (F5)"));
    assert!(tooltip_says(
        &mut harness,
        "Pause",
        "Pauses the game in play mode"
    ));

    click(&mut harness, "Play");
    assert!(tooltip_says(&mut harness, "Pause", "Pause (F6)"));
    assert!(tooltip_says(&mut harness, "Stop", "Stop (Shift+F5)"));
    // Without a game in the Viewport (REQ-EDITOR-268).
    assert!(tooltip_says(
        &mut harness,
        "Restart Scene",
        "in place of a new Play"
    ));
    // Without a project, how to Stop and why no game runs (REQ-EDITOR-277).
    assert!(tooltip_says(
        &mut harness,
        "Play",
        "Stop (Shift+F5) to edit the scene."
    ));
    click(&mut harness, "Pause");
    assert!(tooltip_says(&mut harness, "Pause", "Resume (F6)"));
}

#[test]
fn req_editor_101_the_viewport_toolbar_has_no_play_controls() {
    let dir = TempDir::new().expect("temp dir");
    let harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    // One of each, and it is in the top bar.
    let bar = bar_of(&harness);
    for label in ["Play", "Pause", "Stop"] {
        assert!(bar.contains_rect(rect_of(&harness, label)), "{label}");
    }
    for word in ["Editing", "Resume"] {
        assert!(harness.query_by_label(word).is_none(), "{word}");
    }
}

// --- REQ-EDITOR-102: the frame of play mode -------------------------------------------------

#[test]
fn req_editor_102_the_frame_says_whether_the_game_plays_or_is_paused() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    // Without a project the tab says so (REQ-EDITOR-277).
    let tabs = ["No project open", "Paused · No project open", "Playing"];
    assert!(tabs.iter().all(|t| harness.query_by_label(t).is_none()));

    click(&mut harness, "Play");
    assert!(harness.query_by_label("Playing").is_none());
    let tab = rect_of(&harness, "No project open");
    let viewport = harness.state().viewport.rect;
    assert!(tab.bottom() <= viewport.top(), "above the pane: {tab:?}");
    assert!(
        (tab.right() - viewport.right()).abs() <= 1.0,
        "at its right end"
    );

    click(&mut harness, "Pause");
    assert!(harness.query_by_label("Paused · No project open").is_some());
    click(&mut harness, "Stop");
    assert!(tabs.iter().all(|t| harness.query_by_label(t).is_none()));
}

#[test]
fn req_editor_102_the_frame_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_scene(&dir);
    session.create_entity("Cube");
    assert!(session.play());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("top_bar_play_mode");
}

// --- REQ-EDITOR-103: Build ------------------------------------------------------------------

#[test]
fn req_editor_103_build_is_enabled_when_file_build_is() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(is_disabled(&harness, BUILD), "no project");
    assert!(tooltip_says(
        &mut harness,
        BUILD,
        "Open a project to build it"
    ));

    let other = TempDir::new().expect("temp dir");
    let mut without = session_building(&other, game_of("program_that_builds"));
    without.project.as_mut().expect("a project").descriptor.game = None;
    let mut harness = harness_of(EditorShell::new(without));
    assert!(is_disabled(&harness, BUILD), "no program");
    assert!(tooltip_says(&mut harness, BUILD, "names no program"));
}

#[test]
fn req_editor_103_build_shows_its_progress_and_opens_the_list_of_tasks() {
    let dir = TempDir::new().expect("temp dir");
    let session = session_building(&dir, game_of("program_that_hangs_writing_packs"));
    let mut harness = harness_of(EditorShell::new(session));
    assert!(!is_disabled(&harness, BUILD));
    harness.get_by_label(BUILD).click();
    harness.step();
    assert!(harness.state().session.game_running(), "the build runs");
    harness.step();
    assert!(
        harness.query_by_label("Cancel Build").is_some(),
        "the status bar"
    );
    assert!(harness.query_by_label("Tasks").is_none());
    // While the build runs, the button opens the list of tasks (REQ-EDITOR-151).
    harness.get_by_label(BUILD).click();
    harness.run();
    assert!(harness.query_by_label("Tasks").is_some());

    harness.state_mut().session.stop();
    harness.step();
}

// --- REQ-EDITOR-104: Settings ---------------------------------------------------------------

#[test]
fn req_editor_104_settings_turns_autosave_on() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(!harness.state().session.is_autosave_on());
    click(&mut harness, "Settings");
    assert!(harness.query_by_label("Autosave Every").is_some());
    click(&mut harness, "Autosave");
    assert!(harness.state().session.is_autosave_on());
}

#[test]
fn req_editor_250_settings_chooses_play_in_a_window() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(!harness.state().session.preferences.play.in_window);
    click(&mut harness, "Settings");
    click(&mut harness, "Play in a Window");
    let session = &harness.state().session;
    assert!(session.preferences.play.in_window);
    let saved = vibe_editor::preferences::EditorPreferences::load_from(
        &session.preferences_path().to_path_buf(),
    );
    assert!(saved.play.in_window, "the choice is saved");
}

#[test]
fn req_editor_262_settings_turns_keep_edits_made_during_play_off() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(
        harness.state().session.preferences.play.keep_edits,
        "on by default"
    );
    click(&mut harness, "Settings");
    click(&mut harness, "Keep Edits Made During Play");
    let session = &harness.state().session;
    assert!(!session.preferences.play.keep_edits);
    let saved = vibe_editor::preferences::EditorPreferences::load_from(
        &session.preferences_path().to_path_buf(),
    );
    assert!(!saved.play.keep_edits, "the choice is saved");
}

#[test]
fn req_editor_260_settings_turns_the_build_in_the_background_off() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session_with_scene(&dir)));
    assert!(
        harness.state().session.builds_in_background(),
        "on by default"
    );
    click(&mut harness, "Settings");
    click(&mut harness, "Build in the Background");
    let session = &harness.state().session;
    assert!(!session.builds_in_background());
    let saved = vibe_editor::preferences::EditorPreferences::load_from(
        &session.preferences_path().to_path_buf(),
    );
    assert!(!saved.play.build_in_background, "the choice is saved");
}

#[test]
fn req_editor_104_settings_opens_the_settings_of_the_project() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "game", "Game");
    let mut session = session_with_scene(&dir);
    session.open_project(&root).expect("the project opens");
    let mut harness = harness_of(EditorShell::new(session));
    click(&mut harness, "Settings");
    click(&mut harness, "Project Settings...");
    assert!(harness.query_by_label("Project Settings").is_some());
}
