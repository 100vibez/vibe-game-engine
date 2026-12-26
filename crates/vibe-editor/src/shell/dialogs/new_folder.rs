//! The dialog that asks for the name of a new folder in the Assets pane (REQ-EDITOR-300).

use std::path::PathBuf;

use super::name_field::{Chosen, NameField};
use crate::shell::theme::{self, tokens};
use crate::shell::{icons, EditorShell};

/// The dialog that is open.
pub(super) struct FolderDialog {
    parent: PathBuf,
    /// Where the folder will be made, in words.
    place: String,
    name: NameField,
    /// Why the folder cannot have the name.
    problem: Option<String>,
}

/// Draws the dialog. The second value says whether the name changed.
fn show(ctx: &egui::Context, dialog: &mut FolderDialog) -> (Option<Chosen>, bool) {
    let mut answer = (None, false);
    let modal = egui::Modal::new(egui::Id::unique("new_folder"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            theme::dialog_title(ui, icons::FOLDER, tokens::KIND_FOLDER, "New Folder");
            ui.add_space(tokens::SPACE_2);
            ui.label(&dialog.place);
            let response = dialog.name.show(ui, "Folder name", "");
            // What was wrong with the old name says nothing about the new one.
            let problem = dialog.problem.as_deref().filter(|_| !response.changed());
            let chosen = dialog.name.choose(ui, &response, problem, "Create");
            answer = (chosen, response.changed());
        });
    if answer.0.is_none() && modal.should_close() {
        answer.0 = Some(Chosen::Cancel);
    }
    answer
}

impl EditorShell {
    /// Asks for the name of a new folder in `parent`.
    pub(super) fn ask_new_folder(&mut self, parent: PathBuf) {
        let name = NameField::new(self.session.free_folder_name(&parent));
        let place = self.session.shown_path(&parent);
        self.dialogs.new_folder = Some(FolderDialog {
            place: format!("It will be made in {place}."),
            problem: self.session.check_new_folder(&parent, &name.text).err(),
            parent,
            name,
        });
    }

    /// Draws the dialog and makes the folder when the person says so.
    pub(super) fn new_folder_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialogs.new_folder else {
            return;
        };
        let (chosen, is_changed) = show(ctx, dialog);
        let name = &dialog.name.text;
        match chosen {
            Some(Chosen::Cancel) => self.dialogs.new_folder = None,
            Some(Chosen::Take) => match self.session.make_folder(&dialog.parent, name) {
                Ok(folder) => {
                    self.dialogs.new_folder = None;
                    self.assets.show_folder(folder);
                }
                Err(reason) => dialog.problem = Some(reason),
            },
            // Nothing typed is no mistake yet.
            None if is_changed && name.is_empty() => dialog.problem = None,
            None if is_changed => {
                dialog.problem = self.session.check_new_folder(&dialog.parent, name).err();
            }
            None => {}
        }
    }
}
