//! Play and Build say what they do until the game runs: the stage, Cargo's units, the time,
//! Cancel, the start of the game and the first error (REQ-EDITOR-084 to REQ-EDITOR-087,
//! ADR-0042).
//!
//! The program is this test program, as for the other tests of Play. Asked for the types,
//! `program_that_compiles` acts as Cargo: it writes Cargo's status lines and its progress
//! line, in place with carriage returns, and waits at 3 of 4 units until the test makes
//! the file [`GATE`] in the folder of the project. Asked to play, it says, as a game made
//! with `Game` does, that its window shows a picture.

use std::io::Write;
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, Outcome, PlayState, Progress, Stage, Task, Units};
use vibe_editor::shell::EditorShell;
use vibe_engine::{REPORT_SHOWN, SHOWN_LINE, START_SCENE, WRITE_COMPONENT_TYPES};

use super::{
    has, root_of, session_playing_with, step_until, wait_until, write_types_if_asked, Notices,
    PATIENCE,
};
use crate::support::{harness_of, is_disabled};
use vibe_editor::session::NoticeLevel;

/// The file in the folder of the project that lets `program_that_compiles` finish.
const GATE: &str = "gate";

/// The warning that `program_that_fails_to_compile` writes first, and the note under it.
const WARNING: &str = "warning: unused variable: `x`";
const NOTE: &str = "= note: `#[warn(unused_variables)]` on by default";

/// The error that the programs that fail write.
const ERROR: &str = "error[E0425]: cannot find value `speed` in this scope";

// The programs of the game. Run as tests of their own, they do nothing.

/// Compiles as Cargo does, waiting at 3 of 4 units for the gate, then writes the types;
/// plays, says that its window shows a picture when asked to, and waits.
#[test]
fn program_that_compiles() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_some() {
        compile_as_cargo();
        write_types_if_asked();
        return;
    }
    if std::env::var_os(START_SCENE).is_none() {
        return;
    }
    if std::env::var_os(REPORT_SHOWN).is_some_and(|value| !value.is_empty()) {
        println!("\n{SHOWN_LINE}");
    }
    std::thread::sleep(PATIENCE);
}

/// Fails as a build whose code does not compile.
#[test]
fn program_that_fails_to_compile() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_none() {
        return;
    }
    let mut error = std::io::stderr().lock();
    let _ = write!(
        error,
        "   Compiling fake-game v0.1.0\n    Building [=> ] 1/2: fake-game\r"
    );
    let _ = writeln!(error, "\r{WARNING}\n --> src/lib.rs:1:5\n  |\n  {NOTE}\n");
    let _ = writeln!(error, "{ERROR}\n  --> src/main.rs:42:9\n   |");
    let _ = writeln!(
        error,
        "error: could not compile `fake-game` due to 1 previous error"
    );
    std::process::exit(101);
}

/// Writes the types; panics when it plays, before its window shows a picture.
#[test]
fn program_that_panics() {
    if write_types_if_asked() || std::env::var_os(START_SCENE).is_none() {
        return;
    }
    eprintln!("thread 'main' panicked at src/main.rs:12:5:\nno scene named Yard");
    std::process::exit(101);
}

/// Writes Cargo's lines on the error output: a package that compiles, and the progress
/// line written over in place, up to 3 of 4 units, where it waits for the gate.
fn compile_as_cargo() {
    let mut error = std::io::stderr().lock();
    let _ = writeln!(error, "   Compiling fake-core v0.1.0 (/games/fake-core)");
    for done in 1..=3 {
        let _ = write!(
            error,
            "    Building [==>  ] {done}/4: fake-core, fake-game\r"
        );
        let _ = error.flush();
    }
    let gate = std::env::current_dir().map(|folder| folder.join(GATE));
    let start = Instant::now();
    while gate.as_ref().is_ok_and(|gate| !gate.exists()) && start.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = writeln!(error, "\r     Running `target/debug/fake-game`");
}

// The tests.

