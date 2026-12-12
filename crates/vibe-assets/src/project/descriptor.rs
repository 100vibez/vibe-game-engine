//! Project descriptor for parsing project files (`<name>.vproject`).
//!
//! This module provides types for reading and writing Vibe project configuration
//! files. The [`ProjectDescriptor`] is the root type representing all project
//! settings.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

use super::project_file_in;

/// Current schema version for project files.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Errors that can occur when working with project descriptors.
#[derive(Debug, Error)]
pub enum ProjectError {
    /// The project file was not found at the expected location.
    #[error("Project file not found: {0}")]
    NotFound(PathBuf),

    /// The project file contains invalid data.
    #[error("Invalid project file: {0}")]
    InvalidFormat(String),

    /// An I/O error occurred while reading or writing the project file.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// A folder has more than one project file, so it does not say which project it is.
    #[error("The folder {folder} has more than one project file: {files:?}")]
    SeveralProjectFiles {
        /// The folder.
        folder: PathBuf,
        /// Its project files, in the order of their names.
        files: Vec<PathBuf>,
    },

    /// Failed to parse the TOML content.
    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// Failed to serialize the project to TOML.
    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

/// The root project descriptor, representing the contents of a project file.
///
/// This struct represents the full configuration of a Vibe project, including
/// project metadata, engine requirements, directory paths, and platform targets.
///
/// # Examples
///
/// Creating a new project:
///
/// ```
/// use vibe_assets::project::ProjectDescriptor;
///
/// let project = ProjectDescriptor::new("My Awesome Game");
/// assert_eq!(project.project.name, "My Awesome Game");
/// assert_eq!(project.project.version, "0.1.0");
/// ```
///
/// Loading from a file:
///
/// ```no_run
/// use std::path::Path;
/// use vibe_assets::project::ProjectDescriptor;
///
/// let descriptor = ProjectDescriptor::load(Path::new("my-game.vproject"))
///     .expect("should load project file");
/// println!("Project: {}", descriptor.project.name);
/// ```
///
/// Finding project in directory tree:
///
/// ```no_run
/// use std::path::Path;
/// use vibe_assets::project::ProjectDescriptor;
///
/// // Searches the current folder and its parents for a `.vproject` file
/// let (path, descriptor) = ProjectDescriptor::find_in_directory(Path::new("."))
///     .expect("should find project");
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDescriptor {
    /// Schema version for forward compatibility.
    pub schema_version: u32,

    /// Basic project information.
    pub project: ProjectInfo,

    /// Engine version requirements.
    pub engine: EngineRequirements,

    /// Project directory paths configuration.
    #[serde(default)]
    pub paths: ProjectPathsConfig,

    /// Startup configuration.
    pub startup: StartupConfig,

    /// Platform-specific target configurations.
    #[serde(default)]
    pub targets: TargetConfigs,

    /// Editor-specific settings.
    #[serde(default)]
    pub editor: EditorConfig,
}

impl ProjectDescriptor {
    /// Loads a project descriptor from a file path.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError::NotFound` if the file does not exist,
    /// `ProjectError::Io` if reading fails, or `ProjectError::TomlParse`
    /// if the TOML is invalid.
    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        if !path.exists() {
            return Err(ProjectError::NotFound(path.to_path_buf()));
        }

        let content = fs::read_to_string(path)?;
        let descriptor: Self = toml::from_str(&content)?;

        // Validate schema version
        if descriptor.schema_version > CURRENT_SCHEMA_VERSION {
            return Err(ProjectError::InvalidFormat(format!(
                "Unsupported schema version {} (max supported: {})",
                descriptor.schema_version, CURRENT_SCHEMA_VERSION
            )));
        }

        Ok(descriptor)
    }

    /// Saves the project descriptor to a file path.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError::TomlSerialize` if serialization fails,
    /// or `ProjectError::Io` if writing fails.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }

    /// Searches for a project file (`<name>.vproject`) starting from the given directory
    /// and walking up the directory tree.
    ///
    /// Returns the path to the project file if found, along with the loaded descriptor.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError::NotFound` with the start directory if no project file is
    /// found in the directory tree, `ProjectError::SeveralProjectFiles` if a directory
    /// has more than one, or other errors if the found file cannot be parsed.
    pub fn find_in_directory(start_dir: &Path) -> Result<(PathBuf, Self), ProjectError> {
        for folder in start_dir.ancestors().filter(|folder| folder.is_dir()) {
            if let Some(project_path) = project_file_in(folder)? {
                let descriptor = Self::load(&project_path)?;
                return Ok((project_path, descriptor));
            }
        }
        Err(ProjectError::NotFound(start_dir.to_path_buf()))
    }

