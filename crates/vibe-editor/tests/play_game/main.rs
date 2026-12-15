//! Play starts the program of the game on the open scene, Stop ends it, and its output and
//! its end go to the Console (REQ-EDITOR-078 to REQ-EDITOR-081, ADR-0033).
//!
//! The program of the game is this test program, started again with one of the tests
//! `program_*` below. Each acts only when the editor started it, as a game would: with
//! `VIBE_WRITE_COMPONENT_TYPES` it writes the types, with `VIBE_START_SCENE` it plays.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_assets::project::GameConfig;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, SaveOutcome, PLAY_FOLDER};
use vibe_editor::shell::EditorShell;
use vibe_engine::{START_SCENE, WRITE_COMPONENT_TYPES};
use vibe_scene::{ComponentType, ComponentTypes, SceneDocument, COMPONENT_TYPES_FILE};

use crate::support::{click_menu_once, harness_of, is_disabled, Shell};

mod active_tab;
#[cfg(unix)]
mod cargo;
mod progress;
mod stop;
mod types_record;
mod viewport;

/// How long a test waits for the program before it fails.
pub(crate) const PATIENCE: Duration = Duration::from_secs(60);

/// The component type that the program of the test describes.
pub(crate) const GAME_TYPE: &str = "Spinner";

// The programs of the game. Run as tests of their own, they do nothing.

/// Writes the types when asked to; plays until it is stopped, at most a minute.
#[test]
fn program_that_plays() {
    if write_types_if_asked() {
        return;
    }
    if play_if_asked() {
        std::thread::sleep(PATIENCE);
    }
}

/// Writes the types when asked to; plays and ends by itself.
#[test]
fn program_that_ends() {
    if !write_types_if_asked() {
        play_if_asked();
    }
}

/// Writes the types when asked to; crashes when it plays.
#[test]
fn program_that_crashes() {
    if !write_types_if_asked() && play_if_asked() {
        eprintln!("error: the game broke");
        std::process::exit(3);
    }
}

/// Fails as a build that does not compile, whatever it is asked.
#[test]
fn program_that_does_not_build() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_some() || std::env::var_os(START_SCENE).is_some()
    {
        eprintln!("error[E0425]: cannot find value `speed` in this scope");
        std::process::exit(101);
    }
}

/// Writes nothing when asked for the types, and plays and ends.
#[test]
fn program_that_ignores_the_types() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_none() {
        play_if_asked();
    }
}

/// Hangs while it is asked for the types, as a long build does; plays and waits.
#[test]
fn program_that_hangs_writing_the_types() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_some() || play_if_asked() {
        std::thread::sleep(PATIENCE);
    }
}

/// Starts a program of its own while it is asked for the types, as Cargo starts the
/// compiler, says its id, and waits.
#[cfg(unix)]
#[test]
fn program_with_a_grandchild() {
    if std::env::var_os(WRITE_COMPONENT_TYPES).is_none() {
        return;
    }
    let grandchild = std::process::Command::new("sleep").arg("60").spawn();
    let mut grandchild = grandchild.expect("sleep starts");
    println!("\ngrandchild id {}", grandchild.id());
    // Waits as long as the grandchild runs.
    let _ = grandchild.wait();
}

/// Writes the types of the game, with [`GAME_TYPE`], into the file that the editor named.
pub(crate) fn write_types_if_asked() -> bool {
    let Some(file) = std::env::var_os(WRITE_COMPONENT_TYPES) else {
        return false;
    };
    let spinner = ComponentType::new(GAME_TYPE, serde_json::json!({ "speed": 1.0 }));
    let types = ComponentTypes::new([spinner]);
    types
        .write(Path::new(&file))
        .expect("the types are written");
    // On a line of its own: the test harness has written the name of the test.
    println!("\nwrote the types to {}", Path::new(&file).display());
    true
}

