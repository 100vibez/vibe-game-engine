//! Editor dialogs - modal dialogs for user interactions.

mod create_project;
mod project_browser;

pub use create_project::CreateProjectDialog;
pub use project_browser::{ProjectBrowserDialog, ProjectBrowserResult};
