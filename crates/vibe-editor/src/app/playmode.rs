//! Play mode and status bar management.
//!
//! This module handles:
//! - Play/pause/stop controls
//! - Play mode UI updates
//! - Status bar updates (selection, entity count, camera, FPS)

use std::time::Instant;

use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

use crate::state::PlayState;

use super::EditorApp;

// -----------------------------------------------------------------------------
// Play mode functions
// -----------------------------------------------------------------------------

impl EditorApp {
    /// Starts play mode.
    ///
    /// This saves the current scene and camera state, then enters play mode
    /// where game systems run but scene editing is disabled.
    pub(crate) fn play_scene(&mut self) {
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
    pub(crate) fn pause_scene(&mut self) {
        if self.state.pause_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Resumes play mode from paused state.
    pub(crate) fn resume_scene(&mut self) {
        if self.state.resume_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Stops play mode and restores the saved scene/camera state.
    pub(crate) fn stop_scene(&mut self) {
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
    pub(crate) fn toggle_play(&mut self) {
        if self.state.is_editing() {
            self.play_scene();
        } else {
            self.stop_scene();
        }
    }

    /// Toggles between playing and paused states.
    pub(crate) fn toggle_pause(&mut self) {
        match self.state.play_state() {
            PlayState::Playing => self.pause_scene(),
            PlayState::Paused => self.resume_scene(),
            PlayState::Editing => {}
        }
    }

    /// Updates the UI to reflect the current play state.
    ///
    /// This updates the play state indicator text and button styling.
    pub(crate) fn update_play_mode_ui(&mut self) {
        let play_state = self.state.play_state();

        // Standard button colors
        let button_bg = Color::from_hex("#3c3c3c").expect("valid hex"); // Standard button background
        let play_active_bg = Color::from_hex("#4CAF50").expect("valid hex"); // Green when playing

        // Update play state indicator text
        if let Some(handle) = self.play_state_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let (label, color) = match play_state {
                    PlayState::Editing => (
                        "[Edit Mode]",
                        Color::from_hex("#707070").expect("valid hex"), // Muted gray
                    ),
                    PlayState::Playing => (
                        "[Playing]",
                        Color::from_hex("#4CAF50").expect("valid hex"), // Green
                    ),
                    PlayState::Paused => (
                        "[Paused]",
                        Color::from_hex("#FF9800").expect("valid hex"), // Orange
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
    pub(crate) fn handle_play_mode_buttons(&mut self) {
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

// -----------------------------------------------------------------------------
// Status bar
// -----------------------------------------------------------------------------

impl EditorApp {
    /// Updates the status bar with current information.
    ///
    /// This should be called each frame to display:
    /// - Selection info (number of selected entities)
    /// - Total entity count in the scene
    /// - Camera position
    /// - Frame time and FPS
    pub(crate) fn update_status_bar(&mut self) {
        // Calculate frame time
        let now = Instant::now();
        if let Some(last_time) = self.last_frame_time {
            let frame_time_ms = last_time.elapsed().as_secs_f32() * 1000.0;
            // Exponential moving average for smooth FPS display
            self.smoothed_frame_time_ms = self.smoothed_frame_time_ms * 0.9 + frame_time_ms * 0.1;
        }
        self.last_frame_time = Some(now);

        // Update selection info
        if let Some(handle) = self.status_selection_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let selection_count = self.state.selection().len();
                let selection_text = if selection_count == 0 {
                    "No selection".to_string()
                } else if selection_count == 1 {
                    // Get the name of the selected entity
                    if let Some(scene) = self.state.scene() {
                        if let Some(entity_id) = self.state.selection().first() {
                            if let Some(entity) = scene.get_entity(*entity_id) {
                                format!("Selected: {}", entity.name)
                            } else {
                                "1 entity selected".to_string()
                            }
                        } else {
                            "1 entity selected".to_string()
                        }
                    } else {
                        "1 entity selected".to_string()
                    }
                } else {
                    format!("{selection_count} entities selected")
                };
                text.set_text(&selection_text);
            }
        }

        // Update entity count
        if let Some(handle) = self.status_entity_count_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let entity_count = self.state.scene().map_or(0, |s| s.entities.len());
                text.set_text(format!("Entities: {entity_count}"));
            }
        }

        // Update camera position
        if let Some(handle) = self.status_camera_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                if let Some(viewport) = &self.viewport {
                    let pos = viewport.camera().position();
                    text.set_text(format!("Cam: ({:.1}, {:.1}, {:.1})", pos.x, pos.y, pos.z));
                }
            }
        }

        // Update frame time / FPS
        if let Some(handle) = self.status_fps_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let fps = if self.smoothed_frame_time_ms > 0.0 {
                    1000.0 / self.smoothed_frame_time_ms
                } else {
                    0.0
                };
                text.set_text(format!(
                    "{:.1}ms ({:.0} FPS)",
                    self.smoothed_frame_time_ms, fps
                ));
            }
        }
    }
}
