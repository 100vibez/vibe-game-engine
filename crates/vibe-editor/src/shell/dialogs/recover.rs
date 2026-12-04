//! The question asked when an opened scene has an autosaved copy.

use crate::session::RecoverableScene;

/// The user's answer for the scene asked about.
pub(super) enum Answer {
    /// Put the autosaved changes into the scene.
    Recover,
    /// Remove the autosaved copy and keep the scene as its file has it.
    Discard,
}

/// Draws the question over the editor. `None` while it waits for an answer. It has no
/// Cancel: the copy would be replaced by the next autosave of the scene.
pub(super) fn show(ctx: &egui::Context, scene: &RecoverableScene) -> Option<Answer> {
    let mut answer = None;
    egui::Modal::new(egui::Id::unique("recover_autosave")).show(ctx, |ui| {
        ui.set_max_width(420.0);
        ui.heading("Recover Changes");
        ui.add_space(4.0);
        ui.label(format!(
            "'{}' has autosaved changes that were never saved.",
            scene.name
        ));
        ui.label("The editor did not close in order the last time this scene was open.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Recover").clicked() {
                answer = Some(Answer::Recover);
            }
            if ui.button("Discard").clicked() {
                answer = Some(Answer::Discard);
            }
        });
    });
    answer
}
