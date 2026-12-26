//! REQ-EDITOR-276, criterion 10: Rename and Move in the Assets pane.

use egui::accesskit::Role;
use egui::{Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};

use super::{session, shell, tile, tree_row, Shell, SIZE};

/// Presses at `from`, moves to `to` in steps and lets go.
pub(super) fn drag(harness: &mut Shell, from: Pos2, to: Pos2) {
    press(harness, from, true);
    for step in 1..=4_u8 {
        harness.hover_at(from.lerp(to, f32::from(step) / 4.0));
        harness.step();
    }
    press(harness, to, false);
    harness.run();
}

fn press(harness: &mut Shell, pos: Pos2, pressed: bool) {
    harness.hover_at(pos);
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Takes out the model of the test project, which is no real one: a file that cannot be read may
/// name any other, so the editor would ask before each move.
fn without_the_broken_model(content: &std::path::Path) {
    std::fs::remove_file(content.join("Models/robot.glb")).expect("the model is there");
}

fn show_textures(harness: &mut Shell) {
    tree_row(harness, "Textures").click();
    harness.run();
}

fn type_name(harness: &mut Shell, name: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, "New name")
        .type_text(name);
    harness.run();
}

#[test]
fn req_editor_276_the_menu_renames_a_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    without_the_broken_model(&content);
    tile(&harness, "notes.txt").click_secondary();
    harness.run();
    assert!(
        harness.query_by_label_contains("Rename").is_none(),
        "no asset"
    );
    harness.key_press(Key::Escape);
    harness.run();

    show_textures(&mut harness);
    tile(&harness, "brick.png").click_secondary();
    harness.run();
    harness.get_by_label_contains("Rename...").click();
    harness.run();
    // The old name is selected, so typing replaces it. The ending stays.
    type_name(&mut harness, "clay");
    harness
        .get_by_role_and_label(Role::Button, "Rename")
        .click();
    harness.run();

    tile(&harness, "clay.png");
    let new = content.join("Textures/clay.png");
    assert!(new.is_file() && !content.join("Textures/brick.png").exists());
    assert_eq!(harness.state().session.selected_asset_path, Some(new));
}

/// F2 opens the dialog. A name that cannot be keeps it open with the reason, also after Enter,
/// and Escape leaves everything as it was.
#[test]
fn req_editor_276_a_name_that_cannot_be_says_why() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    std::fs::write(content.join("Textures/taken.png"), "a picture").expect("a file");
    show_textures(&mut harness);
    tile(&harness, "brick.png").click();
    harness.run();
    harness.key_press(Key::F2);
    harness.run();
    type_name(&mut harness, "a?");
    harness.get_by_label("A name cannot have the character ?");
    let rename = harness.get_by_role_and_label(Role::Button, "Rename");
    assert!(rename.accesskit_node().is_disabled());

    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    type_name(&mut harness, "taken");
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("taken.png exists already");

    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness
        .query_by_role_and_label(Role::TextInput, "New name")
        .is_none());
    assert!(content.join("Textures/brick.png").is_file());
}

/// A file dropped on a folder of the grid, of the tree and of the path over the grid.
#[test]
fn req_editor_276_a_file_dropped_on_a_folder_moves_there() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    without_the_broken_model(&content);
    show_textures(&mut harness);
    let centre = |harness: &Shell, name: &str| tile(harness, name).rect().center();

    let (from, to) = (centre(&harness, "brick.png"), centre(&harness, "Walls"));
    drag(&mut harness, from, to);
    assert!(content.join("Textures/Walls/brick.png").is_file());
    assert!(
        !super::has_tile(&harness, "brick.png"),
        "the folder shown stays"
    );

    tile(&harness, "Walls").click();
    harness.get_by_label("Expand Textures").click();
    harness.run();
    tree_row(&harness, "Walls").click();
    harness.run();
    let (from, to) = (
        centre(&harness, "brick.png"),
        tree_row(&harness, "Models").rect().center(),
    );
    drag(&mut harness, from, to);
    assert!(content.join("Models/brick.png").is_file());

    let crumbs = harness.query_all_by_role_and_label(Role::Link, "Textures");
    let to = crumbs.map(|crumb| crumb.rect().center()).next();
    let from = centre(&harness, "stone.png");
    drag(&mut harness, from, to.expect("the path over the grid"));
    assert!(content.join("Textures/stone.png").is_file());
    let selected = &harness.state().session.selected_asset_path;
    assert_eq!(*selected, None, "a drag selects nothing");
}

/// A scene that names the picture by its path is listed, and the person decides.
#[test]
fn req_editor_276_the_person_sees_what_names_the_file_by_its_path() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    let settings = "\npicture = \"Content/Textures/brick.png\"\n";
    std::fs::write(content.join("hero.vsheet"), settings).expect("a file");
    show_textures(&mut harness);
    let old = content.join("Textures/brick.png");
    for (answer, is_moved) in [("Cancel", false), ("Move", true)] {
        let from = tile(&harness, "brick.png").rect().center();
        let to = tile(&harness, "Walls").rect().center();
        drag(&mut harness, from, to);
        harness.get_by_label("Move brick.png?");
        harness.get_by_label("It will move to Content/Textures/Walls.");
        harness.get_by_label("hero.vsheet");
        harness.get_by_label("line 2");
        assert!(old.is_file(), "nothing moves before the answer");
        harness.get_by_role_and_label(Role::Button, answer).click();
        harness.run();
        assert_eq!(old.is_file(), !is_moved, "{answer}");
    }
    assert!(content.join("Textures/Walls/brick.png").is_file());
}

/// A file that cannot be read is not said to name the asset, only that it may.
#[test]
fn req_editor_276_a_file_that_cannot_be_read_is_listed_as_such() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    show_textures(&mut harness);
    let from = tile(&harness, "brick.png").rect().center();
    let to = tile(&harness, "Walls").rect().center();
    drag(&mut harness, from, to);
    harness.get_by_label("1 file cannot be read and may name it by its path:");
    harness.get_by_label("robot.glb");
}

/// A drop that is refused says why.
#[test]
fn req_editor_276_a_refused_drop_is_a_toast() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    std::fs::write(content.join("Textures/Walls/brick.png"), "another").expect("a file");
    show_textures(&mut harness);
    let from = tile(&harness, "brick.png").rect().center();
    let to = tile(&harness, "Walls").rect().center();
    drag(&mut harness, from, to);
    let mut toasts = harness.state().session.open_toasts();
    let toast = &toasts.next().expect("a toast").toast;
    assert_eq!(toast.title, "brick.png did not move");
    assert_eq!(toast.line, "brick.png exists already");
    assert!(content.join("Textures/brick.png").is_file());
}

/// How the dialogs look: a name that cannot be, and a list longer than its room.
#[test]
fn req_editor_276_the_dialogs_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    let line = "load(\"Textures/brick.png\");\n";
    for level in 1..=8 {
        let file = content.join(format!("level_{level}.toml"));
        std::fs::write(file, line.repeat(level)).expect("a file");
    }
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
    tile(&harness, "brick.png").click();
    harness.run();
    super::wait_for_thumbnail(&mut harness, "brick.png");
    super::inspection::wait(&mut harness, "Preview of brick.png");
    harness.key_press(Key::F2);
    harness.run();
    type_name(&mut harness, "clay:");
    harness.remove_cursor();
    harness.run();
    harness.snapshot("assets_rename");

    harness.key_press(Key::Backspace);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Rename brick.png?");
    harness.snapshot("assets_rename_users");
}
