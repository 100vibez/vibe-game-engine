//! Play explains why no game will run (REQ-EDITOR-277): with no project, or a project that
//! names no program, the tooltip of Play, the tab of the frame of play mode and the Console
//! say which and how to set a game up, and play mode locks the scene as before.

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState};
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::{click, harness_of, is_disabled, project, session, Shell};

/// The accessible name of the Build button of the top bar.
const BUILD: &str = "Build the game";

/// The tabs of the frame for a game that runs, which neither case shows.
const RUNNING_TABS: [&str; 4] = [
    "Playing",
    "Starting the game",
    "Playing · Edits reach the game",
    "Playing in the game's window",
];

/// The two cases without a game, with the literal texts of REQ-EDITOR-277, written out here so
/// that a change of wording in the editor fails these tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoGame {
    NoProject,
    NoProgram,
}

impl NoGame {
    fn tab(self) -> &'static str {
        match self {
            NoGame::NoProject => "No project open",
            NoGame::NoProgram => "No game program",
        }
    }

    fn paused_tab(self) -> &'static str {
        match self {
            NoGame::NoProject => "Paused · No project open",
            NoGame::NoProgram => "Paused · No game program",
        }
    }

    fn explanation(self) -> &'static str {
        match self {
            NoGame::NoProject => "No game will run. Open or create a project with a game program.",
            NoGame::NoProgram => {
                "The project names no program. No game will run. Close the editor and save \
                 your scenes when asked. In a text editor, add [game] with a package or \
                 program to the .vproject file. Reopen the project. See “Connect the game” in \
                 “Your first project”."
            }
        }
    }

    /// The warning of the Console, with `stop` the shortcut of Stop.
    fn warning(self, stop: &str) -> String {
        match self {
            NoGame::NoProject => format!(
                "No game is running: no project is open. Stop ({stop}). Open or create a \
                 project with a game program."
            ),
            NoGame::NoProgram => format!(
                "No game is running: the project names no program. Stop ({stop}). Close the \
                 editor and save your scenes when asked. In a text editor, add [game] with a \
                 package or program to the .vproject file. Reopen the project. See “Connect \
                 the game” in “Your first project”."
            ),
        }
    }
}

/// A session with a scene of one selected entity, `Cube`, with unsaved changes; in the
/// project `Old` without a program when `reason` says so.
fn session_for(dir: &TempDir, reason: NoGame) -> EditorSession {
    let mut session = session(dir);
    if reason == NoGame::NoProgram {
        let root = project(dir, "Old", "Old");
        session.open_project(&root).expect("the project opens");
        let project = session.project.as_mut().expect("a project");
        project.descriptor.game = None;
        project.descriptor.save(&project.file).expect("written");
    }
    session.new_scene();
    session.create_entity("Cube");
    session.take_notices();
    session
}

