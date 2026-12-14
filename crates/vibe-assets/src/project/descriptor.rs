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

use super::{project_file_in, GameConfig};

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
    #[error("The project file cannot be read or written: {0}")]
    Io(#[from] std::io::Error),

    /// A folder has more than one project file, so it does not say which project it is.
    #[error("The folder {folder} has more than one project file: {files:?}")]
    SeveralProjectFiles {
        /// The folder.
        folder: PathBuf,
        /// Its project files, in the order of their names.
        files: Vec<PathBuf>,
    },

    /// Failed to parse the TOML content. Said in one line, with its place and its reason:
    /// "TOML parse error at line 2, column 9: unclosed table, expected `]`".
    #[error("{}", toml_parse_line(.0))]
    TomlParse(#[from] toml::de::Error),

    /// Failed to serialize the project to TOML.
    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

/// A parse error of TOML in one line: the place that the error names first, then its
/// reason. The error's own text spans several lines, with the line of the file and a mark.
fn toml_parse_line(error: &toml::de::Error) -> String {
    let text = error.to_string();
    let first = text.lines().next().unwrap_or_default();
    let reason = error.message().trim();
    if first.starts_with("TOML parse error") && first.trim() != reason {
        format!("{}: {reason}", first.trim())
    } else {
        format!("TOML parse error: {reason}")
    }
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

    /// The program of the game, which the editor starts (ADR-0033). A file without the
    /// section `[game]` names none, and is written without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<GameConfig>,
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
            game: None,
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
mod tests;
