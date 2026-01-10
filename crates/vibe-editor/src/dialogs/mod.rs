//! Editor dialogs - modal dialogs for user interactions.

mod confirm_save;
mod create_project;
mod project_browser;

pub use confirm_save::{ConfirmSaveDialog, ConfirmSaveResult};
pub use create_project::CreateProjectDialog;
pub use project_browser::{ProjectBrowserDialog, ProjectBrowserResult};