/// Calls [`EditorSession::update_game`] until `done` is true of the progress of the task,
/// and gives the notices that came meanwhile.
fn wait_for_progress(
    session: &mut EditorSession,
    done: impl Fn(&Progress) -> bool,
) -> (Progress, Notices) {
    let start = Instant::now();
    let mut notices = Vec::new();
    loop {
        session.update_game();
        let taken = session.take_notices().into_iter();
        notices.extend(taken.map(|notice| (notice.level, notice.message)));
        if let Some(progress) = session.task_progress().filter(|p| done(p)) {
            return (progress, notices);
        }
        assert!(start.elapsed() < PATIENCE, "waited too long: {notices:#?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Lets `program_that_compiles` in the project of `session` finish its build.
fn open_gate(session: &EditorSession) {
    std::fs::write(root_of(session).join(GATE), "").expect("the gate is made");
}

fn outcome(session: &EditorSession) -> Option<Outcome> {
    session.task_end().map(|end| end.outcome.clone())
}

#[test]
fn req_editor_084_play_goes_through_its_stages_with_cargo_count() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_compiles"));
    // The game shows itself in a window of its own (REQ-EDITOR-250, criterion 5).
    session.preferences.play.in_window = true;
    assert!(session.play());
    let progress = session.task_progress().expect("Play runs");
    assert_eq!(progress.task, Task::Play);
    // A built program is not compiled by Cargo: it writes the types at once.
    assert_eq!(progress.stage, Stage::WritingTypes);
    assert!(session.game_starting());

    let three = Units {
        done: 3,
        planned: 4,
    };
    let (progress, notices) = wait_for_progress(&mut session, |p| p.units == Some(three));
    assert_eq!(progress.compiling, ["fake-core", "fake-game"]);
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "game:    Compiling fake-core"
    ));
    let progress_lines = notices.iter().filter(|(_, m)| m.contains("Building ["));
    assert_eq!(progress_lines.count(), 0, "{notices:#?}");

    open_gate(&session);
    let (progress, _) = wait_for_progress(&mut session, |p| p.stage == Stage::Starting);
    assert_eq!(
        progress.units, None,
        "the counts of the build stay with the build"
    );
    let notices = wait_until(&mut session, |s, _| s.task_end().is_some());
    assert_eq!(outcome(&session), Some(Outcome::Running));
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "The game runs in its own window"
    ));
    let toast = session
        .toasts()
        .last()
        .map(|posted| posted.toast.line.clone());
    let toast = toast.expect("the toast of the end of Play");
    assert!(
        toast.starts_with("It plays in its own window after"),
        "{toast}"
    );
    assert!(!notices.iter().any(|(_, m)| m.contains(SHOWN_LINE)));
    assert!(!notices.iter().any(|(_, m)| m == "game: "), "{notices:#?}");
    assert!(!session.game_starting());
    assert!(session.game_running());
    assert!(session.stop());
}

#[test]
fn req_editor_084_cancel_ends_the_build_and_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_compiles"));
    assert!(session.play());
    wait_for_progress(&mut session, |p| p.units.is_some());
    let id = session.game_process_id().expect("the program runs");

    assert!(session.cancel_task());
    assert_eq!(outcome(&session), Some(Outcome::Cancelled));
    assert_eq!(session.play_state(), PlayState::Editing);
    assert!(!session.game_running());
    assert!(!session.cancel_task(), "nothing runs");
    #[cfg(unix)]
    assert!(!super::process_exists(id), "the process {id} has ended");
    #[cfg(not(unix))]
    let _ = id;

    // A new task forgets the end of the one before.
    assert!(session.play());
    assert_eq!(session.task_end(), None);
    assert!(session.stop());
}

#[test]
fn req_editor_087_a_build_that_fails_gives_its_first_error() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_fails_to_compile"));
    assert!(session.play());
    let notices = wait_until(&mut session, |s, _| s.play_state() == PlayState::Editing);

    let Some(Outcome::Failed { reason, error }) = outcome(&session) else {
        panic!("the task failed: {:?}", session.task_end());
    };
    assert!(reason.contains("101"), "{reason}");
    let error = error.expect("the first error");
    assert_eq!(error.message, ERROR);
    assert_eq!(error.location.as_deref(), Some("src/main.rs:42:9"));
    // The whole output is in the Console, each diagnostic as one entry with the level of
    // its header (REQ-EDITOR-089).
    let entry = format!("game: {ERROR}\n  --> src/main.rs:42:9\n   |");
    assert!(
        notices.contains(&(NoticeLevel::Error, entry)),
        "{notices:#?}"
    );
    let warning = format!("game: {WARNING}\n --> src/lib.rs:1:5\n  |\n  {NOTE}");
    assert!(
        notices.contains(&(NoticeLevel::Warn, warning)),
        "{notices:#?}"
    );
    assert!(!notices
        .iter()
        .any(|(level, m)| *level == NoticeLevel::Info && m.contains("-->")));
    assert!(has(
        &notices,
        NoticeLevel::Error,
        "game: error: could not compile"
    ));
}

#[test]
fn req_editor_086_a_game_that_ends_before_its_window_opens_fails_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_panics"));
    assert!(session.play());
    wait_until(&mut session, |s, _| s.play_state() == PlayState::Editing);

    let Some(Outcome::Failed { reason, error }) = outcome(&session) else {
        panic!("the task failed: {:?}", session.task_end());
    };
    assert!(reason.contains("before its window opened"), "{reason}");
    let error = error.expect("the panic");
    assert_eq!(error.message, "no scene named Yard");
    assert_eq!(error.location.as_deref(), Some("src/main.rs:12:5"));
}

