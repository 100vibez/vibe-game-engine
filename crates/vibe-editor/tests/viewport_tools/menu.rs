//! REQ-EDITOR-053: the context menu of the viewport.

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use tempfile::TempDir;
use vibe_core::Transform;

use super::{harness, id, is_disabled, screen, selection, session, Shell};
use crate::support::copied_text;

/// A point of the viewport where no entity is drawn.
const EMPTY_SPACE: Vec3 = Vec3::new(-3.0, 0.0, 3.0);

/// Presses and releases the right button where `point` of the scene appears.
fn right_click_in_scene(harness: &mut Shell, point: Vec3) {
    let pos = screen(harness, point);
    right_click_at(harness, pos);
}

/// Presses and releases the right button at `pos` of the window.
pub(super) fn right_click_at(harness: &mut Shell, pos: egui::Pos2) {
    harness.hover_at(pos);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
}

fn choose(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

fn entity_names(harness: &Shell) -> Vec<String> {
    let document = harness.state().session.active_document().expect("scene");
    let entities = document.entities.iter();
    entities.map(|entity| entity.name.clone()).collect()
}

/// A shell with Cube at the origin and Far at x = 3, nothing selected.
fn shell_with_two_entities(dir: &TempDir) -> Shell {
    let entities = [
        ("Cube", Transform::IDENTITY),
        ("Far", Transform::from_xyz(3.0, 0.0, 0.0)),
    ];
    harness(session(dir, &entities))
}

#[test]
fn req_editor_053_a_right_click_on_an_entity_selects_it_and_offers_its_items() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_entities(&dir);
    right_click_in_scene(&mut harness, Vec3::ZERO);
    assert_eq!(selection(&harness), [id(&harness, "Cube")]);
    for item in ["Create", "Duplicate", "Copy", "Paste", "Delete"] {
        harness.get_by_label(item);
    }
    harness.get_by_label("Focus on Selection");
    harness.get_by_label("Reset Camera");
    assert!(is_disabled(&harness, "Paste"), "nothing was copied yet");

    choose(&mut harness, "Duplicate");
    assert!(harness.query_by_label("Reset Camera").is_none(), "closed");
    assert_eq!(entity_names(&harness).len(), 3);
}

#[test]
fn req_editor_053_a_right_click_keeps_a_selection_that_holds_the_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_entities(&dir);
    let both = vec![id(&harness, "Cube"), id(&harness, "Far")];
    harness.state_mut().session.set_selection(both.clone());
    harness.run();

    right_click_in_scene(&mut harness, Vec3::ZERO);
    assert_eq!(selection(&harness), both);
    choose(&mut harness, "Delete");
    assert!(entity_names(&harness).is_empty(), "both are deleted");
}

#[test]
fn req_editor_053_empty_space_offers_create_paste_and_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_entities(&dir);
    let cube = vec![id(&harness, "Cube")];
    harness.state_mut().session.set_selection(cube.clone());
    harness.state_mut().session.copy_selected();
    harness.run();

    right_click_in_scene(&mut harness, EMPTY_SPACE);
    assert_eq!(selection(&harness), cube, "the selection is kept");
    for item in ["Duplicate", "Copy", "Delete"] {
        assert!(harness.query_by_label(item).is_none(), "{item}");
    }
    choose(&mut harness, "Paste");
    assert_eq!(entity_names(&harness).len(), 3);

    right_click_in_scene(&mut harness, EMPTY_SPACE);
    choose(&mut harness, "Create");
    choose(&mut harness, "Sphere");
    assert!(entity_names(&harness).contains(&"Sphere".to_string()));
}

