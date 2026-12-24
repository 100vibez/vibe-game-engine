//! The colour grading of a scene in the Environment pane (REQ-RND-098).

use super::*;
use vibe_renderer::SceneGrade;

fn grading(harness: &Shell) -> SceneGrade {
    let data = &entity(harness, ENVIRONMENT_ENTITY).components["SceneGrade"];
    serde_json::from_value(data.as_json().clone()).expect("read")
}

// REQ-RND-098, criterion 7
#[test]
fn req_rnd_098_the_values_show_in_the_editor_and_survive_saving_and_loading() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    let steps = undo_count(&harness);

    click(&mut harness, "Add Color Grading");
    assert_eq!(undo_count(&harness), steps + 1, "one undo step");
    assert_eq!(grading(&harness), SceneGrade::default());
    assert_eq!(number(&harness, "Scene Grade Temperature"), 6500.0);
    type_number(&mut harness, "Scene Grade Temperature", "3000");
    type_number(&mut harness, "Scene Grade Tint", "-12");
    type_number(&mut harness, "Scene Grade Contrast", "1.1");
    // A number that is typed may be beyond the slider.
    type_number(&mut harness, "Scene Grade Saturation", "2.5");
    assert_eq!(undo_count(&harness), steps + 5);

    let file = dir.path().join("graded.vscene");
    let session = &harness.state().session;
    let scene = session.active_document().expect("a scene");
    scene.save(&file).expect("saved");
    let mut loaded = super::session(&dir);
    assert!(loaded.open_scene(&file));
    let scene = loaded.active_document().expect("the scene");
    let carrier = scene.entities.iter().find(|e| e.name == ENVIRONMENT_ENTITY);
    let grade = &carrier.expect("the entity").components["SceneGrade"];
    let grade: SceneGrade = serde_json::from_value(grade.as_json().clone()).expect("read");
    let expected = SceneGrade {
        temperature: 3000.0,
        tint: -12.0,
        contrast: 1.1,
        saturation: 2.5,
        ..SceneGrade::default()
    };
    assert_eq!(grade, expected);

    undo(&mut harness);
    assert_eq!(grading(&harness).saturation, 1.0);
}

// REQ-RND-098, criterion 7
#[test]
fn req_rnd_098_a_drag_of_the_temperature_slider_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Color Grading");
    let steps = undo_count(&harness);
    let slider = harness.get_by_label("Temperature slider");
    slider.scroll_to_me();
    harness.run();
    let rect = harness.get_by_label("Temperature slider").rect();
    let at = |part: f32| egui::pos2(rect.left() + rect.width() * part, rect.center().y);
    harness.drag_at(at(0.5));
    harness.run();
    harness.hover_at(at(0.3));
    harness.run();
    harness.hover_at(at(0.0));
    harness.run();
    harness.drop_at(at(0.0));
    harness.run();
    assert_eq!(grading(&harness).temperature, 2000.0, "the blue end");
    assert_eq!(undo_count(&harness), steps + 1);
    undo(&mut harness);
    assert_eq!(grading(&harness).temperature, 6500.0);
}

// REQ-RND-098, criterion 7
#[test]
fn req_rnd_098_another_setting_joins_the_entity_of_the_grading() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = new_scene_shell(&dir);
    click(&mut harness, "Add Color Grading");
    click(&mut harness, "Add Fog");
    let environment = entity(&harness, ENVIRONMENT_ENTITY);
    assert!(environment.has_component("SceneGrade"));
    assert!(environment.has_component("FogSettings"));
}

#[test]
fn req_rnd_098_the_rows_of_the_grading_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = super::session(&dir);
    session.new_daylight_scene();
    let mut harness = shell(session, true);
    click(&mut harness, "Add Color Grading");
    harness.get_by_label("Highlights").scroll_to_me();
    harness.run();
    harness.snapshot("environment_color_grading");
}
