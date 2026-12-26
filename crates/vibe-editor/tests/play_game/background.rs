//! The build in the background: an edit of the game's sources starts Play's `cargo build` a
//! second later, at a low priority, and the program then writes the component types; another
//! edit starts it again; Play waits for it; it is quiet when it goes well and one toast when it
//! fails; the setting turns it off (REQ-EDITOR-257 to REQ-EDITOR-260, ADR-0114).
//!
//! Cargo is a shell script that the environment variable `CARGO` names, as in `cargo.rs`. It
//! describes the package `game` in the folder `game` of the project (`cargo metadata`); a
//! build writes its niceness into `niceness`, its process id into `pids` and then its
//! arguments into `cargo-runs`, all in the folder of the project, which is not watched. It waits while the
//! file `hold` exists, fails with an error while `broken` exists, and otherwise says that it
//! built this test program, which then plays as `program_that_plays`; while `fresh` exists,
//! it says that it compiled nothing, as Cargo says of a program that is up to date.
//!
//! The watch builds once when it starts (REQ-EDITOR-274, `opening_build.rs`): the tests here
//! begin once that build has ended.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::session::{
    EditorSession, NoticeLevel, Stage, ToastLevel, Units, BACKGROUND_BUILD, BUILD_QUIET_TIME,
};

use super::{has, plays, process_exists, root_of, session_playing_with, wait_until, GAME_TYPE};

/// Set, to the program that the script says it built, in the test program that runs a test
/// `with_background_*`.
pub(super) const BUILT: &str = "VIBE_TEST_BUILT_PROGRAM";

const ERROR: &str = "error[E0425]: cannot find value `speed` in this scope";

/// The command line of Play's build, as the script writes it.
pub(super) const PLAYS_BUILD: &str =
    "build --package game --message-format=json-render-diagnostics";

/// The script that acts as Cargo.
const SCRIPT: &str = r#"#!/bin/sh
if [ "$1" = metadata ]; then
  printf '{"workspace_root":"%s","packages":[{"name":"game","manifest_path":"%s/game/Cargo.toml","dependencies":[]}]}\n' "$PWD" "$PWD"
  exit 0
fi
ps -o nice= -p $$ | tr -d ' ' > niceness
printf '%s\n' "$*" >> cargo-runs
# Last: a test waits for it, and then reads the others.
echo $$ >> pids
fresh=true
if [ ! -f fresh ]; then
  fresh=false
  echo "   Compiling game v0.1.0 (/games/game)" >&2
fi
printf '    Building [=>   ] 1/2: game\r' >&2
while [ -f hold ]; do sleep 0.05; done
if [ -f broken ]; then
  echo 'error[E0425]: cannot find value `speed` in this scope' >&2
  echo '  --> src/main.rs:42:9' >&2
  echo 'error: could not compile `game` (bin "game") due to 1 previous error' >&2
  exit 101
fi
printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"game"},"executable":"%s","fresh":%s}\n' "$VIBE_TEST_BUILT_PROGRAM" "$fresh"
echo "    Finished \`dev\` profile [unoptimized] target(s) in 0.01s" >&2
"#;

/// Runs the test `with_background_<name>` in a test program of its own, with `CARGO` set to
/// the script, and fails when it fails.
fn run_with_cargo(name: &str) {
    run_test_with_cargo(&format!("play_game::background::with_background_{name}"));
}

/// Runs the test `full_name` in a test program of its own, with `CARGO` set to the script,
/// and fails when it fails.
pub(super) fn run_test_with_cargo(full_name: &str) {
    let dir = TempDir::new().expect("temp dir");
    let cargo = dir.path().join("cargo");
    std::fs::write(&cargo, SCRIPT).expect("the script is written");
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&cargo, executable).expect("the script runs");
    let test = std::env::current_exe().expect("the test program");
    let output = Command::new(&test)
        .args(["--exact", full_name, "--nocapture", "--test-threads=1"])
        .env("CARGO", &cargo)
        .env(BUILT, &test)
        .output()
        .expect("the test program runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the test ran: {stdout}");
}