#[test]
fn req_editor_053_the_menu_focuses_and_resets_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_entities(&dir);
    let start = harness.state().session.camera.clone();

    right_click_in_scene(&mut harness, EMPTY_SPACE);
    assert!(is_disabled(&harness, "Focus on Selection"));
    harness.key_press(egui::Key::Escape);
    harness.run();

    right_click_in_scene(&mut harness, Vec3::new(3.0, 0.0, 0.0));
    choose(&mut harness, "Focus on Selection");
    let focused = harness.state().session.camera.clone();
    assert!(focused.target.distance(Vec3::new(3.0, 0.0, 0.0)) < 0.01);

    // The camera moved: a corner of the pane, where the focused entity is not.
    let corner = harness.state().viewport.rect.left_bottom() + egui::vec2(20.0, -20.0);
    right_click_at(&mut harness, corner);
    choose(&mut harness, "Reset Camera");
    let camera = &harness.state().session.camera;
    assert_eq!(camera.target, start.target);
    assert_eq!(camera.distance, start.distance);
}

#[test]
fn req_editor_053_play_mode_and_no_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_two_entities(&dir);
    assert!(harness.state_mut().session.play());
    harness.run();
    right_click_in_scene(&mut harness, Vec3::ZERO);
    for item in ["Duplicate", "Paste", "Delete"] {
        assert!(is_disabled(&harness, item), "{item}");
    }
    assert!(!is_disabled(&harness, "Copy"));
    assert!(!is_disabled(&harness, "Reset Camera"));

    let empty =
        vibe_editor::session::EditorSession::with_preferences_path(dir.path().join("empty.json"));
    let mut harness = super::harness(empty);
    let pos = harness.state().viewport.rect.center();
    right_click_at(&mut harness, pos);
    assert!(harness.query_by_label("Reset Camera").is_none());
}

/// A shell with Box at the origin and Far at x = 3: no entity has the name of a kind that
/// Create offers.
fn shell_with_box(dir: &TempDir) -> Shell {
    let entities = [
        ("Box", Transform::IDENTITY),
        ("Far", Transform::from_xyz(3.0, 0.0, 0.0)),
    ];
    harness(session(dir, &entities))
}

/// The name of the last entity of the scene and whether it has a mesh.
fn last_entity(harness: &Shell) -> (String, bool) {
    let document = harness.state().session.active_document().expect("scene");
    let entity = document.entities.last().expect("an entity");
    (entity.name.clone(), entity.components.contains_key("Mesh"))
}

#[test]
fn req_editor_053_create_offers_each_kind_and_copy_copies() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_box(&dir);
    for (item, name, mesh) in [
        ("Empty Entity", "New Entity", false),
        ("Cube", "Cube", true),
        ("Plane", "Plane", true),
    ] {
        right_click_in_scene(&mut harness, EMPTY_SPACE);
        choose(&mut harness, "Create");
        choose(&mut harness, item);
        assert_eq!(last_entity(&harness), (name.to_string(), mesh), "{item}");
    }
    assert_eq!(entity_names(&harness).len(), 5);

    right_click_in_scene(&mut harness, Vec3::new(3.0, 0.0, 0.0));
    choose(&mut harness, "Copy");
    let copied = harness.state().session.clipboard().iter();
    let copied: Vec<&str> = copied.map(|entity| entity.name.as_str()).collect();
    assert_eq!(copied, ["Far"]);
}

#[test]
fn req_editor_053_copy_puts_the_names_on_the_system_clipboard() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_box(&dir);
    right_click_in_scene(&mut harness, Vec3::new(3.0, 0.0, 0.0));
    harness.get_by_label("Copy").click();
    harness.step();
    assert_eq!(copied_text(&harness).as_deref(), Some("Far"));
}

#[test]
fn req_editor_053_create_is_disabled_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_box(&dir);
    assert!(harness.state_mut().session.play());
    harness.run();
    right_click_in_scene(&mut harness, EMPTY_SPACE);
    choose(&mut harness, "Create");
    for item in ["Empty Entity", "Cube", "Plane", "Sphere"] {
        assert!(is_disabled(&harness, item), "{item}");
    }
    choose(&mut harness, "Sphere");
    assert_eq!(entity_names(&harness), ["Box", "Far"]);
}
