//! The bloom of a scene in the Environment pane (REQ-RND-097).

use super::*;
use vibe_renderer::SceneBloom;

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_strength_and_width_show_in_the_editor_and_survive_saving_and_loading() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);

    click(&mut harness, "Add Bloom");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    assert_eq!(number(&harness, "Scene Bloom Strength"), 20.0);
    assert_eq!(number(&harness, "Scene Bloom Width"), 4.5);
    type_number(&mut harness, "Scene Bloom Strength", "7.5");
    type_number(&mut harness, "Scene Bloom Width", "12");

    let file = dir.path().join("glow.vscene");
    let session = &harness.state().session;
    let scene = session.active_document().expect("a scene");
    scene.save(&file).expect("saved");
    let mut loaded = super::session(&dir);
    assert!(loaded.open_scene(&file));
    let scene = loaded.active_document().expect("the scene");
    let carrier = scene.entities.iter().find(|e| e.name == ENVIRONMENT_ENTITY);
    let bloom = &carrier.expect("the entity").components["SceneBloom"];
    let bloom: SceneBloom = serde_json::from_value(bloom.as_json().clone()).expect("read");
    assert_eq!((bloom.strength, bloom.width), (7.5, 12.0));
}

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_bloom_joins_the_settings_that_the_scene_has() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Bloom");
    click(&mut harness, "Add Fog");
    let environment = entity(&harness, ENVIRONMENT_ENTITY);
    assert!(environment.has_component("SceneBloom"));
    assert!(environment.has_component("FogSettings"));
}
