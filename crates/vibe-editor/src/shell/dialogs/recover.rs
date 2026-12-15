//! The question asked when an opened scene has an autosaved copy.

use crate::session::RecoverableScene;
use crate::shell::icons;
use crate::shell::theme::{self, tokens, ButtonKind};

/// The user's answer for the scene asked about.
pub(super) enum Answer {
    /// Put the autosaved changes into the scene.
    Recover,
    /// Remove the autosaved copy and keep the scene as its file has it.
    Discard,
}

/// Draws the question over the editor. `None` while it waits for an answer. It has no
/// Cancel: the copy would be replaced by the next autosave of the scene. Recover is the
/// primary action (REQ-EDITOR-212).
pub(super) fn show(ctx: &egui::Context, scene: &RecoverableScene) -> Option<Answer> {
    let mut answer = None;
    egui::Modal::new(egui::Id::unique("recover_autosave"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            theme::dialog_title(ui, icons::INFO, tokens::ACCENT, "Recover Changes");
            ui.add_space(tokens::SPACE_2);
            ui.label(format!(
                "'{}' has autosaved changes that were never saved.",
                scene.name
            ));
            let why = "The editor did not close in order the last time this scene was open.";
            ui.label(egui::RichText::new(why).color(tokens::TEXT_SECONDARY));
            ui.add_space(tokens::SPACE_8);
            let right = [
                ("Recover", ButtonKind::Primary),
                ("Discard", ButtonKind::Secondary),
            ];
            answer = match theme::button_row(ui, &[], &right) {
                Some("Recover") => Some(Answer::Recover),
                Some(_) => Some(Answer::Discard),
                None => None,
            };
        });
    answer
}
