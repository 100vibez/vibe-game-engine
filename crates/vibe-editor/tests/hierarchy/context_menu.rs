//! REQ-EDITOR-010: the context menu of the Hierarchy pane.

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use super::{click, names, parent_name, right_click, selected_names, shell};
use crate::support::copied_text;

#[test]
fn req_editor_010_the_menu_acts_on_the_row_under_the_pointer() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");

    right_click(&mut harness, "Sphere");
    assert_eq!(selected_names(&harness), ["Sphere"]);
    click(&mut harness, "Delete");

    assert_eq!(names(&harness), ["Cube", "Wheel", "Light"]);
    assert!(selected_names(&harness).is_empty());
}

#[test]
fn req_editor_010_a_right_click_on_a_selected_row_keeps_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Sphere");
    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();

    right_click(&mut harness, "Light");
    assert_eq!(selected_names(&harness), ["Sphere", "Light"]);
    click(&mut harness, "Delete");

    assert_eq!(names(&harness), ["Cube", "Wheel"]);
}

#[test]
fn req_editor_010_copy_paste_and_duplicate() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    assert!(harness.get_by_label("Paste").accesskit_node().is_disabled());
    click(&mut harness, "Copy");

    right_click(&mut harness, "Light");
    click(&mut harness, "Paste");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("Sphere (Copy)")
    );
    assert_eq!(selected_names(&harness), ["Sphere (Copy)"]);

    right_click(&mut harness, "Light");
    click(&mut harness, "Duplicate");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("Light (Copy)")
    );
}

#[test]
fn req_editor_010_copy_also_puts_the_names_on_the_system_clipboard() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    right_click(&mut harness, "Sphere");
    harness.get_by_label("Copy").click();
    harness.step();
    assert_eq!(copied_text(&harness).as_deref(), Some("Sphere"));
}

#[test]
fn req_scene_013_create_plane_from_the_menu_adds_a_mesh_and_a_material() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    click(&mut harness, "Create");
    click(&mut harness, "Plane");

    let document = harness
        .state()
        .session
        .active_document()
        .expect("a scene is active");
    let created = document.entities.last().expect("an entity was created");
    assert_eq!(created.name, "Plane");
    assert!(created.components.contains_key("Mesh"));
    assert!(created.components.contains_key("Material"));
}

#[test]
fn req_editor_010_create_from_the_menu_of_a_row_and_of_the_empty_area() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    click(&mut harness, "Create");
    click(&mut harness, "Plane");
    assert_eq!(names(&harness).last().map(String::as_str), Some("Plane"));
    assert_eq!(parent_name(&harness, "Plane"), None);

    let below = harness.get_by_label("Plane").rect().center() + egui::vec2(0.0, 200.0);
    harness.hover_at(below);
    harness.event(egui::Event::PointerButton {
        pos: below,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: below,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness.query_by_label("Delete").is_none());
    assert!(harness.query_by_label("Rename").is_none());
    click(&mut harness, "Create");
    click(&mut harness, "Empty Entity");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("New Entity")
    );
}

/// Clicks the item `name` of the open Create menu. The rows of the tree have names of
/// shapes too, and are shown selected or not; a menu item is neither.
fn click_create_item(harness: &mut super::Shell, name: &str) {
    harness
        .get_by(|node| node.label().as_deref() == Some(name) && node.toggled().is_none())
        .click();
    harness.run();
}

#[test]
fn req_editor_010_create_cube_and_create_sphere_add_a_root_named_after_the_shape() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    let before = names(&harness).len();

    for shape in ["Cube", "Sphere"] {
        right_click(&mut harness, "Wheel");
        click(&mut harness, "Create");
        click_create_item(&mut harness, shape);

        let document = harness.state().session.active_document().expect("scene");
        let created = document.entities.last().expect("an entity was created");
        assert_eq!(created.name, shape);
        assert_eq!(created.parent, None, "{shape} is a root");
        assert!(
            created.components.contains_key("Mesh"),
            "{shape} has a mesh"
        );
    }
    assert_eq!(names(&harness).len(), before + 2);
}
