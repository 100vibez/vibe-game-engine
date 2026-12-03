//! The menu bar of the shell.
//!
//! It holds the actions the shell needs to be usable and testable. The full menus and the
//! keyboard shortcuts are ported by issue #73.

use super::EditorShell;

impl EditorShell {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New Scene").clicked() {
                    self.session.new_scene();
                }
                if ui.button("Exit").clicked() {
                    self.exit_requested = true;
                }
            });
            ui.menu_button("Edit", |ui| {
                let undo = egui::Button::new("Undo");
                if ui.add_enabled(self.session.can_undo(), undo).clicked() {
                    self.session.undo();
                }
                let redo = egui::Button::new("Redo");
                if ui.add_enabled(self.session.can_redo(), redo).clicked() {
                    self.session.redo();
                }
            });
            ui.menu_button("Entity", |ui| {
                let has_scene = self.session.active_document().is_some();
                let create = egui::Button::new("Create Empty");
                if ui.add_enabled(has_scene, create).clicked() {
                    self.session.create_entity("Empty");
                }
            });
            ui.menu_button("Window", |ui| {
                if ui.button("Reset Layout").clicked() {
                    self.reset_layout();
                }
            });
        });
    }
}
