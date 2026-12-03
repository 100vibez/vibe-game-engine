//! Play mode controls of the editor window.
//!
//! The play state itself lives in [`crate::session`]; this module forwards the actions and
//! updates the buttons and the indicator.

use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

use crate::session::PlayState;

use super::EditorApp;

impl EditorApp {
    /// Starts play mode.
    pub(super) fn play_scene(&mut self) {
        if self.session.play() {
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
        }
    }

    /// Stops play mode and shows the restored scene.
    pub(super) fn stop_scene(&mut self) {
        if self.session.stop() {
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
            self.inspected_entity = None; // Force inspector refresh
        }
    }

    /// Toggles between play and edit modes.
    #[allow(dead_code)] // No shortcut is bound to it yet (see #47)
    pub(super) fn toggle_play(&mut self) {
        if self.session.play_state().is_editing() {
            self.play_scene();
        } else {
            self.stop_scene();
        }
    }

    /// Toggles between playing and paused states.
    pub(super) fn toggle_pause(&mut self) {
        let changed = match self.session.play_state() {
            PlayState::Playing => self.session.pause(),
            PlayState::Paused => self.session.resume(),
            PlayState::Editing => false,
        };
        if changed {
            self.update_play_mode_ui();
        }
    }

    /// Updates the UI to reflect the current play state.
    ///
    /// This updates the play state indicator text and button styling.
    pub(super) fn update_play_mode_ui(&mut self) {
        let play_state = self.session.play_state();

        // Standard button colors
        let button_bg = Color::from_hex("#3c3c3c").expect("valid hex color");
        let play_active_bg = Color::from_hex("#4CAF50").expect("valid hex color");

        // Update play state indicator text
        if let Some(handle) = self.play_state_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let (label, color) = match play_state {
                    PlayState::Editing => (
                        "[Edit Mode]",
                        Color::from_hex("#707070").expect("valid hex color"),
                    ),
                    PlayState::Playing => (
                        "[Playing]",
                        Color::from_hex("#4CAF50").expect("valid hex color"),
                    ),
                    PlayState::Paused => (
                        "[Paused]",
                        Color::from_hex("#FF9800").expect("valid hex color"),
                    ),
                };
                text.set_text(label);
                text.color = Some(color);
            }
        }

        // Update play button background based on state
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(match play_state {
                    PlayState::Playing | PlayState::Paused => play_active_bg,
                    PlayState::Editing => button_bg,
                });
            }
        }

        // Update pause button text based on state
        if let Some(handle) = self.pause_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                let label = match play_state {
                    PlayState::Playing => "Pause",
                    PlayState::Paused => "Resume",
                    _ => "Pause",
                };
                button.set_label(label);
            }
        }

        log::info!("Play mode UI updated: {:?}", self.session.play_state());
    }

    /// Handles play mode button clicks.
    pub(super) fn handle_play_mode_buttons(&mut self) {
        // Check if play button was clicked
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() && self.session.play_state().is_editing() {
                    self.play_scene();
                }
            }
        }

        // Check if pause button was clicked
        if let Some(handle) = self.pause_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.toggle_pause();
                }
            }
        }

        // Check if stop button was clicked
        if let Some(handle) = self.stop_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() && self.session.play_state().is_play_mode() {
                    self.stop_scene();
                }
            }
        }
    }
}
