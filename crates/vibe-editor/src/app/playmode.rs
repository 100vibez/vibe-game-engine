//! Play mode functionality for the editor.
//!
//! Handles transitioning between edit/play/pause states and updating UI accordingly.

#![allow(dead_code)]

use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

use crate::state::PlayState;

use super::EditorApp;

impl EditorApp {
    /// Starts play mode by saving the current camera state and switching to playing.
    pub(super) fn play_scene(&mut self) {
        let camera = match &self.viewport {
            Some(viewport) => viewport.camera().clone(),
            None => return,
        };

        if self.state.play_scene(camera) {
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
        }
    }

    /// Pauses play mode.
    pub(super) fn pause_scene(&mut self) {
        if self.state.pause_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Resumes play mode from paused state.
    pub(super) fn resume_scene(&mut self) {
        if self.state.resume_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Stops play mode and restores the saved scene/camera state.
    pub(super) fn stop_scene(&mut self) {
        if let Some(camera) = self.state.stop_scene() {
            // Restore camera state
            if let Some(viewport) = &mut self.viewport {
                *viewport.camera_mut() = camera;
            }
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
            self.inspected_entity = None; // Force inspector refresh
        }
    }

    /// Toggles between play and edit modes.
    pub(super) fn toggle_play(&mut self) {
        if self.state.is_editing() {
            self.play_scene();
        } else {
            self.stop_scene();
        }
    }

    /// Toggles between playing and paused states.
    pub(super) fn toggle_pause(&mut self) {
        match self.state.play_state() {
            PlayState::Playing => self.pause_scene(),
            PlayState::Paused => self.resume_scene(),
            PlayState::Editing => {}
        }
    }

    /// Updates the UI to reflect the current play state.
    ///
    /// This updates the play state indicator text and button styling.
    pub(super) fn update_play_mode_ui(&mut self) {
        let play_state = self.state.play_state();

        // Standard button colors
        let button_bg = Color::from_hex("#3c3c3c").expect("valid hex color"); // Standard button background
        let play_active_bg = Color::from_hex("#4CAF50").expect("valid hex color"); // Green when playing

        // Update play state indicator text
        if let Some(handle) = self.play_state_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let (label, color) = match play_state {
                    PlayState::Editing => (
                        "[Edit Mode]",
                        Color::from_hex("#707070").expect("valid hex color"), // Muted gray
                    ),
                    PlayState::Playing => (
                        "[Playing]",
                        Color::from_hex("#4CAF50").expect("valid hex color"), // Green
                    ),
                    PlayState::Paused => (
                        "[Paused]",
                        Color::from_hex("#FF9800").expect("valid hex color"), // Orange
                    ),
                };
                text.set_text(label);
                text.color = Some(color);
            }
        }

        // Update play button background based on state
        // Green highlight when playing/paused, standard otherwise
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

        log::info!("Play mode UI updated: {:?}", self.state.play_state());
    }

    /// Handles play mode button clicks.
    pub(super) fn handle_play_mode_buttons(&mut self) {
        // Check if play button was clicked
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() && self.state.is_editing() {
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
                if button.was_clicked() && self.state.is_play_mode() {
                    self.stop_scene();
                }
            }
        }
    }
}
