//! Play of a Cargo package: Cargo builds it once, and the editor starts the program that
//! Cargo says it built (REQ-EDITOR-078, REQ-EDITOR-080, REQ-EDITOR-084, REQ-EDITOR-087,
//! ADR-0033).
//!
//! Cargo is a shell script that the environment variable `CARGO` names. It describes a
//! package `game` without sources to the build in the background (`cargo metadata`), and
//! otherwise writes its arguments into the file `cargo-arguments` of the folder of the
//! project, Cargo's status lines on the error output, and its messages on the standard output:
//! the program that it built is this test program, which then plays as `program_that_plays`. With the file
//! `broken` in the folder of the project it fails as a build with an error does; with the
//! file `hang` it waits, as a long build does.
//!
//! The editor reads `CARGO` when it makes the command, and a test cannot change the
//! environment of the tests that run beside it. So each test starts this test program again
//! on a test `with_cargo_*`, with `CARGO` set; run without it, that test does nothing.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::session::{EditorSession, NoticeLevel, Outcome, PlayState, Stage};

use super::{has, plays, root_of, session_playing_with, wait_until};

/// Set, to the program that the script says it built, in the test program that runs a test
/// `with_cargo_*`.
const BUILT: &str = "VIBE_TEST_BUILT_PROGRAM";

/// The file of the project into which the script writes its arguments, one run a line.
const ARGUMENTS: &str = "cargo-arguments";

const ERROR: &str = "error[E0425]: cannot find value `speed` in this scope";

/// The script that acts as Cargo.
const SCRIPT: &str = r#"#!/bin/sh
if [ "$1" = metadata ]; then
  printf '{"workspace_root":"%s","packages":[{"name":"game","manifest_path":"%s/game/Cargo.toml","dependencies":[]}]}\n' "$PWD" "$PWD"
  exit 0
fi
printf '%s\n' "$*" >> cargo-arguments
echo "   Compiling game v0.1.0 (/games/game)" >&2
if [ -f hang ]; then sleep 60; fi
if [ -f broken ]; then
  echo 'error[E0425]: cannot find value `speed` in this scope' >&2
  echo '  --> src/main.rs:42:9' >&2
  echo 'error: could not compile `game` (bin "game") due to 1 previous error' >&2
  exit 101
fi
printf '{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"game"},"executable":null,"fresh":false}\n'
printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"game"},"executable":"%s","fresh":false}\n' "$VIBE_TEST_BUILT_PROGRAM"
echo '{"reason":"build-finished","success":true}'
echo "    Finished \`dev\` profile [unoptimized] target(s) in 0.01s" >&2
"#;

/// Runs the test `with_cargo_<name>` in a test program of its own, with `CARGO` set to the
/// script, and fails when it fails.
fn run_with_cargo(name: &str) {
    let dir = TempDir::new().expect("temp dir");
    let cargo = dir.path().join("cargo");
    std::fs::write(&cargo, SCRIPT).expect("the script is written");
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&cargo, executable).expect("the script runs");
    let test = std::env::current_exe().expect("the test program");
    let full_name = format!("play_game::cargo::with_cargo_{name}");
    let output = Command::new(&test)
        .args(["--exact", &full_name, "--nocapture", "--test-threads=1"])
        .env("CARGO", &cargo)
        .env(BUILT, &test)
        .output()
        .expect("the test program runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the test ran: {stdout}");
}

/// The session of a project whose game is the package `game`, when this test program runs
/// a test `with_cargo_*`; `None` otherwise.
fn session_with_cargo(dir: &TempDir) -> Option<EditorSession> {
    std::env::var_os(BUILT)?;
    let mut session = session_playing_with(dir, None);
    let program = super::game_of("program_that_plays");
    let project = session.project.as_mut().expect("a project");
    project.descriptor.game = Some(GameConfig {
        arguments: program.arguments,
        ..GameConfig::cargo("game")
    });
    Some(session)
}

/// The runs of the script, with their arguments.
fn cargo_runs(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join(ARGUMENTS)).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

fn built_program() -> PathBuf {
    PathBuf::from(std::env::var_os(BUILT).expect("the program of the script"))
}

#[test]
fn req_editor_078_cargo_builds_once_and_the_program_that_it_built_plays() {
    run_with_cargo("builds_once");
}

#[test]
fn with_cargo_builds_once() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = session_with_cargo(&dir) else {
        return;
    };
    let root = root_of(&session);
    assert!(session.play());
    assert_eq!(
        session.task_progress().map(|p| p.stage),
        Some(Stage::Compiling)
    );
    let notices = wait_until(&mut session, plays);
    let build = "build --package game --message-format=json-render-diagnostics";
    assert_eq!(cargo_runs(&root), [build], "one build in the dev profile");
    let started = format!("Starting the game: {}", built_program().display());
    assert!(has(&notices, NoticeLevel::Info, &started), "{notices:#?}");
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "Wrote the component types"
    ));
    assert!(!notices.iter().any(|(_, m)| m.contains("compiler-artifact")));
    assert!(session.stop());

    // Nothing changed: Cargo builds once more, and the game starts without the types.
    assert!(session.play());
    let notices = wait_until(&mut session, plays);
    assert_eq!(cargo_runs(&root), [build, build]);
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "component types are up to date"
    ));
    assert!(!has(
        &notices,
        NoticeLevel::Info,
        "Wrote the component types"
    ));
    assert!(session.stop());
}

#[test]
fn req_editor_080_a_build_that_fails_is_reported_and_not_played() {
    run_with_cargo("fails");
}

#[test]
fn with_cargo_fails() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = session_with_cargo(&dir) else {
        return;
    };
    std::fs::write(root_of(&session).join("broken"), "").expect("the file is made");
    assert!(session.play());
    let notices = wait_until(&mut session, |s, _| s.play_state() == PlayState::Editing);

    assert!(has(&notices, NoticeLevel::Error, &format!("game: {ERROR}")));
    assert!(has(
        &notices,
        NoticeLevel::Error,
        "The game did not compile"
    ));
    assert!(!has(&notices, NoticeLevel::Info, "Starting the game"));
    assert!(!session.game_running());
    let end = session.task_end().map(|end| end.outcome.clone());
    let Some(Outcome::Failed { reason, error }) = end else {
        panic!("Play failed: {:?}", session.task_end());
    };
    assert!(
        reason.contains("did not compile") && reason.contains("101"),
        "{reason}"
    );
    let error = error.expect("the first error");
    assert_eq!(error.message, ERROR);
    assert_eq!(error.location.as_deref(), Some("src/main.rs:42:9"));
}

#[test]
fn req_editor_084_cancel_ends_the_build_of_play() {
    run_with_cargo("cancel");
}

#[test]
fn with_cargo_cancel() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = session_with_cargo(&dir) else {
        return;
    };
    std::fs::write(root_of(&session).join("hang"), "").expect("the file is made");
    assert!(session.play());
    wait_until(&mut session, |s, _| {
        s.task_progress().is_some_and(|p| !p.compiling.is_empty())
    });
    let id = session.game_process_id().expect("Cargo runs");

    assert!(session.cancel_task());
    let end = session.task_end().map(|end| end.outcome.clone());
    assert_eq!(end, Some(Outcome::Cancelled));
    assert_eq!(session.play_state(), PlayState::Editing);
    assert!(!session.game_running());
    assert!(!super::process_exists(id), "Cargo {id} has ended");
}