    /// Creates a new project descriptor with default values.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            project: ProjectInfo::new(name),
            engine: EngineRequirements::default(),
            paths: ProjectPathsConfig::default(),
            startup: StartupConfig::default(),
            targets: TargetConfigs::default(),
            editor: EditorConfig::default(),
        }
    }
}

/// Basic project information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// The unique identifier for this project.
    pub id: Uuid,

    /// Human-readable project name.
    pub name: String,

    /// Project version string.
    #[serde(default = "default_version")]
    pub version: String,

    /// Optional project description.
    #[serde(default)]
    pub description: Option<String>,

    /// Optional list of author names/emails.
    #[serde(default)]
    pub authors: Vec<String>,
}

fn default_version() -> String {
    "0.1.0".to_string()
}

impl ProjectInfo {
    /// Creates new project info with the given name and a generated UUID.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            version: default_version(),
            description: None,
            authors: Vec::new(),
        }
    }
}

/// Engine version requirements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineRequirements {
    /// Minimum required engine version (semver).
    pub min_version: String,

    /// Optional maximum compatible engine version.
    #[serde(default)]
    pub max_version: Option<String>,
}

impl Default for EngineRequirements {
    fn default() -> Self {
        Self {
            min_version: "0.1.0".to_string(),
            max_version: None,
        }
    }
}

/// Project directory paths configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPathsConfig {
    /// Content root directories (relative to project root).
    #[serde(default = "default_content_roots")]
    pub content_roots: Vec<String>,

    /// Configuration root directory.
    #[serde(default = "default_config_root")]
    pub config_root: String,

    /// Source code root directory.
    #[serde(default = "default_source_root")]
    pub source_root: String,

    /// Plugins root directory.
    #[serde(default = "default_plugins_root")]
    pub plugins_root: String,
}

fn default_content_roots() -> Vec<String> {
    vec!["Content".to_string()]
}

fn default_config_root() -> String {
    "Config".to_string()
}

fn default_source_root() -> String {
    "Source".to_string()
}

fn default_plugins_root() -> String {
    "Plugins".to_string()
}

impl Default for ProjectPathsConfig {
    fn default() -> Self {
        Self {
            content_roots: default_content_roots(),
            config_root: default_config_root(),
            source_root: default_source_root(),
            plugins_root: default_plugins_root(),
        }
    }
}

/// Startup configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StartupConfig {
    /// Default scene to load on startup.
    #[serde(default)]
    pub default_scene: Option<String>,

    /// Default game mode class/script.
    #[serde(default)]
    pub default_game_mode: Option<String>,

    /// Startup map/level for the editor.
    #[serde(default)]
    pub editor_startup_map: Option<String>,
}

/// Platform-specific target configurations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetConfigs {
    /// Windows target configuration.
    #[serde(default)]
    pub windows: Option<TargetConfig>,

    /// macOS target configuration.
    #[serde(default)]
    pub macos: Option<TargetConfig>,

    /// Linux target configuration.
    #[serde(default)]
    pub linux: Option<TargetConfig>,

    /// Web (WASM) target configuration.
    #[serde(default)]
    pub web: Option<TargetConfig>,

    /// iOS target configuration.
    #[serde(default)]
    pub ios: Option<TargetConfig>,

    /// Android target configuration.
    #[serde(default)]
    pub android: Option<TargetConfig>,
}

/// Configuration for a specific target platform.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetConfig {
    /// Whether this target is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Additional content roots for this platform.
    #[serde(default)]
    pub extra_content_roots: Vec<String>,

    /// Platform-specific settings as key-value pairs.
    #[serde(default)]
    pub settings: std::collections::HashMap<String, toml::Value>,
}

fn default_true() -> bool {
    true
}

impl Default for TargetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extra_content_roots: Vec::new(),
            settings: std::collections::HashMap::new(),
        }
    }
}

