//! The question asked before an action closes scenes with unsaved changes.

use std::collections::VecDeque;

use crate::session::UnsavedScene;
use crate::shell::icons;
use crate::shell::theme::{self, tokens, ButtonKind};

use super::Pending;

/// The question, one scene at a time, and the action that waits for the answers.
pub(super) struct Confirm {
    /// What runs once every scene is answered for.
    pub action: Pending,
    /// The scenes not answered for yet; the first is the one asked about.
    pub scenes: VecDeque<UnsavedScene>,
    /// Why the last Save of the first scene failed.
    pub error: Option<String>,
}

const SAVE: &str = "Save";
const DONT_SAVE: &str = "Don't Save";
const CANCEL: &str = "Cancel";

/// The user's answer for the scene asked about.
pub(super) enum Answer {
    /// Save the scene, then go on.
    Save,
    /// Go on without saving the scene.
    DontSave,
    /// Give up the action.
    Cancel,
}

/// Draws the question over the editor. `None` while it waits for an answer, or when
/// nothing is asked. Save is the primary action; Don't Save stands apart at the left
/// (REQ-EDITOR-212).
pub(super) fn show(ctx: &egui::Context, confirm: &Confirm) -> Option<Answer> {
    let scene = confirm.scenes.front()?;
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("unsaved_changes"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            theme::dialog_title(ui, icons::WARNING, tokens::STATE_WARNING, "Unsaved Changes");
            ui.add_space(tokens::SPACE_2);
            ui.label(format!(
                "Do you want to save the changes to '{}'?",
                scene.name
            ));
            let lost = "Your changes are lost if you don't save them.";
            ui.label(egui::RichText::new(lost).color(tokens::TEXT_SECONDARY));
            let others = confirm.scenes.len() - 1;
            if others > 0 {
                let text = match others {
                    1 => "1 other scene has unsaved changes.".to_string(),
                    n => format!("{n} other scenes have unsaved changes."),
                };
                ui.label(egui::RichText::new(text).color(tokens::TEXT_SECONDARY));
            }
            if let Some(error) = &confirm.error {
                ui.colored_label(tokens::STATE_ERROR, error);
            }
            ui.add_space(tokens::SPACE_8);
            let left = [(DONT_SAVE, ButtonKind::Secondary)];
            let right = [(SAVE, ButtonKind::Primary), (CANCEL, ButtonKind::Secondary)];
            answer = match theme::button_row(ui, &left, &right) {
                Some(SAVE) => Some(Answer::Save),
                Some(DONT_SAVE) => Some(Answer::DontSave),
                Some(_) => Some(Answer::Cancel),
                None => None,
            };
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}
