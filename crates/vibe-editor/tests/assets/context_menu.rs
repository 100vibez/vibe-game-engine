//! REQ-EDITOR-020: the context menu of the Assets pane.

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::{click_at, count, empty_space, shell, tile, tree_row};

#[test]
fn req_editor_020_the_menu_of_a_scene_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    tree_row(&harness, "Scenes").click();
    harness.run();

    tile(&harness, "level.scene.json").click_secondary();
    harness.run();
    harness.get_by_label("Copy Path");
    harness.get_by_label("Show in File Manager");
    harness.get_by_label("Open").click();
    harness.run();

    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1);
    assert_eq!(
        session.selected_asset_path,
        Some(content.join("Scenes/level.scene.json")),
        "a right click selects the file"
    );
}

#[test]
fn req_editor_020_copy_path_puts_the_full_path_on_the_clipboard() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);

    tile(&harness, "notes.txt").click_secondary();
    harness.run();
    assert!(harness.query_by_label("Open").is_none(), "not a scene");
    harness.get_by_label("Copy Path").click();
    harness.step();

    let expected = content.join("notes.txt").display().to_string();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|command| *command == egui::OutputCommand::CopyText(expected.clone()));
    assert!(copied, "the path is copied");
}

#[test]
fn req_editor_020_the_menu_of_a_folder_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);

    tile(&harness, "Models").click_secondary();
    harness.run();
    harness.get_by_label("Open").click();
    harness.run();

    harness.get_by_label("Content / Models");
    tile(&harness, "robot.glb");
}

#[test]
fn req_editor_020_the_menu_of_empty_space_refreshes() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    std::fs::write(content.join("added.txt"), b"").expect("file");

    let pos = empty_space(&harness);
    click_at(&mut harness, pos, egui::PointerButton::Secondary);
    harness.get_by_label("Show in File Manager");
    assert!(harness.query_by_label("Copy Path").is_none());
    // The toolbar button and, lower, the menu item.
    assert_eq!(count(&harness, "Refresh"), 2);
    tree_row(&harness, "Refresh").click();
    harness.run();

    tile(&harness, "added.txt");
}
