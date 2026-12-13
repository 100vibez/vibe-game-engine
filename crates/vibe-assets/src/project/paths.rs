//! Project path resolution utilities.
//!
//! This module provides resolved path structures for working with project
//! directories, including content roots, configuration directories, and
//! generated asset cache directories.
//!
//! # Examples
//!
//! ```
//! use std::path::Path;
//! use vibe_assets::project::{ProjectPathsConfig, ResolvedPaths};
//!
//! let config = ProjectPathsConfig::default();
//! let resolved = ResolvedPaths::from_project(Path::new("/my/project"), &config);
//!
//! // Access resolved paths
//! assert_eq!(resolved.project_root, Path::new("/my/project"));
//! assert_eq!(resolved.cache_dir, Path::new("/my/project/.vibe/Cache"));
//! ```

use super::ProjectPathsConfig;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Resolved absolute paths for a project.
///
/// This struct contains all the resolved absolute paths needed for
/// working with a Vibe project. It is computed from a `ProjectPathsConfig`
/// and a project root directory.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use vibe_assets::project::{ProjectPathsConfig, ResolvedPaths};
///
/// let config = ProjectPathsConfig {
///     content_roots: vec!["Content".to_string(), "DLC".to_string()],
///     ..Default::default()
/// };
///
/// let resolved = ResolvedPaths::from_project(Path::new("/game"), &config);
///
/// // Content directories
/// assert_eq!(resolved.content_dirs.len(), 2);
/// assert_eq!(resolved.primary_content_dir(), Some(&Path::new("/game/Content").to_path_buf()));
///
/// // Generated directories under .vibe/
/// assert_eq!(resolved.asset_db_dir, Path::new("/game/.vibe/AssetDb"));
/// assert_eq!(resolved.built_platform_dir("windows"), Path::new("/game/.vibe/Built/windows"));
/// ```
#[derive(Debug, Clone)]
pub struct ResolvedPaths {
    /// The root directory of the project.
    pub project_root: PathBuf,

    /// Resolved content directories (absolute paths).
    pub content_dirs: Vec<PathBuf>,

    /// Resolved configuration directory.
    pub config_dir: PathBuf,

    /// Resolved source code directory.
    pub source_dir: PathBuf,

    /// Resolved plugins directory.
    pub plugins_dir: PathBuf,

    /// The `.vibe/` directory for generated files.
    pub vibe_dir: PathBuf,

    /// The asset database directory (`.vibe/AssetDb/`).
    pub asset_db_dir: PathBuf,

    /// The cache directory (`.vibe/Cache/`).
    pub cache_dir: PathBuf,

    /// The directory of built assets (`.vibe/Built/`).
    pub built_dir: PathBuf,
}

impl ResolvedPaths {
    /// Creates resolved paths from a project root and path configuration.
    ///
    /// # Arguments
    ///
    /// * `root` - The project root directory (where the project file is located)
    /// * `paths` - The path configuration from the project descriptor
    #[must_use]
    pub fn from_project(root: &Path, paths: &ProjectPathsConfig) -> Self {
        let project_root = root.to_path_buf();
        let vibe_dir = project_root.join(".vibe");

        Self {
            project_root: project_root.clone(),
            content_dirs: paths
                .content_roots
                .iter()
                .map(|p| project_root.join(p))
                .collect(),
            config_dir: project_root.join(&paths.config_root),
            source_dir: project_root.join(&paths.source_root),
            plugins_dir: project_root.join(&paths.plugins_root),
            vibe_dir: vibe_dir.clone(),
            asset_db_dir: vibe_dir.join("AssetDb"),
            cache_dir: vibe_dir.join("Cache"),
            built_dir: vibe_dir.join("Built"),
        }
    }

    /// Returns the directory of built assets for a specific platform.
    ///
    /// # Arguments
    ///
    /// * `platform` - The target platform name (e.g., "windows", "macos", "web")
    #[must_use]
    pub fn built_platform_dir(&self, platform: &str) -> PathBuf {
        self.built_dir.join(platform)
    }