/// Reads the scene that the editor named and says what it is.
fn play_if_asked() -> bool {
    let Some(file) = std::env::var_os(START_SCENE) else {
        return false;
    };
    let scene = SceneDocument::load(&file).expect("the scene of Play reads");
    let folder = std::env::current_dir().expect("a working folder");
    let file = Path::new(&file).display();
    println!(
        "\nplaying {} from {file} in {}",
        scene.name,
        folder.display()
    );
    eprintln!("[WARN game] the game warns");
    true
}

// The tests.

/// A session with the project `Game` in `dir`, whose program is this test program run as
/// the test `program`, and an unsaved scene with an entity.
pub(crate) fn session_playing_with(dir: &TempDir, program: Option<&str>) -> EditorSession {
    let root = dir.path().join("Game");
    let mut project = ProjectState::create(&root, "Game").expect("a project");
    project.descriptor.game = program.map(game_of);
    project
        .descriptor
        .save(&project.file)
        .expect("the project file is written");
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_project(&root).expect("the project opens");
    session.new_scene();
    session.create_entity("Cube");
    session.take_notices();
    session
}

/// The section `[game]` that runs this test program as the test `program`.
pub(crate) fn game_of(program: &str) -> GameConfig {
    let test = std::env::current_exe().expect("the test program");
    let full_name = format!("play_game::{program}");
    let arguments = ["--exact", &full_name, "--nocapture", "--test-threads=1"];
    GameConfig {
        arguments: arguments.map(str::to_owned).to_vec(),
        ..GameConfig::built(test.to_string_lossy())
    }
}

pub(crate) type Notices = Vec<(NoticeLevel, String)>;

/// Calls [`EditorSession::update_game`] until `done` is true of the session and of the
/// notices that it gave since the call, and gives those notices.
pub(crate) fn wait_until(
    session: &mut EditorSession,
    done: impl Fn(&EditorSession, &Notices) -> bool,
) -> Notices {
    let start = Instant::now();
    let mut notices = Vec::new();
    loop {
        session.update_game();
        let taken = session.take_notices().into_iter();
        notices.extend(taken.map(|notice| (notice.level, notice.message)));
        if done(session, &notices) {
            return notices;
        }
        assert!(start.elapsed() < PATIENCE, "waited too long: {notices:#?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether one of `notices` has the level and contains the text.
pub(crate) fn has(notices: &Notices, level: NoticeLevel, text: &str) -> bool {
    notices.iter().any(|(l, m)| *l == level && m.contains(text))
}

/// Whether the game has said that it plays.
pub(crate) fn plays(_: &EditorSession, notices: &Notices) -> bool {
    has(notices, NoticeLevel::Info, "game: playing")
}

/// Whether the session is back to editing.
pub(crate) fn editing(session: &EditorSession, _: &Notices) -> bool {
    session.play_state() == PlayState::Editing
}

/// The project folder of the session.
pub(crate) fn root_of(session: &EditorSession) -> PathBuf {
    let project = session.project.as_ref().expect("a project");
    project.root.clone()
}

/// Whether the process `id` exists. Only Unix can tell without a library.
#[cfg(unix)]
pub(crate) fn process_exists(id: u32) -> bool {
    let mut check = std::process::Command::new("kill");
    let output = check.args(["-0", &id.to_string()]).output();
    output.is_ok_and(|output| output.status.success())
}

#[test]
fn req_editor_078_play_writes_the_open_scene_and_starts_the_game_on_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    let root = root_of(&session);
    let open = session.active_document().expect("a scene").clone();

    assert!(session.play());
    assert_eq!(session.play_state(), PlayState::Playing);
    assert!(session.game_running());
    let file = session.play_scene_file().expect("the file of Play");
    assert_eq!(
        file,
        root.join(".vibe").join(PLAY_FOLDER).join("Untitled.vscene")
    );
    let written = SceneDocument::load(&file).expect("the scene is written");
    assert_eq!(written.to_json().ok(), open.to_json().ok());

    // The game writes its line of play to stdout and its warning to stderr, which the editor
    // reads on two threads: either may come first.
    let warns = |_: &EditorSession, notices: &Notices| {
        has(
            notices,
            NoticeLevel::Warn,
            "game: [WARN game] the game warns",
        )
    };
    let notices = wait_until(&mut session, |s, n| plays(s, n) && warns(s, n));
    // The types were written first, and read again.
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "Wrote the component types"
    ));
    assert!(root.join(COMPONENT_TYPES_FILE).is_file());
    assert!(session.component_type(GAME_TYPE).is_some());
    // The game plays the scene of Play, in the folder of the project.
    let folder = root.canonicalize().expect("the folder of the project");
    let line = format!(
        "game: playing {} from {} in {}",
        open.name,
        file.display(),
        folder.display()
    );
    assert!(has(&notices, NoticeLevel::Info, &line), "{notices:#?}");
    assert!(has(
        &notices,
        NoticeLevel::Warn,
        "game: [WARN game] the game warns"
    ));
    assert!(session.game_running());
    assert!(session.stop());
}