#[test]
fn req_editor_086_the_play_button_says_that_the_game_starts() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_compiles"));
    session.preferences.play.in_window = true;
    let mut harness = harness_of(EditorShell::new(session));
    harness.get_by_label("Play").click();
    harness.run();
    step_until(&mut harness, |shell| {
        let progress = shell.session.task_progress();
        progress.is_some_and(|p| p.units.is_some())
    });
    assert!(
        is_disabled(&harness, "Play"),
        "Play cannot be pressed twice"
    );
    assert!(harness.query_by_label("Starting the game").is_some());
    // The status bar shows the task (REQ-EDITOR-150), and a click lists it with its share.
    assert!(harness.query_by_label("3 / 4").is_some());
    assert!(harness.query_by_label("Cancel Play").is_some());
    // The left of the status bar does not repeat Cargo's lines (REQ-EDITOR-156).
    let message = harness
        .get_by_label("Last message")
        .accesskit_node()
        .value();
    let message = message.expect("a message");
    assert!(!message.starts_with("game:"), "{message}");
    harness.get_by_label("3 / 4").click();
    harness.run();
    assert!(harness.query_by_label("3 / 4  ·  75%").is_some());

    open_gate(&harness.state().session);
    step_until(&mut harness, |shell| shell.session.task_end().is_some());
    assert!(harness.query_by_label("The game is running").is_some());
    assert!(harness
        .query_by_label("Playing in the game's window")
        .is_some());
    assert!(harness.query_by_label("Cancel Play").is_none());
    harness.get_by_label("Stop").click();
    harness.run();
}

#[test]
fn req_editor_150_the_status_bar_cancels_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("progress::program_that_compiles"));
    session.preferences.play.in_window = true;
    let mut harness = harness_of(EditorShell::new(session));
    harness.get_by_label("Play").click();
    harness.run();
    step_until(&mut harness, |shell| {
        let progress = shell.session.task_progress();
        progress.is_some_and(|p| p.units.is_some())
    });
    harness.get_by_label("Cancel Play").click();
    harness.run();
    let session = &harness.state().session;
    assert_eq!(outcome(session), Some(Outcome::Cancelled));
    assert_eq!(session.play_state(), PlayState::Editing);
    assert!(
        harness.query_by_label("Play cancelled").is_some(),
        "a toast"
    );
}

#[test]
fn req_editor_087_show_in_console_reveals_the_first_error() {
    let dir = TempDir::new().expect("temp dir");
    let session = session_playing_with(&dir, Some("progress::program_that_fails_to_compile"));
    let mut harness = harness_of(EditorShell::new(session));
    // The Assets pane is in front of the Console.
    harness.get_by_label("Assets").click();
    harness.run();
    harness.get_by_label("Play").click();
    harness.run();
    step_until(&mut harness, |shell| shell.session.task_end().is_some());
    assert_eq!(failed_labels(&harness), 1, "the toast");
    assert!(
        harness.query_by_label(ERROR).is_some(),
        "the error is on the toast"
    );
    assert!(harness.query_by_label("src/main.rs:42:9").is_some());

    harness.get_by_label("Show in Console").click();
    harness.run();
    // One entry for the error with its place, under the text of its header.
    let indent = " ".repeat("[ERROR] game: ".len());
    let entry = format!("[ERROR] game: {ERROR}\n{indent}  --> src/main.rs:42:9");
    assert!(
        harness.query_by_label_contains(&entry).is_some(),
        "the Console shows it"
    );
    assert!(
        harness.query_by_label("Warn (1)").is_some(),
        "the warning counts"
    );
    // The failure stays until it is closed (REQ-EDITOR-153).
    assert_eq!(failed_labels(&harness), 1);
    harness.get_by_label("Close Play failed").click();
    harness.run();
    assert_eq!(failed_labels(&harness), 0);
    assert_eq!(harness.state().session.open_toasts().count(), 0);
}

/// The number of texts that say that Play failed.
fn failed_labels(harness: &crate::support::Shell) -> usize {
    harness.query_all_by_label("Play failed").count()
}

#[test]
fn req_editor_084_build_goes_through_its_stages() {
    let dir = TempDir::new().expect("temp dir");
    let game = crate::build_game::game_of("program_that_builds");
    let mut session = crate::build_game::session_building(&dir, game);
    assert!(session.build_project());
    let mut stages = Vec::new();
    let start = Instant::now();
    while session.task_progress().is_some() {
        let stage = session.task_progress().map(|p| p.stage);
        if stages.last() != stage.as_ref() {
            stages.extend(stage);
        }
        session.update_game();
        assert!(start.elapsed() < PATIENCE, "waited too long: {stages:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(stages.first(), Some(&Stage::Preparing));
    assert!(stages.contains(&Stage::WritingPacks), "{stages:?}");
    assert_eq!(stages.last(), Some(&Stage::Finishing));
    let Some(Outcome::Done(message)) = outcome(&session) else {
        panic!("the build is done: {:?}", session.task_end());
    };
    assert!(message.starts_with("Built the project into"), "{message}");
    let build = session.build_folder().expect("a build folder");
    assert!(build.join("Game.vproject").is_file());
}