    /// Returns the logs directory (`.vibe/Logs/`).
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.vibe_dir.join("Logs")
    }

    /// Returns the thumbnails directory (`.vibe/Thumbnails/`).
    #[must_use]
    pub fn thumbnails_dir(&self) -> PathBuf {
        self.vibe_dir.join("Thumbnails")
    }

    /// Returns the saved directory for user-generated content (`.vibe/Saved/`).
    #[must_use]
    pub fn saved_dir(&self) -> PathBuf {
        self.vibe_dir.join("Saved")
    }

    /// Creates all necessary generated directories if they don't exist.
    ///
    /// This creates the `.vibe/` directory structure including:
    /// - `.vibe/AssetDb/`
    /// - `.vibe/Cache/`
    /// - `.vibe/Built/`
    /// - `.vibe/Logs/`
    /// - `.vibe/Thumbnails/`
    /// - `.vibe/Saved/`
    ///
    /// # Errors
    ///
    /// Returns an I/O error if directory creation fails.
    pub fn ensure_generated_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.asset_db_dir)?;
        std::fs::create_dir_all(&self.cache_dir)?;
        std::fs::create_dir_all(&self.built_dir)?;
        std::fs::create_dir_all(self.logs_dir())?;
        std::fs::create_dir_all(self.thumbnails_dir())?;
        std::fs::create_dir_all(self.saved_dir())?;
        Ok(())
    }

    /// Checks if all content directories exist.
    #[must_use]
    pub fn content_dirs_exist(&self) -> bool {
        self.content_dirs.iter().all(|p| p.exists())
    }

    /// Returns the first content directory, or `None` if there are none configured.
    #[must_use]
    pub fn primary_content_dir(&self) -> Option<&PathBuf> {
        self.content_dirs.first()
    }

    /// The file of a path in the first content folder, such as `Scenes/Main.vscene`. An
    /// absolute path is given as it is. `None` when there is no content folder.
    #[must_use]
    pub fn content_file(&self, path: &str) -> Option<PathBuf> {
        Some(self.primary_content_dir()?.join(path))
    }
}

/// Serde-compatible version of `ProjectPaths` for the project descriptor.
///
/// This is used in `ProjectDescriptor` for serialization, while `ResolvedPaths`
/// is the runtime representation with absolute paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPaths {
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

impl Default for ProjectPaths {
    fn default() -> Self {
        Self {
            content_roots: default_content_roots(),
            config_root: default_config_root(),
            source_root: default_source_root(),
            plugins_root: default_plugins_root(),
        }
    }
}

impl From<&ProjectPathsConfig> for ProjectPaths {
    fn from(config: &ProjectPathsConfig) -> Self {
        Self {
            content_roots: config.content_roots.clone(),
            config_root: config.config_root.clone(),
            source_root: config.source_root.clone(),
            plugins_root: config.plugins_root.clone(),
        }
    }
}

impl From<&ProjectPaths> for ProjectPathsConfig {
    fn from(paths: &ProjectPaths) -> Self {
        Self {
            content_roots: paths.content_roots.clone(),
            config_root: paths.config_root.clone(),
            source_root: paths.source_root.clone(),
            plugins_root: paths.plugins_root.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_resolved_paths_from_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();

        let config = ProjectPathsConfig {
            content_roots: vec!["Content".to_string(), "DLC".to_string()],
            config_root: "Config".to_string(),
            source_root: "Source".to_string(),
            plugins_root: "Plugins".to_string(),
        };

        let resolved = ResolvedPaths::from_project(root, &config);

        assert_eq!(resolved.project_root, root);
        assert_eq!(resolved.content_dirs.len(), 2);
        assert_eq!(resolved.content_dirs[0], root.join("Content"));
        assert_eq!(resolved.content_dirs[1], root.join("DLC"));
        assert_eq!(resolved.config_dir, root.join("Config"));
        assert_eq!(resolved.source_dir, root.join("Source"));
        assert_eq!(resolved.plugins_dir, root.join("Plugins"));
        assert_eq!(resolved.vibe_dir, root.join(".vibe"));
        assert_eq!(resolved.asset_db_dir, root.join(".vibe/AssetDb"));
        assert_eq!(resolved.cache_dir, root.join(".vibe/Cache"));
        assert_eq!(resolved.built_dir, root.join(".vibe/Built"));
    }

    #[test]
    fn test_built_platform_dir() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig::default();

        let resolved = ResolvedPaths::from_project(root, &config);

        assert_eq!(
            resolved.built_platform_dir("windows"),
            root.join(".vibe/Built/windows")
        );
        assert_eq!(
            resolved.built_platform_dir("macos"),
            root.join(".vibe/Built/macos")
        );
        assert_eq!(
            resolved.built_platform_dir("web"),
            root.join(".vibe/Built/web")
        );
    }

