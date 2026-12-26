//! Whether Undo is for the scene or for the files of the project (REQ-EDITOR-304): it follows
//! the pane that the person used last.

use egui::{DragAndDrop, Ui};

use super::actions::Action;
use super::{EditorShell, Pane};

/// What Undo and Redo act on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum UndoPlace {
    /// The active scene.
    #[default]
    Scene,
    /// The files in the Assets pane.
    Files,
}

impl UndoPlace {
    /// Follows a press in `pane`, whose body is `ui`, and something that is dropped there. A
    /// press in a dialog or a menu over the pane does not count.
    pub(super) fn follow(&mut self, ui: &Ui, pane: Pane) {
        // Asked for outside of `input`, which holds the lock of the context.
        let is_dragging = DragAndDrop::has_any_payload(ui.ctx());
        let (is_used, at) = ui.input(|input| {
            let pointer = &input.pointer;
            let is_drop = pointer.any_released() && is_dragging;
            (pointer.any_pressed() || is_drop, pointer.interact_pos())
        });
        let Some(at) = at.filter(|at| is_used && ui.max_rect().contains(*at)) else {
            return;
        };
        if ui.ctx().layer_id_at(at) == Some(ui.layer_id()) {
            *self = match pane {
                Pane::Assets => Self::Files,
                _ => Self::Scene,
            };
        }
    }
}

impl EditorShell {
    /// Whether Undo, or Redo with `redo`, has something to act on.
    pub(super) fn has_step(&self, redo: bool) -> bool {
        let session = &self.session;
        match (self.undo_place, redo) {
            (UndoPlace::Files, false) => session.file_step_to_undo().is_some(),
            (UndoPlace::Files, true) => session.file_step_to_redo().is_some(),
            (UndoPlace::Scene, false) => session.can_undo() && session.scene_editable(),
            (UndoPlace::Scene, true) => session.can_redo() && session.scene_editable(),
        }
    }

    /// Undoes the last step of what the person used last, or does it again with `redo`.
    pub(super) fn take_step(&mut self, redo: bool) {
        let session = &mut self.session;
        let is_done = match (self.undo_place, redo) {
            (UndoPlace::Files, false) => session.undo_file_step(),
            (UndoPlace::Files, true) => session.redo_file_step(),
            (UndoPlace::Scene, false) => session.undo(),
            (UndoPlace::Scene, true) => session.redo(),
        };
        if is_done && self.undo_place == UndoPlace::Files {
            self.assets.read_again();
        }
    }

    /// The items Undo and Redo of the Edit menu, each with the step that it acts on.
    pub(super) fn step_items(&mut self, ui: &mut Ui) {
        for (action, name, redo) in [(Action::Undo, "Undo", false), (Action::Redo, "Redo", true)] {
            let step = self.has_step(redo).then(|| self.step(redo)).flatten();
            let label = step.map_or_else(|| name.to_owned(), |step| format!("{name} {step}"));
            self.item(ui, action, &label);
        }
    }

    fn step(&self, redo: bool) -> Option<String> {
        let session = &self.session;
        match (self.undo_place, redo) {
            (UndoPlace::Files, false) => session.file_step_to_undo(),
            (UndoPlace::Files, true) => session.file_step_to_redo(),
            (UndoPlace::Scene, false) => session.step_to_undo().map(str::to_owned),
            (UndoPlace::Scene, true) => session.step_to_redo().map(str::to_owned),
        }
    }
}