/// Editor-specific configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EditorConfig {
    /// Recent files list (managed by editor).
    #[serde(default)]
    pub recent_files: Vec<String>,

    /// Editor window layout preset name.
    #[serde(default)]
    pub layout: Option<String>,

    /// Custom editor settings as key-value pairs.
    #[serde(default)]
    pub settings: std::collections::HashMap<String, toml::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    fn create_test_project_toml() -> String {
        r#"
schema_version = 1

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Test Project"
version = "1.0.0"
description = "A test project"
authors = ["Test Author <test@example.com>"]

[engine]
min_version = "0.1.0"

[paths]
content_roots = ["Content", "DLC"]
config_root = "Config"
source_root = "Source"
plugins_root = "Plugins"

[startup]
default_scene = "Levels/MainMenu.vscene"

[targets.windows]
enabled = true

[editor]
layout = "default"
"#
        .to_string()
    }

    #[test]
    fn test_load_valid_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        let mut file = fs::File::create(&project_path).expect("failed to create file");
        file.write_all(create_test_project_toml().as_bytes())
            .expect("failed to write file");

        let descriptor = ProjectDescriptor::load(&project_path).expect("failed to load project");

        assert_eq!(descriptor.schema_version, 1);
        assert_eq!(descriptor.project.name, "Test Project");
        assert_eq!(descriptor.project.version, "1.0.0");
        assert_eq!(
            descriptor.project.description,
            Some("A test project".to_string())
        );
        assert_eq!(descriptor.paths.content_roots.len(), 2);
        assert_eq!(
            descriptor.startup.default_scene,
            Some("Levels/MainMenu.vscene".to_string())
        );
    }

    #[test]
    fn test_load_missing_project() {
        let result = ProjectDescriptor::load(Path::new("/nonexistent/test.vproject"));
        assert!(matches!(result, Err(ProjectError::NotFound(_))));
    }

    #[test]
    fn test_load_invalid_toml() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        fs::write(&project_path, "this is not valid { toml").expect("failed to write file");

        let result = ProjectDescriptor::load(&project_path);
        assert!(matches!(result, Err(ProjectError::TomlParse(_))));
    }

    #[test]
    fn test_save_and_reload() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        let original = ProjectDescriptor::new("My Game");
        original
            .save(&project_path)
            .expect("failed to save project");

        let loaded = ProjectDescriptor::load(&project_path).expect("failed to load project");

        assert_eq!(loaded.project.name, "My Game");
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_find_in_directory() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        let mut file = fs::File::create(&project_path).expect("failed to create file");
        file.write_all(create_test_project_toml().as_bytes())
            .expect("failed to write file");

        // Create a subdirectory
        let sub_dir = temp_dir.path().join("Content").join("Levels");
        fs::create_dir_all(&sub_dir).expect("failed to create subdirs");

        // Search from subdirectory
        let (found_path, descriptor) =
            ProjectDescriptor::find_in_directory(&sub_dir).expect("failed to find project");

        assert_eq!(found_path, project_path);
        assert_eq!(descriptor.project.name, "Test Project");
    }

    #[test]
    fn test_find_in_directory_not_found() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let result = ProjectDescriptor::find_in_directory(temp_dir.path());
        assert!(matches!(result, Err(ProjectError::NotFound(_))));
    }

    #[test]
    fn test_default_paths() {
        let paths = ProjectPathsConfig::default();
        assert_eq!(paths.content_roots, vec!["Content"]);
        assert_eq!(paths.config_root, "Config");
        assert_eq!(paths.source_root, "Source");
        assert_eq!(paths.plugins_root, "Plugins");
    }

    #[test]
    fn test_new_project_descriptor() {
        let descriptor = ProjectDescriptor::new("New Game");
        assert_eq!(descriptor.project.name, "New Game");
        assert_eq!(descriptor.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(descriptor.project.version, "0.1.0");
        assert!(!descriptor.project.id.is_nil());
    }

    #[test]
    fn test_unsupported_schema_version() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        let toml_content = r#"
schema_version = 999

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Future Project"
version = "1.0.0"

[engine]
min_version = "0.1.0"

[startup]
"#;

        fs::write(&project_path, toml_content).expect("failed to write file");

        let result = ProjectDescriptor::load(&project_path);
        assert!(matches!(result, Err(ProjectError::InvalidFormat(_))));
    }

    #[test]
    fn test_minimal_project_file() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_path = temp_dir.path().join("test.vproject");

        // Minimal valid project file
        let toml_content = r#"
schema_version = 1

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Minimal"

[engine]
min_version = "0.1.0"

[startup]
"#;

        fs::write(&project_path, toml_content).expect("failed to write file");

        let descriptor = ProjectDescriptor::load(&project_path).expect("failed to load");
        assert_eq!(descriptor.project.name, "Minimal");
        // Should use defaults for missing optional fields
        assert_eq!(descriptor.project.version, "0.1.0");
        assert!(descriptor.project.description.is_none());
        assert!(descriptor.project.authors.is_empty());
    }
}
