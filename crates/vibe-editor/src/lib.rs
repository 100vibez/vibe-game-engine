//! Vibe Editor - Visual scene editor for Vibe Game Engine.
//!
//! The editor is split in two layers:
//!
//! - [`session`]: the editor's state and its operations (scenes, selection, commands, play
//!   mode, project, preferences). It needs no window and no GPU device, so tests drive it
//!   directly.
//! - [`app`]: the window, the renderers and the widgets of the old interface, built on
//!   `vibe-ui`. It forwards user actions to the session and then refreshes what is shown.
//!
//! The interface is moving to egui (ADR-0002). Until the last panel is ported, the new one
//! lives next to the old one and has its own binary, `vibe-editor-egui`:
//!
//! - [`shell`]: the menu bar and the docked panes, drawn with egui. No window, no GPU.
//! - [`window`]: the window that hosts the shell, and the rendering of the scene into the
//!   viewport pane.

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
pub mod shell;
pub mod thumbnails;
mod viewport;
pub mod window;
