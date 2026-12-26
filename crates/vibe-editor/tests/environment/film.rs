//! The film grain and the vignette of a scene in the Environment pane (REQ-RND-101).

use super::*;
use vibe_renderer::{SceneDithering, SceneFilm, SceneSharpening};
use vibe_scene::EntityData;

fn film(entity: &EntityData) -> SceneFilm {
    let data = &entity.components["SceneFilm"];
    serde_json::from_value(data.as_json().clone()).expect("read")
}

// REQ-RND-101, criterion 8
#[test]
fn req_rnd_101_the_values_show_in_the_editor_and_survive_saving_and_loading() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);
    click(&mut harness, "Add Film Grain and Vignette");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    let shown = |harness: &Shell| film(&entity(harness, ENVIRONMENT_ENTITY));
    assert_eq!(shown(&harness), SceneFilm::default());
    assert_eq!(number(&harness, "Scene Film Grain Size"), 1.0);
    type_number(&mut harness, "Scene Film Grain", "0.15");
    type_number(&mut harness, "Scene Film Grain Size", "1.5");
    type_number(&mut harness, "Scene Film Vignette", "0.3");
    assert_eq!(undo_count(&harness), steps + 4);

    let file = dir.path().join("film.vscene");
    let session = &harness.state().session;
    let scene = session.active_document().expect("a scene");
    scene.save(&file).expect("saved");
    let mut loaded = super::session(&dir);
    assert!(loaded.open_scene(&file));
    let scene = loaded.active_document().expect("the scene");
    let carrier = scene.entities.iter().find(|e| e.name == ENVIRONMENT_ENTITY);
    let expected = SceneFilm {
        grain: 0.15,
        grain_size: 1.5,
        vignette: 0.3,
        ..SceneFilm::default()
    };
    assert_eq!(film(carrier.expect("the entity")), expected);

    undo(&mut harness);
    assert_eq!(shown(&harness).vignette, 0.0);
}

// REQ-RND-108, criterion 10
#[test]
fn req_rnd_108_a_scene_chooses_its_noise_before_the_rounding_in_the_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Film Grain and Vignette");
    let shown = |harness: &Shell| film(&entity(harness, ENVIRONMENT_ENTITY)).dithering;
    assert_eq!(shown(&harness), SceneDithering::AsProject);
    let steps = undo_count(&harness);
    let named = "Scene Film Dithering";
    let items = [
        ("New each frame", SceneDithering::NewEachFrame),
        ("Off", SceneDithering::Off),
        ("Still", SceneDithering::Still),
    ];
    for (item, noise) in items {
        harness.get_by_label(named).scroll_to_me();
        harness.run();
        harness.get_by_label(named).click();
        harness.run();
        harness.get_by_label(item).click();
        harness.run();
        assert_eq!(shown(&harness), noise, "{item}");
    }
    assert_eq!(undo_count(&harness), steps + 3, "one undo step for each");
    undo(&mut harness);
    undo(&mut harness);
    undo(&mut harness);
    assert_eq!(shown(&harness), SceneDithering::AsProject);
    assert_eq!(
        harness.get_by_label(named).value().as_deref(),
        Some("As the project")
    );
}

// REQ-RND-135, criterion 7
#[test]
fn req_rnd_135_a_scene_gets_a_sharpness_of_its_own_in_the_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Film Grain and Vignette");
    let shown = |harness: &Shell| film(&entity(harness, ENVIRONMENT_ENTITY));
    let number = "Scene Film Sharpness";
    assert!(harness.query_by_label(number).is_none(), "nothing to set");
    let steps = undo_count(&harness);
    harness.get_by_label("Scene Film Sharpening").scroll_to_me();
    harness.run();
    click(&mut harness, "Scene Film Sharpening");
    click(&mut harness, "Own");
    assert_eq!(shown(&harness).sharpening, SceneSharpening::Own);
    type_number(&mut harness, number, "0.5");
    assert_eq!(shown(&harness).sharpness, 0.5);
    assert_eq!(undo_count(&harness), steps + 2, "one undo step for each");
    undo(&mut harness);
    undo(&mut harness);
    assert_eq!(shown(&harness), SceneFilm::default());
}

// REQ-RND-101, criterion 8
#[test]
fn req_rnd_101_the_rows_of_the_film_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = super::session(&dir);
    session.new_daylight_scene();
    let mut harness = shell(session, true);
    click(&mut harness, "Add Film Grain and Vignette");
    type_number(&mut harness, "Scene Film Grain", "0.15");
    type_number(&mut harness, "Scene Film Vignette", "0.3");
    harness.get_by_label("Vignette").scroll_to_me();
    harness.run();
    harness.snapshot("environment_film");
}
