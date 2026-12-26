//! The question before an asset goes to the trash: what goes, and what uses it
//! (REQ-EDITOR-302).

use std::path::{Path, PathBuf};

use super::move_asset::users::{list, names_of, rows_of, LIST_HEIGHT, UNREAD_HEIGHT};
use crate::session::move_asset::{DeletePlan, PathUser, UserPlace};
use crate::shell::theme::{self, tokens, ButtonKind};
use crate::shell::{icons, EditorShell};

const DELETE: &str = "Delete";
const CANCEL: &str = "Cancel";

/// Draws the question. `None` while it waits for an answer, and else whether to delete.
fn show(ctx: &egui::Context, plan: &DeletePlan) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("delete_asset"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            explain(ui, plan);
            let right = [
                (DELETE, ButtonKind::Primary),
                (CANCEL, ButtonKind::Secondary),
            ];
            let clicked = theme::button_row(ui, &[], &right);
            answer = clicked.map(|button| button == DELETE);
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}

fn explain(ui: &mut egui::Ui, plan: &DeletePlan) {
    let name = plan.file().file_name().unwrap_or_default();
    let title = format!("Delete {}?", name.to_string_lossy());
    theme::dialog_title(ui, icons::WARNING, tokens::STATE_WARNING, &title);
    ui.add_space(tokens::SPACE_2);
    ui.label("It goes to the trash, and you can bring it back from there.");
    let along: Vec<_> = plan.along().iter().map(PathBuf::as_path).collect();
    match along.len() {
        0 => {}
        1 => drop(ui.label(format!(
            "1 file that only it uses goes too: {}.",
            names_of(&along)
        ))),
        n => drop(ui.label(format!(
            "{n} files that only it uses go too: {}.",
            names_of(&along)
        ))),
    }
    let is_unread = |user: &&PathUser| matches!(user.place, UserPlace::Unreadable(_));
    let (unread, users): (Vec<_>, Vec<_>) = plan.users().iter().partition(is_unread);
    let unread: Vec<_> = unread.into_iter().cloned().collect();
    let users: Vec<_> = users.into_iter().cloned().collect();
    if !users.is_empty() {
        let rows = rows_of(&users);
        ui.label(match rows.len() {
            1 => "1 file uses it and will not find it afterwards:".to_owned(),
            n => format!("{n} files use it and will not find it afterwards:"),
        });
        list(ui, &rows, plan.file(), LIST_HEIGHT);
    }
    if !unread.is_empty() {
        let rows = rows_of(&unread);
        ui.label(match rows.len() {
            1 => "1 file cannot be read and may use it:".to_owned(),
            n => format!("{n} files cannot be read and may use it:"),
        });
        list(ui, &rows, plan.file(), UNREAD_HEIGHT);
    }
}

impl EditorShell {
    /// Asks whether to delete the asset `file`, or says why it cannot be deleted.
    pub(in crate::shell) fn ask_delete(&mut self, file: &Path) {
        match self.session.plan_delete(file) {
            Ok(plan) => self.dialogs.deleting = Some(plan),
            Err(reason) => self.session.tell_not_deleted(file, &reason),
        }
    }

    /// Draws the question and carries out the answer.
    pub(super) fn delete_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(plan) = &self.dialogs.deleting else {
            return;
        };
        let Some(is_yes) = show(ctx, plan) else {
            return;
        };
        let plan = self.dialogs.deleting.take();
        if let Some(plan) = plan.filter(|_| is_yes) {
            // The session says how it went.
            self.session.delete_asset(&plan);
            self.assets.read_again();
        }
    }
}
