//! Restart Scene sends the scene as it is to the game in the Viewport (REQ-EDITOR-268).
//!
//! The game is `viewport::program_for_the_viewport`, which writes the scene of each restart
//! into `restarts.txt`; the game's side is REQ-CORE-025.

use std::time::{Duration, Instant};

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, PlayState};
use vibe_editor::shell::EditorShell;
use vibe_scene::{ComponentData, SceneDocument};

use super::live_edits::{session_with_lamp, wait_for_edits};
use super::viewport::{play_in_viewport, RESTARTS};
use super::{root_of, PATIENCE};
use crate::support::{harness_of, is_disabled};

/// The accessible name of the button of Restart Scene in the top bar.
const RESTART: &str = "Restart Scene";

/// Waits until the game got `count` restarts, and gives their scenes.
fn wait_for_restarts(session: &mut EditorSession, count: usize) -> Vec<SceneDocument> {
    let file = root_of(session).join(RESTARTS);
    let start = Instant::now();
    loop {
        session.update_game();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let got: Vec<SceneDocument> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("a scene"))
            .collect();
        if got.len() >= count {
            return got;
        }
        assert!(start.elapsed() < PATIENCE, "{} of {count}", got.len());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn req_editor_268_restart_scene_sends_the_scene_with_the_changes_made_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(session.can_restart_scene());
    let brighter = json!({ "color": [1.0, 1.0, 1.0], "intensity": 4.0, "range": 10.0 });
    assert!(session.set_component(lamp, "PointLight", ComponentData::from(brighter), None));
    wait_for_edits(&mut session, 1);
    let before = session.active_document().expect("the scene").clone();

    assert!(session.restart_scene());

    let got = wait_for_restarts(&mut session, 1);
    let scene = session.active_document().expect("the scene");
    assert_eq!(&got[0], scene, "the scene as the editor has it");
    let light = &got[0].get_entity(lamp).expect("the lamp").components["PointLight"];
    assert_eq!(light.get("intensity"), Some(&json!(4.0)));
    assert_eq!(scene, &before, "a restart does not change the scene");
    assert!(session.scene_editable(), "the scene stays editable");
    assert!(session.stop());
}

#[test]
fn req_editor_268_restart_scene_acts_only_while_the_game_plays_in_the_viewport() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _) = session_with_lamp(&dir);
    assert!(!session.can_restart_scene(), "while editing");
    assert!(!session.restart_scene());

    session.preferences.play.in_window = true;
    assert!(session.play());
    assert!(!session.can_restart_scene(), "with the game in a window");
    assert!(!session.restart_scene());
    assert!(session.stop());
}

#[test]
fn req_editor_268_the_button_of_the_play_group_and_its_key_restart_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let session = play_in_viewport(session);
    let mut harness = harness_of(EditorShell::new(session));
    harness.run();
    assert!(
        !is_disabled(&harness, RESTART),
        "while the game plays in the Viewport"
    );

    harness.get_by_label(RESTART).click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F5);
    harness.run();

    let session = &mut harness.state_mut().session;
    assert_eq!(wait_for_restarts(session, 2).len(), 2);
    assert_eq!(session.play_state(), PlayState::Playing, "not stopped");
    assert!(session.stop());
    harness.run();
    assert!(is_disabled(&harness, RESTART), "while editing");
}
