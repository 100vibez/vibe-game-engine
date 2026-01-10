//! Play mode functionality for the editor.
//!
//! Handles transitioning between edit/play/pause states and updating UI accordingly.

#![allow(dead_code)]

use uuid::Uuid;
use vibe_scene::SceneDocument;
use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

use crate::viewport::OrbitCamera;

use super::EditorApp;

/// The current play state of the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayState {
    /// Normal editor mode - scene can be edited.
    #[default]
    Editing,
    /// Scene is running - game systems are active.
    Playing,
    /// Scene is paused - game systems are suspended.
    Paused,
}

impl PlayState {
    /// Returns true if the editor is in editing mode.
    pub fn is_editing(&self) -> bool {
        matches!(self, PlayState::Editing)
    }

    /// Returns true if the editor is in playing or paused mode.
    pub fn is_play_mode(&self) -> bool {
        matches!(self, PlayState::Playing | PlayState::Paused)
    }

    /// Returns true if the scene is actively running.
    pub fn is_playing(&self) -> bool {
        matches!(self, PlayState::Playing)
    }

    /// Returns true if the scene is paused.
    pub fn is_paused(&self) -> bool {
        matches!(self, PlayState::Paused)
    }
}

/// Saved state before entering play mode.
///
/// This captures everything needed to restore the editor to its pre-play state.
#[derive(Clone)]
pub struct SavedPlayState {
    /// The scene document before play mode started (cloned).
    pub scene: SceneDocument,
    /// The camera state before play mode started.
    pub camera: OrbitCamera,
    /// The selection before play mode started.
    pub selection: Vec<Uuid>,
    /// Which scene tab was active when play started.
    pub scene_index: usize,
}

impl EditorApp {
    /// Returns the current play state.
    pub fn play_state(&self) -> PlayState {
        self.play_state
    }

    /// Returns whether the editor is in editing mode.
    pub fn is_editing(&self) -> bool {
        self.play_state.is_editing()
    }

    /// Returns whether the editor is in play mode (playing or paused).
    pub fn is_play_mode(&self) -> bool {
        self.play_state.is_play_mode()
    }

    /// Starts play mode by saving the current camera state and switching to playing.
    pub(super) fn play_scene(&mut self) {
        // Can only start playing from editing mode
        if !self.play_state.is_editing() {
            log::warn!("Cannot start play mode: already in play mode");
            return;
        }

        // Get camera state
        let camera = match &self.viewport {
            Some(viewport) => viewport.camera().clone(),
            None => return,
        };

        // Get active scene and its index from SceneManager
        let (scene_index, scene_clone, selection) = {
            let active_index = match self.scene_manager.active_index() {
                Some(idx) => idx,
                None => {
                    log::warn!("Cannot start play mode: no scene loaded");
                    return;
                }
            };
            let active_scene = match self.scene_manager.active_scene() {
                Some(s) => s,
                None => {
                    log::warn!("Cannot start play mode: no scene loaded");
                    return;
                }
            };
            (
                active_index,
                active_scene.document().clone(),
                active_scene.selection().to_vec(),
            )
        };

        // Save the current state
        self.saved_play_state = Some(SavedPlayState {
            scene: scene_clone,
            camera,
            selection,
            scene_index,
        });

        // Enter play mode
        self.play_state = PlayState::Playing;
        log::info!("Entered play mode");

        self.update_play_mode_ui();
        self.sync_hierarchy_tree();
    }

    /// Pauses play mode.
    pub(super) fn pause_scene(&mut self) {
        if !self.play_state.is_playing() {
            log::warn!("Cannot pause: not currently playing");
            return;
        }

        self.play_state = PlayState::Paused;
        log::info!("Scene paused");
        self.update_play_mode_ui();
    }

    /// Resumes play mode from paused state.
    pub(super) fn resume_scene(&mut self) {
        if !self.play_state.is_paused() {
            log::warn!("Cannot resume: not currently paused");
            return;
        }

        self.play_state = PlayState::Playing;
        log::info!("Scene resumed");
        self.update_play_mode_ui();
    }

    /// Stops play mode and restores the saved scene/camera state.
    pub(super) fn stop_scene(&mut self) {
        if !self.play_state.is_play_mode() {
            log::warn!("Cannot stop: not in play mode");
            return;
        }

        // Take the saved state
        let saved = match self.saved_play_state.take() {
            Some(s) => s,
            None => {
                log::error!("No saved state to restore!");
                self.play_state = PlayState::Editing;
                return;
            }
        };

        // Restore scene document and selection to the active scene
        if let Some(scene) = self.scene_manager.active_scene_mut() {
            // Replace the document with the saved one
            *scene.document_mut() = saved.scene;
            scene.set_selection(saved.selection);
            scene.mark_clean(); // Restored state is clean
        }

        // Restore camera state
        if let Some(viewport) = &mut self.viewport {
            *viewport.camera_mut() = saved.camera;
        }

        // Return to editing mode
        self.play_state = PlayState::Editing;
        log::info!("Exited play mode, state restored");

        self.update_play_mode_ui();
        self.sync_hierarchy_tree();
        self.inspected_entity = None; // Force inspector refresh
    }

    /// Toggles between play and edit modes.
    pub(super) fn toggle_play(&mut self) {
        if self.play_state.is_editing() {
            self.play_scene();
        } else {
            self.stop_scene();
        }
    }

    /// Toggles between playing and paused states.
    pub(super) fn toggle_pause(&mut self) {
        match self.play_state {
            PlayState::Playing => self.pause_scene(),
            PlayState::Paused => self.resume_scene(),
            PlayState::Editing => {}
        }
    }

    /// Updates the UI to reflect the current play state.
    ///
    /// This updates the play state indicator text and button styling.
    pub(super) fn update_play_mode_ui(&mut self) {
        let play_state = self.play_state;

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

        log::info!("Play mode UI updated: {:?}", self.play_state);
    }

    /// Handles play mode button clicks.
    pub(super) fn handle_play_mode_buttons(&mut self) {
        // Check if play button was clicked
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() && self.play_state.is_editing() {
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
                if button.was_clicked() && self.play_state.is_play_mode() {
                    self.stop_scene();
                }
            }
        }
    }
}