/// The session of a project whose game is the package `game`, with its sources, once the
/// build in the background watches them, when this test program runs a test
/// `with_background_*`; `None` otherwise.
fn watching_session(dir: &TempDir) -> Option<EditorSession> {
    std::env::var_os(BUILT)?;
    let mut session = session_playing_with(dir, None);
    let program = super::game_of("program_that_plays");
    let project = session.project.as_mut().expect("a project");
    project.descriptor.game = Some(GameConfig {
        arguments: program.arguments,
        ..GameConfig::cargo("game")
    });
    let game = root_of(&session).join("game");
    std::fs::create_dir_all(game.join("src")).expect("the folder of the package");
    std::fs::write(game.join("Cargo.toml"), "[package]\nname = \"game\"\n").expect("written");
    std::fs::write(game.join("src/main.rs"), "fn main() {}\n").expect("written");
    wait_until(&mut session, |s, _| s.background_build_watches() == Some(2));
    // The build that the start of the watch started, and the run of the types after it.
    let root = root_of(&session);
    wait_until(&mut session, |s, _| {
        !cargo_runs(&root).is_empty() && s.background_build_wake().is_none()
    });
    for name in ["cargo-runs", "pids", "niceness"] {
        std::fs::remove_file(root.join(name)).expect("the file of the script is removed");
    }
    Some(session)
}

/// Changes a source of the game, as an edit does.
fn edit(session: &EditorSession) {
    let file = root_of(session).join("game/src/main.rs");
    let text = std::fs::read_to_string(&file).expect("read");
    std::fs::write(&file, format!("{text}// edited\n")).expect("written");
}

/// The builds that the script ran, with their arguments.
pub(super) fn cargo_runs(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join("cargo-runs")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// The process ids of the builds that the script ran.
pub(super) fn pids(root: &Path) -> Vec<u32> {
    let text = std::fs::read_to_string(root.join("pids")).unwrap_or_default();
    text.lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect()
}

/// A file of the project that the script reads.
fn file(session: &EditorSession, name: &str) -> PathBuf {
    root_of(session).join(name)
}

/// Waits until `count` builds have started.
pub(super) fn wait_for_runs(session: &mut EditorSession, count: usize) {
    let root = root_of(session);
    wait_until(session, |_, _| cargo_runs(&root).len() >= count);
}

/// Edits a source of the game, and checks that the watch wakes the window by itself, with
/// nothing that asks it in between, after it asked for no frames while nothing changed.
/// Returns when the edit was made.
fn edit_and_see_the_window_woken(session: &mut EditorSession) -> Instant {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    session.set_background_build_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }));
    wait_until(session, |s, _| s.background_build_watches() == Some(2));
    assert_eq!(
        session.background_build_wake(),
        None,
        "no frames while idle"
    );
    let edited = Instant::now();
    edit(session);
    while wakes.load(Ordering::Relaxed) == 0 {
        assert!(
            edited.elapsed() < super::PATIENCE,
            "the watch never woke the window"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    session.update_game();
    assert!(
        session.background_build_wake().is_some(),
        "a frame when it is due"
    );
    edited
}

#[test]
fn req_editor_257_an_edit_starts_the_build_after_the_quiet_second() {
    run_with_cargo("edit");
}

#[test]
fn with_background_edit() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = watching_session(&dir) else {
        return;
    };
    let root = root_of(&session);
    assert!(
        cargo_runs(&root).is_empty(),
        "nothing more is built before a change"
    );
    let edited = edit_and_see_the_window_woken(&mut session);
    wait_for_runs(&mut session, 1);
    assert!(
        edited.elapsed() >= BUILD_QUIET_TIME,
        "not before the quiet second"
    );
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD], "Play's command");
    let niceness = std::fs::read_to_string(root.join("niceness")).expect("niceness");
    assert_eq!(niceness.trim(), "10", "at a low priority");

    let notices = wait_until(&mut session, |s, _| !s.background_build_runs());
    assert!(session.toasts().is_empty(), "no toast when it went well");
    assert!(!notices.iter().any(|(level, _)| *level != NoticeLevel::Info));
    assert!(session.tasks().is_empty(), "it left the status bar");
    assert_eq!(cargo_runs(&root).len(), 1, "built once");
    assert!(
        session.component_type(GAME_TYPE).is_some(),
        "the program wrote the component types after the build"
    );

    // Play finds the program built and its types written: one check of Cargo, and the game.
    assert!(session.play());
    let notices = wait_until(&mut session, plays);
    assert!(has(&notices, NoticeLevel::Info, "types are up to date"));
    assert!(!has(
        &notices,
        NoticeLevel::Info,
        "Writing the component types"
    ));
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD, PLAYS_BUILD]);
    assert!(session.stop());
}

#[test]
fn req_editor_257_a_second_edit_starts_the_build_again() {
    run_with_cargo("second_edit");
}

