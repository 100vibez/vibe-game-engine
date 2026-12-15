//! Play plays the scene of the active tab, with several scenes open (REQ-EDITOR-078).

use std::path::{Path, PathBuf};
use std::time::Instant;

use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NoticeLevel, SaveOutcome, PLAY_FOLDER};
use vibe_scene::SceneDocument;

use super::{editing, root_of, session_playing_with, wait_until};

/// Saves the active scene of `session` as `name` in the scenes of the project.
fn save_as(session: &mut EditorSession, name: &str) -> PathBuf {
    let file = root_of(session)
        .join("Content")
        .join("Scenes")
        .join(format!("{name}.vscene"));
    let saved = session.save_active_scene_as(&file, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved);
    file
}

/// Plays, waits until the game has ended, and gives the line in which it said what it
/// played.
fn play_and_hear(session: &mut EditorSession) -> String {
    assert!(session.play());
    let notices = wait_until(session, editing);
    let played = notices
        .iter()
        .find(|(_, m)| m.starts_with("game: playing "));
    let (_, line) = played.unwrap_or_else(|| panic!("the game played: {notices:#?}"));
    line.clone()
}

/// The names of the entities in the scene file `file`.
fn entities_in(file: &Path) -> Vec<String> {
    let scene = SceneDocument::load(file).expect("the scene of Play reads");
    scene.entities.into_iter().map(|e| e.name).collect()
}

#[test]
fn req_editor_078_play_plays_the_scene_of_the_active_tab() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ends"));
    save_as(&mut session, "Courtyard");
    session.new_scene();
    session.create_entity("Table");
    save_as(&mut session, "Room");
    session.create_entity("Unsaved chair");
    assert_eq!(session.scenes.len(), 2);

    // The second tab is active.
    let line = play_and_hear(&mut session);
    let play = root_of(&session).join(".vibe").join(PLAY_FOLDER);
    let room = play.join("Room.vscene");
    assert!(line.starts_with("game: playing Room from "), "{line}");
    assert!(line.contains(&room.display().to_string()), "{line}");
    assert_eq!(entities_in(&room), ["Table", "Unsaved chair"]);

    // The first tab, made active.
    let first = session.scenes.iter().next().expect("a scene").tab_id();
    assert!(session.activate_scene(first));
    let line = play_and_hear(&mut session);
    assert!(line.starts_with("game: playing Courtyard from "), "{line}");
    let courtyard = play.join("Courtyard.vscene");
    assert!(line.contains(&courtyard.display().to_string()), "{line}");
    assert_eq!(entities_in(&courtyard), ["Cube"]);
    let notices = session.take_notices();
    assert!(!notices.iter().any(|n| n.level == NoticeLevel::Error));
}

#[test]
fn req_editor_078_an_untitled_tab_beside_saved_ones_is_played() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("program_that_ends"));
    save_as(&mut session, "Courtyard");
    session.new_scene();
    session.create_entity("Sketch");

    let line = play_and_hear(&mut session);
    let untitled = root_of(&session)
        .join(".vibe")
        .join(PLAY_FOLDER)
        .join("Untitled.vscene");
    assert!(line.contains(&untitled.display().to_string()), "{line}");
    assert_eq!(entities_in(&untitled), ["Sketch"]);
}
