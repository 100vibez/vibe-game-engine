//! Recent projects management for the editor.
//!
//! This module provides tracking of recently opened projects, allowing users
//! to quickly access projects they have worked on previously. The list is
//! persisted to disk as JSON.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Default maximum number of recent projects to track.
const DEFAULT_MAX_PROJECTS: usize = 10;

/// Information about a recently opened project.
///
/// This struct stores metadata about a project that has been opened in the editor,
/// including its name, path, and when it was last opened.
///
/// # Example
///
/// ```
/// use std::path::PathBuf;
/// use std::time::SystemTime;
/// use vibe_editor::recent_projects::RecentProject;
///
/// let project = RecentProject {
///     name: "My Game".to_string(),
///     path: PathBuf::from("/path/to/my-game"),
///     last_opened: SystemTime::now(),
/// };
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentProject {
    /// Project name (typically from vibe.project.toml).
    pub name: String,
    /// Path to project root (directory containing vibe.project.toml).
    pub path: PathBuf,
    /// Last time this project was opened.
    #[serde(with = "system_time_serde")]
    pub last_opened: SystemTime,
}

impl RecentProject {
    /// Creates a new `RecentProject` with the current time as `last_opened`.
    ///
    /// # Arguments
    ///
    /// * `name` - The project name
    /// * `path` - Path to the project root directory
    #[must_use]
    pub fn new(name: String, path: PathBuf) -> Self {
        Self {
            name,
            path,
            last_opened: SystemTime::now(),
        }
    }
}

/// Manages the list of recently opened projects.
///
/// This struct maintains a list of recently opened projects, keeping the most
/// recent at the front. It handles deduplication (by path), limits the list
/// to a configurable maximum, and provides methods for persistence.
///
/// # Example
///
/// ```
/// use std::path::PathBuf;
/// use vibe_editor::recent_projects::RecentProjectsManager;
///
/// let mut manager = RecentProjectsManager::new(10);
/// manager.add_project("My Game".to_string(), PathBuf::from("/path/to/my-game"));
/// manager.add_project("Demo".to_string(), PathBuf::from("/path/to/demo"));
///
/// // Most recent is first
/// assert_eq!(manager.projects()[0].name, "Demo");
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentProjectsManager {
    /// List of recent projects, most recent first.
    projects: Vec<RecentProject>,
    /// Maximum number of projects to track.
    #[serde(default = "default_max_projects")]
    max_projects: usize,
}

fn default_max_projects() -> usize {
    DEFAULT_MAX_PROJECTS
}

impl RecentProjectsManager {
    /// Creates a new empty recent projects manager.
    ///
    /// # Arguments
    ///
    /// * `max_projects` - Maximum number of projects to track
    #[must_use]
    pub fn new(max_projects: usize) -> Self {
        Self {
            projects: Vec::new(),
            max_projects,
        }
    }

    /// Adds or updates a project in the recent projects list.
    ///
    /// If a project with the same path already exists, it is removed and
    /// re-added at the front with updated information. Otherwise, a new
    /// entry is added at the front.
    ///
    /// If the list exceeds the maximum projects limit, the oldest entry
    /// is removed.
    ///
    /// # Arguments
    ///
    /// * `name` - The project name
    /// * `path` - Path to the project root directory
    pub fn add_project(&mut self, name: String, path: PathBuf) {
        // Remove existing entry with the same path (to move it to front)
        self.projects.retain(|p| p.path != path);

        // Add new entry at front
        self.projects.insert(0, RecentProject::new(name, path));

        // Trim to max projects
        if self.projects.len() > self.max_projects {
            self.projects.truncate(self.max_projects);
        }
    }

    /// Removes a project from the recent projects list by its path.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the project root directory to remove
    pub fn remove_project(&mut self, path: &Path) {
        self.projects.retain(|p| p.path != path);
    }

    /// Returns a slice of the recent projects.
    ///
    /// Projects are ordered with most recent first.
    #[must_use]
    pub fn projects(&self) -> &[RecentProject] {
        &self.projects
    }

    /// Loads recent projects from a JSON file.
    ///
    /// If the file doesn't exist or cannot be parsed, returns a new empty
    /// manager with the specified `max_projects`.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the JSON file to load from
    ///
    /// # Returns
    ///
    /// A `Result` containing the loaded manager or an error message.
    pub fn load(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read recent projects file: {e}"))?;

        let manager: Self = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse recent projects: {e}"))?;

        log::info!("Loaded {} recent projects from {:?}", manager.len(), path);
        Ok(manager)
    }

