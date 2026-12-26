//! REQ-EDITOR-301: Duplicate in the Assets pane.

use std::time::Instant;

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};

use super::{has_tile, session, shell, tile, tree_row, Shell, SIZE, THUMBNAIL_TIMEOUT};

/// Runs frames until the pane shows the tile `name`.
fn wait_for_tile(harness: &mut Shell, name: &str) {
    let start = Instant::now();
    while !has_tile(harness, name) {
        assert!(start.elapsed() < THUMBNAIL_TIMEOUT, "no tile {name}");
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.step();
    }
}

/// Draws some frames. The Inspector may still read the file that is selected, so the pane does
/// not come to rest.
fn draw(harness: &mut Shell) {
    harness.run_steps(6);
}

fn show_textures(harness: &mut Shell) {
    tree_row(harness, "Textures").click();
    harness.run();
}

/// Criteria 1 and 9: the menu makes the copy, which is selected. A folder and a file that is no
/// asset do not have the item.
#[test]
fn req_editor_301_the_menu_duplicates_an_asset() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    for name in ["Models", "notes.txt"] {
        tile(&harness, name).click_secondary();
        harness.run();
        assert!(harness.query_by_label_contains("Duplicate").is_none());
        harness.key_press(Key::Escape);
        harness.run();
    }
    show_textures(&mut harness);
    tile(&harness, "brick.png").click_secondary();
    draw(&mut harness);
    harness.get_by_label_contains("Duplicate").click();
    draw(&mut harness);
    wait_for_tile(&mut harness, "brick 2.png");
    let copy = content.join("Textures/brick 2.png");
    assert!(copy.is_file());
    assert_eq!(harness.state().session.selected_asset_path, Some(copy));
}

/// Criterion 1: the key duplicates what is selected, an asset or an entity.
#[test]
fn req_editor_301_the_key_duplicates_what_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    let session = &mut harness.state_mut().session;
    session.new_scene();
    session.create_entity("Cube");
    session.select_all();
    let entities = |harness: &Shell| super::scene_names(harness).len();
    let before = entities(&harness);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::D);
    harness.run();
    assert_eq!(entities(&harness), before + 1);

    show_textures(&mut harness);
    tile(&harness, "brick.png").click();
    draw(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::D);
    draw(&mut harness);
    wait_for_tile(&mut harness, "brick 2.png");
    assert_eq!(entities(&harness), before + 1, "no entity more");
    assert!(content.join("Textures/brick 2.png").is_file());
}

/// Criterion 9: a search that finds the copy stays, and one that would hide it ends.
#[test]
fn req_editor_301_the_copy_is_shown_in_a_search() {
    use egui::accesskit::Role;
    for (search, stays) in [("brick", true), ("brick.png", false)] {
        let dir = TempDir::new().expect("temp dir");
        let (mut harness, _) = shell(&dir);
        harness.get_by_role(Role::TextInput).focus();
        harness.run();
        harness.get_by_role(Role::TextInput).type_text(search);
        harness.run();
        tile(&harness, "brick.png").click_secondary();
        draw(&mut harness);
        harness.get_by_label_contains("Duplicate").click();
        draw(&mut harness);
        wait_for_tile(&mut harness, "brick 2.png");
        let folder = harness.query_by_label("Content / Textures");
        assert_eq!(folder.is_none(), stays, "{search}");
    }
}

/// How the menu of an asset looks.
#[test]
fn req_editor_301_the_menu_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session(&dir);
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    show_textures(&mut harness);
    super::wait_for_thumbnail(&mut harness, "brick.png");
    tile(&harness, "brick.png").click_secondary();
    draw(&mut harness);
    super::inspection::wait(&mut harness, "Preview of brick.png");
    harness.run();
    harness.snapshot("assets_asset_menu");
}
