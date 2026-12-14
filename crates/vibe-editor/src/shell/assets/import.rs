//! Import into the folder that the Assets pane shows: files chosen in the dialog of Import,
//! or dropped on the window (ADR-0050). The copying is the session's, in the background
//! ([`EditorSession::import_assets`], REQ-EDITOR-190); once it is done, the pane reads the
//! folder again and selects the first file made.

use std::path::PathBuf;

use super::{Action, Content};
use crate::session::EditorSession;
use crate::shell::{EditorShell, FileRequest};

/// The files dropped on the window in this frame, to import.
pub(super) fn dropped_files(ui: &egui::Ui) -> Option<Action> {
    let files: Vec<PathBuf> = ui.ctx().input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect()
    });
    (!files.is_empty()).then_some(Action::Import(files))
}

/// Whether files are dragged over the window, which the pane imports when they are dropped.
pub(super) fn files_hovering(ui: &egui::Ui) -> bool {
    ui.ctx().input(|input| !input.raw.hovered_files.is_empty())
}

/// Starts copying `files` into the folder shown.
pub(super) fn import(session: &mut EditorSession, content: &Content, files: &[PathBuf]) {
    session.import_assets(files, &content.current);
}

/// Reads the folder again after an import that made something, and selects the first file
/// it made.
pub(super) fn imported(session: &mut EditorSession, content: &mut Content, made: Vec<PathBuf>) {
    if made.is_empty() {
        return;
    }
    content.refresh();
    if let Some(first) = made.into_iter().find(|path| path.is_file()) {
        session.select_asset(first);
    }
}

impl EditorShell {
    /// When Import was clicked in the Assets pane, asks for the files and copies them into
    /// the folder that the pane shows.
    pub(in crate::shell) fn import_requested_assets(&mut self) {
        let Some(folder) = self.assets.import_request.take() else {
            return;
        };
        let request = FileRequest::ImportAssets { start: None };
        let files = self.pick_many(&request);
        if files.is_empty() {
            return;
        }
        let Some(content) = self.assets.content.as_mut() else {
            return;
        };
        content.current = folder;
        import(&mut self.session, content, &files);
    }
}
