//! REQ-EDITOR-014: component values are changed in the Inspector.

use egui_kittest::kittest::Queryable;
use serde_json::json;
use tempfile::TempDir;

use super::{
    drag_sideways, entity, shell, type_into_number, type_into_text, undo_count, value, Shell,
};

#[test]
fn req_editor_014_a_flag_and_a_number_change_one_value() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let light = |harness: &Shell| entity(harness, "Crate").components["Light"].0.clone();

    harness.get_by_label("Light cast_shadows").click();
    harness.run();
    assert_eq!(light(&harness)["cast_shadows"], json!(false));

    type_into_number(&mut harness, "Light intensity", "2.25", egui::Key::Enter);
    assert_eq!(light(&harness)["intensity"], json!(2.25));
    assert_eq!(light(&harness)["kind"], json!("point"));
    assert_eq!(
        entity(&harness, "Crate").components["Health"].0,
        json!({ "max": 100 })
    );

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(light(&harness)["intensity"], json!(1.5));
    assert_eq!(light(&harness)["cast_shadows"], json!(false));
}

#[test]
fn req_editor_014_a_whole_number_stays_whole_and_a_drag_is_one_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    drag_sideways(&mut harness, "Health max", 40.0);
    let max = entity(&harness, "Crate").components["Health"].0["max"].clone();
    assert!(max.is_i64(), "{max}");
    assert!(max.as_i64() > Some(100), "{max}");
    assert_eq!(undo_count(&harness), steps + 1);

    drag_sideways(&mut harness, "Light color 2", 30.0);
    let color = entity(&harness, "Crate").components["Light"].0["color"].clone();
    assert_eq!(color[0], json!(1.0));
    assert!(color[1].as_f64() > Some(0.5), "{color}");
    assert_eq!(undo_count(&harness), steps + 2);
}

#[test]
fn req_editor_014_a_text_is_applied_on_enter_and_kept_on_escape() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let kind = |harness: &Shell| entity(harness, "Crate").components["Light"].0["kind"].clone();

    type_into_text(&mut harness, "Light kind", "spot", egui::Key::Escape);
    assert_eq!(kind(&harness), json!("point"));

    type_into_text(&mut harness, "Light kind", "spot", egui::Key::Enter);
    assert_eq!(kind(&harness), json!("spot"));

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(kind(&harness), json!("point"));
    assert_eq!(value(&harness, "Light kind"), "point");
}
