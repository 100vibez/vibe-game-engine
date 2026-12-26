//! REQ-EDITOR-300: New Folder in the Assets pane.

use egui::accesskit::Role;
use egui::{Key, PointerButton};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};

use super::{
    click_at, empty_space, has_tile, is_shown_selected, session, shell, tile, toolbar_button,
    tree_row, Shell, SIZE,
};

/// Chooses New Folder in the menu that is open.
fn choose(harness: &mut Shell) {
    harness.get_by_label("New Folder...").click();
    harness.run();
}

/// Opens the dialog from the empty space of the content folder.
fn ask_in_content(harness: &mut Shell) {
    let pos = empty_space(harness);
    click_at(harness, pos, PointerButton::Secondary);
    choose(harness);
}

fn type_name(harness: &mut Shell, name: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, "Folder name")
        .type_text(name);
    harness.run();
}

fn proposed(harness: &Shell) -> String {
    let field = harness.get_by_role_and_label(Role::TextInput, "Folder name");
    field.value().unwrap_or_default()
}

fn create(harness: &mut Shell) {
    let button = harness.get_by_role_and_label(Role::Button, "Create");
    button.click();
    harness.run();
}

fn is_dialog_open(harness: &Shell) -> bool {
    let field = harness.query_by_role_and_label(Role::TextInput, "Folder name");
    field.is_some()
}

/// Criteria 1, 2 and 7, from the empty space: the folder is made in the folder shown, and is
/// then selected in the tree and shown, empty.
#[test]
fn req_editor_300_the_menu_of_the_empty_space_makes_a_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    ask_in_content(&mut harness);
    harness.get_by_label("It will be made in Content.");
    assert_eq!(proposed(&harness), "New Folder");
    // The proposed name is selected, so typing replaces it.
    type_name(&mut harness, "Sounds");
    create(&mut harness);

    assert!(content.join("Sounds").is_dir());
    assert!(!is_dialog_open(&harness));
    harness.get_by_label("Content / Sounds");
    harness.get_by_label("This folder is empty");
    assert!(is_shown_selected(&tree_row(&harness, "Sounds")));
}

/// Criteria 1 and 2, from a tile: Enter takes the proposed name, and a second folder right
/// after the first gets the next name that is free.
#[test]
fn req_editor_300_a_second_folder_gets_the_next_name() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    for name in ["New Folder", "New Folder 2"] {
        tree_row(&harness, "Content").click();
        harness.run();
        tile(&harness, "Models").click_secondary();
        harness.run();
        choose(&mut harness);
        harness.get_by_label("It will be made in Content/Models.");
        assert_eq!(proposed(&harness), name);
        harness.key_press(Key::Enter);
        harness.run();
        assert!(content.join("Models").join(name).is_dir());
        assert!(is_shown_selected(&tree_row(&harness, name)));
    }
}

/// Criterion 1, from the tree, whose folder need not be the one shown, and from the list.
#[test]
fn req_editor_300_the_tree_and_the_list_have_the_menu() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    tree_row(&harness, "Textures").click_secondary();
    harness.run();
    harness.get_by_label("Copy Path");
    choose(&mut harness);
    harness.get_by_label("It will be made in Content/Textures.");
    type_name(&mut harness, "Floors");
    create(&mut harness);
    assert!(content.join("Textures/Floors").is_dir());

    tree_row(&harness, "Content").click();
    harness.run();
    toolbar_button(&harness, "List").click();
    harness.run();
    let row = harness.query_all_by_label("Scenes");
    let row = row.max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    row.expect("a row of the list").click_secondary();
    harness.run();
    choose(&mut harness);
    harness.get_by_label("It will be made in Content/Scenes.");
}

/// Criteria 2, 4 and 6: a name that cannot be says why, and Enter and Create do nothing with it.
/// Escape and Cancel make nothing.
#[test]
fn req_editor_300_a_name_that_cannot_be_says_why() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    let count = || std::fs::read_dir(&content).expect("the content").count();
    let before = count();
    ask_in_content(&mut harness);
    for (name, why) in [
        ("a?", "A name cannot have the character ?"),
        ("models", "Models exists already"),
    ] {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        harness.run();
        type_name(&mut harness, name);
        harness.get_by_label(why);
        let button = harness.get_by_role_and_label(Role::Button, "Create");
        assert!(button.accesskit_node().is_disabled(), "{name}");
        harness.key_press(Key::Enter);
        harness.run();
        harness.get_by_label(why);
    }
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    type_name(&mut harness, "Sounds");
    assert!(harness.query_by_label("Models exists already").is_none());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!is_dialog_open(&harness));

    ask_in_content(&mut harness);
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(!is_dialog_open(&harness));
    assert_eq!(count(), before);
}

/// Criteria 4 and 6: the name was taken while the dialog was open, which stays, with the reason.
#[test]
fn req_editor_300_a_name_taken_meanwhile_keeps_the_dialog() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    ask_in_content(&mut harness);
    type_name(&mut harness, "Sounds");
    std::fs::write(content.join("sounds"), "a file").expect("a file");
    create(&mut harness);
    harness.get_by_label("sounds exists already");
    assert!(is_dialog_open(&harness));

    std::fs::remove_file(content.join("sounds")).expect("removed");
    std::fs::remove_dir_all(content.join("Models")).expect("removed");
    harness.key_press(Key::Escape);
    harness.run();
    // The pane still shows a folder that is gone.
    tile(&harness, "Models").click_secondary();
    harness.run();
    choose(&mut harness);
    harness.get_by_label_contains("There is no folder");
    let button = harness.get_by_role_and_label(Role::Button, "Create");
    assert!(button.accesskit_node().is_disabled());
}

/// Criterion 7: a search would hide the new folder, so it ends.
#[test]
fn req_editor_300_the_new_folder_is_shown_after_a_search() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("brick");
    harness.run();
    assert!(has_tile(&harness, "brick.png"));
    tree_row(&harness, "Models").click_secondary();
    harness.run();
    choose(&mut harness);
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Content / Models / New Folder");
    harness.get_by_label("This folder is empty");
}

/// How the menu of a folder and the dialog look.
#[test]
fn req_editor_300_the_menu_and_the_dialog_match_the_snapshot() {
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
    tile(&harness, "Textures").click_secondary();
    harness.run();
    harness.snapshot("assets_folder_menu");
    choose(&mut harness);
    harness.remove_cursor();
    harness.run();
    harness.snapshot("assets_new_folder");
}
