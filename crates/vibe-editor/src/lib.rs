//! Vibe Editor - Visual scene editor for Vibe Game Engine.
//!
//! The editor is split in two layers:
//!
//! - [`session`]: the editor's state and its operations (scenes, selection, commands, play
//!   mode, project, preferences). It needs no window and no GPU device, so tests drive it
//!   directly.
//! - [`app`]: the window, the renderers and the widgets. It forwards user actions to the
//!   session and then refreshes what is shown.

pub mod app;
mod commands;
mod context_menu;
mod dialogs;
mod entity_renderer;
mod gizmo;
mod grid;
pub mod layout;
mod mesh_thumbnails;
mod panels;
mod picking;
pub mod preferences;
pub mod project;
pub mod recent_projects;
pub mod scene;
pub mod session;
pub mod thumbnails;
mod viewport;
