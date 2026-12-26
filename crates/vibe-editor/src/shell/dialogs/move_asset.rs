//! Renaming and moving a file of the Assets pane (REQ-EDITOR-276): the dialog that asks for the
//! new name, and the one that lists what names the file by its path before it moves.

pub(super) mod users;

use std::path::{Path, PathBuf};

use super::name_field::{Chosen, NameField};
use crate::session::move_asset::names::check_file_name;
use crate::session::move_asset::{MovePlan, DID_NOT_MOVE, WAS_NOT_RENAMED};
use crate::shell::assets::AssetRequest;
use crate::shell::theme::{self, tokens};
use crate::shell::{icons, EditorShell};
use users::Question;

const RENAME: &str = "Rename";
const MOVE: &str = "Move";
const CANCEL: &str = "Cancel";

/// The dialog that is open.
pub(super) enum MoveDialog {
    /// Asks for the new name of a file.
    Name(NameDialog),
    /// Asks whether to move, since something names the file by its path.
    Users(Question),
}

/// What is typed as the new name.
pub(super) struct NameDialog {
    file: PathBuf,
    /// The name without its ending, which stays.
    name: NameField,
    ending: String,
    /// Why the file cannot have the name that was asked for last.
    refused: Option<String>,
}

impl NameDialog {
    fn new(file: PathBuf) -> Self {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let (stem, ending) = match name.rsplit_once('.') {
            Some((stem, ending)) => (stem.to_owned(), format!(".{ending}")),
            None => (name.into_owned(), String::new()),
        };
        Self {
            file,
            name: NameField::new(stem),
            ending,
            refused: None,
        }
    }

    fn full_name(&self) -> String {
        format!("{}{}", self.name.text, self.ending)
    }

    /// Why the name cannot be, as far as the name alone says it. Nothing typed is no mistake yet.
    fn problem(&self) -> Option<String> {
        if self.name.text.is_empty() {
            return None;
        }
        let old = self.file.file_name().unwrap_or_default().to_string_lossy();
        let broken = check_file_name(&old, &self.full_name()).err();
        broken.map(|error| error.to_string())
    }
}

/// What the person chose.
enum Answer {
    Rename,
    Move,
    Cancel,
}

fn show(ctx: &egui::Context, dialog: &mut MoveDialog) -> Option<Answer> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("move_asset"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            answer = match dialog {
                MoveDialog::Name(name) => ask_name(ui, name),
                MoveDialog::Users(question) => users::ask(ui, question),
            };
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}

fn ask_name(ui: &mut egui::Ui, dialog: &mut NameDialog) -> Option<Answer> {
    let old = dialog.file.file_name().unwrap_or_default();
    let title = format!("Rename {}", old.to_string_lossy());
    theme::dialog_title(ui, icons::FILE, tokens::TEXT_SECONDARY, &title);
    ui.add_space(tokens::SPACE_2);
    let response = dialog.name.show(ui, "New name", &dialog.ending);
    if response.changed() {
        dialog.refused = None;
    }
    let problem = dialog.problem();
    let shown = problem.as_deref().or(dialog.refused.as_deref());
    match dialog.name.choose(ui, &response, shown, RENAME)? {
        Chosen::Cancel => Some(Answer::Cancel),
        Chosen::Take => problem.is_none().then_some(Answer::Rename),
    }
}

impl EditorShell {
    /// Starts what was asked for in the Assets pane.
    pub(in crate::shell) fn take_asset_request(&mut self) {
        match self.assets.take_request() {
            Some(AssetRequest::Rename(file)) => {
                if let Err(reason) = self.session.can_move_assets() {
                    self.session
                        .tell_refused_move(&file, WAS_NOT_RENAMED, &reason);
                    return;
                }
                self.dialogs.moving = Some(MoveDialog::Name(NameDialog::new(file)));
            }
            Some(AssetRequest::Into(file, folder)) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                if let Err(reason) = self.plan_and_move(&file, &folder, &name, MOVE) {
                    self.session.tell_refused_move(&file, DID_NOT_MOVE, &reason);
                }
            }
            Some(AssetRequest::NewFolder(parent)) => self.ask_new_folder(parent),
            Some(AssetRequest::Delete(file)) => self.ask_delete(&file),
            None => {}
        }
    }

    /// Moves `file`, or asks first when something names it by its path. `Err` has the reason
    /// why it cannot move.
    fn plan_and_move(
        &mut self,
        file: &Path,
        folder: &Path,
        name: &str,
        verb: &'static str,
    ) -> Result<(), String> {
        let plan = self.session.plan_move(file, folder, name)?;
        self.dialogs.moving = None;
        match plan {
            Some(plan) if plan.by_path().is_empty() => self.carry_out_move(&plan),
            Some(plan) => {
                let effect = if verb == RENAME {
                    format!("Its new name will be {name}.")
                } else {
                    format!("It will move to {}.", self.session.shown_path(folder))
                };
                let question = Question { plan, verb, effect };
                self.dialogs.moving = Some(MoveDialog::Users(question));
            }
            None => {}
        }
        Ok(())
    }

    fn carry_out_move(&mut self, plan: &MovePlan) {
        // The session says why when it does not move.
        let _ = self.session.move_asset(plan);
        self.assets.read_again();
    }

    /// Draws the dialog of a move and carries out what the person chose.
    pub(super) fn move_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialogs.moving else {
            return;
        };
        match (show(ctx, dialog), dialog) {
            (None, _) => {}
            (Some(Answer::Rename), MoveDialog::Name(name)) => {
                let (file, new) = (name.file.clone(), name.full_name());
                let folder = file.parent().unwrap_or(&file).to_owned();
                let refused = self.plan_and_move(&file, &folder, &new, RENAME).err();
                if let Some(MoveDialog::Name(name)) = &mut self.dialogs.moving {
                    name.refused = refused;
                }
            }
            (Some(Answer::Move), MoveDialog::Users(question)) => {
                let plan = question.plan.clone();
                self.dialogs.moving = None;
                self.carry_out_move(&plan);
            }
            (Some(_), _) => self.dialogs.moving = None,
        }
    }
}
