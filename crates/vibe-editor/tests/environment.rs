//! The Environment pane: the sky, the sun, the ambient light, the fog and the exposure of the
//! active scene (REQ-EDITOR-270), and the additions of those that a scene lacks
//! (REQ-EDITOR-271). Its fields are found by their accessible names, as the Inspector's:
//! the component and the field in words ("Fog Settings Density"), and "Sun Elevation" and
//! "Sun Azimuth" for the direction of the sun.

use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use glam::Vec3;
use serde_json::{json, Value};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::scene::starter::{SUN_DIRECTION, SUN_LUX};
use vibe_editor::session::{
    angles_of_direction, EditorSession, ENVIRONMENT_ENTITY, NEW_FOG_DENSITY,
};
use vibe_editor::shell::{install_theme, EditorShell};

type Shell = Harness<'static, EditorShell>;

/// The scene of the demo game with the most entities.
fn courtyard() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    root.join("Content/Scenes/Courtyard.vscene")
}

fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("preferences.json"))
}

/// A shell on `session` with the Environment pane open in front of the Inspector; drawn with
/// a GPU when `drawn`, for a snapshot, in a window high enough for every section.
fn shell(session: EditorSession, drawn: bool) -> Shell {
    let mut builder = Harness::builder().with_context_setup(install_theme);
    if drawn {
        builder = builder
            .with_size(egui::vec2(1280.0, 1160.0))
            .renderer(crate::support::painter::renderer());
    } else {
        builder = builder.with_size(egui::vec2(1280.0, 720.0));
    }
    let mut harness = builder.build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness.get_by_label("Environment").click();
    harness.run();
    harness
}

/// A shell with the scene that File > New Scene makes.
fn new_scene_shell(dir: &TempDir) -> Shell {
    let mut session = session(dir);
    session.new_daylight_scene();
    shell(session, false)
}

/// A shell with a scene without entities: File > New Empty Scene.
fn empty_scene_shell(dir: &TempDir) -> Shell {
    let mut session = session(dir);
    session.new_scene();
    shell(session, false)
}

fn number(harness: &Shell, label: &str) -> f32 {
    let text = harness
        .get_by_label(label)
        .value()
        .unwrap_or_else(|| panic!("{label} has a value"));
    text.parse()
        .unwrap_or_else(|_| panic!("{label} shows a number: {text}"))
}

/// Scrolls the pane to the number field `label`, clicks it, types `text` over its value and presses Enter.
fn type_number(harness: &mut Shell, label: &str, text: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run();
    harness.get_by_label(label).click();
    harness.run();
    harness.get_by_label(label).type_text(text);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

/// Scrolls the pane to the button `label` and clicks it.
fn click(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run();
    harness.get_by_label(label).click();
    harness.run();
}

/// The entity of the active scene named `name`.
fn entity<'a>(harness: &'a Shell, name: &str) -> &'a vibe_scene::EntityData {
    let document = harness.state().session.active_document().expect("a scene");
    let found = document.entities.iter().find(|entity| entity.name == name);
    found.unwrap_or_else(|| panic!("an entity {name}"))
}

/// The field `key` of the component `component` of the entity `name`.
fn field(harness: &Shell, name: &str, component: &str, key: &str) -> Value {
    let data = entity(harness, name).components.get(component);
    let data = data.unwrap_or_else(|| panic!("{name} has {component}"));
    data.get(key).cloned().unwrap_or(Value::Null)
}

fn undo_count(harness: &Shell) -> usize {
    let scene = harness
        .state()
        .session
        .scenes
        .active_scene()
        .expect("scene");
    scene.command_history().undo_count()
}

fn undo(harness: &mut Shell) {
    assert!(harness.state_mut().session.undo());
    harness.run();
}

// --- REQ-EDITOR-270: the pane ---------------------------------------------------------------

