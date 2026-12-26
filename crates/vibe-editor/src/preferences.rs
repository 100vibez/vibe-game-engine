//! Editor preferences management.
//!
//! This module handles saving and loading editor preferences to/from a JSON file.
//! Preferences are stored in a platform-appropriate location:
//! - macOS: ~/Library/Application Support/vibe-editor/preferences.json
//! - Linux: ~/.config/vibe-editor/preferences.json
//! - Windows: %APPDATA%\vibe-editor\preferences.json
//!
//! Falls back to ~/.vibe-editor/preferences.json if the platform-specific
//! directory cannot be determined.

mod markers;
mod play;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use markers::{IconSize, MarkerGroup, MarkerPreferences};
pub use play::{PlayPreferences, DEFAULT_RELEASE_KEYS};

/// Maximum number of recent files to track.
const MAX_RECENT_FILES: usize = 10;

/// Manages the list of recently opened scene files.
///
/// This struct tracks the most recently opened scene files, maintaining
/// them in order with the most recent at the front. It handles deduplication
/// and limits the list to a configurable maximum.
///
/// # Example
///
/// ```
/// use vibe_editor::preferences::RecentFilesManager;
///
/// let mut manager = RecentFilesManager::new();
/// manager.add("/path/to/scene1.json");
/// manager.add("/path/to/scene2.json");
///
/// // Most recent is first
/// assert_eq!(manager.get_recent()[0].to_str(), Some("/path/to/scene2.json"));
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFilesManager {
    /// List of recent file paths, most recent first.
    files: Vec<PathBuf>,
    /// Maximum number of entries to keep.
    #[serde(default = "default_max_entries")]
    max_entries: usize,
}

fn default_max_entries() -> usize {
    MAX_RECENT_FILES
}

impl RecentFilesManager {
    /// Creates a new empty recent files manager.
    #[must_use]
    pub fn new() -> Self {
        Self {
            files: Vec::new(),
            max_entries: MAX_RECENT_FILES,
        }
    }

    /// Creates a new recent files manager with a custom max entries limit.
    #[must_use]
    pub fn with_max_entries(max_entries: usize) -> Self {
        Self {
            files: Vec::new(),
            max_entries,
        }
    }

    /// Adds a file path to the front of the recent files list.
    ///
    /// If the path already exists in the list, it is moved to the front.
    /// If the list exceeds the maximum entries, the oldest entry is removed.
    ///
    /// # Arguments
    ///
    /// * `path` - The file path to add
    pub fn add(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref().to_path_buf();

        // Remove existing entry if present (to move it to front)
        self.files.retain(|p| p != &path);

        // Add to front
        self.files.insert(0, path);

        // Trim to max entries
        if self.files.len() > self.max_entries {
            self.files.truncate(self.max_entries);
        }
    }

    /// Returns a slice of the recent file paths.
    ///
    /// Files are ordered with most recent first.
    #[must_use]
    pub fn get_recent(&self) -> &[PathBuf] {
        &self.files
    }

    /// Removes a specific file from the recent files list.
    ///
    /// This is useful when a file no longer exists or has been deleted.
    ///
    /// # Arguments
    ///
    /// * `path` - The file path to remove
    pub fn remove(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref();
        self.files.retain(|p| p != path);
    }

    /// Puts `new` in the place of `old`, for a file that moved. The other entry of `new` goes.
    pub fn replace(&mut self, old: &Path, new: &Path) {
        self.files.retain(|path| path != new);
        for path in self.files.iter_mut().filter(|path| *path == old) {
            path.clone_from(&new.to_path_buf());
        }
    }

    /// Clears all recent files.
    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// Returns the number of recent files.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Returns true if there are no recent files.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Returns the maximum number of entries.
    #[must_use]
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Sets the maximum number of entries.
    ///
    /// If the current list is longer than the new maximum, it is truncated.
    pub fn set_max_entries(&mut self, max_entries: usize) {
        self.max_entries = max_entries;
        if self.files.len() > max_entries {
            self.files.truncate(max_entries);
        }
    }

    /// Removes entries for files that no longer exist on disk.
    ///
    /// Returns the number of entries removed.
    pub fn prune_missing(&mut self) -> usize {
        let initial_len = self.files.len();
        self.files.retain(|p| p.exists());
        initial_len - self.files.len()
    }

