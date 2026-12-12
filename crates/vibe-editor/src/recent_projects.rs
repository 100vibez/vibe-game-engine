//! Recent projects management for the editor.
//!
//! This module provides tracking of recently opened projects, allowing users
//! to quickly access projects they have worked on previously. The list is
//! persisted to disk as JSON.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use vibe_assets::project::has_project_file;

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
    /// Project name (typically from the project file).
    pub name: String,
    /// Path to project root (directory containing the project file, `<name>.vproject`).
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
    /// A project is considered to exist if its directory contains a project file
    /// (`<name>.vproject`). A directory with more than one is kept: opening it says what
    /// is wrong.
    ///
    /// Returns the number of entries removed.
    pub fn prune_missing(&mut self) -> usize {
        let initial_len = self.projects.len();
        self.projects.retain(|p| has_project_file(&p.path));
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
        return count_ago(mins, "1 minute ago", "minutes");
    }

    let hours = mins / 60;
    if hours < 24 {
        return count_ago(hours, "1 hour ago", "hours");
    }

    let days = hours / 24;
    if days < 7 {
        return count_ago(days, "Yesterday", "days");
    }

    let weeks = days / 7;
    if weeks < 4 {
        return count_ago(weeks, "1 week ago", "weeks");
    }

    let months = days / 30;
    if months < 12 {
        return count_ago(months, "1 month ago", "months");
    }

    let years = days / 365;
    count_ago(years, "1 year ago", "years")
}

/// The text for `count` units of time ago: `one` for a single unit, otherwise the count
/// with the plural name of the unit.
fn count_ago(count: u64, one: &str, units: &str) -> String {
    if count == 1 {
        one.to_string()
    } else {
        format!("{count} {units} ago")
    }
}

#[cfg(test)]
mod tests;