// REQ-EDITOR-270, criteria 1 and 2
#[test]
fn req_editor_270_a_new_scene_shows_its_sky_sun_and_exposure_whatever_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let harness = new_scene_shell(&dir);

    let (elevation, azimuth) = angles_of_direction(SUN_DIRECTION);
    assert!((number(&harness, "Sun Elevation") - elevation).abs() < 0.01);
    assert!((number(&harness, "Sun Azimuth") - azimuth).abs() < 0.01);
    assert_eq!(number(&harness, "Directional Light Intensity"), SUN_LUX);
    assert_eq!(number(&harness, "Skybox Intensity"), 1.0);
    assert_eq!(number(&harness, "Camera Exposure EV100"), 15.0);
    harness.get_by_label("Add Ambient Light");
    harness.get_by_label("Add Fog");
    assert!(harness.state().session.selection().is_empty());
}

// REQ-EDITOR-270, criterion 2
#[test]
fn req_editor_270_without_a_scene_the_pane_says_so() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(session(&dir), false);
    harness.get_by_label("No scene open");
}

// REQ-EDITOR-270, criterion 3
#[test]
fn req_editor_270_the_sun_turns_by_its_elevation_and_undo_turns_it_back() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let before = field(&harness, "Sun", "DirectionalLight", "direction");
    let steps = undo_count(&harness);

    type_number(&mut harness, "Sun Elevation", "30");

    let direction: Vec3 =
        serde_json::from_value(field(&harness, "Sun", "DirectionalLight", "direction"))
            .expect("a direction");
    let (elevation, azimuth) = angles_of_direction(direction);
    let (_, azimuth_before) = angles_of_direction(SUN_DIRECTION);
    assert!((elevation - 30.0).abs() < 0.01, "{elevation}");
    assert!((azimuth - azimuth_before).abs() < 0.01, "the azimuth stays");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    undo(&mut harness);
    assert_eq!(
        field(&harness, "Sun", "DirectionalLight", "direction"),
        before
    );
}

// REQ-EDITOR-270, criterion 3
#[test]
fn req_editor_270_a_value_changed_in_the_pane_changes_the_entity_and_undo_reverts_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);

    type_number(&mut harness, "Directional Light Intensity", "40000");
    type_number(&mut harness, "Camera Exposure EV100", "13");

    assert_eq!(
        field(&harness, "Sun", "DirectionalLight", "intensity"),
        json!(40000.0)
    );
    assert_eq!(
        field(&harness, "Camera", "CameraExposure", "ev100"),
        json!(13.0)
    );
    undo(&mut harness);
    assert_eq!(
        field(&harness, "Camera", "CameraExposure", "ev100"),
        json!(15.0)
    );
    undo(&mut harness);
    let intensity = field(&harness, "Sun", "DirectionalLight", "intensity");
    assert_eq!(intensity.as_f64(), Some(f64::from(SUN_LUX)));
}

// REQ-EDITOR-270, criterion 4
#[test]
fn req_editor_270_the_name_of_the_entity_selects_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let sun = entity(&harness, "Sun").id;

    click(&mut harness, "Select Sun");

    assert_eq!(harness.state().session.selection(), [sun]);
}

// REQ-EDITOR-270, criterion 6
#[test]
fn req_editor_270_the_pane_follows_the_courtyard_lit_by_the_late_afternoon() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.open_scene(&courtyard());
    let harness = shell(session, false);

    let picture = harness.get_by_label("Skybox Picture").value();
    assert!(
        picture.is_some_and(|name| name.contains("qwantani")),
        "the sky's picture"
    );
    assert_eq!(number(&harness, "Skybox Illuminance"), 14000.0);
    assert_eq!(number(&harness, "Directional Light Intensity"), 40000.0);
    assert!((number(&harness, "Sun Elevation") - 24.0).abs() < 0.1);
    assert_eq!(number(&harness, "Camera Exposure EV100"), 13.0);
}

#[test]
fn req_editor_270_the_pane_of_a_new_scene_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_daylight_scene();
    let mut harness = shell(session, true);
    harness.run();
    // A procedural sky has no file to read, even when demo content is installed.
    let reasons = harness
        .query_all_by_label("Choose an HDR sky picture")
        .count();
    assert_eq!(reasons, 2);
    harness.snapshot("environment_new_scene");
}

