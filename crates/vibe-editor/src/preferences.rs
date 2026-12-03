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

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use vibe_ui::widgets::dock_container::DockLayout;

use crate::layout::LayoutPreset;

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

/// Theme preference for the editor UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    /// Dark theme (default).
    #[default]
    Dark,
    /// Light theme.
    Light,
    /// Follow system theme setting.
    System,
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
}

impl Default for ProjectPreferences {
    fn default() -> Self {
        Self {
            last_project_path: None,
            auto_load_last_project: false,
            recent_projects_path: PathBuf::from("recent_projects.json"),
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

    /// Window X position (if known).
    pub window_x: Option<i32>,

    /// Window Y position (if known).
    pub window_y: Option<i32>,

    /// Whether the window was maximized.
    pub window_maximized: bool,

    /// UI theme preference.
    pub theme: ThemePreference,

    /// Recently opened files manager.
    #[serde(default)]
    pub recent_files: RecentFilesManager,

    /// Path to the last opened project (legacy field, use `project.last_project_path` instead).
    #[serde(default)]
    pub last_project_path: Option<PathBuf>,

    /// Whether to show the viewport grid.
    pub viewport_grid_visible: bool,

    /// Size of transform gizmos in the viewport.
    pub viewport_gizmo_size: f32,

    /// Whether to enable auto-save.
    pub auto_save: bool,

    /// Auto-save interval in seconds.
    pub auto_save_interval_secs: u32,

    /// Current dock layout (persisted).
    #[serde(default)]
    pub dock_layout: Option<DockLayout>,

    /// Current layout preset name (if using a preset).
    #[serde(default)]
    pub layout_preset: Option<LayoutPreset>,

    /// Project-related preferences.
    #[serde(default)]
    pub project: ProjectPreferences,

    /// The arrangement of the panes of the egui editor, in the form its shell
    /// ([`crate::shell`]) writes and reads. Kept as plain JSON so that a value the shell
    /// cannot use gives the default arrangement instead of making the whole file unreadable.
    /// `None` until the egui editor first exits.
    #[serde(default)]
    pub pane_layout: Option<serde_json::Value>,
}

impl Default for EditorPreferences {
    fn default() -> Self {
        Self {
            window_width: 1280,
            window_height: 720,
            window_x: None,
            window_y: None,
            window_maximized: false,
            theme: ThemePreference::Dark,
            recent_files: RecentFilesManager::new(),
            last_project_path: None,
            viewport_grid_visible: true,
            viewport_gizmo_size: 1.0,
            auto_save: false,
            auto_save_interval_secs: 300, // 5 minutes
            dock_layout: None,
            layout_preset: Some(LayoutPreset::Standard),
            project: ProjectPreferences::default(),
            pane_layout: None,
        }
    }
}

impl EditorPreferences {
    /// Sets the dock layout and clears the preset (custom layout).
    pub fn set_dock_layout(&mut self, layout: DockLayout) {
        self.dock_layout = Some(layout);
        self.layout_preset = None;
    }

    /// Sets the layout preset and clears the custom layout.
    pub fn set_layout_preset(&mut self, preset: LayoutPreset) {
        self.layout_preset = Some(preset);
        self.dock_layout = None;
    }

    /// Returns the dock layout to use, either custom or from preset.
    #[must_use]
    pub fn get_dock_layout(&self) -> DockLayout {
        if let Some(layout) = &self.dock_layout {
            layout.clone()
        } else {
            self.layout_preset
                .unwrap_or(LayoutPreset::Standard)
                .create_layout()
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
            Ok(content) => match serde_json::from_str(&content) {
                Ok(prefs) => {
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

    /// Updates window position from winit position.
    pub fn update_window_position(&mut self, x: i32, y: i32) {
        self.window_x = Some(x);
        self.window_y = Some(y);
    }

    /// Updates window size from winit size.
    pub fn update_window_size(&mut self, width: u32, height: u32) {
        self.window_width = width;
        self.window_height = height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_default_preferences() {
        let prefs = EditorPreferences::default();

        assert_eq!(prefs.window_width, 1280);
        assert_eq!(prefs.window_height, 720);
        assert_eq!(prefs.window_x, None);
        assert_eq!(prefs.window_y, None);
        assert!(!prefs.window_maximized);
        assert_eq!(prefs.theme, ThemePreference::Dark);
        assert!(prefs.recent_files.is_empty());
        assert_eq!(prefs.last_project_path, None);
        assert!(prefs.viewport_grid_visible);
        assert!((prefs.viewport_gizmo_size - 1.0).abs() < f32::EPSILON);
        assert!(!prefs.auto_save);
        assert_eq!(prefs.auto_save_interval_secs, 300);
    }

    #[test]
    fn test_save_and_load() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test_prefs.json");

        let mut prefs = EditorPreferences::default();
        prefs.window_width = 1920;
        prefs.window_height = 1080;
        prefs.window_x = Some(100);
        prefs.window_y = Some(200);
        prefs.window_maximized = true;
        prefs.theme = ThemePreference::Light;
        prefs.viewport_grid_visible = false;
        prefs.auto_save = true;
        prefs.auto_save_interval_secs = 60;

        // Save
        prefs.save_to(&path).unwrap();

        // Load
        let loaded = EditorPreferences::load_from(&path);

        assert_eq!(loaded.window_width, 1920);
        assert_eq!(loaded.window_height, 1080);
        assert_eq!(loaded.window_x, Some(100));
        assert_eq!(loaded.window_y, Some(200));
        assert!(loaded.window_maximized);
        assert_eq!(loaded.theme, ThemePreference::Light);
        assert!(!loaded.viewport_grid_visible);
        assert!(loaded.auto_save);
        assert_eq!(loaded.auto_save_interval_secs, 60);
    }

    #[test]
    fn test_load_missing_file_returns_default() {
        let path = PathBuf::from("/nonexistent/path/prefs.json");
        let prefs = EditorPreferences::load_from(&path);

        assert_eq!(prefs.window_width, 1280);
        assert_eq!(prefs.window_height, 720);
    }

    #[test]
    fn test_load_invalid_json_returns_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("invalid.json");

        fs::write(&path, "not valid json").unwrap();

        let prefs = EditorPreferences::load_from(&path);
        assert_eq!(prefs.window_width, 1280);
    }

    #[test]
    fn test_add_recent_file() {
        let mut prefs = EditorPreferences::default();

        prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe"));
        prefs.add_recent_file(PathBuf::from("/path/to/file2.vibe"));
        prefs.add_recent_file(PathBuf::from("/path/to/file3.vibe"));

        let recent = prefs.get_recent_files();
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0], PathBuf::from("/path/to/file3.vibe"));
        assert_eq!(recent[1], PathBuf::from("/path/to/file2.vibe"));
        assert_eq!(recent[2], PathBuf::from("/path/to/file1.vibe"));
    }

    #[test]
    fn test_add_duplicate_recent_file_moves_to_front() {
        let mut prefs = EditorPreferences::default();

        prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe"));
        prefs.add_recent_file(PathBuf::from("/path/to/file2.vibe"));
        prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe")); // Re-add file1

        let recent = prefs.get_recent_files();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0], PathBuf::from("/path/to/file1.vibe"));
        assert_eq!(recent[1], PathBuf::from("/path/to/file2.vibe"));
    }

    #[test]
    fn test_recent_files_capped_at_10() {
        let mut prefs = EditorPreferences::default();

        for i in 0..15 {
            prefs.add_recent_file(PathBuf::from(format!("/path/to/file{}.vibe", i)));
        }

        let recent = prefs.get_recent_files();
        assert_eq!(recent.len(), 10);
        // Most recent should be at front
        assert_eq!(recent[0], PathBuf::from("/path/to/file14.vibe"));
    }

    #[test]
    fn test_clear_recent_files() {
        let mut prefs = EditorPreferences::default();
        prefs.add_recent_file(PathBuf::from("/path/to/file.vibe"));

        assert!(!prefs.get_recent_files().is_empty());

        prefs.clear_recent_files();
        assert!(prefs.get_recent_files().is_empty());
    }

    // Tests for RecentFilesManager
    #[test]
    fn test_recent_files_manager_new() {
        let manager = RecentFilesManager::new();
        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
        assert_eq!(manager.max_entries(), MAX_RECENT_FILES);
    }

    #[test]
    fn test_recent_files_manager_with_max_entries() {
        let manager = RecentFilesManager::with_max_entries(5);
        assert_eq!(manager.max_entries(), 5);
    }

    #[test]
    fn test_recent_files_manager_add_and_get() {
        let mut manager = RecentFilesManager::new();
        manager.add("/path/to/file1.vibe");
        manager.add("/path/to/file2.vibe");

        let recent = manager.get_recent();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0], PathBuf::from("/path/to/file2.vibe"));
        assert_eq!(recent[1], PathBuf::from("/path/to/file1.vibe"));
    }

    #[test]
    fn test_recent_files_manager_most_recent() {
        let mut manager = RecentFilesManager::new();
        assert!(manager.most_recent().is_none());

        manager.add("/path/to/file1.vibe");
        assert_eq!(
            manager.most_recent(),
            Some(&PathBuf::from("/path/to/file1.vibe"))
        );

        manager.add("/path/to/file2.vibe");
        assert_eq!(
            manager.most_recent(),
            Some(&PathBuf::from("/path/to/file2.vibe"))
        );
    }

    #[test]
    fn test_recent_files_manager_remove() {
        let mut manager = RecentFilesManager::new();
        manager.add("/path/to/file1.vibe");
        manager.add("/path/to/file2.vibe");

        manager.remove("/path/to/file2.vibe");
        assert_eq!(manager.len(), 1);
        assert_eq!(
            manager.get_recent()[0],
            PathBuf::from("/path/to/file1.vibe")
        );
    }

    #[test]
    fn test_recent_files_manager_from_vec() {
        let files = vec![
            PathBuf::from("/path/to/file1.vibe"),
            PathBuf::from("/path/to/file2.vibe"),
        ];
        let manager = RecentFilesManager::from_vec(files);
        assert_eq!(manager.len(), 2);
    }

    #[test]
    fn test_update_window_position() {
        let mut prefs = EditorPreferences::default();

        prefs.update_window_position(150, 250);

        assert_eq!(prefs.window_x, Some(150));
        assert_eq!(prefs.window_y, Some(250));
    }

    #[test]
    fn test_update_window_size() {
        let mut prefs = EditorPreferences::default();

        prefs.update_window_size(1600, 900);

        assert_eq!(prefs.window_width, 1600);
        assert_eq!(prefs.window_height, 900);
    }

    #[test]
    fn test_theme_serialization() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("theme_test.json");

        for theme in [
            ThemePreference::Dark,
            ThemePreference::Light,
            ThemePreference::System,
        ] {
            let mut prefs = EditorPreferences::default();
            prefs.theme = theme;
            prefs.save_to(&path).unwrap();

            let loaded = EditorPreferences::load_from(&path);
            assert_eq!(loaded.theme, theme);
        }
    }

    #[test]
    fn test_preferences_path_not_empty() {
        let path = EditorPreferences::preferences_path();
        assert!(!path.as_os_str().is_empty());
        assert!(path.ends_with("preferences.json"));
    }
}