#[test]
fn req_editor_078_a_saved_scene_is_played_as_it_is_with_the_name_of_its_file() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ends"));
    let file = root_of(&session)
        .join("Content")
        .join("Scenes")
        .join("Yard.vscene");
    let saved = session.save_active_scene_as(&file, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved);
    session.create_entity("Unsaved");

    assert!(session.play());
    let played = session.play_scene_file().expect("the file of Play");
    assert_eq!(played.file_name(), file.file_name());
    let written = SceneDocument::load(&played).expect("written");
    let names: Vec<&str> = written.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Cube", "Unsaved"]);
    wait_until(&mut session, editing);
}

#[test]
fn req_editor_078_a_project_without_a_program_plays_without_a_game() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, None);

    assert!(session.play());
    assert!(!session.game_running());
    let notices = session.take_notices();
    assert!(notices
        .iter()
        .any(|n| n.level == NoticeLevel::Warn && n.message.contains("names no program")));
    assert!(session.stop());
}

#[test]
fn req_editor_079_stop_ends_the_program_and_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    session.create_entity("Sphere");
    let before = session.active_document().expect("a scene").to_json().ok();
    assert!(session.play());
    wait_until(&mut session, plays);
    let id = session.game_process_id().expect("the game runs");
    assert!(!session.pause(), "a program cannot be paused");

    assert!(session.stop());
    assert!(!session.game_running());
    assert_eq!(session.play_state(), PlayState::Editing);
    let notices = session.take_notices();
    assert!(notices.iter().any(|n| n.message == "Stopped the game"));
    assert_eq!(
        session.active_document().expect("a scene").to_json().ok(),
        before
    );
    #[cfg(unix)]
    assert!(!process_exists(id), "the process {id} has ended");
    #[cfg(not(unix))]
    let _ = id;
}

#[test]
fn req_editor_079_a_game_that_ends_ends_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ends"));
    assert!(session.play());

    let notices = wait_until(&mut session, editing);
    assert!(plays(&session, &notices), "{notices:#?}");
    assert!(has(&notices, NoticeLevel::Info, "The game ended"));
    assert!(!session.game_running());
}

#[test]
fn req_editor_080_a_game_that_crashes_is_reported_and_the_editor_goes_on() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_crashes"));
    assert!(session.play());

    let notices = wait_until(&mut session, editing);
    assert!(has(
        &notices,
        NoticeLevel::Error,
        "game: error: the game broke"
    ));
    assert!(has(&notices, NoticeLevel::Error, "The game ended with"));
    let status = if cfg!(unix) {
        "exit status: 3"
    } else {
        "exit code: 3"
    };
    assert!(has(&notices, NoticeLevel::Error, status), "{notices:#?}");
    // The editor goes on: the scene can be changed and played again.
    session.create_entity("After");
    assert!(session.play());
    assert!(session.stop());
}

