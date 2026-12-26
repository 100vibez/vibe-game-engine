//! Project descriptor and path management.
//!
//! This module provides functionality for loading and managing Vibe project files
//! (`<name>.vproject`), including path resolution for content, configuration,
//! and generated asset directories.
//!
//! # Overview
//!
//! A Vibe project is defined by one file at its root whose name ends in `.vproject`. Its
//! content is TOML. This module provides:
//!
//! - [`ProjectDescriptor`] - Parses and represents the project configuration
//! - [`project_file_in`] and [`project_file_name`] - Find and name the project file
//! - [`ResolvedPaths`] - Resolves relative paths to absolute paths for runtime use
//! - [`Project`] and [`start_scene_file`] - A project as a game reads it, and its start scene
//! - [`GameConfig`] - The program of the game, which the editor starts
//! - [`ProjectPacks`] - The packs of a build of a project, beside its project file
//!
//! # Examples
//!
//! Loading a project and resolving paths:
//!
//! ```no_run
//! use std::path::Path;
//! use vibe_assets::project::{ProjectDescriptor, ResolvedPaths};
//!
//! // Find and load project from current directory or parents
//! let (project_path, descriptor) = ProjectDescriptor::find_in_directory(
//!     Path::new(".")
//! ).expect("should find the project file");
//!
//! // Resolve paths relative to project root
//! let project_root = project_path.parent().unwrap();
//! let paths = ResolvedPaths::from_project(project_root, &descriptor.paths);
//!
//! // Access resolved directories
//! println!("Content: {:?}", paths.content_dirs);
//! println!("Cache: {:?}", paths.cache_dir);
//! ```
//!
//! Creating a new project:
//!
//! ```no_run
//! use std::path::Path;
//! use vibe_assets::project::{project_file_name, ProjectDescriptor};
//!
//! let project = ProjectDescriptor::new("My Game");
//! let file = project_file_name(&project.project.name);
//! assert_eq!(file, "My Game.vproject");
//! project.save(Path::new(&file)).expect("should save");
//! ```

mod descriptor;
mod file;
mod game;
mod open;
mod packs;
mod paths;
mod startup_text;

pub use descriptor::*;
pub use file::*;
pub use game::*;
pub use open::*;
pub use packs::*;
pub use paths::*;
pub use startup_text::with_startup_scenes;
