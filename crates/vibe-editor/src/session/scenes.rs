//! Scene operations: new, open, save, close, commands and selection.

use std::path::{Path, PathBuf};
use std::time::Instant;

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::commands::Command;
use crate::scene::{starter, OpenScene};

use super::{autosave, EditorSession, NoticeLevel};

/// An open scene with changes that closing it would lose; see
/// [`EditorSession::unsaved_scenes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedScene {
    /// The scene's tab id, which stays the same while it is open.
    pub tab_id: u64,
    /// The name the editor shows for the scene.
    pub name: String,
    /// Whether the scene has a file to save to. Without one it needs Save As.
    pub has_file: bool,
}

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
    /// Creates a new scene without entities and makes it active: File > New Empty Scene
    /// (REQ-EDITOR-098).
    ///
    /// Refused in play mode, which belongs to the scene it started in; a notice says so.
    pub fn new_scene(&mut self) {
        self.create_scene(|_| {});
    }

    /// Creates a new scene with a sun, a sky and a camera exposed for them
    /// ([`starter::add_daylight`]) and makes it active: File > New Scene (REQ-EDITOR-097).
    ///
    /// Refused in play mode, as [`Self::new_scene`] is.
    pub fn new_daylight_scene(&mut self) {
        self.create_scene(starter::add_daylight);
    }

    /// Creates a new scene, lets `fill` add its first entities, and makes it active. The
    /// camera of the viewport goes back to the view it starts with (REQ-EDITOR-170).
    fn create_scene(&mut self, fill: impl FnOnce(&mut SceneDocument)) {
        if self.refused_in_play("create a scene") {
            return;
        }
        self.camera.reset();
        let scene = self.scenes.new_scene_with(fill);
        let name = scene.display_name().to_string();
        self.notify(NoticeLevel::Info, format!("Created new scene: {name}"));
    }

    /// Opens a scene file, or activates it when it is already open.
    ///
    /// A scene that was not open is first seen from its active camera, when it has one
    /// (REQ-EDITOR-170). Returns `true` when the scene is now the active one. Refused in play
    /// mode; a notice says so.
    pub fn open_scene(&mut self, path: &Path) -> bool {
        if self.refused_in_play("open a scene") {
            return false;
        }
        let was_open = self.scenes.find_by_path(path).is_some();
        match self.scenes.open_scene(path) {
            Ok((_, scene)) => {
                let tab_id = scene.tab_id();
                let name = scene.display_name().to_string();
                let path_str = path.to_string_lossy();
                self.notify(
                    NoticeLevel::Info,
                    format!("Opened scene: {name} ({path_str})"),
                );
                self.add_recent_file(&path_str);
                self.look_for_autosave(tab_id);
                if !was_open {
                    self.look_from_scene_camera();
                }
                true
            }
            Err(e) => {
                self.notify(NoticeLevel::Error, format!("Failed to open scene: {e}"));
                false
            }
        }
    }

    /// Makes the open scene `tab_id` the active one. Returns `true` when it is now active.
    ///
    /// Refused in play mode, which belongs to the scene it started in.
    pub fn activate_scene(&mut self, tab_id: u64) -> bool {
        self.play_state.is_editing() && self.scenes.set_active_by_tab_id(tab_id)
    }

    /// Closes the open scene `tab_id` without saving it. Returns `true` when it was closed.
    ///
    /// When it was the active scene, the scene that takes its place in the order becomes
    /// active, or the last one. Refused in play mode.
    pub fn close_scene(&mut self, tab_id: u64) -> bool {
        if !self.play_state.is_editing() {
            return false;
        }
        let Some(index) = self.scenes.find_by_tab_id(tab_id) else {
            return false;
        };
        let Some(scene) = self.scenes.close_scene(index) else {
            return false;
        };
        // The user saved the scene or chose not to: its autosaved copy has no use.
        if let Some(path) = scene.path() {
            autosave::remove_copy(path);
        }
        let name = scene.display_name().to_string();
        self.notify(NoticeLevel::Info, format!("Closed scene: {name}"));
        true
    }

    /// Saves the active scene to its file.
    ///
    /// `now` restarts the autosave interval.
    pub fn save_active_scene(&mut self, now: Instant) -> SaveOutcome {
        match self.active_tab_id() {
            Some(tab_id) => self.save_scene(tab_id, now),
            None => self.no_scene_to_save(),
        }
    }

    /// Saves the active scene to `path`, which becomes its file.
    ///
    /// `now` restarts the autosave interval.
    pub fn save_active_scene_as(&mut self, path: &Path, now: Instant) -> SaveOutcome {
        match self.active_tab_id() {
            Some(tab_id) => self.save_scene_as(tab_id, path, now),
            None => self.no_scene_to_save(),
        }
    }

    /// Saves the open scene `tab_id` to its file, whether it is active or not.
    ///
    /// `now` restarts the autosave interval.
    pub fn save_scene(&mut self, tab_id: u64, now: Instant) -> SaveOutcome {
        let Some(index) = self.scenes.find_by_tab_id(tab_id) else {
            return self.no_scene_to_save();
        };
        let Some(scene) = self.scenes.get_mut(index) else {
            return self.no_scene_to_save();
        };
        if scene.path().is_none() {
            return SaveOutcome::NeedsPath;
        }
        let result = scene.save();
        let message = format!("Saved scene: {}", scene.display_name());
        self.finish_save(index, result, message, now)
    }

    /// Saves the open scene `tab_id` to `path`, which becomes its file.
    ///
    /// The autosaved copy of the file the scene had before is removed too: its changes are
    /// in `path` now. `now` restarts the autosave interval.
    pub fn save_scene_as(&mut self, tab_id: u64, path: &Path, now: Instant) -> SaveOutcome {
        let Some(index) = self.scenes.find_by_tab_id(tab_id) else {
            return self.no_scene_to_save();
        };
        let Some(scene) = self.scenes.get_mut(index) else {
            return self.no_scene_to_save();
        };
        let old_path = scene.path().map(Path::to_path_buf);
        let result = scene.save_as(path);
        let name = scene.display_name().to_string();
        let message = format!("Saved scene: {name} ({})", path.to_string_lossy());
        let outcome = self.finish_save(index, result, message, now);
        if let (SaveOutcome::Saved, Some(old_path)) = (outcome, old_path) {
            autosave::remove_copy(&old_path);
        }
        outcome
    }

    /// Whether the editor is in play mode, where the active scene must stay; then a notice
    /// says that it cannot `action`.
    fn refused_in_play(&mut self, action: &str) -> bool {
        if self.play_state.is_editing() {
            return false;
        }
        self.notify(
            NoticeLevel::Warn,
            format!("Cannot {action} during Play: stop it first"),
        );
        true
    }

    /// The tab id of the active scene.
    fn active_tab_id(&self) -> Option<u64> {
        self.scenes.active_scene().map(OpenScene::tab_id)
    }

    /// Reports that there is no scene to save.
    fn no_scene_to_save(&mut self) -> SaveOutcome {
        self.notify(NoticeLevel::Warn, "No scene to save");
        SaveOutcome::NoScene
    }

    /// Reports a save of the scene at `index`, and on success records its file and saves the
    /// asset registry.
    fn finish_save(
        &mut self,
        index: usize,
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
            .get(index)
            .and_then(OpenScene::path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        self.add_recent_file(&path);
        autosave::remove_copy(Path::new(&path));
        self.last_autosave = Some(now);
        if let Err(e) = self.save_asset_registry() {
            log::warn!("Failed to save asset registry: {e}");
        }
        SaveOutcome::Saved
    }

    /// The open scenes whose changes would be lost if they were closed now, in the order
    /// they were opened.
    ///
    /// That is every scene with unsaved changes, except an untitled scene that holds nothing:
    /// no entity, no description and no metadata.
    #[must_use]
    pub fn unsaved_scenes(&self) -> Vec<UnsavedScene> {
        self.scenes
            .iter()
            .filter(|scene| scene.is_dirty() && !is_blank_untitled(scene))
            .map(|scene| UnsavedScene {
                tab_id: scene.tab_id(),
                name: scene.display_name().to_string(),
                has_file: scene.path().is_some(),
            })
            .collect()
    }

    /// The folder in which the file dialogs for scenes start: the `Scenes` folder of the
    /// project's content folder if it exists, else the content folder, else the project
    /// folder. `None` without a project.
    #[must_use]
    pub fn scene_folder(&self) -> Option<PathBuf> {
        let project = self.project.as_ref()?;
        let content = project
            .paths
            .primary_content_dir()
            .cloned()
            .unwrap_or_else(|| project.root.clone());
        let scenes = content.join("Scenes");
        Some(if scenes.is_dir() { scenes } else { content })
    }

    /// Executes a command on the active scene and records it for undo.
    ///
    /// Returns `true` when the command ran. Refused in play mode, where the scene cannot be
    /// changed; a notice says so.
    pub fn execute_command(&mut self, command: Box<dyn Command>) -> bool {
        if self.refused_in_play("change the scene") {
            return false;
        }
        self.change_active_scene(|scene| scene.execute_command(command))
    }

    /// Undoes the last command of the active scene. Returns `true` when one was undone.
    ///
    /// Refused in play mode, like every change of the scene; a notice says so.
    pub fn undo(&mut self) -> bool {
        if self.refused_in_play("undo") {
            return false;
        }
        self.change_active_scene(OpenScene::undo)
    }

    /// Redoes the last undone command. Returns `true` when one was redone.
    ///
    /// Refused in play mode, like every change of the scene; a notice says so.
    pub fn redo(&mut self) -> bool {
        if self.refused_in_play("redo") {
            return false;
        }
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

    /// Selects every entity of the active scene. Returns how many are selected.
    pub fn select_all(&mut self) -> usize {
        let Some(document) = self.active_document() else {
            return 0;
        };
        let all: Vec<Uuid> = document.entities.iter().map(|entity| entity.id).collect();
        let count = all.len();
        self.set_selection(all);
        count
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

/// Whether `scene` is untitled and holds nothing that closing it would lose: it is empty, or
/// still as File > New Scene made it.
fn is_blank_untitled(scene: &OpenScene) -> bool {
    let document = scene.document();
    let empty = document.entities.is_empty()
        && document.description.is_none()
        && document.metadata.is_empty();
    scene.path().is_none() && (empty || scene.is_as_created())
}
