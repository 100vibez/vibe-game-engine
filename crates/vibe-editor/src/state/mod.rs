//! Editor state management.

#![allow(dead_code)]

mod recent_projects;

pub use recent_projects::{RecentProject, RecentProjectsManager};

use std::path::{Path, PathBuf};

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::app::project_ops::ProjectState;
use crate::viewport::OrbitCamera;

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

/// Saved editor state before entering play mode.
#[derive(Clone)]
pub struct SavedEditorState {
    /// The scene document before play mode started.
    pub scene: SceneDocument,
    /// The camera state before play mode started.
    pub camera: OrbitCamera,
    /// The selection before play mode started.
    pub selection: Vec<Uuid>,
}

/// The editor state, managing scenes, selection, and play mode.
pub struct EditorState {
    /// Current scene document.
    scene: Option<SceneDocument>,

    /// Currently selected entity IDs.
    selection: Vec<Uuid>,

    /// Whether the scene has unsaved changes.
    dirty: bool,

    /// Path to the current scene file (absolute path).
    scene_path: Option<String>,

    /// Current play state of the editor.
    play_state: PlayState,

    /// Saved editor state before entering play mode.
    saved_state: Option<SavedEditorState>,

    /// Current project state (None if no project loaded).
    /// Scenes are relative to the project's content directory when a project is loaded.
    project: Option<ProjectState>,
}

impl EditorState {
    /// Creates a new editor state.
    pub fn new() -> Self {
        Self {
            scene: None,
            selection: Vec::new(),
            dirty: false,
            scene_path: None,
            play_state: PlayState::default(),
            saved_state: None,
            project: None,
        }
    }

    // -------------------------------------------------------------------------
    // Play mode operations
    // -------------------------------------------------------------------------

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

    /// Starts play mode, saving the current state for later restoration.
    ///
    /// # Arguments
    ///
    /// * `camera` - The current camera state to save.
    ///
    /// # Returns
    ///
    /// `true` if play mode was started, `false` if already in play mode or no scene.
    pub fn play_scene(&mut self, camera: OrbitCamera) -> bool {
        // Can only start playing from editing mode
        if !self.play_state.is_editing() {
            log::warn!("Cannot start play mode: already in play mode");
            return false;
        }

        // Must have a scene to play
        let scene = match &self.scene {
            Some(s) => s.clone(),
            None => {
                log::warn!("Cannot start play mode: no scene loaded");
                return false;
            }
        };

        // Save the current state
        self.saved_state = Some(SavedEditorState {
            scene,
            camera,
            selection: self.selection.clone(),
        });

        // Enter play mode
        self.play_state = PlayState::Playing;
        log::info!("Entered play mode");
        true
    }

    /// Pauses the scene if currently playing.
    ///
    /// # Returns
    ///
    /// `true` if paused, `false` if not currently playing.
    pub fn pause_scene(&mut self) -> bool {
        if !self.play_state.is_playing() {
            log::warn!("Cannot pause: not currently playing");
            return false;
        }

        self.play_state = PlayState::Paused;
        log::info!("Scene paused");
        true
    }

    /// Resumes the scene if currently paused.
    ///
    /// # Returns
    ///
    /// `true` if resumed, `false` if not currently paused.
    pub fn resume_scene(&mut self) -> bool {
        if !self.play_state.is_paused() {
            log::warn!("Cannot resume: not currently paused");
            return false;
        }

        self.play_state = PlayState::Playing;
        log::info!("Scene resumed");
        true
    }

    /// Stops play mode and restores the saved state.
    ///
    /// # Returns
    ///
    /// The saved camera state if play mode was stopped, `None` if not in play mode.
    pub fn stop_scene(&mut self) -> Option<OrbitCamera> {
        if !self.play_state.is_play_mode() {
            log::warn!("Cannot stop: not in play mode");
            return None;
        }

        // Restore the saved state
        let saved = self.saved_state.take()?;
        self.scene = Some(saved.scene);
        self.selection = saved.selection;

        // Return to editing mode
        self.play_state = PlayState::Editing;
        log::info!("Exited play mode, state restored");

        Some(saved.camera)
    }

    /// Toggles between play and edit modes.
    ///
    /// If editing, starts playing. If playing or paused, stops.
    pub fn toggle_play(&mut self, camera: OrbitCamera) -> Option<OrbitCamera> {
        if self.play_state.is_editing() {
            self.play_scene(camera);
            None
        } else {
            self.stop_scene()
        }
    }

    /// Toggles between playing and paused states.
    ///
    /// Only works when in play mode (playing or paused).
    pub fn toggle_pause(&mut self) -> bool {
        match self.play_state {
            PlayState::Playing => self.pause_scene(),
            PlayState::Paused => self.resume_scene(),
            PlayState::Editing => {
                log::warn!("Cannot toggle pause: not in play mode");
                false
            }
        }
    }

    /// Returns a reference to the current scene.
    pub fn scene(&self) -> Option<&SceneDocument> {
        self.scene.as_ref()
    }

    /// Returns a mutable reference to the current scene.
    pub fn scene_mut(&mut self) -> Option<&mut SceneDocument> {
        self.scene.as_mut()
    }

    /// Creates a new empty scene.
    pub fn new_scene(&mut self) {
        self.scene = Some(SceneDocument::new("Untitled Scene"));
        self.selection.clear();
        self.dirty = false;
        self.scene_path = None;
    }

