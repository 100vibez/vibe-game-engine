//! Project operations for loading, creating, and managing projects.
//!
//! This module provides types and functions for managing Vibe Engine projects
//! in the editor, including loading project descriptors, creating new projects,
//! and resolving project paths.

use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::project::{
    has_project_file, project_file_in, project_file_name, start_scene_file, ProjectDescriptor,
    ResolvedPaths,
};
use vibe_engine::renderer::RenderChoices;

/// State of the currently loaded project.
#[derive(Debug)]
pub struct ProjectState {
    /// The loaded project descriptor.
    pub descriptor: ProjectDescriptor,
    /// Resolved paths for this project.
    pub paths: ResolvedPaths,
    /// Project root directory.
    pub root: PathBuf,
    /// The project file, `<name>.vproject` in the root. Its name is given when the project
    /// is made, and does not follow a later change of the name of the project.
    pub file: PathBuf,
    /// Whether project has unsaved changes.
    #[allow(dead_code)] // Reserved for project dirty tracking
    pub dirty: bool,
}

/// Error type for project operations.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// Project file not found at the expected location.
    #[error("Project file not found: {0}")]
    NotFound(PathBuf),

    /// Failed to load project descriptor.
    #[error("Failed to load project: {0}")]
    #[allow(dead_code)] // Reserved for detailed project load error handling
    LoadError(String),

    /// Failed to create project.
    #[error("Failed to create project: {0}")]
    CreateError(String),

    /// The editor is in play mode, which belongs to the scene it started in.
    #[error("Stop Play before opening or creating a project")]
    InPlayMode,

    /// A program of the game runs: it writes the component types, builds the project or
    /// runs its build, and belongs to the project that is open.
    #[error("Stop the program of the game before opening or creating a project")]
    GameRunning,

    /// Invalid project path provided.
    #[error("Invalid project path: {0}")]
    InvalidPath(String),

    /// I/O error during project operations.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Project descriptor error from vibe-assets.
    #[error("Project descriptor error: {0}")]
    Descriptor(#[from] vibe_assets::project::ProjectError),
}

impl ProjectState {
    /// Loads a project from a directory that has one project file (`<name>.vproject`).
    ///
    /// # Arguments
    ///
    /// * `project_root` - The directory containing the project file.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError::NotFound` if the directory does not exist or has no project
    /// file, `ProjectError::InvalidPath` if the path is not a directory, or
    /// `ProjectError::Descriptor` if the directory has more than one project file or the
    /// project file cannot be parsed.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use vibe_editor::project::ProjectState;
    ///
    /// let project = ProjectState::load(Path::new("/path/to/my-game"))
    ///     .expect("should load project");
    /// println!("Loaded project: {}", project.descriptor.project.name);
    /// ```
    pub fn load(project_root: &Path) -> Result<Self, ProjectError> {
        // Validate the path
        if !project_root.exists() {
            return Err(ProjectError::NotFound(project_root.to_path_buf()));
        }

        if !project_root.is_dir() {
            return Err(ProjectError::InvalidPath(format!(
                "Expected directory, got file: {}",
                project_root.display()
            )));
        }

        // Find the project file
        let Some(project_file) = project_file_in(project_root)? else {
            return Err(ProjectError::NotFound(project_root.to_path_buf()));
        };

        // Load the descriptor
        let descriptor = ProjectDescriptor::load(&project_file)?;

        // Resolve paths
        let paths = ResolvedPaths::from_project(project_root, &descriptor.paths);

        // Ensure generated directories exist
        paths.ensure_generated_dirs()?;

        Ok(Self {
            descriptor,
            paths,
            root: project_root.to_path_buf(),
            file: project_file,
            dirty: false,
        })
    }

    /// Creates a new project at the given path.
    ///
    /// This creates:
    /// - The project directory (if it doesn't exist)
    /// - `<name>.vproject` with the project descriptor, see [`project_file_name`]
    /// - The default Content directory structure
    /// - The `.vibe/` generated directories
    ///
    /// # Arguments
    ///
    /// * `project_root` - The directory where the project will be created.
    /// * `name` - The name of the project.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError::CreateError` if the directory already contains a project,
    /// or `ProjectError::Io` if directory/file creation fails.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use vibe_editor::project::ProjectState;
    ///
    /// let project = ProjectState::create(Path::new("/path/to/new-game"), "My New Game")
    ///     .expect("should create project");
    /// ```
    pub fn create(project_root: &Path, name: &str) -> Result<Self, ProjectError> {
        // Check if project already exists
        if has_project_file(project_root) {
            return Err(ProjectError::CreateError(format!(
                "Project already exists at: {}",
                project_root.display()
            )));
        }

        // Create the project directory if needed
        if !project_root.exists() {
            fs::create_dir_all(project_root)?;
        }
        let project_file = project_root.join(project_file_name(name));

        // Create the descriptor
        let descriptor = ProjectDescriptor::new(name);

        // Save the project file
        descriptor
            .save(&project_file)
            .map_err(|e| ProjectError::CreateError(format!("Failed to save project file: {e}")))?;

        // Resolve paths
        let paths = ResolvedPaths::from_project(project_root, &descriptor.paths);

        // Create the content directories
        for content_dir in &paths.content_dirs {
            fs::create_dir_all(content_dir)?;
        }

        // Create Scenes subdirectory in primary content
        if let Some(primary_content) = paths.primary_content_dir() {
            let scenes_dir = primary_content.join("Scenes");
            fs::create_dir_all(&scenes_dir)?;
        }

        // Create config directory, with the render settings of a new project (ADR-0045)
        fs::create_dir_all(&paths.config_dir)?;
        let rendering = vibe_engine::rendering_file(&paths.config_dir);
        vibe_engine::write_render_choices(&rendering, &RenderChoices::for_new_project())
            .map_err(ProjectError::CreateError)?;

        // Ensure generated directories exist
        paths.ensure_generated_dirs()?;

        log::info!(
            "Created new project '{}' at: {}",
            name,
            project_root.display()
        );

        Ok(Self {
            descriptor,
            paths,
            root: project_root.to_path_buf(),
            file: project_file,
            dirty: false,
        })
    }

