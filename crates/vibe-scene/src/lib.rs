//! Scene format and loading for Vibe game engine.
//!
//! This crate provides:
//! - Scene document format (JSON-based)
//! - Scene serialization and deserialization
//! - Scene spawning into ECS world
//! - Entity data structures for editor integration

mod document;
mod entity;
mod error;
mod spawner;

pub use document::SceneDocument;
pub use entity::{ComponentData, EntityData};
pub use error::SceneError;
pub use spawner::SceneSpawner;

/// Version information for the scene crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