#[test]
fn req_editor_080_a_game_that_does_not_build_is_reported_and_not_played() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_does_not_build"));
    assert!(session.play());

    let notices = wait_until(&mut session, editing);
    assert!(has(&notices, NoticeLevel::Error, "game: error[E0425]"));
    assert!(has(
        &notices,
        NoticeLevel::Error,
        "Cannot write the component types"
    ));
    assert!(!has(&notices, NoticeLevel::Info, "Starting the game"));
    assert!(!session.game_running());
}

#[test]
fn req_editor_080_a_program_that_cannot_start_is_reported() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    let project = session.project.as_mut().expect("a project");
    project.descriptor.game = Some(GameConfig::built("Build/missing-game"));

    assert!(!session.play());
    assert_eq!(session.play_state(), PlayState::Editing);
    let notices = session.take_notices();
    let error = notices.iter().find(|n| n.level == NoticeLevel::Error);
    let error = error.expect("an error");
    assert!(error.message.contains("missing-game"), "{}", error.message);
}

#[test]
fn req_editor_081_the_types_are_written_on_request_and_read_again() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_plays"));
    assert!(session.component_type(GAME_TYPE).is_none());

    assert!(session.write_component_types());
    assert!(!session.write_component_types(), "one at a time");
    assert!(!session.play(), "not while the program runs");
    let notices = wait_until(&mut session, |s, _| !s.game_running());
    assert!(has(
        &notices,
        NoticeLevel::Info,
        "Wrote the component types"
    ));
    assert!(session.component_type(GAME_TYPE).is_some());
    assert_eq!(session.play_state(), PlayState::Editing);

    let written = ComponentTypes::read(&root_of(&session).join(COMPONENT_TYPES_FILE));
    assert!(written.expect("the file").get(GAME_TYPE).is_some());
}

#[test]
fn req_editor_081_no_types_are_written_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, None);
    assert!(session.play());
    assert!(!session.write_component_types());
    assert!(!session.game_running());
}

/// Steps the shell until `done`.
pub(crate) fn step_until(harness: &mut Shell, done: impl Fn(&EditorShell) -> bool) {
    let start = Instant::now();
    while !done(harness.state()) {
        assert!(start.elapsed() < PATIENCE, "waited too long");
        std::thread::sleep(Duration::from_millis(10));
        harness.step();
    }
    harness.run();
}

#[test]
fn req_editor_079_the_toolbar_plays_and_stops_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let session = session_playing_with(&dir, Some("program_that_plays"));
    let mut harness = harness_of(EditorShell::new(session));

    harness.get_by_label("Play").click();
    // One frame: the next one would already look at the program, which may have ended.
    harness.step();
    assert!(harness.state().session.game_running());
    step_until(&mut harness, |shell| {
        let session = &shell.session;
        session.component_type(GAME_TYPE).is_some() && session.game_running()
    });
    assert!(is_disabled(&harness, "Play"));
    assert!(
        is_disabled(&harness, "Pause"),
        "the program cannot be paused"
    );
    assert!(!is_disabled(&harness, "Stop"));

    harness.get_by_label("Stop").click();
    harness.run();
    assert!(!harness.state().session.game_running());
    assert_eq!(harness.state().session.play_state(), PlayState::Editing);
}

#[test]
fn req_editor_081_the_file_menu_writes_the_types() {
    let dir = TempDir::new().expect("temp dir");
    let without = session_playing_with(&dir, None);
    let mut harness = harness_of(EditorShell::new(without));
    harness.get_by_label("File").click();
    harness.run();
    assert!(is_disabled(&harness, "Write Component Types"), "no program");

    let other = TempDir::new().expect("temp dir");
    let session = session_playing_with(&other, Some("program_that_plays"));
    let mut harness = harness_of(EditorShell::new(session));
    click_menu_once(&mut harness, "File", "Write Component Types");
    assert!(harness.state().session.game_running());
    step_until(&mut harness, |shell| !shell.session.game_running());
    assert!(harness.state().session.component_type(GAME_TYPE).is_some());
}
