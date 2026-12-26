//! How evenly bounced light changes (REQ-RND-105) and what temporal smoothing keeps (REQ-RND-021),
//! in the Environment pane.

use super::*;
use vibe_renderer::{SceneBouncedLight, SceneSmoothing};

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
    type_number(&mut harness, rounds, "15");
    let light = &entity(&harness, ENVIRONMENT_ENTITY).components["SceneBouncedLight"];
    let light: SceneBouncedLight = serde_json::from_value(light.as_json().clone()).expect("read");
    assert_eq!((light.largest_step, light.rounds_before_picture), (0.5, 15));
    undo(&mut harness);
    assert_eq!(number(&harness, rounds), 40.0);
}

// A value that the game cannot read would lose the whole setting.
#[test]
fn req_rnd_105_the_pane_takes_only_numbers_that_the_game_reads() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Bounced Light");
    let step = "Scene Bounced Light Largest Step";
    let rounds = "Scene Bounced Light Rounds Before Picture";
    for (label, typed, kept) in [
        (step, "-1", 0.0),
        (step, "1000", 255.0),
        (rounds, "-1", 0.0),
        (rounds, "1e10", 400.0),
    ] {
        type_number(&mut harness, label, typed);
        assert_eq!(number(&harness, label), kept, "{label}: {typed}");
        let light = &entity(&harness, ENVIRONMENT_ENTITY).components["SceneBouncedLight"];
        serde_json::from_value::<SceneBouncedLight>(light.as_json().clone()).expect("read");
    }
}

// Criterion 12
#[test]
fn req_rnd_021_keeping_thin_things_is_a_setting_of_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);
    click(&mut harness, "Add Smoothing");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    let kept = |harness: &Shell| {
        let data = &entity(harness, ENVIRONMENT_ENTITY).components["SceneSmoothing"];
        let read: SceneSmoothing = serde_json::from_value(data.as_json().clone()).expect("read");
        read.keep_thin_things
    };
    assert!(kept(&harness), "a new setting changes nothing");
    click(&mut harness, "Scene Smoothing Keep Thin Things");
    assert!(!kept(&harness));
    undo(&mut harness);
    assert!(kept(&harness));
}
