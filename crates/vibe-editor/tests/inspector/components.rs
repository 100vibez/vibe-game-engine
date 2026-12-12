//! REQ-EDITOR-014: component values are changed in the Inspector.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use tempfile::TempDir;
use vibe_scene::ComponentData;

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

#[test]
fn req_editor_014_a_text_is_applied_when_a_text_field_above_takes_the_focus() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let kind = |harness: &Shell| entity(harness, "Crate").components["Light"].0["kind"].clone();
    let steps = undo_count(&harness);

    harness.get_by_label("Light kind").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Light kind").type_text("spot");
    harness.run();
    harness.get_by_label("Name").click();
    harness.run();

    assert_eq!(kind(&harness), json!("spot"));
    assert_eq!(entity(&harness, "Crate").name, "Crate");
    assert_eq!(undo_count(&harness), steps + 1);
}

#[test]
fn req_editor_014_other_values_are_shown_as_text_that_cannot_be_changed() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let crate_id = super::id(&harness.state().session, "Crate");
    let components = &mut harness
        .state_mut()
        .session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(crate_id))
        .expect("Crate exists")
        .components;
    let tags = json!({ "names": ["a", "b"], "none": null, "extra": { "b": 2 } });
    components.insert("Tags".to_string(), ComponentData(tags));
    components.insert("Raw".to_string(), ComponentData(json!([1, "x"])));
    harness.run();
    let before = entity(&harness, "Crate").components.clone();
    let steps = undo_count(&harness);

    for shown in [r#"["a","b"]"#, "null", r#"{"b":2}"#, r#"[1,"x"]"#] {
        let node = harness.get_by_label(shown);
        assert_ne!(node.accesskit_node().role(), Role::TextInput, "{shown}");
        node.click();
        harness.run();
        harness.get_by_label(shown).type_text("changed");
        harness.key_press(egui::Key::Enter);
        harness.run();
    }
    for field in ["Tags names", "Tags none", "Tags extra", "Raw"] {
        let editable = harness
            .query_all_by_label(field)
            .any(|node| node.accesskit_node().role() == Role::TextInput);
        assert!(!editable, "{field} has a field");
    }
    assert_eq!(entity(&harness, "Crate").components, before);
    assert_eq!(undo_count(&harness), steps);
}
