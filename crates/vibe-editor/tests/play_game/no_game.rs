//! Play without a program, then with one (REQ-EDITOR-277): the steps of the guidance connect
//! the same project, and a project that names a program shows none of the guidance, whether
//! the game starts, runs or fails.

use std::path::Path;
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;
use vibe_assets::project::{GameConfig, ProjectDescriptor};
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, SaveOutcome};
use vibe_editor::shell::EditorShell;

use super::viewport::play_in_viewport;
use super::{game_of, session_playing_with, step_until, PATIENCE};
use crate::support::{click, click_menu, harness_of, is_disabled, Shell};

/// The texts of the guidance, which a project with a program never shows.
const GUIDANCE: [&str; 4] = [
    "No project open",
    "No game program",
    "No game is running",
    "No game will run.",
];

/// The game that plays in the Viewport.
const VIEWPORT_GAME: &str = "viewport::program_for_the_viewport";

/// Whether `harness` shows any text of the guidance.
fn shows_guidance(harness: &Shell) -> bool {
    GUIDANCE
        .iter()
        .any(|text| harness.query_all_by_label_contains(text).next().is_some())
}

/// Whether the tooltip of Play, once the pointer rests on it, or its accessible description
/// gives any of the guidance.
fn play_gives_guidance(harness: &mut Shell) -> bool {
    let description = harness.get_by_label("Play").accesskit_node().description();
    let described = description.is_some_and(|d| GUIDANCE.iter().any(|t| d.contains(t)));
    let centre = harness.get_by_label("Play").rect().center();
    harness.hover_at(centre);
    // The tooltip waits half a second; each step is a quarter.
    harness.run_steps(4);
    harness.run();
    let shown = shows_guidance(harness);
    harness.remove_cursor();
    harness.run();
    described || shown
}

/// Whether the Console, once shown, has a line that contains `text`. The status bar can
/// repeat the last line, so the text may be there twice.
fn console_shows(harness: &mut Shell, text: &str) -> bool {
    harness.get_by_label("Console").click();
    harness.run();
    harness.query_all_by_label_contains(text).next().is_some()
}

/// The project file, as it is on disk.
fn on_disk(file: &Path) -> ProjectDescriptor {
    ProjectDescriptor::load(file).expect("the project file reads")
}

/// Shows the first frame of the game in the Viewport, without a GPU: Play has received a
/// frame, and the game is no longer starting.
fn show_first_frame(session: &mut EditorSession) {
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < PATIENCE, "waited too long for a frame");
        session.update_game();
        if session.show_game_frame(|_, _| Ok(())).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!session.game_starting(), "the first frame ends the start");
}

/// Plays without a program: a warning, no process, no edits, and the scene back after Stop.
fn play_without_a_program(session: &mut EditorSession) {
    let before = session.active_document().expect("a scene").to_json().ok();
    assert!(session.play());
    let notices = session.take_notices();
    assert!(notices.iter().any(|n| n.level == NoticeLevel::Warn
        && n.message.starts_with(
            "No game is running: the project names no program. Stop (Shift+F5). Close the editor"
        )));
    assert!(!session.game_running(), "no process");
    assert!(!session.create_entity("Refused"), "edits are refused");
    assert!(session.stop());
    let after = session.active_document().expect("a scene").to_json().ok();
    assert_eq!(after, before);
}

/// Follows the guidance: changes the name of the project on disk, edits the saved scene and
/// closes the editor, saving the scene when asked. The name on disk survives.
fn close_and_save_when_asked(session: EditorSession, file: &Path) {
    let mut descriptor = on_disk(file);
    descriptor.project.name = "Renamed outside".to_owned();
    descriptor.save(file).expect("written");
    let mut harness = harness_of(EditorShell::new(session));
    harness.state_mut().session.create_entity("Unsaved");
    harness.run();
    click_menu(&mut harness, "File", "Exit");
    click(&mut harness, "Save");
    assert!(harness.state().exit_requested());
    assert_eq!(on_disk(file).project.name, "Renamed outside");
}

/// Opens the project of `file` and its scene `scene` in a fresh session, which shows no
/// guidance and offers Build.
fn reopen(dir: &TempDir, file: &Path, scene: &Path) -> EditorSession {
    let preferences = dir.path().join("again").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    let root = file.parent().expect("the folder of the project");
    session.open_project(root).expect("the same project opens");
    assert!(session.open_scene(scene));
    let document = session.active_document().expect("the scene");
    let names: Vec<&str> = document.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Cube", "Unsaved"], "the scene saved at close");
    let mut harness = harness_of(EditorShell::new(session));
    assert!(!is_disabled(&harness, "Build the game"), "Build when idle");
    assert!(!shows_guidance(&harness), "the guidance clears");
    let placeholder = EditorSession::with_preferences_path(dir.path().join("p.json"));
    std::mem::replace(&mut harness.state_mut().session, placeholder)
}

