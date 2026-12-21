//! The settings of the scene and the render settings of the project reach the game in the
//! Viewport during Play (REQ-EDITOR-267), also when they are changed in the Environment pane
//! (REQ-EDITOR-270).
//!
//! The game is `viewport::program_for_the_viewport`, which writes each edit that it gets into
//! `edits.txt` and the render settings into `render_choices.txt`; the game's side is
//! REQ-CORE-023.

use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use serde_json::{json, Value};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::{EditorSession, NoticeLevel};
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_engine::renderer::RenderChoices;
use vibe_scene::{ComponentData, EntityData};

use super::live_edits::{session_with_lamp, wait_for_edits};
use super::viewport::{play_in_viewport, RENDER_CHOICES};
use super::{root_of, PATIENCE};

/// The playing session, whose scene has an "Environment" with a thin fog and a dim ambient
/// light; the id of the environment.
fn playing_with_environment(dir: &TempDir) -> (EditorSession, Uuid) {
    let (mut session, _) = session_with_lamp(dir);
    let environment = EntityData::new("Environment")
        .with_component("FogSettings", fog(0.01))
        .with_component("AmbientLight", ambient(0.1));
    let id = environment.id;
    let document = session.active_document_mut().expect("a scene");
    document.entities.push(environment);
    (play_in_viewport(session), id)
}

fn fog(density: f64) -> ComponentData {
    ComponentData::from(json!({ "enabled": true, "density": density }))
}

fn ambient(intensity: f64) -> ComponentData {
    ComponentData::from(json!({ "color": [1.0, 1.0, 1.0], "intensity": intensity }))
}

/// Waits until the game got `count` render settings, and gives them.
fn wait_for_choices(session: &mut EditorSession, count: usize) -> Vec<RenderChoices> {
    let file = root_of(session).join(RENDER_CHOICES);
    let start = Instant::now();
    loop {
        session.update_game();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let got: Vec<RenderChoices> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("render settings"))
            .collect();
        if got.len() >= count {
            return got;
        }
        assert!(start.elapsed() < PATIENCE, "{} of {count}", got.len());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn req_editor_267_a_change_of_the_fog_and_the_ambient_light_reaches_the_game_as_settings() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, environment) = playing_with_environment(&dir);

    assert!(session.set_component(environment, "FogSettings", fog(0.08), None));
    assert!(session.set_component(environment, "AmbientLight", ambient(0.6), None));
    assert!(session.undo());

    let got = wait_for_edits(&mut session, 3);
    assert!(got.iter().all(|edit| edit.changed.is_empty()), "{got:?}");
    let whole = json!({ "enabled": true, "density": 0.08 });
    assert_eq!(got[0].settings.get("FogSettings"), Some(&whole));
    assert_eq!(got[0].settings.len(), 1, "the ambient light did not change");
    let light = &got[1].settings["AmbientLight"];
    assert_eq!(light["intensity"], json!(0.6));
    assert_eq!(
        got[2].settings["AmbientLight"]["intensity"],
        json!(0.1),
        "Undo"
    );
    assert!(session.take_notices().is_empty());
    assert!(session.stop());
}

#[test]
fn req_editor_267_deleting_the_entity_of_the_settings_takes_them_from_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, environment) = playing_with_environment(&dir);

    session.set_selection(vec![environment]);
    assert_eq!(session.delete_selected(), 1);

    let got = wait_for_edits(&mut session, 1);
    assert_eq!(got[0].removed, [environment]);
    assert_eq!(got[0].settings["FogSettings"], Value::Null);
    assert_eq!(got[0].settings["AmbientLight"], Value::Null);
    assert!(session.stop());
}

#[test]
fn req_editor_267_a_render_choice_reaches_the_game_at_once() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    let off = RenderChoices {
        bloom: false,
        contact_shadows: false,
        ..session.render_choices().clone()
    };

    assert!(session.set_render_choices(off.clone()));
    let mut on = off.clone();
    on.bloom = true;
    assert!(session.set_render_choices(on.clone()));

    assert_eq!(wait_for_choices(&mut session, 2), [off, on]);
    assert!(session.stop());
}

#[test]
fn req_editor_267_with_the_game_in_its_own_window_a_notice_says_the_next_play() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _) = session_with_lamp(&dir);
    session.preferences.play.in_window = true;
    assert!(session.play());
    session.take_notices();
    let choices = RenderChoices {
        bloom: false,
        ..session.render_choices().clone()
    };

    assert!(session.set_render_choices(choices));

    let notices = session.take_notices();
    let told = notices
        .iter()
        .find(|notice| notice.level == NoticeLevel::Info);
    let told = told.expect("a notice").message.clone();
    assert!(told.contains("next Play"), "{told}");
    assert!(session.stop());
}

/// Scrolls the pane to the widget `label` and clicks it.
fn click(harness: &mut Harness<'static, EditorShell>, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run();
    harness.get_by_label(label).click();
    harness.run();
}

// REQ-EDITOR-270, criterion 3
#[test]
fn req_editor_270_fog_added_and_changed_in_the_environment_pane_reaches_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let session = play_in_viewport(session);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    click(&mut harness, "Environment");

    click(&mut harness, "Add Fog");
    let label = "Fog Settings Density";
    click(&mut harness, label);
    harness.get_by_label(label).type_text("0.08");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    let session = &mut harness.state_mut().session;
    let got = wait_for_edits(session, 2);
    assert_eq!(got[0].settings["FogSettings"]["enabled"], json!(true));
    assert_eq!(got[1].settings["FogSettings"]["density"], json!(0.08));
    assert!(session.stop());
}

#[test]
fn req_editor_283_fog_hex_edit_reaches_play() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280., 720.))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(play_in_viewport(session)),
        );
    h.run();
    click(&mut h, "Environment");
    click(&mut h, "Add Fog");
    click(&mut h, "Fog Settings Color picker");
    click(&mut h, "Hex");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("Hex").type_text("FF0000");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let session = &mut h.state_mut().session;
    let edits = wait_for_edits(session, 2);
    assert!(session.stop());
    assert_eq!(
        edits[1].settings["FogSettings"]["color"],
        json!([1., 0., 0.])
    );
}
