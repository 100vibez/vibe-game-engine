//! REQ-EDITOR-133: Import and files dropped on the window copy into the folder shown.

use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::shell::{EditorShell, FileRequest};

use super::{harness_for, session, tile, tree_row, Shell};
use crate::support::Picker;

/// Files outside the project to import: a texture and a glTF model with its buffer and image.
fn outside(dir: &TempDir) -> PathBuf {
    let folder = dir.path().join("downloads");
    std::fs::create_dir_all(folder.join("textures")).expect("folder");
    std::fs::write(folder.join("rock.png"), b"png").expect("texture");
    let json = r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"barrel.bin"}],
        "images":[{"uri":"textures/barrel_diff.jpg"}]}"#;
    std::fs::write(folder.join("barrel.gltf"), json).expect("model");
    std::fs::write(folder.join("barrel.bin"), b"bin").expect("buffer");
    std::fs::write(folder.join("textures/barrel_diff.jpg"), b"jpg").expect("image");
    folder
}

fn shell_with_picker(dir: &TempDir) -> (Shell, Picker, PathBuf) {
    let (session, content) = session(dir);
    let mut shell = EditorShell::new(session);
    let picker = Picker::install(&mut shell);
    let harness = egui_kittest::Harness::builder()
        .with_size(super::SIZE)
        .with_context_setup(vibe_editor::shell::install_theme)
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    (harness, picker, content)
}

fn import(harness: &mut Shell) {
    harness.get_by_label("Import").click();
    wait_for_import(harness);
}

/// Runs frames until the import that runs in the background is done (REQ-EDITOR-190), and
/// then until its toast has slid in and the interface is still.
fn wait_for_import(harness: &mut Shell) {
    let start = std::time::Instant::now();
    harness.step();
    while harness.state().session.background_work_runs() {
        assert!(
            start.elapsed() < super::THUMBNAIL_TIMEOUT,
            "the import ends"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    harness.run_steps(4);
    harness.run();
}

#[test]
fn req_editor_133_import_copies_a_file_into_the_folder_shown_and_selects_it() {
    let dir = TempDir::new().expect("temp dir");
    let downloads = outside(&dir);
    let (mut harness, picker, content) = shell_with_picker(&dir);
    tree_row(&harness, "Textures").click();
    harness.run();

    let known = |harness: &Shell| {
        let session = &harness.state().session;
        session
            .asset_registry
            .as_ref()
            .map_or(0, |registry| registry.len())
    };
    let before = known(&harness);
    picker.answer(Some(&downloads.join("rock.png")));
    import(&mut harness);

    assert!(matches!(
        picker.requests()[..],
        [FileRequest::ImportAssets { .. }]
    ));
    let copied = content.join("Textures/rock.png");
    assert_eq!(std::fs::read(&copied).expect("copied"), b"png");
    assert!(downloads.join("rock.png").exists(), "the original stays");
    tile(&harness, "rock.png");
    assert_eq!(harness.state().session.selected_asset_path, Some(copied));
    assert_eq!(
        known(&harness),
        before + 1,
        "the registry knows the new file"
    );

    // A second import of the same file takes the next free name.
    picker.answer(Some(&downloads.join("rock.png")));
    import(&mut harness);
    assert!(content.join("Textures/rock 2.png").exists());
    tile(&harness, "rock 2.png");
}

#[test]
fn req_editor_133_a_model_is_copied_with_its_files_into_a_folder_of_its_own() {
    let dir = TempDir::new().expect("temp dir");
    let downloads = outside(&dir);
    let (mut harness, picker, content) = shell_with_picker(&dir);
    tree_row(&harness, "Models").click();
    harness.run();

    picker.answer(Some(&downloads.join("barrel.gltf")));
    import(&mut harness);

    let folder = content.join("Models/barrel");
    for file in ["barrel.gltf", "barrel.bin", "textures/barrel_diff.jpg"] {
        assert!(folder.join(file).is_file(), "{file} is copied");
    }
    tile(&harness, "barrel");
}

#[test]
fn req_editor_133_cancelling_the_dialog_copies_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, picker, content) = shell_with_picker(&dir);
    let before = std::fs::read_dir(&content).expect("content").count();

    picker.answer(None);
    import(&mut harness);

    assert_eq!(
        std::fs::read_dir(&content).expect("content").count(),
        before
    );
    assert_eq!(harness.state().session.selected_asset_path, None);
}

#[test]
fn req_editor_133_files_dropped_on_the_window_are_imported() {
    let dir = TempDir::new().expect("temp dir");
    let downloads = outside(&dir);
    let (session, content) = session(&dir);
    let mut harness = harness_for(session, 0.25);
    tree_row(&harness, "Scenes").click();
    harness.run();

    drop_file(&mut harness, &downloads.join("rock.png"));

    assert!(content.join("Scenes/rock.png").is_file());
    tile(&harness, "rock.png");
}

/// A file dropped on the window, as the window's integration gives it to egui.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Drops `path` on the window, as the system does at the end of a drag from a file manager.
fn drop_file(harness: &mut Shell, path: &Path) {
    let file = std::sync::Arc::new(Dropped(path.to_path_buf()));
    harness.input_mut().dropped_files.push(file);
    wait_for_import(harness);
}
