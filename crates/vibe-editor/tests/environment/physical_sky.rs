//! REQ-EDITOR-288: the explanation follows the active document, including undo.
use super::*;
use egui_kittest::kittest::NodeT;
use vibe_editor::session::NewComponent;
use vibe_renderer::Skybox;
use vibe_scene::{ComponentData, SceneDocument};

fn mode(h: &Shell, physical: bool) {
    for name in ["Skybox Picture", "Skybox Intensity"] {
        h.get_by_label(name);
    }
    for name in ["Physical sky", "Intensity scales the sky and its light."] {
        assert_eq!(h.query_by_label(name).is_some(), physical, "{name}");
    }
    for name in ["Skybox Illuminance", "Skybox Rotation"] {
        assert_eq!(h.query_by_label(name).is_none(), physical, "{name}");
    }
}

#[test]
fn req_editor_288_only_picture_skies_have_calibration_and_rotation() {
    let dir = TempDir::new().expect("dir");
    let mut h = empty_scene_shell(&dir);
    h.get_by_label("Add Sky");
    assert!(h.query_by_label("Physical sky").is_none());
    click(&mut h, "Add Sky");
    mode(&h, true);
    h.get_by_label("No scene sun");
    h.get_by_label_contains("π lux");
    assert!(h.query_by_label_contains("nearly black").is_none());
    click(&mut h, "Add Sun");
    h.get_by_label("Lit by the Sun.");
    assert!(h.query_by_label("No scene sun").is_none());
    undo(&mut h);
    h.get_by_label("No scene sun");
    undo(&mut h);
    h.get_by_label("Add Sky");
}

#[test]
fn req_editor_288_only_the_active_camera_at_ev15_gets_the_fallback_warning() {
    let dir = TempDir::new().expect("dir");
    let mut h = new_scene_shell(&dir);
    let sun = entity(&h, "Sun").id;
    let camera = entity(&h, "Camera").id;
    mode(&h, true);
    assert!(h.state_mut().session.set_entity_enabled(sun, false));
    h.run();
    h.get_by_label("Add Sun");
    h.get_by_label_contains("π lux");
    h.get_by_label_contains("nearly black");
    type_number(&mut h, "Camera Exposure EV100", "0");
    h.get_by_label_contains("π lux");
    assert!(h.query_by_label_contains("nearly black").is_none());
    assert!(h
        .state_mut()
        .session
        .remove_component(camera, "CameraExposure"));
    h.run();
    h.get_by_label_contains("π lux");
    assert!(h.query_by_label_contains("nearly black").is_none());
    undo(&mut h);
    undo(&mut h);
    h.get_by_label_contains("nearly black");
    undo(&mut h);
    h.get_by_label("Lit by the Sun.");
}

#[test]
fn req_editor_288_spawned_lamps_prevent_the_fallback_and_ambient_does_not() {
    for lamp in [NewComponent::PointLight, NewComponent::SpotLight] {
        let dir = TempDir::new().expect("dir");
        let mut h = new_scene_shell(&dir);
        let sun = entity(&h, "Sun").id;
        let floor = entity(&h, "Floor").id;
        assert!(h.state_mut().session.set_entity_enabled(sun, false));
        h.run();
        click(&mut h, "Add Ambient Light");
        h.get_by_label_contains("π lux");
        assert!(h.state_mut().session.add_component(floor, lamp));
        h.state_mut().session.set_selection(vec![floor]);
        h.run();
        h.get_by_label_contains("physical sky is dark");
        assert!(h.query_by_label_contains("π lux").is_none());
        assert!(h.state_mut().session.set_entity_enabled(floor, false));
        h.run();
        h.get_by_label_contains("π lux");
        assert!(h.query_by_label_contains("physical sky is dark").is_none());
    }
}

fn assign(h: &mut Shell, sky: &Skybox) {
    let id = entity(h, "Sky").id;
    let data = ComponentData::from_value(sky).expect("sky data");
    let before = undo_count(h);
    assert!(h
        .state_mut()
        .session
        .set_component(id, "Skybox", data, None));
    h.run();
    assert_eq!(undo_count(h), before + 1);
}

fn reopen(h: &Shell, path: &Path, sky: &Skybox) {
    let scene = h.state().session.active_document().expect("active");
    scene.save(path).expect("save");
    let back = SceneDocument::load(path).expect("reopen");
    let entity = back.find_entity_by_name("Sky").expect("sky");
    let read: Skybox = entity.components["Skybox"].to_value().expect("sky");
    assert_eq!(read.picture, sky.picture);
    assert_eq!(
        (read.illuminance, read.rotation, read.intensity),
        (14000., 0.4, 1.3)
    );
}

#[test]
fn req_editor_288_picture_assignment_and_undo_preserve_settings_across_tabs() {
    let dir = TempDir::new().expect("dir");
    let mut h = new_scene_shell(&dir);
    let tab = h
        .state()
        .session
        .scenes
        .active_scene()
        .expect("scene")
        .tab_id();
    let mut sky = Skybox {
        picture: Some("missing.hdr".into()),
        intensity: 1.3,
        rotation: 0.4,
        illuminance: 14000.,
    };
    assign(&mut h, &sky);
    mode(&h, false);
    reopen(&h, &dir.path().join("picture.vscene"), &sky);
    h.state_mut().session.new_daylight_scene();
    h.run();
    mode(&h, true);
    assert!(h.state_mut().session.activate_scene(tab));
    h.run();
    mode(&h, false);
    sky.picture = None;
    assign(&mut h, &sky);
    mode(&h, true);
    reopen(&h, &dir.path().join("physical.vscene"), &sky);
    undo(&mut h);
    mode(&h, false);
    assert!(h.state_mut().session.redo());
    h.run();
    mode(&h, true);
    let before = undo_count(&h);
    h.run();
    assert_eq!(undo_count(&h), before);
    type_number(&mut h, "Skybox Intensity", "2");
    assert_eq!(number(&h, "Skybox Intensity"), 2.);
    assert_eq!(number(&h, "Directional Light Intensity"), SUN_LUX);
    assert_eq!(number(&h, "Camera Exposure EV100"), 15.);
}

#[test]
fn req_editor_288_tab_leaves_physical_sky_without_visiting_picture_settings() {
    let dir = TempDir::new().expect("dir");
    let mut h = new_scene_shell(&dir);
    h.get_by_label("Skybox Intensity").focus();
    h.run();
    assert!(h
        .get_by_label("Skybox Intensity")
        .accesskit_node()
        .is_focused());
    for _ in 0..10 {
        h.key_press(egui::Key::Tab);
        h.run();
        mode(&h, true);
        if h.get_by_label("Sun Elevation")
            .accesskit_node()
            .is_focused()
        {
            return;
        }
    }
    panic!("Tab did not reach Sun Elevation");
}
