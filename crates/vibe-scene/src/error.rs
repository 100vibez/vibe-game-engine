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
    InvalidComponentData { component: String, message: String },

    /// Circular parent reference detected.
    #[error("Circular parent reference detected for entity {0}")]
    CircularReference(uuid::Uuid),

    /// The parent of an entity is not in the scene.
    #[error("Entity '{name}' ({entity}) has the parent {parent}, which is not in the scene")]
    DanglingParent {
        /// The entity that names the parent.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
        /// The parent that is missing.
        parent: uuid::Uuid,
    },

    /// An entity is its own ancestor.
    #[error("Entity '{name}' ({entity}) is its own ancestor")]
    ParentCycle {
        /// An entity of the cycle.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
    },

    /// An entity of a world is marked as always loaded, and so is an entity over it
    /// (REQ-SCENE-035). The mark of the entity over it holds for it already.
    #[error(
        "Entity '{name}' ({entity}) is marked as always loaded, and so is the entity \
         '{over_name}' ({over}) over it: one of the two marks has to go"
    )]
    MarkUnderMark {
        /// The marked entity that is under another.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
        /// The marked entity over it.
        over: uuid::Uuid,
        /// The name of the entity over it.
        over_name: String,
    },

    /// Two entities of a scene have the same id.
    #[error("Entity '{name}' has the id {entity}, which an earlier entity of the scene has")]
    DuplicateEntity {
        /// The id that is used twice.
        entity: uuid::Uuid,
        /// The name of the second entity with that id.
        name: String,
    },

    /// The parent of an entity of a part of a world is not in the part and not in the
    /// running world (REQ-SCENE-037).
    #[error(
        "Entity '{name}' ({entity}) has the parent {parent}, which is not in its part of \
         the world and not in the running world"
    )]
    ParentNotInWorld {
        /// The entity that names the parent.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
        /// The parent that is missing.
        parent: uuid::Uuid,
    },

    /// An entity of a scene has an id that an entity of the world has already.
    #[error("Entity '{name}' has the id {entity}, which an entity of the world has already")]
    IdInWorld {
        /// The id that is in the world.
        entity: uuid::Uuid,
        /// The name of the entity of the scene with that id.
        name: String,
    },

    /// The source of an instance cannot be read, or is not a valid scene.
    #[error("The instance '{name}' ({entity}) of the scene '{scene}' is not put in: {error}")]
    Instance {
        /// The id of the instance, as it is in the scene that is spawned.
        entity: uuid::Uuid,
        /// The name of the instance.
        name: String,
        /// The path of the source.
        scene: String,
        /// What went wrong with the source.
        error: Box<SceneError>,
    },

    /// A scene is an instance inside itself, directly or through other scenes.
    #[error("A scene is inside itself: {}", chain.join(" -> "))]
    SceneInItself {
        /// The paths of the scenes from the outside in. The last one is the same as an
        /// earlier one.
        chain: Vec<String>,
    },

    /// A handle names no spawn of the world: the spawn was removed.
    #[error("The scene with the handle {0} is not in the world: it was removed")]
    NotSpawned(crate::SceneHandle),

    /// The bytes of a runtime scene cannot be read or written (REQ-SCENE-026).
    #[error("The runtime scene cannot be used: {0}")]
    RuntimeScene(String),

    /// Runtime scenes were built with other component types, or another form or encoding,
    /// than this program has (REQ-SCENE-029). The text names the first thing that differs.
    #[error("The runtime scenes were built for another program: {0}. Build the scenes again")]
    Stamp(String),

    /// A scene is not read from the pack of runtime scenes of a game (REQ-SCENE-031).
    #[error("The scene '{scene}' is not loaded from the pack of scenes ({pack}): {error}")]
    FromPack {
        /// The name of the scene, as the game gave it.
        scene: String,
        /// The pack: its file, or `in memory`.
        pack: String,
        /// What went wrong: the error of the reader of the pack.
        error: std::sync::Arc<dyn std::error::Error + Send + Sync>,
    },

    /// The box of a model file cannot be found (REQ-SCENE-033).
    #[error(
        "The model '{}' of the entity '{}' ({}) of the scene '{}' cannot be read: {}",
        .0.file, .0.name, .0.entity, .0.scene, .0.error
    )]
    Model(Box<ModelError>),

    /// The bytes of the header of a built world cannot be read or written (REQ-SCENE-036).
    #[error("The header of the world cannot be used: {0}")]
    WorldHeader(String),

    /// The grid of a world cannot be used (REQ-SCENE-034).
    #[error("The grid of the world cannot be used: {0}")]
    Grid(String),

    /// Unknown component type.
    #[error("Unknown component type: {0}")]
    UnknownComponent(String),
}

/// A model file whose box cannot be found, in [`SceneError::Model`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelError {
    /// The name of the scene that is built.
    pub scene: String,
    /// The id of the entity that names the model.
    pub entity: uuid::Uuid,
    /// The name of that entity.
    pub name: String,
    /// The model file, as the component names it.
    pub file: String,
    /// Why the model cannot be read.
    pub error: String,
}
