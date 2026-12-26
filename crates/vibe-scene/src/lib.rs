//! Scene format and loading for Vibe game engine.
//!
//! This crate provides:
//! - Scene document format (JSON-based)
//! - Scene serialization and deserialization
//! - Scene spawning into ECS world
//! - Entity data structures for editor integration
//! - High-level entity builder API
//! - Extensible component registry

mod asset_names;
mod boxes;
mod builder;
mod component_types;
mod document;
mod edits;
mod entity;
mod entity_ref;
mod error;
mod fields;
mod from_code;
mod groups;
mod id_map;
mod instances;
mod overrides;
mod parts;
mod registry;
mod runtime;
mod sources;
mod spawned;
mod spawner;
mod stamp;
mod tags;
mod validate;
mod world;

pub use asset_names::NameInScene;
pub use boxes::{AxisBox, EntityBoxes, Extent, ModelBoxes, ModelMesh, PlacedBounds};
pub use builder::{ColliderShape, EntityBuilder, RigidBodyType, SceneBuilderExt};
pub use component_types::{
    ComponentKind, ComponentType, ComponentTypes, ComponentTypesError, FieldKind,
    COMPONENT_TYPES_FILE, COMPONENT_TYPES_VERSION,
};
pub use document::{SceneDocument, SCENE_FORMAT_VERSION};
pub use edits::{
    apply_merge_patch, merge_patch, read_edited_setting, scene_settings, EditProblem, EditWarning,
    EntityEdit, SceneEdit, SettingProblem, SettingWarning, SCENE_SETTINGS,
};
pub use entity::{ComponentData, Components, EntityData, InstanceData};
pub use entity_ref::EntityRef;
pub use error::{LayerReference, ModelError, SceneError, TwoMarks};
pub use fields::{read_setting, SpawnProblem, SpawnWarning};
pub use id_map::EntityIdMap;
pub use instances::derived_id;
pub use overrides::OverrideData;
pub use registry::{ComponentRegistry, Encoded, EncodedComponent};
pub use runtime::{
    BuiltScene, IdInText, KeptAsText, KeptScenes, RuntimeEntity, RuntimeScene, SceneOfBuild,
    RUNTIME_SCENE_VERSION, SCENE_BUILD_VERSION,
};
pub use sources::SceneSources;
pub use spawned::{InScene, SceneHandle};
pub use spawner::SceneSpawner;
pub use stamp::{SceneStamp, TypeStamp};
pub use tags::Tags;
pub use world::{
    AlwaysLoaded, AlwaysLoadedEntity, BuiltWorld, Cell, CellOfWorld, GridSettings, InLayer,
    ReferenceEffect, Unit, UnitReference, WhyAlwaysLoaded, WorldHeader, WorldParts,
    WORLD_HEADER_VERSION,
};

/// Version information for the scene crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
