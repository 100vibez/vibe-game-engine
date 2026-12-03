//! Tool mode management for the editor.
//!
//! Handles gizmo mode switching and tool button UI updates.

use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

use crate::gizmo::GizmoMode;

use super::EditorApp;

impl EditorApp {
    /// Sets the current gizmo mode and updates the UI.
    pub(super) fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        if self.session.gizmo_mode == mode {
            return; // No change needed
        }

        self.session.gizmo_mode = mode;
        self.update_tool_button_highlighting();
        self.update_tool_mode_text();

        log::info!("Gizmo mode: {mode:?}");
    }

    /// Updates the viewport overlay text to show the current tool mode.
    pub(super) fn update_tool_mode_text(&mut self) {
        if let Some(handle) = self.tool_mode_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let mode_text = format!(
                    "{} ({})",
                    self.session.gizmo_mode.display_name(),
                    self.session.gizmo_mode.shortcut()
                );
                text.set_text(&mode_text);
            }
        }
    }

    /// Updates the tool button highlighting based on the current gizmo mode.
    pub(super) fn update_tool_button_highlighting(&mut self) {
        let active_bg = Color::from_hex("#0078d4").expect("valid hex color"); // Accent blue
        let inactive_bg = Color::from_hex("#3c3c3c").expect("valid hex color"); // Dark gray

        // Update Select button
        if let Some(handle) = self.select_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.session.gizmo_mode == GizmoMode::Select {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Move button
        if let Some(handle) = self.move_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.session.gizmo_mode == GizmoMode::Translate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Rotate button
        if let Some(handle) = self.rotate_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.session.gizmo_mode == GizmoMode::Rotate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Scale button
        if let Some(handle) = self.scale_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.session.gizmo_mode == GizmoMode::Scale {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }
    }
}
