//! The native file dialogs, shown with `rfd`.
//!
//! The dialogs block until the user answers. They are opened from the frame, which runs on
//! the thread of the event loop: the main thread, which macOS needs. On Linux `rfd` asks the
//! XDG desktop portal over D-Bus, and falls back to `zenity`; it needs no window handle.

use std::path::{Path, PathBuf};

use rfd::FileDialog;

use crate::shell::{FilePicker, FileRequest};

/// Shows each request as a native file dialog.
pub(super) struct NativeFilePicker;

impl FilePicker for NativeFilePicker {
    fn pick(&mut self, request: &FileRequest) -> Option<PathBuf> {
        match request {
            FileRequest::ProjectFolder { start } => {
                dialog("Open Project Folder", start.as_deref()).pick_folder()
            }
            FileRequest::ProjectLocation { start } => {
                dialog("Location of the New Project", start.as_deref()).pick_folder()
            }
            FileRequest::OpenScene { start } => dialog("Open Scene", start.as_deref())
                .add_filter("Scene Files", &["vscene"])
                .add_filter("All Files", &["*"])
                .pick_file(),
            FileRequest::ImportAssets { start } => dialog("Import", start.as_deref()).pick_file(),
            FileRequest::SaveScene { start, file_name } => {
                dialog("Save Scene As", start.as_deref())
                    .add_filter("Scene Files", &["vscene"])
                    .set_file_name(file_name)
                    .save_file()
            }
        }
    }

    fn pick_many(&mut self, request: &FileRequest) -> Vec<PathBuf> {
        match request {
            FileRequest::ImportAssets { start } => Self::import_dialog(start.as_deref()),
            other => self.pick(other).into_iter().collect(),
        }
    }
}

impl NativeFilePicker {
    /// The dialog of Import, in which several files can be chosen.
    fn import_dialog(start: Option<&Path>) -> Vec<PathBuf> {
        dialog("Import", start).pick_files().unwrap_or_default()
    }
}

/// A dialog with `title` that starts in `start` when that folder exists.
fn dialog(title: &str, start: Option<&Path>) -> FileDialog {
    let dialog = FileDialog::new().set_title(title);
    match start {
        Some(folder) if folder.is_dir() => dialog.set_directory(folder),
        _ => dialog,
    }
}