    /// Returns the most recently opened file, if any.
    #[must_use]
    pub fn most_recent(&self) -> Option<&PathBuf> {
        self.files.first()
    }

    /// Returns an iterator over the recent files.
    pub fn iter(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.iter()
    }

    /// Creates from an existing Vec of paths.
    #[must_use]
    pub fn from_vec(files: Vec<PathBuf>) -> Self {
        let mut manager = Self::new();
        manager.files = files;
        if manager.files.len() > manager.max_entries {
            manager.files.truncate(manager.max_entries);
        }
        manager
    }
}

impl Default for RecentFilesManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Project-related preferences.
///
/// These preferences control how the editor handles project loading and tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPreferences {
    /// Path to the last opened project (for auto-load feature).
    pub last_project_path: Option<PathBuf>,

    /// Whether to automatically load the last opened project on startup.
    pub auto_load_last_project: bool,

    /// Path to store recent projects list.
    pub recent_projects_path: PathBuf,

    /// The folder in which the user last created a project: where a new project is made
    /// (REQ-EDITOR-032).
    #[serde(default)]
    pub projects_folder: Option<PathBuf>,
}

impl Default for ProjectPreferences {
    fn default() -> Self {
        Self {
            last_project_path: None,
            auto_load_last_project: false,
            recent_projects_path: PathBuf::from("recent_projects.json"),
            projects_folder: None,
        }
    }
}

/// Editor preferences that persist between sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorPreferences {
    /// Window width in logical pixels.
    pub window_width: u32,

    /// Window height in logical pixels.
    pub window_height: u32,

    /// Recently opened files manager.
    #[serde(default)]
    pub recent_files: RecentFilesManager,

    /// Path to the last opened project (legacy field, use `project.last_project_path` instead).
    #[serde(default)]
    pub last_project_path: Option<PathBuf>,

    /// Whether to enable auto-save.
    pub auto_save: bool,

    /// Auto-save interval in seconds.
    pub auto_save_interval_secs: u32,

    /// Project-related preferences.
    #[serde(default)]
    pub project: ProjectPreferences,

    /// The arrangement of the panes of the editor, in the form its shell
    /// ([`crate::shell`]) writes and reads. Kept as plain JSON so that a value the shell
    /// cannot use gives the default arrangement instead of making the whole file unreadable.
    /// `None` until the editor first exits.
    #[serde(default)]
    pub pane_layout: Option<serde_json::Value>,

    /// Which markers the viewport shows, and how large (REQ-EDITOR-158).
    #[serde(default)]
    pub markers: MarkerPreferences,

    /// How Play shows the game, and the keys that take the input back from it
    /// (REQ-EDITOR-250, REQ-EDITOR-252).
    #[serde(default)]
    pub play: PlayPreferences,
}

impl Default for EditorPreferences {
    fn default() -> Self {
        Self {
            window_width: 1280,
            window_height: 720,
            recent_files: RecentFilesManager::new(),
            last_project_path: None,
            auto_save: false,
            auto_save_interval_secs: 300, // 5 minutes
            project: ProjectPreferences::default(),
            pane_layout: None,
            markers: MarkerPreferences::default(),
            play: PlayPreferences::default(),
        }
    }
}

impl EditorPreferences {
    /// Creates a new `EditorPreferences` with default values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the path to the preferences file.
    ///
    /// Uses platform-appropriate config directories:
    /// - macOS: ~/Library/Application Support/vibe-editor/preferences.json
    /// - Linux: ~/.config/vibe-editor/preferences.json
    /// - Windows: %APPDATA%\vibe-editor\preferences.json
    ///
    /// Falls back to ~/.vibe-editor/preferences.json if the platform-specific
    /// directory cannot be determined.
    #[must_use]
    pub fn preferences_path() -> PathBuf {
        // Try platform-specific config directory
        if let Some(config_dir) = Self::config_dir() {
            config_dir.join("preferences.json")
        } else {
            // Fall back to home directory
            Self::fallback_path()
        }
    }

