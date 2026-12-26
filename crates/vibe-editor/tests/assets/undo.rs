//! REQ-EDITOR-304: Undo follows the pane that was used last.

use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::{click_at, count, empty_space, has_tile, scene_names, shell, tile, Shell};

/// Shows the Edit menu, checks its items and closes it.
fn edit_menu_has(harness: &mut Shell, items: [&str; 2]) {
    harness.get_by_label("Edit").click();
    harness.run();
    for item in items {
        assert_eq!(count(harness, item), 1, "{item}");
    }
    harness.key_press(Key::Escape);
    harness.run();
}

fn press(harness: &mut Shell, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn make_folder(harness: &mut Shell) {
    let pos = empty_space(harness);
    click_at(harness, pos, PointerButton::Secondary);
    harness.get_by_label("New Folder...").click();
    harness.run();
    harness.get_by_label("Create").click();
    harness.run();
    harness.get_by_label("Content / New Folder");
}

/// Criteria 6 and 7.
#[test]
fn req_editor_304_undo_follows_the_pane_that_was_used_last() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    let session = &mut harness.state_mut().session;
    session.new_scene();
    session.create_entity("Cube");
    harness.run();
    edit_menu_has(&mut harness, ["Undo Create entity 'Cube'", "Redo"]);

    make_folder(&mut harness);
    edit_menu_has(&mut harness, ["Undo New Folder New Folder", "Redo"]);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert!(!has_tile(&harness, "New Folder") && has_tile(&harness, "notes.txt"));
    assert_eq!(scene_names(&harness), ["Cube"], "the scene stays");
    edit_menu_has(&mut harness, ["Undo", "Redo New Folder New Folder"]);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(scene_names(&harness), ["Cube"], "no file step is left");
    press(&mut harness, Modifiers::COMMAND, Key::Y);
    assert!(has_tile(&harness, "New Folder"));

    harness.get_by_label("Cube").click();
    harness.run();
    edit_menu_has(&mut harness, ["Undo Create entity 'Cube'", "Redo"]);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert!(scene_names(&harness).is_empty());
    assert!(has_tile(&harness, "New Folder"), "the files stay");

    // An entity made from the menu is a step of the scene, also after a click on a file.
    tile(&harness, "notes.txt").click();
    harness.run();
    crate::support::click_menu(&mut harness, "Entity", "Create Empty");
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert!(scene_names(&harness).is_empty());
    assert!(has_tile(&harness, "New Folder"));
}

/// Criterion 6: what is dropped on the Viewport is for the scene, a click on a file is not.
#[test]
fn req_editor_304_a_drop_on_the_viewport_is_for_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    let session = &mut harness.state_mut().session;
    session.new_scene();
    session.create_entity("Cube");
    harness.run();
    let file = tile(&harness, "notes.txt").rect().center();
    click_at(&mut harness, file, PointerButton::Primary);
    edit_menu_has(&mut harness, ["Undo", "Redo"]);
    super::tree_row(&harness, "Scenes").click();
    harness.run();
    let scene = tile(&harness, "level.vscene").rect().center();
    let viewport = harness
        .state()
        .viewport
        .rect
        .expect("the Viewport")
        .center();
    super::moving::drag(&mut harness, scene, viewport);
    edit_menu_has(&mut harness, ["Undo Create entity 'Cube'", "Redo"]);
}
