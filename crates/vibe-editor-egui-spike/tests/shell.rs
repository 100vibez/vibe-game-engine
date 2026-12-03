//! Headless tests of the editor shell: no window, widgets found by name.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use vibe_editor_egui_spike::shell::EditorShell;

fn harness() -> Harness<'static, EditorShell> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::with_demo_scene(),
        )
}

#[test]
fn clicking_a_hierarchy_row_selects_the_entity() {
    let mut harness = harness();
    harness.run();
    assert!(harness.state().scene.selection().is_empty());
    harness.get_by_label("Nothing selected");

    harness.get_by_label("Sphere").click();
    harness.run();

    let shell = harness.state();
    let selected = shell.scene.selection()[0];
    let entity = shell
        .scene
        .document()
        .get_entity(selected)
        .expect("selected entity exists");
    assert_eq!(entity.name, "Sphere");
    harness.get_by_label("Selected: Sphere");
}

#[test]
fn create_from_the_menu_then_undo() {
    let mut harness = harness();
    harness.run();
    assert_eq!(harness.state().scene.document().entity_count(), 3);

    harness.get_by_label("Entity").click();
    harness.run();
    harness.get_by_label("Create Empty").click();
    harness.run();
    assert_eq!(harness.state().scene.document().entity_count(), 4);
    assert!(harness.state().scene.is_dirty());

    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().scene.document().entity_count(), 3);
}

#[test]
fn delete_from_the_inspector_removes_the_row() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("Sphere").click();
    harness.run();
    harness.get_by_label("Delete Entity").click();
    harness.run();

    assert!(harness.query_by_label("Sphere").is_none());
    assert_eq!(harness.state().scene.document().entity_count(), 2);
}

#[test]
fn default_layout_matches_the_snapshot() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .wgpu()
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::with_demo_scene(),
        );
    harness.run();
    harness.get_by_label("Cube").click();
    harness.run();
    harness.snapshot("default_layout");
}