    #[test]
    fn test_ensure_generated_dirs() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig::default();

        let resolved = ResolvedPaths::from_project(root, &config);
        resolved
            .ensure_generated_dirs()
            .expect("failed to create dirs");

        assert!(resolved.vibe_dir.exists());
        assert!(resolved.asset_db_dir.exists());
        assert!(resolved.cache_dir.exists());
        assert!(resolved.built_dir.exists());
        assert!(resolved.logs_dir().exists());
        assert!(resolved.thumbnails_dir().exists());
        assert!(resolved.saved_dir().exists());
    }

    #[test]
    fn test_content_dirs_exist() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig::default();

        let resolved = ResolvedPaths::from_project(root, &config);

        // Initially content dirs don't exist
        assert!(!resolved.content_dirs_exist());

        // Create content directory
        std::fs::create_dir_all(&resolved.content_dirs[0]).expect("failed to create content dir");

        // Now it should exist
        assert!(resolved.content_dirs_exist());
    }

    #[test]
    fn test_primary_content_dir() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig {
            content_roots: vec!["Content".to_string(), "DLC".to_string()],
            ..Default::default()
        };

        let resolved = ResolvedPaths::from_project(root, &config);

        assert_eq!(resolved.primary_content_dir(), Some(&root.join("Content")));
    }

    #[test]
    fn test_primary_content_dir_empty() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig {
            content_roots: vec![],
            ..Default::default()
        };

        let resolved = ResolvedPaths::from_project(root, &config);

        assert_eq!(resolved.primary_content_dir(), None);
    }

    #[test]
    fn test_project_paths_default() {
        let paths = ProjectPaths::default();
        assert_eq!(paths.content_roots, vec!["Content"]);
        assert_eq!(paths.config_root, "Config");
        assert_eq!(paths.source_root, "Source");
        assert_eq!(paths.plugins_root, "Plugins");
    }

    #[test]
    fn test_project_paths_conversion() {
        let config = ProjectPathsConfig {
            content_roots: vec!["Assets".to_string()],
            config_root: "Cfg".to_string(),
            source_root: "Src".to_string(),
            plugins_root: "Ext".to_string(),
        };

        let paths = ProjectPaths::from(&config);
        assert_eq!(paths.content_roots, vec!["Assets"]);
        assert_eq!(paths.config_root, "Cfg");

        let config_back = ProjectPathsConfig::from(&paths);
        assert_eq!(config_back.content_roots, vec!["Assets"]);
        assert_eq!(config_back.config_root, "Cfg");
    }

    #[test]
    fn test_additional_dirs() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let root = temp_dir.path();
        let config = ProjectPathsConfig::default();

        let resolved = ResolvedPaths::from_project(root, &config);

        assert_eq!(resolved.logs_dir(), root.join(".vibe/Logs"));
        assert_eq!(resolved.thumbnails_dir(), root.join(".vibe/Thumbnails"));
        assert_eq!(resolved.saved_dir(), root.join(".vibe/Saved"));
    }
}