/// A shell for `session`, on macOS when `mac`.
fn shell_on(session: EditorSession, mac: bool) -> Shell {
    if !mac {
        return harness_of(EditorShell::new(session));
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_os(egui::os::OperatingSystem::Mac)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// The lines that the tooltip of `label` shows, once the pointer rests on it.
fn tooltip_of(harness: &mut Shell, label: &str, expected: &str) -> bool {
    let centre = harness.get_by_label(label).rect().center();
    harness.hover_at(centre);
    // The tooltip waits half a second; each step is a quarter.
    harness.run_steps(4);
    harness.run();
    let shown = harness.query_by_label(expected).is_some();
    harness.remove_cursor();
    harness.run();
    shown
}

/// Whether the Console, once shown, has a line that contains `text`. The status bar can
/// repeat the last line, so the text may be there twice.
fn console_shows(harness: &mut Shell, text: &str) -> bool {
    harness.get_by_label("Console").click();
    harness.run();
    harness.query_all_by_label_contains(text).next().is_some()
}

/// The accessible description of Play.
fn play_description(harness: &Shell) -> Option<String> {
    harness.get_by_label("Play").accesskit_node().description()
}

/// What the tooltip of Play says after its first line: in play mode, how to Stop first,
/// written `stop`.
fn play_lines(reason: NoGame, play_mode: bool, stop: &str) -> String {
    let explanation = reason.explanation();
    if play_mode {
        format!("Stop ({stop}) to edit the scene.\n{explanation}")
    } else {
        explanation.to_owned()
    }
}

/// Whether both Build controls, the top bar's and File > Build, are unavailable.
fn build_unavailable(harness: &mut Shell) -> bool {
    let top_bar = is_disabled(harness, BUILD);
    harness.get_by_label("File").click();
    harness.run();
    let menu = is_disabled(harness, "Build");
    harness.key_press(Key::Escape);
    harness.run();
    top_bar && menu
}

/// Whether the tab of the frame says `text`, as a label, and no running game.
fn tab_says(harness: &Shell, text: &str) -> bool {
    let running = RUNNING_TABS
        .iter()
        .any(|t| harness.query_by_label(t).is_some());
    harness.query_by_label(text).is_some() && !running
}

/// Before Play: the tooltip and description of Play give the reason, and Build is not
/// available.
fn check_before_play(harness: &mut Shell, reason: NoGame, play: &str) {
    let lines = play_lines(reason, false, "");
    assert!(!is_disabled(harness, "Play"));
    assert!(tooltip_of(harness, "Play", &format!("{play}\n{lines}")));
    assert_eq!(play_description(harness).as_deref(), Some(lines.as_str()));
    assert!(build_unavailable(harness), "before Play");
}

/// In play mode: the tab, the tooltip, the description and the Console say the reason; a
/// later message does not take the tab away; Pause and Resume keep it.
fn check_play_mode(harness: &mut Shell, reason: NoGame, play: &str, stop: &str) {
    assert_eq!(harness.state().session.play_state(), PlayState::Playing);
    assert!(!harness.state().session.game_running(), "no process");
    assert!(!harness.state().session.game_starting(), "no spinner");
    assert!(tab_says(harness, reason.tab()), "{}", reason.tab());
    let lines = play_lines(reason, true, stop);
    assert!(is_disabled(harness, "Play"));
    assert!(tooltip_of(harness, "Play", &format!("{play}\n{lines}")));
    assert_eq!(play_description(harness).as_deref(), Some(lines.as_str()));
    let warning = reason.warning(stop);
    assert!(console_shows(harness, &warning), "{warning}");
    assert!(build_unavailable(harness), "in play mode");

    harness.state_mut().session.create_entity("Later");
    harness.run();
    assert!(tab_says(harness, reason.tab()), "after another notice");
    harness.key_press(Key::F6);
    harness.run();
    assert!(tab_says(harness, reason.paused_tab()), "paused");
    harness.key_press(Key::F6);
    harness.run();
    assert!(tab_says(harness, reason.tab()), "resumed");
}

/// How the editor writes Shift+F5: with the symbol on macOS when its fonts have the symbols
/// of the keys, and in words otherwise.
fn stop_spelling(harness: &Shell, mac: bool) -> String {
    let shortcut = egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::F5);
    let spelling = harness.ctx.format_shortcut(&shortcut);
    let expected: &[&str] = if mac {
        &["⇧F5", "Shift+F5"]
    } else {
        &["Shift+F5"]
    };
    assert!(expected.contains(&spelling.as_str()), "{spelling}");
    spelling
}

/// Plays and stops `reason` by the buttons, or by F5 and Shift+F5 when `keys`, on macOS when
/// `mac`, with the game in a window of its own when `in_window`.
fn check_guidance(reason: NoGame, keys: bool, mac: bool, in_window: bool) {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_for(&dir, reason);
    session.preferences.play.in_window = in_window;
    let mut harness = shell_on(session, mac);
    let play = "Play (F5)";
    let stop = stop_spelling(&harness, mac);
    check_before_play(&mut harness, reason, play);
    if keys {
        harness.key_press(Key::F5);
        harness.run();
    } else {
        click(&mut harness, "Play");
    }
    // The guidance writes Stop's shortcut as Stop's own tooltip does.
    assert!(tooltip_of(&mut harness, "Stop", &format!("Stop ({stop})")));
    check_play_mode(&mut harness, reason, play, &stop);
    if keys {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::F5);
        harness.run();
    } else {
        click(&mut harness, "Stop");
    }
    assert_eq!(harness.state().session.play_state(), PlayState::Editing);
    assert!(!tab_says(&harness, reason.tab()), "no frame after Stop");
    assert!(build_unavailable(&mut harness), "after Stop");
}

#[test]
fn req_editor_277_play_guidance_without_a_project() {
    check_guidance(NoGame::NoProject, false, false, false);
    check_guidance(NoGame::NoProject, true, true, true);
}

#[test]
fn req_editor_277_play_guidance_without_a_program() {
    check_guidance(NoGame::NoProgram, true, false, false);
    check_guidance(NoGame::NoProgram, false, true, true);
}

#[test]
fn req_editor_277_play_guidance_keeps_the_scene_locked_and_restores_it() {
    for reason in [NoGame::NoProject, NoGame::NoProgram] {
        let dir = TempDir::new().expect("temp dir");
        let mut session = session_for(&dir, reason);
        let before = session.active_document().expect("a scene").to_json().ok();
        let selection = session.selection().to_vec();
        session.camera.distance += 3.0;
        let camera = session.camera.distance;
        assert!(session.can_undo());

        assert!(session.play());
        let notices = session.take_notices();
        let warning = reason.warning("Shift+F5");
        assert!(notices
            .iter()
            .any(|n| n.level == NoticeLevel::Warn && n.message == warning));
        assert!(!session.game_running(), "no process");
        assert!(!session.scene_editable(), "locked");
        session.create_entity("Locked");
        assert!(
            session.pause() && !session.scene_editable(),
            "locked while paused"
        );
        assert!(
            session.resume() && !session.scene_editable(),
            "locked when resumed"
        );
        session.camera.distance += 1.0;

        assert!(session.stop());
        let after = session.active_document().expect("a scene").to_json().ok();
        assert_eq!(after, before, "the scene as before Play");
        assert_eq!(session.selection(), selection.as_slice());
        assert!((session.camera.distance - camera).abs() < f32::EPSILON);
        let scene = session.scenes.active_scene().expect("a scene");
        assert!(scene.is_dirty(), "unsaved as before Play");
        assert!(session.can_undo() && session.scene_editable());
    }
}

#[test]
fn req_editor_277_play_guidance_asks_for_a_scene_without_one() {
    for reason in [NoGame::NoProject, NoGame::NoProgram] {
        let dir = TempDir::new().expect("temp dir");
        let mut session = session_for(&dir, reason);
        session.scenes.close_all();
        let mut harness = harness_of(EditorShell::new(session));
        assert!(is_disabled(&harness, "Play"));
        let expected = "Play (F5)\nOpen a scene to play it";
        assert!(tooltip_of(&mut harness, "Play", expected), "{reason:?}");
        harness.key_press(Key::F5);
        harness.run();
        assert_eq!(harness.state().session.play_state(), PlayState::Editing);
        let notices = harness.state_mut().session.take_notices();
        assert!(!notices
            .iter()
            .any(|n| n.level == NoticeLevel::Warn && n.message.contains("No game")));
    }
}
