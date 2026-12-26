//! How evenly bounced light changes, in the Environment pane (REQ-RND-105).

use super::*;
use vibe_renderer::SceneBouncedLight;

#[test]
fn req_rnd_105_the_largest_step_of_bounced_light_is_a_setting_of_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);
    click(&mut harness, "Add Bounced Light");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    let label = "Scene Bounced Light Largest Step";
    assert_eq!(number(&harness, label), 2.0);
    type_number(&mut harness, label, "0.5");
    let environment = entity(&harness, ENVIRONMENT_ENTITY);
    let light = environment.components["SceneBouncedLight"].as_json();
    let light: SceneBouncedLight = serde_json::from_value(light.clone()).expect("read");
    assert_eq!(light.largest_step, 0.5);
    let rounds = "Scene Bounced Light Rounds Before Picture";
    assert_eq!(number(&harness, rounds), 40.0);
}