#[test]
fn with_background_second_edit() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = watching_session(&dir) else {
        return;
    };
    let root = root_of(&session);
    std::fs::write(file(&session, "hold"), "").expect("the file is made");
    edit(&session);
    wait_until(&mut session, |s, _| {
        s.tasks().iter().any(|task| task.name == BACKGROUND_BUILD) && !pids(&root).is_empty()
    });
    let listed = session.tasks();
    assert_eq!(listed[0].stage, "Compiling the game in the background");
    assert!(listed[0].cancellable);
    let first = pids(&root)[0];

    edit(&session);
    wait_until(&mut session, |s, _| !s.background_build_runs());
    assert!(!process_exists(first), "the build {first} was stopped");
    wait_for_runs(&mut session, 2);
    std::fs::remove_file(file(&session, "hold")).expect("removed");
    wait_until(&mut session, |s, _| !s.background_build_runs());
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD, PLAYS_BUILD]);
    assert!(session.toasts().is_empty());
}

#[test]
fn req_editor_258_play_during_a_build_waits_for_it() {
    run_with_cargo("play");
}

#[test]
fn with_background_play() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = watching_session(&dir) else {
        return;
    };
    let root = root_of(&session);
    std::fs::write(file(&session, "hold"), "").expect("the file is made");
    edit(&session);
    wait_until(&mut session, |s, _| {
        s.tasks().iter().any(|task| task.name == BACKGROUND_BUILD)
    });

    assert!(session.play());
    assert!(!session.background_build_runs(), "Play has taken it over");
    assert!(session.game_running());
    let progress = session.task_progress().expect("Play's progress");
    assert_eq!(progress.stage, Stage::Compiling);
    let units = Units {
        done: 1,
        planned: 2,
    };
    assert_eq!(progress.units, Some(units), "Cargo's count so far");
    let names: Vec<String> = session.tasks().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["Play"], "one task, one Cargo");

    std::fs::remove_file(file(&session, "hold")).expect("removed");
    let notices = wait_until(&mut session, plays);
    let waits = "Play waits for the background build";
    assert!(has(&notices, NoticeLevel::Info, waits));
    assert!(has(&notices, NoticeLevel::Info, "Compiling game v0.1.0"));
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD], "no second Cargo");
    assert!(session.stop());
}

#[test]
fn req_editor_259_a_build_that_fails_is_one_toast_with_its_first_error() {
    run_with_cargo("fails");
}

#[test]
fn with_background_fails() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = watching_session(&dir) else {
        return;
    };
    std::fs::write(file(&session, "broken"), "").expect("the file is made");
    edit(&session);
    let notices = wait_until(&mut session, |s, _| !s.toasts().is_empty());
    let toasts = session.toasts();
    assert_eq!(toasts.len(), 1, "one toast for the build");
    let toast = &toasts[0].toast;
    assert_eq!(toast.level, ToastLevel::Error);
    assert_eq!(toast.title, format!("{BACKGROUND_BUILD} failed"));
    let error = toast.error.clone().expect("the first error");
    assert_eq!(error.message, ERROR);
    assert_eq!(error.location.as_deref(), Some("src/main.rs:42:9"));
    let line = format!("game: {ERROR}");
    assert!(has(&notices, NoticeLevel::Error, &line), "{notices:#?}");

    // Still broken: the new failure replaces the toast of the one before.
    edit(&session);
    wait_until(&mut session, |s, _| s.toasts().len() == 2);
    let open: Vec<_> = session.open_toasts().collect();
    assert_eq!(open.len(), 1, "one open toast");

    // Mended: the toast of the failure closes, and none says that it went well.
    std::fs::remove_file(file(&session, "broken")).expect("removed");
    edit(&session);
    wait_for_runs(&mut session, 3);
    wait_until(&mut session, |s, _| !s.background_build_runs());
    assert_eq!(session.open_toasts().count(), 0);
    assert_eq!(session.toasts().len(), 2);
}

#[test]
fn req_editor_260_with_the_setting_off_nothing_is_built() {
    run_with_cargo("off");
}

#[test]
fn with_background_off() {
    let dir = TempDir::new().expect("temp dir");
    let Some(mut session) = watching_session(&dir) else {
        return;
    };
    let root = root_of(&session);
    std::fs::write(file(&session, "hold"), "").expect("the file is made");
    edit(&session);
    wait_until(&mut session, |_, _| !pids(&root).is_empty());
    let running = pids(&root)[0];

    session.set_build_in_background(false);
    assert!(!session.background_build_runs(), "the build stops");
    assert!(!process_exists(running), "the build {running} has ended");
    assert_eq!(
        session.background_build_watches(),
        None,
        "nothing is watched"
    );
    std::fs::remove_file(file(&session, "hold")).expect("removed");
    edit(&session);
    let start = Instant::now();
    while start.elapsed() < BUILD_QUIET_TIME * 3 {
        session.update_game();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(cargo_runs(&root).len(), 1, "no build while it is off");
    assert_eq!(session.background_build_wake(), None, "no frames for it");
}
