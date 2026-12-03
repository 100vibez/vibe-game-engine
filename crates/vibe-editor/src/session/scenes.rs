//! Scene operations: new, open, save, autosave, commands and selection.

use std::path::Path;
use std::time::{Duration, Instant};

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::commands::Command;
use crate::scene::OpenScene;

use super::{EditorSession, NoticeLevel};

/// What [`EditorSession::save_active_scene`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    /// The scene was written to its file.
    Saved,
    /// The scene has no file yet: ask for a path and call
    /// [`EditorSession::save_active_scene_as`].
    NeedsPath,
    /// There is no active scene.
    NoScene,
    /// Writing failed; a notice carries the reason.
    Failed,
}

impl EditorSession {
    /// Creates a new empty scene and makes it active.
    pub fn new_scene(&mut self) {
        let name = self.scenes.new_scene().display_name().to_string();
        self.notify(NoticeLevel::Info, format!("Created new scene: {name}"));
    }

    /// Opens a scene file, or activates it when it is already open.
    ///
    /// Returns `true` when the scene is now the active one.
    pub fn open_scene(&mut self, path: &Path) -> bool {
        match self.scenes.open_scene(path) {
            Ok((_, scene)) => {
                let name = scene.display_name().to_string();
                let path_str = path.to_string_lossy();
                self.notify(
                    NoticeLevel::Info,
                    format!("Opened scene: {name} ({path_str})"),
                );
                self.add_recent_file(&path_str);
                true
            }
            Err(e) => {
                self.notify(NoticeLevel::Error, format!("Failed to open scene: {e}"));
                false
            }
        }
    }

    /// Saves the active scene to its file.
    ///
    /// `now` restarts the autosave interval.
    pub fn save_active_scene(&mut self, now: Instant) -> SaveOutcome {
        let Some(scene) = self.scenes.active_scene_mut() else {
            self.notify(NoticeLevel::Warn, "No scene to save");
            return SaveOutcome::NoScene;
        };
        if scene.path().is_none() {
            return SaveOutcome::NeedsPath;
        }
        let result = scene.save();
        let name = scene.display_name().to_string();
        self.finish_save(result, format!("Saved scene: {name}"), now)
    }

    /// Saves the active scene to `path`, which becomes its file.
    ///
    /// `now` restarts the autosave interval.
    pub fn save_active_scene_as(&mut self, path: &Path, now: Instant) -> SaveOutcome {
        let Some(scene) = self.scenes.active_scene_mut() else {
            self.notify(NoticeLevel::Warn, "No scene to save");
            return SaveOutcome::NoScene;
        };
        let result = scene.save_as(path);
        let name = scene.display_name().to_string();
        let message = format!("Saved scene: {name} ({})", path.to_string_lossy());
        self.finish_save(result, message, now)
    }

    /// Reports a save, and on success records the file and saves the asset registry.
    fn finish_save(
        &mut self,
        result: Result<(), String>,
        message: String,
        now: Instant,
    ) -> SaveOutcome {
        if let Err(e) = result {
            self.notify(NoticeLevel::Error, format!("Failed to save scene: {e}"));
            return SaveOutcome::Failed;
        }
        self.notify(NoticeLevel::Info, message);
        let path = self
            .scenes
            .active_scene()
            .and_then(OpenScene::path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        self.add_recent_file(&path);
        self.last_autosave = Some(now);
        if let Err(e) = self.save_asset_registry() {
            log::warn!("Failed to save asset registry: {e}");
        }
        SaveOutcome::Saved
    }

    /// Saves the active scene when autosave is due.
    ///
    /// Autosave is due when it is enabled in the preferences, the scene has unsaved changes
    /// and a file, and the interval has passed since the last save. Returns `true` when the
    /// scene was saved.
    pub fn autosave_if_due(&mut self, now: Instant) -> bool {
        if !self.preferences.auto_save {
            return false;
        }
        let due = self
            .scenes
            .active_scene()
            .is_some_and(|s| s.is_dirty() && s.path().is_some());
        if !due {
            return false;
        }
        let interval = Duration::from_secs(self.preferences.auto_save_interval_secs as u64);
        let interval_passed = self
            .last_autosave
            .is_none_or(|last| now.duration_since(last) >= interval);
        if !interval_passed {
            return false;
        }
        let Some(scene) = self.scenes.active_scene_mut() else {
            return false;
        };
        let result = scene.save();
        let path = scene
            .path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        match result {
            Ok(()) => {
                self.last_autosave = Some(now);
                self.notify(NoticeLevel::Info, format!("Autosaved: {path}"));
                true
            }
            Err(e) => {
                self.notify(NoticeLevel::Error, format!("Autosave failed: {e}"));
                false
            }
        }
    }

    /// Executes a command on the active scene and records it for undo.
    ///
    /// Returns `true` when the command ran.
    pub fn execute_command(&mut self, command: Box<dyn Command>) -> bool {
        self.change_active_scene(|scene| scene.execute_command(command))
    }

    /// Undoes the last command of the active scene. Returns `true` when one was undone.
    pub fn undo(&mut self) -> bool {
        self.change_active_scene(OpenScene::undo)
    }

    /// Redoes the last undone command. Returns `true` when one was redone.
    pub fn redo(&mut self) -> bool {
        self.change_active_scene(OpenScene::redo)
    }

    /// Runs `change` on the active scene and marks the scene dirty when it reports a change.
    fn change_active_scene(&mut self, change: impl FnOnce(&mut OpenScene) -> bool) -> bool {
        let Some(scene) = self.scenes.active_scene_mut() else {
            return false;
        };
        let changed = change(scene);
        if changed {
            scene.mark_dirty();
        }
        changed
    }

    /// Whether the active scene has a command to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.scenes.active_scene().is_some_and(OpenScene::can_undo)
    }

    /// Whether the active scene has a command to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.scenes.active_scene().is_some_and(OpenScene::can_redo)
    }

    /// The document of the active scene.
    #[must_use]
    pub fn active_document(&self) -> Option<&SceneDocument> {
        self.scenes.active_scene().map(OpenScene::document)
    }

    /// The document of the active scene, for direct changes that bypass undo.
    pub fn active_document_mut(&mut self) -> Option<&mut SceneDocument> {
        self.scenes.active_scene_mut().map(OpenScene::document_mut)
    }

    /// The selected entities of the active scene.
    #[must_use]
    pub fn selection(&self) -> &[Uuid] {
        self.scenes.active_scene().map_or(&[], OpenScene::selection)
    }

    /// Selects entities in the active scene and clears the asset selection: the two are
    /// mutually exclusive.
    pub fn set_selection(&mut self, selection: Vec<Uuid>) {
        self.selected_asset_path = None;
        if let Some(scene) = self.scenes.active_scene_mut() {
            scene.set_selection(selection);
        }
    }

    /// Clears the entity selection of the active scene.
    pub fn clear_selection(&mut self) {
        if let Some(scene) = self.scenes.active_scene_mut() {
            scene.clear_selection();
        }
    }

    /// Whether the active scene has unsaved changes.
    #[must_use]
    pub fn is_active_scene_dirty(&self) -> bool {
        self.scenes.active_scene().is_some_and(OpenScene::is_dirty)
    }

    /// Marks the active scene as having unsaved changes.
    pub fn mark_active_scene_dirty(&mut self) {
        if let Some(scene) = self.scenes.active_scene_mut() {
            scene.mark_dirty();
        }
    }
}