    /// Opens a scene from a file path.
    pub fn open_scene(&mut self, path: &str) -> Result<(), String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

        let scene: SceneDocument =
            serde_json::from_str(&content).map_err(|e| format!("Failed to parse scene: {}", e))?;

        self.scene = Some(scene);
        self.selection.clear();
        self.dirty = false;
        self.scene_path = Some(path.to_string());

        log::info!("Opened scene: {}", path);
        Ok(())
    }

    /// Saves the current scene.
    pub fn save_scene(&mut self) -> Result<(), String> {
        let path = self.scene_path.as_ref().ok_or("No scene path set")?;

        self.save_scene_as(path.clone())
    }

    /// Saves the scene to a specific path.
    pub fn save_scene_as(&mut self, path: String) -> Result<(), String> {
        let scene = self.scene.as_ref().ok_or("No scene to save")?;

        let content = serde_json::to_string_pretty(scene)
            .map_err(|e| format!("Failed to serialize scene: {}", e))?;

        std::fs::write(&path, content).map_err(|e| format!("Failed to write file: {}", e))?;

        self.scene_path = Some(path.clone());
        self.dirty = false;

        log::info!("Saved scene: {}", path);
        Ok(())
    }

    /// Returns the current selection.
    pub fn selection(&self) -> &[Uuid] {
        &self.selection
    }

    /// Sets the selection.
    pub fn set_selection(&mut self, selection: Vec<Uuid>) {
        self.selection = selection;
    }

    /// Clears the selection.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Returns whether the scene has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the scene as modified.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Returns the scene file path.
    pub fn scene_path(&self) -> Option<&str> {
        self.scene_path.as_deref()
    }

    // -------------------------------------------------------------------------
    // Project operations
    // -------------------------------------------------------------------------

    /// Returns a reference to the current project state.
    pub fn project(&self) -> Option<&ProjectState> {
        self.project.as_ref()
    }

    /// Returns a mutable reference to the current project state.
    pub fn project_mut(&mut self) -> Option<&mut ProjectState> {
        self.project.as_mut()
    }

    /// Sets the current project state.
    ///
    /// This should be called when a project is loaded or created.
    pub fn set_project(&mut self, project: Option<ProjectState>) {
        self.project = project;
    }

    /// Returns true if a project is currently loaded.
    pub fn has_project(&self) -> bool {
        self.project.is_some()
    }

    /// Returns the project name if a project is loaded.
    pub fn project_name(&self) -> Option<&str> {
        self.project.as_ref().map(|p| p.name())
    }

    /// Returns the project root path if a project is loaded.
    pub fn project_root(&self) -> Option<&Path> {
        self.project.as_ref().map(|p| p.root.as_path())
    }

    /// Gets the current scene path relative to the project content root.
    ///
    /// If no project is loaded, returns `None`.
    /// If the scene path is not within the project content directories, returns `None`.
    ///
    /// # Arguments
    ///
    /// * `project_root` - The project root directory (for explicit override, otherwise uses internal project)
    ///
    /// # Returns
    ///
    /// The scene path relative to the primary content directory, or `None` if not applicable.
    pub fn scene_path_relative_to_project(&self, project_root: &Path) -> Option<PathBuf> {
        let scene_path = self.scene_path.as_ref()?;
        let scene_path = Path::new(scene_path);

        // Use provided project_root to find content directory
        // By convention, content is in "Content" subdirectory
        let content_dir = project_root.join("Content");

        // Try to strip the content directory prefix
        scene_path
            .strip_prefix(&content_dir)
            .ok()
            .map(|p| p.to_path_buf())
    }

    /// Resolves a project-relative scene path to an absolute path.
    ///
    /// This converts a path like `Scenes/Main.vscene` to an absolute path
    /// within the project's primary content directory.
    ///
    /// # Arguments
    ///
    /// * `project_root` - The project root directory
    /// * `relative_path` - The scene path relative to the content directory
    ///
    /// # Returns
    ///
    /// The absolute path to the scene file.
    pub fn resolve_scene_path(&self, project_root: &Path, relative_path: &Path) -> PathBuf {
        project_root.join("Content").join(relative_path)
    }

    /// Gets the scene path relative to the current project's content directory.
    ///
    /// This is a convenience method that uses the internally stored project state.
    ///
    /// # Returns
    ///
    /// The relative scene path, or `None` if no project is loaded or scene is not in project.
    pub fn current_scene_relative_path(&self) -> Option<PathBuf> {
        let project = self.project.as_ref()?;
        let scene_path = self.scene_path.as_ref()?;
        let scene_path = Path::new(scene_path);

        // Try to find the scene in any of the project's content directories
        for content_dir in &project.paths.content_dirs {
            if let Ok(relative) = scene_path.strip_prefix(content_dir) {
                return Some(relative.to_path_buf());
            }
        }

        None
    }

    /// Resolves a relative scene path using the current project's content directory.
    ///
    /// This is a convenience method that uses the internally stored project state.
    ///
    /// # Arguments
    ///
    /// * `relative_path` - The scene path relative to the content directory
    ///
    /// # Returns
    ///
    /// The absolute path, or `None` if no project is loaded.
    pub fn resolve_scene_path_from_project(&self, relative_path: &Path) -> Option<PathBuf> {
        let project = self.project.as_ref()?;
        let primary_content = project.paths.primary_content_dir()?;
        Some(primary_content.join(relative_path))
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}
