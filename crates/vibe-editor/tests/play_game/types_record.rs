//! Play writes the component types only when the program of the game changed since it wrote
//! them, or the file of the types did (REQ-EDITOR-230, ADR-0033).

use std::path::Path;
use std::time::Duration;

use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::session::{EditorSession, NoticeLevel, Stage};
use vibe_scene::COMPONENT_TYPES_FILE;

use super::{game_of, has, plays, root_of, session_playing_with, wait_until, Notices};

const WROTE: &str = "Wrote the component types";
const UP_TO_DATE: &str = "component types are up to date";

/// Plays until the game plays, and stops it; gives the notices and the stage that Play
/// entered first after Cargo.
fn play_once(session: &mut EditorSession) -> (Notices, Option<Stage>) {
    assert!(session.play());
    let stage = session.task_progress().map(|p| p.stage);
    let notices = wait_until(session, plays);
    assert!(session.stop());
    (notices, stage)
}

/// Moves the time of the last change of `file` by a second.
fn touch(file: &Path) {
    let at = std::fs::metadata(file).and_then(|m| m.modified());
    let at = at.expect("a time") + Duration::from_secs(1);
    let handle = std::fs::File::options().write(true).open(file);
    handle
        .and_then(|h| h.set_modified(at))
        .expect("the time is set");
}

#[test]
fn req_editor_230_play_writes_the_types_only_when_something_changed() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    let (notices, stage) = play_once(&mut session);
    assert!(has(&notices, NoticeLevel::Info, WROTE), "{notices:#?}");
    assert_eq!(stage, Some(Stage::WritingTypes));

    // The same program: the game starts at once.
    let (notices, stage) = play_once(&mut session);
    assert!(has(&notices, NoticeLevel::Info, UP_TO_DATE), "{notices:#?}");
    assert!(!has(&notices, NoticeLevel::Info, WROTE));
    assert_eq!(stage, Some(Stage::Starting));

    // The file of the types changed.
    touch(&root_of(&session).join(COMPONENT_TYPES_FILE));
    let (notices, _) = play_once(&mut session);
    assert!(has(&notices, NoticeLevel::Info, WROTE), "{notices:#?}");

    // Another program: the test program at another path.
    let test = std::env::current_exe().expect("the test program");
    let other = dir.path().join("other-game");
    if std::fs::hard_link(&test, &other).is_err() {
        std::fs::copy(&test, &other).expect("a copy of the test program");
    }
    let game = GameConfig {
        arguments: game_of("program_that_plays").arguments,
        ..GameConfig::built(other.to_string_lossy())
    };
    session.project.as_mut().expect("a project").descriptor.game = Some(game);
    let (notices, _) = play_once(&mut session);
    assert!(has(&notices, NoticeLevel::Info, WROTE), "{notices:#?}");
    let (notices, _) = play_once(&mut session);
    assert!(has(&notices, NoticeLevel::Info, UP_TO_DATE), "{notices:#?}");
}

#[test]
fn req_editor_230_write_component_types_writes_them_also_when_up_to_date() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    play_once(&mut session);
    assert!(session.write_component_types());
    let notices = wait_until(&mut session, |s, _| !s.game_running());
    assert!(has(&notices, NoticeLevel::Info, WROTE), "{notices:#?}");
}

#[test]
fn req_editor_230_a_program_that_writes_no_types_is_run_again() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ignores_the_types"));
    for _ in 0..2 {
        assert!(session.play());
        let notices = wait_until(&mut session, |s, _| !s.game_running());
        let warned = has(&notices, NoticeLevel::Warn, "ended without writing");
        assert!(warned, "{notices:#?}");
        assert!(!has(&notices, NoticeLevel::Info, UP_TO_DATE));
        session.stop();
    }
}
