//! Spike for issue #58: the editor shell on egui.
//!
//! The modules below are the editor's own files, included unchanged. Which of
//! them compile here, without `vibe-ui` and without `EditorApp`, is part of
//! what the spike measures.

#![allow(dead_code, clippy::pedantic)]

#[path = "../../vibe-editor/src/commands/mod.rs"]
pub mod commands;
#[path = "../../vibe-editor/src/entity_renderer.rs"]
pub mod entity_renderer;
#[path = "../../vibe-editor/src/grid.rs"]
pub mod grid;
#[path = "../../vibe-editor/src/scene/mod.rs"]
pub mod scene;
#[path = "../../vibe-editor/src/viewport.rs"]
pub mod viewport;

pub mod shell;
pub mod viewport_target;
