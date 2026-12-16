//! The build in the background when a project opens: opening a project whose game is a Cargo
//! package starts Play's `cargo build` a second after the watch has looked at the sources,
//! with no change; a build that compiles nothing is not listed; the setting off builds
//! nothing until it is turned on; Play during the build waits for it (REQ-EDITOR-274).
//!
//! Cargo is the script of `background.rs`. While the file `fresh` exists in the folder of the
//! project, it says that it compiled nothing, as Cargo says of a program that is up to date.

use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{
    EditorSession, NoticeLevel, BACKGROUND_BUILD, BUILD_QUIET_TIME, QUIET_TIME,
};

use super::background::{cargo_runs, pids, run_test_with_cargo, wait_for_runs, BUILT, PLAYS_BUILD};
use super::{has, plays, root_of, wait_until, GAME_TYPE};

/// Runs the test `with_opening_<name>` with the script as Cargo.
fn run_with_cargo(name: &str) {
    run_test_with_cargo(&format!("play_game::opening_build::with_opening_{name}"));
}

/// The project `Game` in `dir`, whose game is the package `game` with its sources, and the
/// files in its folder that the script reads, named by `files`.
fn project(dir: &TempDir, files: &[&str]) -> std::path::PathBuf {
    let root = dir.path().join("Game");
    let mut project = ProjectState::create(&root, "Game").expect("a project");
    let program = super::game_of("program_that_plays");
    project.descriptor.game = Some(GameConfig {
        arguments: program.arguments,
        ..GameConfig::cargo("game")
    });
    project.descriptor.save(&project.file).expect("written");
    let game = root.join("game");
    std::fs::create_dir_all(game.join("src")).expect("the folder of the package");
    std::fs::write(game.join("Cargo.toml"), "[package]\nname = \"game\"\n").expect("written");
    std::fs::write(game.join("src/main.rs"), "fn main() {}\n").expect("written");
    for name in files {
        std::fs::write(root.join(name), "").expect("the file is made");
    }
    root
}

/// A session that opens the project of [`project`], with the build in the background on or
/// off, when this test program runs a test `with_opening_*`; `None` otherwise. Gives the
/// session and the time at which the project had opened.
fn opening_session(dir: &TempDir, on: bool, files: &[&str]) -> Option<(EditorSession, Instant)> {
    std::env::var_os(BUILT)?;
    let root = project(dir, files);
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.preferences.play.build_in_background = on;
    session.open_project(&root).expect("the project opens");
    let opened = Instant::now();
    session.update_game();
    assert!(
        !session.background_build_runs(),
        "the project opens without waiting for a build"
    );
    Some((session, opened))
}

/// Whether the build in the background is done: none runs and none is due.
fn built(session: &EditorSession, _: &super::Notices) -> bool {
    session.background_build_watches().is_some() && session.background_build_wake().is_none()
}

/// Calls the session for `time`, as the frames of the window do.
fn go_on_for(session: &mut EditorSession, time: Duration) {
    let start = Instant::now();
    while start.elapsed() < time {
        session.update_game();
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn req_editor_274_opening_a_project_starts_the_build() {
    run_with_cargo("starts");
}

#[test]
fn with_opening_starts() {
    let dir = TempDir::new().expect("temp dir");
    let Some((mut session, opened)) = opening_session(&dir, true, &["hold"]) else {
        return;
    };
    let root = root_of(&session);
    wait_until(&mut session, |_, _| !pids(&root).is_empty());
    assert!(
        opened.elapsed() >= BUILD_QUIET_TIME,
        "a second after the watch has looked"
    );
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD], "Play's command");
    let niceness = std::fs::read_to_string(root.join("niceness")).expect("niceness");
    assert_eq!(niceness.trim(), "10", "at a low priority");
    wait_until(&mut session, |s, _| {
        s.tasks().iter().any(|task| task.name == BACKGROUND_BUILD)
    });
    let listed = session.tasks();
    assert_eq!(listed[0].stage, "Compiling the game in the background");

    std::fs::remove_file(root.join("hold")).expect("removed");
    let notices = wait_until(&mut session, built);
    assert!(session.toasts().is_empty(), "no toast when it went well");
    assert!(!notices.iter().any(|(level, _)| *level != NoticeLevel::Info));
    assert!(session.tasks().is_empty(), "it left the status bar");
    assert!(
        session.component_type(GAME_TYPE).is_some(),
        "the program wrote the component types after the build"
    );
    go_on_for(&mut session, BUILD_QUIET_TIME * 2);
    assert_eq!(cargo_runs(&root).len(), 1, "built once");
}

#[test]
fn req_editor_274_a_build_that_compiles_nothing_is_not_listed() {
    run_with_cargo("fresh");
}

#[test]
fn with_opening_fresh() {
    let dir = TempDir::new().expect("temp dir");
    let Some((mut session, _)) = opening_session(&dir, true, &["hold", "fresh"]) else {
        return;
    };
    let root = root_of(&session);
    wait_until(&mut session, |_, _| !pids(&root).is_empty());
    let running = Instant::now();
    go_on_for(&mut session, QUIET_TIME * 3);
    assert!(session.background_build_runs(), "the build still runs");
    assert!(
        session.tasks().is_empty(),
        "nothing compiles: not listed after {:?}",
        running.elapsed()
    );

    std::fs::remove_file(root.join("hold")).expect("removed");
    wait_until(&mut session, built);
    assert!(session.toasts().is_empty());
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD]);
}

#[test]
fn req_editor_274_with_the_setting_off_opening_builds_nothing_until_it_is_turned_on() {
    run_with_cargo("off");
}

#[test]
fn with_opening_off() {
    let dir = TempDir::new().expect("temp dir");
    let Some((mut session, _)) = opening_session(&dir, false, &[]) else {
        return;
    };
    let root = root_of(&session);
    go_on_for(&mut session, BUILD_QUIET_TIME * 3);
    assert!(cargo_runs(&root).is_empty(), "no build while it is off");
    assert_eq!(session.background_build_watches(), None);
    assert_eq!(session.background_build_wake(), None, "no frames for it");

    let turned_on = Instant::now();
    session.set_build_in_background(true);
    wait_for_runs(&mut session, 1);
    assert!(turned_on.elapsed() >= BUILD_QUIET_TIME);
    wait_until(&mut session, built);
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD]);
}

#[test]
fn req_editor_274_play_during_the_opening_build_waits_for_it() {
    run_with_cargo("play");
}

#[test]
fn with_opening_play() {
    let dir = TempDir::new().expect("temp dir");
    let Some((mut session, _)) = opening_session(&dir, true, &["hold"]) else {
        return;
    };
    let root = root_of(&session);
    wait_until(&mut session, |s, _| {
        s.background_build_runs() && !pids(&root).is_empty()
    });
    session.new_scene();
    session.create_entity("Cube");

    assert!(session.play());
    assert!(!session.background_build_runs(), "Play has taken it over");
    let names: Vec<String> = session.tasks().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["Play"], "one task, one Cargo");

    std::fs::remove_file(root.join("hold")).expect("removed");
    let notices = wait_until(&mut session, plays);
    let waits = "Play waits for the background build";
    assert!(has(&notices, NoticeLevel::Info, waits));
    assert_eq!(cargo_runs(&root), [PLAYS_BUILD], "no second Cargo");
    assert!(session.stop());
}
