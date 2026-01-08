//! Project descriptor and path management.
//!
//! This module provides functionality for loading and managing Vibe project files
//! (`vibe.project.toml`), including path resolution for content, configuration,
//! and generated asset directories.
//!
//! # Overview
//!
//! A Vibe project is defined by a `vibe.project.toml` file at its root. This module
//! provides:
//!
//! - [`ProjectDescriptor`] - Parses and represents the project configuration
//! - [`ResolvedPaths`] - Resolves relative paths to absolute paths for runtime use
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
//! ).expect("should find vibe.project.toml");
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
//! use vibe_assets::project::ProjectDescriptor;
//!
//! let project = ProjectDescriptor::new("My Game");
//! project.save(Path::new("vibe.project.toml")).expect("should save");
//! ```

mod descriptor;
mod paths;

pub use descriptor::*;
pub use paths::*;