    /// Saves recent projects to a JSON file.
    ///
    /// Creates the parent directory if it doesn't exist.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the JSON file to save to
    ///
    /// # Returns
    ///
    /// `Ok(())` if successful, or an error message if saving failed.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory for recent projects: {e}"))?;
        }

        // Serialize to JSON with pretty formatting
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize recent projects: {e}"))?;

        // Write to file
        std::fs::write(path, content)
            .map_err(|e| format!("Failed to write recent projects to {path:?}: {e}"))?;

        log::info!("Saved {} recent projects to {:?}", self.len(), path);
        Ok(())
    }

    /// Returns the number of recent projects.
    #[must_use]
    pub fn len(&self) -> usize {
        self.projects.len()
    }

    /// Returns true if there are no recent projects.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.projects.is_empty()
    }

    /// Returns the maximum number of projects to track.
    #[must_use]
    pub fn max_projects(&self) -> usize {
        self.max_projects
    }

    /// Sets the maximum number of projects to track.
    ///
    /// If the current list is longer than the new maximum, it is truncated.
    pub fn set_max_projects(&mut self, max_projects: usize) {
        self.max_projects = max_projects;
        if self.projects.len() > max_projects {
            self.projects.truncate(max_projects);
        }
    }

    /// Returns the most recently opened project, if any.
    #[must_use]
    pub fn most_recent(&self) -> Option<&RecentProject> {
        self.projects.first()
    }

    /// Returns an iterator over the recent projects.
    pub fn iter(&self) -> impl Iterator<Item = &RecentProject> {
        self.projects.iter()
    }

    /// Removes entries for projects that no longer exist on disk.
    ///
    /// A project is considered to exist if its directory contains a
    /// vibe.project.toml file.
    ///
    /// Returns the number of entries removed.
    pub fn prune_missing(&mut self) -> usize {
        let initial_len = self.projects.len();
        self.projects
            .retain(|p| p.path.join("vibe.project.toml").exists());
        initial_len - self.projects.len()
    }

    /// Clears all recent projects.
    pub fn clear(&mut self) {
        self.projects.clear();
    }
}

impl Default for RecentProjectsManager {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_PROJECTS)
    }
}

/// Serde helper module for `SystemTime` serialization.
///
/// Serializes `SystemTime` as milliseconds since `UNIX_EPOCH` for JSON compatibility.
mod system_time_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    pub fn serialize<S>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let duration = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
        let millis = duration.as_millis() as u64;
        millis.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<SystemTime, D::Error>
    where
        D: Deserializer<'de>,
    {
        let millis = u64::deserialize(deserializer)?;
        Ok(UNIX_EPOCH + Duration::from_millis(millis))
    }
}