    /// Returns the platform-specific config directory for vibe-editor.
    fn config_dir() -> Option<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            // macOS: ~/Library/Application Support/vibe-editor
            dirs_next::data_dir().map(|d| d.join("vibe-editor"))
        }

        #[cfg(target_os = "windows")]
        {
            // Windows: %APPDATA%\vibe-editor
            dirs_next::config_dir().map(|d| d.join("vibe-editor"))
        }

        #[cfg(target_os = "linux")]
        {
            // Linux: ~/.config/vibe-editor
            dirs_next::config_dir().map(|d| d.join("vibe-editor"))
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            // Other platforms: fall back to config_dir
            dirs_next::config_dir().map(|d| d.join("vibe-editor"))
        }
    }

    /// Returns the fallback path (~/.vibe-editor/preferences.json).
    fn fallback_path() -> PathBuf {
        dirs_next::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".vibe-editor")
            .join("preferences.json")
    }

    /// Loads preferences from the default location.
    ///
    /// If the file doesn't exist or cannot be parsed, returns default preferences.
    #[must_use]
    pub fn load() -> Self {
        Self::load_from(&Self::preferences_path())
    }

    /// Loads preferences from a specific path.
    ///
    /// If the file doesn't exist or cannot be parsed, returns default preferences.
    #[must_use]
    pub fn load_from(path: &PathBuf) -> Self {
        match std::fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<Self>(&content) {
                Ok(mut prefs) => {
                    prefs.play.check_camera_keys();
                    log::info!("Loaded preferences from {path:?}");
                    prefs
                }
                Err(e) => {
                    log::warn!("Failed to parse preferences from {path:?}: {e}");
                    Self::default()
                }
            },
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Failed to read preferences from {path:?}: {e}");
                } else {
                    log::info!("No preferences file found at {path:?}, using defaults");
                }
                Self::default()
            }
        }
    }

    /// Saves preferences to the default location.
    ///
    /// Creates the parent directory if it doesn't exist.
    ///
    /// # Returns
    ///
    /// `Ok(())` if successful, or an error message if saving failed.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::preferences_path())
    }

    /// Saves preferences to a specific path.
    ///
    /// Creates the parent directory if it doesn't exist.
    ///
    /// # Returns
    ///
    /// `Ok(())` if successful, or an error message if saving failed.
    pub fn save_to(&self, path: &PathBuf) -> Result<(), String> {
        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create preferences directory: {e}"))?;
        }

        // Serialize to JSON with pretty formatting
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize preferences: {e}"))?;

        // Write to file
        std::fs::write(path, content)
            .map_err(|e| format!("Failed to write preferences to {path:?}: {e}"))?;

        log::info!("Saved preferences to {path:?}");
        Ok(())
    }

    /// Adds a file to the recent files list.
    ///
    /// The file is moved to the front of the list if it already exists.
    /// The list is capped at the configured maximum entries.
    pub fn add_recent_file(&mut self, path: impl AsRef<Path>) {
        self.recent_files.add(path);
    }

    /// Adds a file to recent files and saves preferences to disk.
    ///
    /// This is a convenience method that adds the file and persists changes.
    pub fn add_recent_file_and_save(&mut self, path: impl AsRef<Path>) {
        self.recent_files.add(path);
        if let Err(e) = self.save() {
            log::error!("Failed to save preferences after adding recent file: {e}");
        }
    }

    /// Clears the recent files list.
    pub fn clear_recent_files(&mut self) {
        self.recent_files.clear();
    }

    /// Clears recent files and saves preferences to disk.
    ///
    /// This is a convenience method that clears and persists changes.
    pub fn clear_recent_files_and_save(&mut self) {
        self.recent_files.clear();
        if let Err(e) = self.save() {
            log::error!(
                "Failed to save preferences after clearing recent files: {}",
                e
            );
        }
    }

    /// Returns the list of recent files.
    #[must_use]
    pub fn get_recent_files(&self) -> &[PathBuf] {
        self.recent_files.get_recent()
    }

    /// Returns a reference to the recent files manager.
    #[must_use]
    pub fn recent_files_manager(&self) -> &RecentFilesManager {
        &self.recent_files
    }

    /// Returns a mutable reference to the recent files manager.
    pub fn recent_files_manager_mut(&mut self) -> &mut RecentFilesManager {
        &mut self.recent_files
    }

    /// Updates window size from winit size.
    pub fn update_window_size(&mut self, width: u32, height: u32) {
        self.window_width = width;
        self.window_height = height;
    }
}

#[cfg(test)]
mod tests;