#[test]
fn req_editor_270_the_pane_of_the_courtyard_with_fog_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    assert!(session.open_scene(&courtyard()));
    // Keep the displayed basename, but never start a background search in a snapshot.
    let environment = session.scene_environment().expect("environment");
    let sky = environment.sky.expect("sky");
    let scene = session.active_document_mut().expect("scene");
    let entity = scene.get_entity_mut(sky).expect("sky entity");
    let skybox = entity.components.get_mut("Skybox").expect("skybox");
    let picture = &mut skybox.0["picture"];
    let file = Path::new(picture.as_str().expect("HDR picture"))
        .file_name()
        .expect("name");
    let missing = dir.path().join(file);
    *picture = json!(missing.to_string_lossy().replace('\\', "/"));
    // The scene-open notice includes the machine's checkout path in the status bar.
    session.take_notices();
    let mut harness = shell(session, true);
    click(&mut harness, "Add Fog");
    harness.remove_cursor();
    harness.run();
    let reasons = harness
        .query_all_by_label("Sky picture could not be loaded")
        .count();
    assert_eq!(reasons, 2);
    harness.snapshot("environment_courtyard_fog");
}

// --- REQ-EDITOR-271: what a scene lacks -----------------------------------------------------

// REQ-EDITOR-271, criteria 1 and 2
#[test]
fn req_editor_271_add_fog_puts_fog_that_is_on_on_an_entity_of_its_own() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);

    click(&mut harness, "Add Fog");

    assert_eq!(
        field(&harness, ENVIRONMENT_ENTITY, "FogSettings", "enabled"),
        json!(true)
    );
    assert_eq!(
        field(&harness, ENVIRONMENT_ENTITY, "FogSettings", "mode"),
        json!("Exponential")
    );
    let density = field(&harness, ENVIRONMENT_ENTITY, "FogSettings", "density");
    assert_eq!(density.as_f64(), Some(f64::from(NEW_FOG_DENSITY)));
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    assert!(harness.query_by_label("Add Fog").is_none());
    type_number(&mut harness, "Fog Settings Density", "0.05");
    let density = field(&harness, ENVIRONMENT_ENTITY, "FogSettings", "density");
    assert_eq!(density.as_f64(), Some(0.05));

    undo(&mut harness);
    undo(&mut harness);
    let document = harness.state().session.active_document().expect("a scene");
    assert!(document
        .entities
        .iter()
        .all(|e| e.name != ENVIRONMENT_ENTITY));
    harness.get_by_label("Add Fog");
}

// REQ-EDITOR-271, criterion 2
#[test]
fn req_editor_271_the_second_setting_goes_to_the_entity_of_the_first() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);

    click(&mut harness, "Add Fog");
    click(&mut harness, "Add Ambient Light");

    let environment = entity(&harness, ENVIRONMENT_ENTITY);
    assert!(environment.has_component("FogSettings"));
    assert!(environment.has_component("AmbientLight"));
    let document = harness.state().session.active_document().expect("a scene");
    let carriers = document
        .entities
        .iter()
        .filter(|e| e.name == ENVIRONMENT_ENTITY);
    assert_eq!(carriers.count(), 1);
    assert_eq!(number(&harness, "Ambient Light Intensity"), 0.1);
}

// REQ-EDITOR-271, criterion 3
#[test]
fn req_editor_271_an_empty_scene_gets_a_sun_and_a_sky() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = empty_scene_shell(&dir);
    harness.get_by_label_contains("the scene has none");

    click(&mut harness, "Add Sun");
    click(&mut harness, "Add Sky");

    assert_eq!(
        field(&harness, "Sun", "DirectionalLight", "cast_shadows"),
        json!(true)
    );
    assert_eq!(field(&harness, "Sky", "Skybox", "picture"), Value::Null);
    assert!(harness.query_by_label("Add Sun").is_none());
    assert_eq!(number(&harness, "Directional Light Intensity"), SUN_LUX);
    undo(&mut harness);
    harness.get_by_label("Add Sky");
}

