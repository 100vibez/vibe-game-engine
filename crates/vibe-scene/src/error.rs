//! Error types for scene operations.

use thiserror::Error;

/// Errors that can occur during scene operations.
#[derive(Debug, Error)]
pub enum SceneError {
    /// Failed to read or write a scene file.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Failed to parse or serialize JSON.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Entity not found in scene.
    #[error("Entity not found: {0}")]
    EntityNotFound(uuid::Uuid),

    /// Component not found on entity.
    #[error("Component '{component}' not found on entity {entity}")]
    ComponentNotFound {
        entity: uuid::Uuid,
        component: String,
    },

    /// Invalid component data.
    #[error("Invalid component data for '{component}': {message}")]
    InvalidComponentData {
        component: String,
        message: String,
    },

    /// Circular parent reference detected.
    #[error("Circular parent reference detected for entity {0}")]
    CircularReference(uuid::Uuid),

    /// Unknown component type.
    #[error("Unknown component type: {0}")]
    UnknownComponent(String),
}
