//! REQ-EDITOR-302: Delete in the Assets pane. A folder is the trash.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::accesskit::Role;
use egui::Key;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_editor::trash::{Trash, Trashed};

use super::{has_tile, session, shell, tile, tree_row, Shell, SIZE};

struct Folder(PathBuf);

impl Trash for Folder {
    fn put(&self, file: &Path) -> std::io::Result<Trashed> {
        let is = self.0.join(file.file_name().unwrap_or_default());
        std::fs::rename(file, &is)?;
        Ok(Trashed {
            was: file.to_owned(),
            is,
            record: None,
        })
    }
}

/// A shell whose trash is a folder, with the folder Textures shown. Gives the picture too.
fn textures(dir: &TempDir) -> (Shell, PathBuf) {
    let (mut harness, content) = shell(dir);
    use_folder(dir, &mut harness);
    show_textures(&mut harness);
    (harness, content.join("Textures/brick.png"))
}

fn use_folder(dir: &TempDir, harness: &mut Shell) {
    let trash = Arc::new(Folder(dir.path().to_owned()));
    harness.state_mut().session.set_trash(trash);
}

fn show_textures(harness: &mut Shell) {
    tree_row(harness, "Textures").click();
    harness.run();
}

/// Draws some frames. The Inspector may still read the file that is selected, so the pane does
/// not come to rest.
fn draw(harness: &mut Shell) {
    harness.run_steps(6);
}

fn click_button(harness: &mut Shell, name: &str) {
    harness.get_by_role_and_label(Role::Button, name).click();
    draw(harness);
}

/// Criteria 1, 2 and 4: the menu asks, and Delete takes the file out of the pane.
#[cfg(unix)]
#[test]
fn req_editor_302_the_menu_deletes_an_asset() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, file) = textures(&dir);
    tile(&harness, "Walls").click_secondary();
    draw(&mut harness);
    assert!(harness.query_by_label_contains("Delete...").is_none());
    harness.key_press(Key::Escape);
    draw(&mut harness);

    tile(&harness, "brick.png").click_secondary();
    draw(&mut harness);
    harness.get_by_label_contains("Delete...").click();
    draw(&mut harness);
    harness.get_by_label("Delete brick.png?");
    assert!(file.is_file(), "it asks first");
    click_button(&mut harness, "Delete");
    assert!(!file.exists() && dir.path().join("brick.png").is_file());
    assert!(!has_tile(&harness, "brick.png"));
    assert_eq!(harness.state().session.selected_asset_path, None);
}

/// Criteria 1 and 4: the key asks for an asset, and deletes an entity at once. Cancel and Escape
/// delete nothing.
#[cfg(unix)]
#[test]
fn req_editor_302_the_key_deletes_what_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, file) = textures(&dir);
    let session = &mut harness.state_mut().session;
    session.new_scene();
    session.create_entity("Cube");
    session.select_all();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert!(super::scene_names(&harness).is_empty());

    tile(&harness, "brick.png").click();
    draw(&mut harness);
    for key in [Key::Delete, Key::Backspace] {
        harness.key_press(key);
        draw(&mut harness);
        harness.get_by_label("Delete brick.png?");
        if key == Key::Delete {
            harness.key_press(Key::Escape);
            draw(&mut harness);
        } else {
            click_button(&mut harness, "Cancel");
        }
        assert!(harness.query_by_label("Delete brick.png?").is_none());
        assert!(file.is_file());
    }
}

/// How the question looks for a file with many users.
#[test]
fn req_editor_302_the_question_matches_the_snapshot() {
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
    use_folder(&dir, &mut harness);
    harness.run();
    show_textures(&mut harness);
    tile(&harness, "brick.png").click();
    draw(&mut harness);
    super::wait_for_thumbnail(&mut harness, "brick.png");
    super::inspection::wait(&mut harness, "Preview of brick.png");
    harness.key_press(Key::Delete);
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("assets_delete");
}
