//! A build that fails or is stopped leaves no build behind, and a build belongs to the
//! project that started it (REQ-EDITOR-082, ADR-0034).
//!
//! The programs are those of `build_game.rs`.

use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::project::ProjectError;
use vibe_editor::session::{EditorSession, NoticeLevel};

use crate::build_game::{build, build_folder, game_of, has_notice, session_building};
use crate::play_game::{has, wait_until};

/// A session whose project was built once with the program that builds, and now names the
/// test program `program`.
fn built_once_then(dir: &TempDir, program: &str) -> EditorSession {
    let mut session = session_building(dir, game_of("program_that_builds"));
    let notices = build(&mut session);
    assert!(
        has(&notices, NoticeLevel::Info, "Built the project"),
        "{notices:#?}"
    );
    assert!(session.has_build());
    let project = session.project.as_mut().expect("a project");
    project.descriptor.game = Some(game_of(program));
    session
}

/// No build is left, Run refuses, and the folder where the build was made is gone.
fn assert_no_build(session: &mut EditorSession) {
    assert!(!session.has_build());
    assert!(!build_folder(session).exists());
    let project = session.project.as_ref().expect("a project");
    assert!(!project.paths.vibe_dir.join("Building").exists());
    session.take_notices();
    assert!(!session.run_build());
    assert!(has_notice(
        session,
        NoticeLevel::Warn,
        "build the project first"
    ));
}

#[test]
fn req_editor_082_a_rebuild_that_fails_leaves_no_build() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = built_once_then(&dir, "program_that_fails_to_build");

    let notices = build(&mut session);

    assert!(
        has(&notices, NoticeLevel::Error, "The build failed"),
        "{notices:#?}"
    );
    assert_no_build(&mut session);
}

#[test]
fn req_editor_082_a_rebuild_that_is_stopped_leaves_no_build() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = built_once_then(&dir, "program_that_hangs_writing_packs");

    assert!(session.build_project());
    wait_until(&mut session, |_, notices| {
        has(notices, NoticeLevel::Info, "Writing the packs")
    });
    assert!(session.stop());

    assert!(!session.game_running());
    assert!(has_notice(
        &mut session,
        NoticeLevel::Info,
        "Stopped the build"
    ));
    assert_no_build(&mut session);
}

#[test]
fn req_editor_082_a_program_that_writes_no_packs_fails_after_a_build() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = built_once_then(&dir, "program_that_writes_no_packs");

    let notices = build(&mut session);

    let text = "The build failed: the program of the game ended without writing the packs";
    assert!(has(&notices, NoticeLevel::Error, text), "{notices:#?}");
    assert_no_build(&mut session);
}

#[test]
fn req_editor_082_a_build_belongs_to_the_project_that_started_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, game_of("program_that_builds"));
    let other = TempDir::new().expect("temp dir");
    let mut other_session = session_building(&other, game_of("program_that_builds"));
    let other_root = other_session
        .project
        .as_ref()
        .expect("a project")
        .root
        .clone();
    other_session.take_notices();

    assert!(session.build_project());
    let opened = session.open_project(&other_root);
    assert!(
        matches!(opened, Err(ProjectError::GameRunning)),
        "{opened:?}"
    );
    let notices = wait_until(&mut session, |s, _| !s.game_running());

    assert!(
        has(&notices, NoticeLevel::Info, "Built the project"),
        "{notices:#?}"
    );
    assert!(session.has_build());
    assert!(!other_session.has_build());
}

#[test]
fn req_editor_082_a_program_in_the_folder_of_the_build_is_refused() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, GameConfig::built("Build/game"));
    let program = build_folder(&session).join("game");
    std::fs::create_dir_all(program.parent().expect("a folder")).expect("made");
    std::fs::write(&program, "a program").expect("written");

    assert!(!session.build_project());

    assert!(has_notice(
        &mut session,
        NoticeLevel::Error,
        "is in the folder of the build"
    ));
    assert_eq!(std::fs::read(&program).expect("kept"), b"a program");
}