/// Formats a `SystemTime` as a human-readable relative time string, such as
/// "5 minutes ago" or "Yesterday".
#[must_use]
pub fn format_relative_time(time: SystemTime) -> String {
    let Ok(elapsed) = time.elapsed() else {
        return "Unknown".to_string();
    };

    let secs = elapsed.as_secs();

    if secs < 60 {
        return "Just now".to_string();
    }

    let mins = secs / 60;
    if mins < 60 {
        return if mins == 1 {
            "1 minute ago".to_string()
        } else {
            format!("{mins} minutes ago")
        };
    }

    let hours = mins / 60;
    if hours < 24 {
        return if hours == 1 {
            "1 hour ago".to_string()
        } else {
            format!("{hours} hours ago")
        };
    }

    let days = hours / 24;
    if days < 7 {
        return if days == 1 {
            "Yesterday".to_string()
        } else {
            format!("{days} days ago")
        };
    }

    let weeks = days / 7;
    if weeks < 4 {
        return if weeks == 1 {
            "1 week ago".to_string()
        } else {
            format!("{weeks} weeks ago")
        };
    }

    let months = days / 30;
    if months < 12 {
        return if months == 1 {
            "1 month ago".to_string()
        } else {
            format!("{months} months ago")
        };
    }

    let years = days / 365;
    if years == 1 {
        "1 year ago".to_string()
    } else {
        format!("{years} years ago")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_recent_project_new() {
        let project = RecentProject::new(
            "Test Project".to_string(),
            PathBuf::from("/path/to/project"),
        );

        assert_eq!(project.name, "Test Project");
        assert_eq!(project.path, PathBuf::from("/path/to/project"));
        // last_opened should be approximately now
        let elapsed = project
            .last_opened
            .elapsed()
            .expect("time should not go backwards");
        assert!(elapsed.as_secs() < 1);
    }

    #[test]
    fn test_recent_projects_manager_new() {
        let manager = RecentProjectsManager::new(5);
        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
        assert_eq!(manager.max_projects(), 5);
    }

    #[test]
    fn test_add_project() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

        assert_eq!(manager.len(), 2);
        // Most recent should be first
        assert_eq!(manager.projects()[0].name, "Project B");
        assert_eq!(manager.projects()[1].name, "Project A");
    }

    #[test]
    fn test_add_duplicate_project_moves_to_front() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));
        manager.add_project("Updated A".to_string(), PathBuf::from("/path/to/a"));

        assert_eq!(manager.len(), 2);
        // Re-added project should be first with updated name
        assert_eq!(manager.projects()[0].name, "Updated A");
        assert_eq!(manager.projects()[1].name, "Project B");
    }

    #[test]
    fn test_max_projects_limit() {
        let mut manager = RecentProjectsManager::new(3);

        manager.add_project("Project 1".to_string(), PathBuf::from("/path/to/1"));
        manager.add_project("Project 2".to_string(), PathBuf::from("/path/to/2"));
        manager.add_project("Project 3".to_string(), PathBuf::from("/path/to/3"));
        manager.add_project("Project 4".to_string(), PathBuf::from("/path/to/4"));

        assert_eq!(manager.len(), 3);
        // Oldest should be removed
        assert_eq!(manager.projects()[0].name, "Project 4");
        assert_eq!(manager.projects()[2].name, "Project 2");
    }

    #[test]
    fn test_remove_project() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

        manager.remove_project(Path::new("/path/to/b"));

        assert_eq!(manager.len(), 1);
        assert_eq!(manager.projects()[0].name, "Project A");
    }

    #[test]
    fn test_most_recent() {
        let mut manager = RecentProjectsManager::new(10);

        assert!(manager.most_recent().is_none());

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        assert_eq!(
            manager.most_recent().map(|p| &p.name),
            Some(&"Project A".to_string())
        );

        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));
        assert_eq!(
            manager.most_recent().map(|p| &p.name),
            Some(&"Project B".to_string())
        );
    }

    #[test]
    fn test_save_and_load() {
        let dir = tempdir().expect("failed to create temp dir");
        let path = dir.path().join("recent_projects.json");

        let mut manager = RecentProjectsManager::new(10);
        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

        // Save
        manager.save(&path).expect("failed to save");

        // Load
        let loaded = RecentProjectsManager::load(&path).expect("failed to load");

        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded.projects()[0].name, "Project B");
        assert_eq!(loaded.projects()[1].name, "Project A");
    }

    #[test]
    fn test_load_nonexistent_file_returns_error() {
        let result = RecentProjectsManager::load(Path::new("/nonexistent/path/projects.json"));
        assert!(result.is_err());
    }

    #[test]
    fn test_load_invalid_json_returns_error() {
        let dir = tempdir().expect("failed to create temp dir");
        let path = dir.path().join("invalid.json");

        fs::write(&path, "not valid json").expect("failed to write test file");

        let result = RecentProjectsManager::load(&path);
        assert!(result.is_err());
    }

    #[test]
    fn test_set_max_projects_truncates() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project 1".to_string(), PathBuf::from("/path/to/1"));
        manager.add_project("Project 2".to_string(), PathBuf::from("/path/to/2"));
        manager.add_project("Project 3".to_string(), PathBuf::from("/path/to/3"));

        assert_eq!(manager.len(), 3);

        manager.set_max_projects(2);

        assert_eq!(manager.len(), 2);
        assert_eq!(manager.max_projects(), 2);
    }

    #[test]
    fn test_clear() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        assert!(!manager.is_empty());

        manager.clear();
        assert!(manager.is_empty());
    }

    #[test]
    fn test_iter() {
        let mut manager = RecentProjectsManager::new(10);

        manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
        manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

        let names: Vec<&str> = manager.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Project B", "Project A"]);
    }

    #[test]
    fn test_default() {
        let manager = RecentProjectsManager::default();
        assert!(manager.is_empty());
        assert_eq!(manager.max_projects(), DEFAULT_MAX_PROJECTS);
    }
}
