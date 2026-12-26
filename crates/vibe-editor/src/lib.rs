//! Vibe Editor - Visual scene editor for Vibe Game Engine.
//!
//! The editor is split in layers:
//!
//! - [`session`]: the editor's state and its operations (scenes, selection, commands, play
//!   mode, project, preferences). It needs no window and no GPU device, so tests drive it
//!   directly.
//! - [`shell`]: the interface, drawn with egui (ADR-0002): the menu bar, the docked panes and
//!   the dialogs. No window, no GPU, so tests drive it with `egui_kittest`.
//! - [`window`]: the window that hosts the shell, and the rendering of the scene into the
//!   viewport pane.
//! - [`game_process`]: the program of the game, which Play starts (ADR-0033).
//! - [`project_build`]: the parts of a build of the project that do not wait for a program
//!   (ADR-0034).

pub mod asset_names;
pub mod cargo_output;
mod commands;
mod diagnostics;
pub mod game_process;
mod gizmo;
mod gltf_uris;
mod grid;
mod mesh_thumbnails;
mod model_loader;
mod picking;
pub mod preferences;
pub mod project;
pub mod project_build;
pub mod recent_projects;
pub mod scene;
pub mod session;
mod shapes;
pub mod shell;
pub mod thumbnails;
pub mod trash;
pub mod viewport;
pub mod window;
mod world_transform;
