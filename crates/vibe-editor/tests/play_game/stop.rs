//! Stop and cancel end every program of the game, Play plays the scene that it wrote, the
//! paths that the game is given are absolute, and a program that writes no types is told
//! (REQ-EDITOR-078, REQ-EDITOR-079, REQ-EDITOR-081).

use std::path::Path;
use std::time::Instant;

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, SaveOutcome};
use vibe_editor::shell::EditorShell;

use super::{editing, game_of, has, plays, root_of, session_playing_with, wait_until, Notices};
use crate::support::{click_menu_once, console_has, harness_of, is_disabled};

/// The text after `prefix` in the first notice that has it.
fn after(notices: &Notices, prefix: &str) -> String {
    let found = notices.iter().find_map(|(_, m)| m.split_once(prefix));
    let (_, rest) = found.unwrap_or_else(|| panic!("no {prefix:?} in {notices:#?}"));
    rest.to_owned()
}

#[cfg(unix)]
#[test]
fn req_editor_079_stop_ends_the_programs_that_the_program_started() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_with_a_grandchild"));
    assert!(session.play());
    let notices = wait_until(&mut session, |_, n| {
        has(n, NoticeLevel::Info, "grandchild id ")
    });
    let grandchild: u32 = after(&notices, "grandchild id ")
        .trim()
        .parse()
        .expect("an id");
    assert!(super::process_exists(grandchild));

    assert!(session.stop());
    // An ended process may wait a moment to be collected by the system.
    let start = Instant::now();
    while super::process_exists(grandchild) && start.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!super::process_exists(grandchild), "{grandchild} has ended");
}

#[test]
fn req_editor_078_play_starts_the_game_on_the_file_that_it_wrote() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    assert!(session.play());
    let written = session.play_scene_file().expect("the file of Play");
    // Save As in play mode, while the types are written, changes the name of the scene.
    let file = root_of(&session).join("Content/Scenes/Renamed.vscene");
    let saved = session.save_active_scene_as(&file, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved);
    assert_ne!(session.play_scene_file(), Some(written.clone()));

    let notices = wait_until(&mut session, plays);
    let from = format!("from {} in", written.display());
    assert!(has(&notices, NoticeLevel::Info, &from), "{notices:#?}");
    assert!(session.stop());
}

#[test]
fn req_editor_078_a_relative_project_folder_gives_the_game_absolute_paths() {
    // A folder in the working folder of the test, named without it.
    let dir = TempDir::new_in(".").expect("temp dir");
    let name = dir.path().file_name().expect("a name");
    let root = Path::new(name).join("Game");
    let mut project = ProjectState::create(&root, "Game").expect("a project");
    project.descriptor.game = Some(game_of("program_that_ends"));
    project.descriptor.save(&project.file).expect("saved");
    let preferences = dir.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_project(&root).expect("the project opens");
    session.new_scene();

    assert!(session.play());
    let notices = wait_until(&mut session, editing);
    let types = after(&notices, "wrote the types to ");
    assert!(Path::new(&types).is_absolute(), "{types}");
    let scene = after(&notices, " from ");
    let scene = scene.split(" in ").next().expect("a path");
    assert!(Path::new(scene).is_absolute(), "{scene}");
}

#[test]
fn req_editor_081_a_run_of_the_types_can_be_stopped() {
    let dir = TempDir::new().expect("temp dir");
    let session = session_playing_with(&dir, Some("program_that_hangs_writing_the_types"));
    let mut harness = harness_of(EditorShell::new(session));
    assert!(is_disabled(&harness, "Stop"), "nothing runs");

    click_menu_once(&mut harness, "File", "Write Component Types");
    assert!(harness.state().session.game_running());
    assert!(is_disabled(&harness, "Play"));
    harness.get_by_label("Stop").click();
    harness.run();

    let session = &harness.state().session;
    assert!(!session.game_running());
    assert_eq!(session.play_state(), PlayState::Editing);
    assert!(console_has(&mut harness, "Stopped the game"));
}

#[test]
fn req_editor_081_a_program_that_writes_no_types_is_a_warning() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ignores_the_types"));

    assert!(session.write_component_types());
    let notices = wait_until(&mut session, |s, _| !s.game_running());
    assert!(has(&notices, NoticeLevel::Warn, "ended without writing"));
    assert!(!has(
        &notices,
        NoticeLevel::Info,
        "Wrote the component types"
    ));

    // Play goes on to the game all the same.
    assert!(session.play());
    let notices = wait_until(&mut session, editing);
    assert!(plays(&session, &notices), "{notices:#?}");
}