// REQ-EDITOR-271, criterion 4
#[test]
fn req_editor_271_add_exposure_gives_the_active_camera_its_exposure() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_daylight_scene();
    let camera = session
        .active_document()
        .and_then(|document| document.entities.iter().find(|e| e.name == "Camera"))
        .map(|camera| camera.id)
        .expect("a camera");
    assert!(session.remove_component(camera, "CameraExposure"));
    let mut harness = shell(session, false);

    click(&mut harness, "Add Exposure");

    assert_eq!(
        field(&harness, "Camera", "CameraExposure", "ev100"),
        json!(15.0)
    );
}

// REQ-EDITOR-271, criterion 5
#[test]
fn req_editor_271_the_settings_of_the_scene_are_not_in_add_component() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_daylight_scene();
    let sun: Uuid = session
        .active_document()
        .and_then(|document| document.entities.iter().find(|e| e.name == "Sun"))
        .map(|sun| sun.id)
        .expect("a sun");
    let addable = session.addable_game_components(sun);
    let settings = vibe_scene::SCENE_SETTINGS;
    assert!(!addable.iter().any(|name| settings.contains(&name.as_str())));
}

// REQ-EDITOR-270, criterion 1
#[test]
fn req_editor_270_the_window_menu_shows_and_hides_the_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    harness.get_by_label("Sun Elevation");

    harness.get_by_label("Window").click();
    harness.run();
    click(&mut harness, "Show Environment");

    assert!(harness.query_by_label("Sun Elevation").is_none());
}

mod bloom;
mod bounced_light;
mod film;
mod grade;
mod physical_sky;

#[test]
fn req_editor_281_sun_and_unitless_exposure_end_together() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = new_scene_shell(&dir);
    let field = "Directional Light Intensity";
    let right = |h: &Shell, label: &str| h.get_by_label(label).rect().right();
    for label in ["Sun Elevation", "Skybox Intensity", "Camera Exposure EV100"] {
        assert!(
            (right(&h, label) - right(&h, field)).abs() <= 1.0,
            "{label}"
        );
    }
    let before = undo_count(&h);
    type_number(&mut h, field, "14000.25");
    assert_eq!(h.get_by_label(field).value().as_deref(), Some("14000"));
    assert_eq!(undo_count(&h), before + 1);
    undo(&mut h);
    assert_eq!(number(&h, field), SUN_LUX);
    assert!(h.state_mut().session.redo());
    h.run();
    h.get_by_label(field).click();
    h.run();
    assert_eq!(h.get_by_label(field).value().as_deref(), Some("14000.25"));
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(undo_count(&h), before + 1);
}

#[test]
fn req_editor_281_courtyard_rounding_does_not_change_the_saved_lux() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = session(&dir);
    assert!(scene.open_scene(&courtyard()));
    let mut h = shell(scene, false);
    type_number(&mut h, "Skybox Illuminance", "14000.25");
    let file = dir.path().join("sky.vscene");
    h.state()
        .session
        .active_document()
        .expect("scene")
        .save(&file)
        .expect("save");
    let mut loaded = session(&dir);
    assert!(loaded.open_scene(&file));
    let mut h = shell(loaded, false);
    assert_eq!(number(&h, "Skybox Illuminance"), 14000.);
    click(&mut h, "Skybox Illuminance");
    assert_eq!(number(&h, "Skybox Illuminance"), 14000.25);
}

#[test]
fn req_editor_281_tabbing_through_lux_keeps_the_fraction_until_edited() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = session(&dir);
    assert!(scene.open_scene(&courtyard()));
    let mut h = shell(scene, false);
    let field = "Skybox Illuminance";
    type_number(&mut h, field, "14000.25");
    let before = undo_count(&h);
    click(&mut h, "Skybox Intensity");
    // A changed row may also have a reset button in the tab order.
    for _ in 0..8 {
        h.key_press(egui::Key::Tab);
        h.run();
        if h.get_by_label(field).is_focused() {
            break;
        }
    }
    assert!(h.get_by_label(field).is_focused());
    assert_eq!(number(&h, field), 14000.25);
    h.key_press(egui::Key::Tab);
    h.run();
    assert_eq!(undo_count(&h), before);
    click(&mut h, field);
    assert_eq!(number(&h, field), 14000.25);
    h.get_by_label(field).type_text("14000");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(undo_count(&h), before + 1);
    click(&mut h, field);
    assert_eq!(number(&h, field), 14000.);
}
