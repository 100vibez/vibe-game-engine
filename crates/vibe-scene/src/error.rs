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

    /// An entity of a world has a mark, always loaded or of a layer, and so has an entity
    /// over it (REQ-SCENE-035). The mark of the entity over it holds for it already.
    #[error(
        "Entity '{}' ({}) is marked as {}, and the entity '{}' ({}) over it is marked as {}: \
         one of the two marks has to go",
        .0.name, .0.entity, mark(.0.layer.as_deref()), .0.over_name, .0.over, mark(.0.over_layer.as_deref())
    )]
    MarkUnderMark(Box<TwoMarks>),

    /// The mark of a layer of an entity does not name a layer (REQ-SCENE-035).
    #[error("Entity '{name}' ({entity}) has the mark of a layer, which names no layer: {why}")]
    LayerName {
        /// The entity with the mark.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
        /// What is wrong with the data of the mark.
        why: String,
    },

    /// An entity of a layer of a world would be always loaded (REQ-SCENE-035). The
    /// content of a layer has a place, so that it is there only while its layer is on.
    #[error(
        "Entity '{name}' ({entity}) is of the layer '{layer}' and would be always loaded: \
         {why}. The content of a layer has to have a cell"
    )]
    LayerWithoutPlace {
        /// The entity.
        entity: uuid::Uuid,
        /// The name of that entity.
        name: String,
        /// The layer that the entity is of, by its mark or by the mark of an entity over
        /// it.
        layer: String,
        /// Why the entity would be always loaded.
        why: crate::WhyAlwaysLoaded,
    },

    /// A component of an entity of a world names an entity, and one of the two is of a
    /// layer that the other is not of (REQ-SCENE-040). The one could be in the running
    /// world without the other.
    #[error(
        "The component '{}' of the entity '{}' ({}), which is {}, names the entity '{}' ({}), \
         which is {}: a reference does not go into a layer or out of it",
        .0.component, .0.name, .0.entity, of_layer(.0.layer.as_deref()),
        .0.named_name, .0.named, of_layer(.0.named_layer.as_deref())
    )]
    ReferenceOutOfLayer(Box<LayerReference>),

    /// A world has no layer with a name that a game gave (REQ-SCENE-038).
    #[error("The world '{world}' has no layer '{layer}'")]
    NoSuchLayer {
        /// The name of the world.
        world: String,
        /// The name that the game gave.
        layer: String,
    },

    /// A game named a layer of a world that is not open (REQ-SCENE-038): a layer is
    /// turned on and off, and read, in an open world.
    #[error("The world is not open, so it has no layer to turn on, to turn off or to read")]
    WorldNotOpen,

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

/// Two marked entities of a world, one under the other, in
/// [`SceneError::MarkUnderMark`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoMarks {
    /// The marked entity that is under another.
    pub entity: uuid::Uuid,
    /// The name of that entity.
    pub name: String,
    /// The layer that its mark names. `None` for the mark "always loaded".
    pub layer: Option<String>,
    /// The marked entity over it.
    pub over: uuid::Uuid,
    /// The name of the entity over it.
    pub over_name: String,
    /// The layer that the mark of the entity over it names. `None` for the mark "always
    /// loaded".
    pub over_layer: Option<String>,
}

/// A reference into a layer of a world or out of it, in
/// [`SceneError::ReferenceOutOfLayer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerReference {
    /// The entity with the component.
    pub entity: uuid::Uuid,
    /// The name of that entity.
    pub name: String,
    /// The name of the component.
    pub component: String,
    /// The layer of that entity. `None` for an entity of no layer.
    pub layer: Option<String>,
    /// The entity that the component names.
    pub named: uuid::Uuid,
    /// The name of the entity that is named.
    pub named_name: String,
    /// The layer of the entity that is named. `None` for an entity of no layer.
    pub named_layer: Option<String>,
}

/// What a mark of a world says, for a message: `None` is the mark "always loaded".
fn mark(layer: Option<&str>) -> String {
    layer.map_or_else(|| "always loaded".to_owned(), |_| of_layer(layer))
}

/// The layer of an entity, for a message.
fn of_layer(layer: Option<&str>) -> String {
    match layer {
        Some(layer) => format!("of the layer '{layer}'"),
        None => "of no layer".to_owned(),
    }
}