    /// Gets the default scene path for this project.
    ///
    /// Returns the path to the default scene if one is configured in the project
    /// descriptor's startup settings. The path is resolved relative to the primary
    /// content directory, by the rule that a game uses too ([`start_scene_file`],
    /// REQ-ASSET-020).
    ///
    /// # Returns
    ///
    /// `Some(PathBuf)` if a default scene is configured, `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use vibe_editor::project::ProjectState;
    ///
    /// let project = ProjectState::load(Path::new("/path/to/my-game")).unwrap();
    /// if let Some(scene_path) = project.default_scene_path() {
    ///     println!("Default scene: {}", scene_path.display());
    /// }
    /// ```
    #[must_use]
    pub fn default_scene_path(&self) -> Option<PathBuf> {
        start_scene_file(&self.descriptor, &self.paths)
    }

    /// Gets the project name from the descriptor.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.descriptor.project.name
    }

    /// Gets the project version from the descriptor.
    #[must_use]
    #[allow(dead_code)] // Public API for accessing project version
    pub fn version(&self) -> &str {
        &self.descriptor.project.version
    }

    /// Marks the project as having unsaved changes.
    #[allow(dead_code)] // Reserved for project dirty tracking
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Marks the project as saved (no unsaved changes).
    #[allow(dead_code)] // Reserved for project dirty tracking
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Checks if the project has unsaved changes.
    #[must_use]
    #[allow(dead_code)] // Reserved for project dirty tracking
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Saves the project descriptor to disk.
    ///
    /// # Errors
    ///
    /// Returns `ProjectError` if the file cannot be written.
    #[allow(dead_code)] // Reserved for project save workflow
    pub fn save(&mut self) -> Result<(), ProjectError> {
        self.descriptor.save(&self.file)?;
        self.dirty = false;
        log::info!("Saved project: {}", self.file.display());
        Ok(())
    }

    /// Gets the path to the project file (`<name>.vproject`).
    #[must_use]
    #[allow(dead_code)] // Public API for accessing project file path
    pub fn project_file_path(&self) -> PathBuf {
        self.file.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("test-game");

        let project =
            ProjectState::create(&project_root, "Test Game").expect("failed to create project");

        assert_eq!(project.name(), "Test Game");
        assert!(!project.is_dirty());
        assert!(project.root.exists());
        assert!(project.project_file_path().exists());
        assert!(project.paths.primary_content_dir().unwrap().exists());
    }

    #[test]
    fn test_load_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("load-test");

        // Create a project first
        let _created =
            ProjectState::create(&project_root, "Load Test").expect("failed to create project");

        // Now load it
        let loaded = ProjectState::load(&project_root).expect("failed to load project");

        assert_eq!(loaded.name(), "Load Test");
        assert!(!loaded.is_dirty());
    }

    #[test]
    fn test_load_nonexistent_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("nonexistent");

        let result = ProjectState::load(&project_root);
        assert!(matches!(result, Err(ProjectError::NotFound(_))));
    }

    #[test]
    fn test_create_duplicate_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("duplicate");

        // Create first project
        let _first =
            ProjectState::create(&project_root, "First").expect("failed to create project");

        // Try to create another at the same location
        let result = ProjectState::create(&project_root, "Second");
        assert!(matches!(result, Err(ProjectError::CreateError(_))));
    }

    #[test]
    fn test_default_scene_path() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("scene-test");

        let mut project =
            ProjectState::create(&project_root, "Scene Test").expect("failed to create project");

        // Initially no default scene
        assert!(project.default_scene_path().is_none());

        // Set a default scene
        project.descriptor.startup.default_scene = Some("Scenes/Main.vscene".to_string());

        let scene_path = project
            .default_scene_path()
            .expect("should have scene path");
        assert!(scene_path.ends_with("Scenes/Main.vscene"));
    }

    #[test]
    fn test_dirty_flag() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("dirty-test");

        let mut project =
            ProjectState::create(&project_root, "Dirty Test").expect("failed to create project");

        assert!(!project.is_dirty());

        project.mark_dirty();
        assert!(project.is_dirty());

        project.mark_clean();
        assert!(!project.is_dirty());
    }

    #[test]
    fn test_save_project() {
        let temp_dir = TempDir::new().expect("failed to create temp dir");
        let project_root = temp_dir.path().join("save-test");

        let mut project =
            ProjectState::create(&project_root, "Save Test").expect("failed to create project");

        // Modify and save
        project.descriptor.project.version = "1.0.0".to_string();
        project.mark_dirty();
        project.save().expect("failed to save");

        assert!(!project.is_dirty());

        // Reload and verify
        let reloaded = ProjectState::load(&project_root).expect("failed to reload project");
        assert_eq!(reloaded.version(), "1.0.0");
    }
}