#[test]
fn req_editor_277_reconnect_same_project() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, None);
    let project = session.project.as_ref().expect("a project");
    let (root, file) = (project.root.clone(), project.file.clone());
    let scene = root.join("Content").join("Scenes").join("Yard.vscene");
    let saved = session.save_active_scene_as(&scene, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved);
    play_without_a_program(&mut session);
    close_and_save_when_asked(session, &file);

    // In a text editor: `[game]` with the test program, in the same file.
    let mut descriptor = on_disk(&file);
    descriptor.game = Some(game_of(VIEWPORT_GAME));
    descriptor.save(&file).expect("written");

    let session = reopen(&dir, &file, &scene);
    let mut session = play_in_viewport(session);
    show_first_frame(&mut session);
    assert!(session.stop());
    // Save Project writes the editor's copy, with a new name to show that it was written.
    let project = session.project.as_mut().expect("a project");
    project.descriptor.project.name = "Saved again".to_owned();
    assert!(session.save_project());
    session.wait_for_saves();
    let descriptor = on_disk(&file);
    assert_eq!(
        descriptor.project.name, "Saved again",
        "the project was saved"
    );
    let game = Some(game_of(VIEWPORT_GAME));
    assert_eq!(descriptor.game, game, "the program stays configured");
}

/// A shell for `session` once it shows `label`, without the guidance at Play or elsewhere.
fn shows_without_guidance(session: EditorSession, label: &str) -> Shell {
    let mut harness = harness_of(EditorShell::new(session));
    assert!(harness.query_by_label(label).is_some(), "{label}");
    assert!(!shows_guidance(&harness), "with {label}");
    assert!(!play_gives_guidance(&mut harness), "Play, with {label}");
    harness
}

#[test]
fn req_editor_277_configured_play() {
    // In the Viewport: starting, then playing once the Viewport shows a frame.
    let dir = TempDir::new().expect("temp dir");
    let mut session = play_in_viewport(session_playing_with(&dir, Some(VIEWPORT_GAME)));
    show_first_frame(&mut session);
    let mut harness = shows_without_guidance(session, "Playing · Edits reach the game");
    harness.state_mut().session.stop();

    // In a window of its own: starting until the build ends, then playing once the game
    // says that its window shows a picture.
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_compiles"));
    session.preferences.play.in_window = true;
    let mut harness = shows_without_guidance(session, "Play");
    click(&mut harness, "Play");
    assert!(harness.query_by_label("Starting the game").is_some());
    assert!(!shows_guidance(&harness), "while starting");
    assert!(!play_gives_guidance(&mut harness), "Play, while starting");
    let root = harness
        .state()
        .session
        .project
        .as_ref()
        .expect("a project")
        .root
        .clone();
    std::fs::write(root.join("gate"), "").expect("the gate is made");
    super::step_until(&mut harness, |shell| shell.session.task_end().is_some());
    assert!(harness
        .query_by_label("Playing in the game's window")
        .is_some());
    assert!(!shows_guidance(&harness), "while playing in its window");
    assert!(!play_gives_guidance(&mut harness), "Play, in its window");
    harness.state_mut().session.stop();
}

/// Plays `game` from the top bar until the editor is back to editing, checking at each frame
/// that no guidance shows, and gives the shell.
fn play_failing(game: GameConfig) -> Shell {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, None);
    session.project.as_mut().expect("a project").descriptor.game = Some(game);
    let mut harness = shows_without_guidance(session, "Play");
    harness.get_by_label("Play").click();
    let start = Instant::now();
    loop {
        harness.step();
        assert!(!shows_guidance(&harness), "while Play fails");
        if harness.state().session.play_state() == PlayState::Editing {
            break;
        }
        assert!(start.elapsed() < PATIENCE, "waited too long");
        std::thread::sleep(Duration::from_millis(10));
    }
    step_until(&mut harness, |shell| !shell.session.game_running());
    harness
}

#[test]
fn req_editor_277_configured_play_reports_errors_without_guidance() {
    let both = GameConfig {
        package: Some("game".to_owned()),
        ..GameConfig::built("Build/game")
    };
    let failing = [
        (GameConfig::default(), "Cannot run the game"),
        (both, "Cannot run the game"),
        (GameConfig::built("Build/missing-game"), "missing-game"),
        (game_of("program_that_does_not_build"), "error[E0425]"),
    ];
    for (game, error) in failing {
        let mut harness = play_failing(game);
        assert!(console_shows(&mut harness, error), "{error}");
        assert!(!shows_guidance(&harness), "{error}");
        assert!(!play_gives_guidance(&mut harness), "Play, after {error}");
    }
}
