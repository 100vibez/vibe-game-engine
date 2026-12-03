//! The question asked before an action closes scenes with unsaved changes.

use std::collections::VecDeque;

use crate::session::UnsavedScene;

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
/// nothing is asked.
pub(super) fn show(ctx: &egui::Context, confirm: &Confirm) -> Option<Answer> {
    let scene = confirm.scenes.front()?;
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("unsaved_changes")).show(ctx, |ui| {
        ui.set_max_width(420.0);
        ui.heading("Unsaved Changes");
        ui.add_space(4.0);
        ui.label(format!(
            "Do you want to save the changes to '{}'?",
            scene.name
        ));
        ui.label("Your changes are lost if you don't save them.");
        let others = confirm.scenes.len() - 1;
        if others > 0 {
            ui.weak(match others {
                1 => "1 other scene has unsaved changes.".to_string(),
                n => format!("{n} other scenes have unsaved changes."),
            });
        }
        if let Some(error) = &confirm.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                answer = Some(Answer::Save);
            }
            if ui.button("Don't Save").clicked() {
                answer = Some(Answer::DontSave);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(Answer::Cancel);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}
