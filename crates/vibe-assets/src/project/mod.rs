//! Project descriptor and path management.
//!
//! This module provides functionality for loading and managing Vibe project files
//! (`vibe.project.toml`), including path resolution for content, configuration,
//! and generated asset directories.

mod descriptor;
mod paths;

pub use descriptor::*;
pub use paths::*;
