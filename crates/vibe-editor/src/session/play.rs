//! Play mode: enter, pause, resume and stop. Play starts the program of the game on the
//! scene, and Stop ends it (`game.rs`, ADR-0033). Stop puts the scene back as it was before
//! Play, but after a Play in the Viewport, whose changes it keeps (`live_edits.rs`,
//! ADR-0115).

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::viewport::OrbitCamera;

use super::EditorSession;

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
    #[must_use]
    pub fn is_editing(&self) -> bool {
        matches!(self, PlayState::Editing)
    }

    /// Returns true if the editor is in playing or paused mode.
    #[must_use]
    pub fn is_play_mode(&self) -> bool {
        matches!(self, PlayState::Playing | PlayState::Paused)
    }

    /// Returns true if the scene is actively running.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        matches!(self, PlayState::Playing)
    }

    /// Returns true if the scene is paused.
    #[must_use]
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
    /// Whether the scene had unsaved changes when play started.
    pub dirty: bool,
}

impl EditorSession {
    /// The current play state.
    #[must_use]
    pub fn play_state(&self) -> PlayState {
        self.play_state
    }

    /// Enters play mode, keeping a copy of the active scene, its selection and the camera,
    /// and starts the program of the game on the scene, when the project names one: the
    /// scene is written into [`EditorSession::play_scene_file`], the program writes the
    /// component types, and then runs the scene (ADR-0033). See
    /// [`EditorSession::update_game`].
    ///
    /// Returns `true` when play mode started: the editor was editing, no program of the
    /// game ran, a scene is active, and the scene was written and the program started when
    /// the project names one.
    pub fn play(&mut self) -> bool {
        if !self.play_state.is_editing() {
            log::warn!("Cannot start play mode: already in play mode");
            return false;
        }
        if self.game.is_some() {
            let message = "Cannot start Play while the program of the game runs";
            self.notify(super::NoticeLevel::Warn, message);
            return false;
        }
        let (Some(scene_index), Some(scene)) =
            (self.scenes.active_index(), self.scenes.active_scene())
        else {
            log::warn!("Cannot start play mode: no scene loaded");
            return false;
        };
        let saved = SavedPlayState {
            scene: scene.document().clone(),
            camera: self.camera.clone(),
            selection: scene.selection().to_vec(),
            scene_index,
            dirty: scene.is_dirty(),
        };
        self.keep_view();
        self.remember_open_scenes();
        self.begin_live_edits();
        if !self.start_game_for_play() {
            self.live_edits = super::live_edits::LiveEdits::default();
            return false;
        }
        self.saved_play_state = Some(saved);
        self.play_state = PlayState::Playing;
        self.start_live_history();
        log::info!("Entered play mode");
        true
    }

    /// Makes Play show the game in a window of its own (`true`) or in the Viewport, from the
    /// next Play on, and saves the preferences (REQ-EDITOR-250).
    pub fn set_play_in_window(&mut self, in_window: bool) {
        self.preferences.play.in_window = in_window;
        if let Err(error) = self.save_preferences() {
            log::warn!("The preferences are not saved: {error}");
        }
    }

    /// Pauses a playing scene. Returns `true` when the state changed. A program of the
    /// game that runs cannot be paused from the editor.
    pub fn pause(&mut self) -> bool {
        if !self.play_state.is_playing() {
            log::warn!("Cannot pause: not currently playing");
            return false;
        }
        if self.game.is_some() {
            let message = "Cannot pause the game: it runs in a program of its own";
            self.notify(super::NoticeLevel::Warn, message);
            return false;
        }
        self.play_state = PlayState::Paused;
        log::info!("Scene paused");
        true
    }

    /// Resumes a paused scene. Returns `true` when the state changed.
    pub fn resume(&mut self) -> bool {
        if !self.play_state.is_paused() {
            log::warn!("Cannot resume: not currently paused");
            return false;
        }
        self.play_state = PlayState::Playing;
        log::info!("Scene resumed");
        true
    }

    /// Leaves play mode: ends the program of the game, if one runs, and restores the
    /// scene, the selection and the camera saved by [`EditorSession::play`]. The scene has
    /// unsaved changes afterwards exactly when it had them before.
    ///
    /// After a Play that showed the game in the Viewport, the changes of the scene made
    /// during Play stay, as undo steps after those of before Play, and Edit > Undo Changes
    /// Made During Play takes them all back ([`EditorSession::undo_play_changes`]); with the
    /// preference `play.keep_edits` off the scene and its history are put back as above
    /// (REQ-EDITOR-262).
    ///
    /// Outside play mode it ends a program of the game that writes the component types
    /// ([`EditorSession::write_component_types`]), so that a run that does not end can be
    /// cancelled.
    ///
    /// Returns `true` when the state was restored or a program was ended.
    pub fn stop(&mut self) -> bool {
        if !self.play_state.is_play_mode() {
            if self.game.is_some() {
                self.stop_game();
                return true;
            }
            log::warn!("Cannot stop: not in play mode");
            return false;
        }
        self.end_transform_drag();
        self.stop_game();
        self.end_viewport_game();
        let Some(saved) = self.saved_play_state.take() else {
            self.play_state = PlayState::Editing;
            log::error!("No saved state to restore!");
            return false;
        };
        let saved = self.end_live_edits(saved);
        self.play_state = PlayState::Editing;
        let Some(saved) = saved else {
            log::info!("Exited play mode, the changes of the scene kept");
            return true;
        };
        if let Some(scene) = self.scenes.active_scene_mut() {
            *scene.document_mut() = saved.scene;
            scene.set_selection(saved.selection);
            if saved.dirty {
                scene.mark_dirty();
            } else {
                scene.mark_clean();
            }
        }
        self.camera = saved.camera;
        log::info!("Exited play mode, state restored");
        true
    }
}
