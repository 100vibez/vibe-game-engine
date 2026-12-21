//! Scene document format for serialization.

use crate::{EntityData, SceneError};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::path::Path;
use uuid::Uuid;

/// The version of the scene format that this engine writes, and the newest that it reads.
pub const SCENE_FORMAT_VERSION: u32 = 3;

/// Reads only the current format. Older text scenes must be updated before loading.
fn supported_format_version<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u32>, D::Error> {
    let version = u32::deserialize(deserializer)?;
    if version == SCENE_FORMAT_VERSION {
        return Ok(Some(version));
    }
    Err(serde::de::Error::custom(format!(
        "the scene is written in format version {version}; this engine reads format version {SCENE_FORMAT_VERSION}"
    )))
}

fn write_current_version<S: Serializer>(_: &u32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u32(SCENE_FORMAT_VERSION)
}

/// A scene document that can be saved to and loaded from JSON files.
///
/// The scene document contains all entity data needed to reconstruct
/// a scene in the ECS world. It serves as the primary format for
/// editor save/load operations.
///
/// # Example JSON Format
///
/// ```json
/// {
///   "format_version": 3,
///   "id": "550e8400-e29b-41d4-a716-446655440000",
///   "name": "Level 1",
///   "entities": [
///     {
///       "id": "a1b2c3d4-...",
///       "name": "Player",
///       "transform": { "position": [0, 1, 0], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1] },
///       "components": {
///         "Camera": {
///           "projection": {
///             "Perspective": { "fov": 60.0, "near": 0.1, "far": 1000.0 }
///           }
///         },
///         "Mesh": { "source": { "Primitive": "Cube" } }
///       }
///     }
///   ]
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SceneDocumentReader")]
pub struct SceneDocument {
    /// The version of the scene format that the document is written in.
    ///
    /// The reader requires [`SCENE_FORMAT_VERSION`] explicitly. Saving writes that version.
    #[serde(serialize_with = "write_current_version")]
    pub format_version: u32,

    /// Unique identifier for this scene.
    pub id: Uuid,

    /// Human-readable name of the scene.
    pub name: String,

    /// Description of the scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// All entities in the scene.
    #[serde(default)]
    pub entities: Vec<EntityData>,

    /// Scene-level metadata.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, serde_json::Value>,
}
vibe_core::resource!(SceneDocument);

/// The input form distinguishes an absent version from a present, invalid version.
#[derive(Deserialize)]
struct SceneDocumentReader {
    #[serde(default, deserialize_with = "supported_format_version")]
    format_version: Option<u32>,
    id: Uuid,
    name: String,
    description: Option<String>,
    #[serde(default)]
    entities: Vec<EntityData>,
    #[serde(default)]
    metadata: BTreeMap<String, serde_json::Value>,
}

impl TryFrom<SceneDocumentReader> for SceneDocument {
    type Error = String;

    fn try_from(reader: SceneDocumentReader) -> Result<Self, Self::Error> {
        let format_version = reader.format_version.ok_or_else(|| {
            format!("missing field `format_version`; this engine requires format version {SCENE_FORMAT_VERSION}")
        })?;
        Ok(Self {
            format_version,
            id: reader.id,
            name: reader.name,
            description: reader.description,
            entities: reader.entities,
            metadata: reader.metadata,
        })
    }
}

impl SceneDocument {
    /// Creates a new empty scene with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: SCENE_FORMAT_VERSION,
            id: Uuid::new_v4(),
            name: name.into(),
            description: None,
            entities: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Creates a scene with a specific ID.
    pub fn with_id(id: Uuid, name: impl Into<String>) -> Self {
        Self {
            format_version: SCENE_FORMAT_VERSION,
            id,
            name: name.into(),
            description: None,
            entities: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Loads a scene from a JSON file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SceneError> {
        let contents = std::fs::read_to_string(path)?;
        let scene = serde_json::from_str(&contents)?;
        Ok(scene)
    }

    /// Saves the scene to a JSON file.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SceneError> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Parses a scene from a JSON string.
    pub fn from_json(json: &str) -> Result<Self, SceneError> {
        let scene = serde_json::from_str(json)?;
        Ok(scene)
    }

    /// Serializes the scene to a JSON string.
    pub fn to_json(&self) -> Result<String, SceneError> {
        let json = serde_json::to_string_pretty(self)?;
        Ok(json)
    }

    /// Serializes the scene to a compact JSON string (no formatting).
    pub fn to_json_compact(&self) -> Result<String, SceneError> {
        let json = serde_json::to_string(self)?;
        Ok(json)
    }

    // --- Entity Operations ---

    /// Adds a new entity to the scene and returns its ID.
    pub fn add_entity(&mut self, entity: EntityData) -> Uuid {
        let id = entity.id;
        self.entities.push(entity);
        id
    }

    /// Creates a new entity with the given name and returns its ID.
    pub fn create_entity(&mut self, name: impl Into<String>) -> Uuid {
        let entity = EntityData::new(name);
        self.add_entity(entity)
    }

    /// Creates a new entity as a child of another entity.
    pub fn create_child_entity(
        &mut self,
        parent: Uuid,
        name: impl Into<String>,
    ) -> Result<Uuid, SceneError> {
        // Verify parent exists
        if !self.entities.iter().any(|e| e.id == parent) {
            return Err(SceneError::EntityNotFound(parent));
        }

        let entity = EntityData::new(name).with_parent(parent);
        Ok(self.add_entity(entity))
    }

    /// Removes an entity from the scene.
    ///
    /// Note: This does not automatically remove children. Use `remove_entity_recursive`
    /// to remove an entity and all its descendants.
    pub fn remove_entity(&mut self, id: Uuid) -> Option<EntityData> {
        if let Some(pos) = self.entities.iter().position(|e| e.id == id) {
            Some(self.entities.remove(pos))
        } else {
            None
        }
    }

    /// Removes an entity and all its descendants.
    pub fn remove_entity_recursive(&mut self, id: Uuid) -> Vec<EntityData> {
        let mut removed = Vec::new();

        // Find all descendants
        let mut to_remove = vec![id];
        let mut i = 0;
        while i < to_remove.len() {
            let parent_id = to_remove[i];
            for entity in &self.entities {
                if entity.parent == Some(parent_id) && !to_remove.contains(&entity.id) {
                    to_remove.push(entity.id);
                }
            }
            i += 1;
        }

        // Remove all entities
        for id in to_remove {
            if let Some(entity) = self.remove_entity(id) {
                removed.push(entity);
            }
        }

        removed
    }

    /// Gets an entity by ID.
    #[must_use]
    pub fn get_entity(&self, id: Uuid) -> Option<&EntityData> {
        self.entities.iter().find(|e| e.id == id)
    }

    /// Gets a mutable entity by ID.
    pub fn get_entity_mut(&mut self, id: Uuid) -> Option<&mut EntityData> {
        self.entities.iter_mut().find(|e| e.id == id)
    }

    /// Finds an entity by name.
    #[must_use]
    pub fn find_entity_by_name(&self, name: &str) -> Option<&EntityData> {
        self.entities.iter().find(|e| e.name == name)
    }

    /// Changes the parent of an entity.
    pub fn reparent_entity(
        &mut self,
        id: Uuid,
        new_parent: Option<Uuid>,
    ) -> Result<(), SceneError> {
        // Check for circular reference
        if let Some(parent_id) = new_parent {
            if parent_id == id {
                return Err(SceneError::CircularReference(id));
            }

            // Check if new_parent is a descendant of id
            let mut current = Some(parent_id);
            while let Some(check_id) = current {
                if let Some(entity) = self.get_entity(check_id) {
                    if entity.parent == Some(id) {
                        return Err(SceneError::CircularReference(id));
                    }
                    current = entity.parent;
                } else {
                    break;
                }
            }
        }

        if let Some(entity) = self.get_entity_mut(id) {
            entity.parent = new_parent;
            Ok(())
        } else {
            Err(SceneError::EntityNotFound(id))
        }
    }

    /// Gets all root entities (entities without parents).
    pub fn root_entities(&self) -> impl Iterator<Item = &EntityData> {
        self.entities.iter().filter(|e| e.is_root())
    }

    /// Gets all children of an entity.
    pub fn children_of(&self, parent: Uuid) -> impl Iterator<Item = &EntityData> {
        self.entities
            .iter()
            .filter(move |e| e.parent == Some(parent))
    }

    /// Returns the total number of entities in the scene.
    #[must_use]
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Checks if the scene is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    // --- Component Operations ---

    /// Sets a component on an entity.
    pub fn set_component<T: Serialize>(
        &mut self,
        entity_id: Uuid,
        component_name: &str,
        value: &T,
    ) -> Result<(), SceneError> {
        let entity = self
            .get_entity_mut(entity_id)
            .ok_or(SceneError::EntityNotFound(entity_id))?;

        let data = crate::ComponentData::from_value(value).map_err(|e| {
            SceneError::InvalidComponentData {
                component: component_name.to_string(),
                message: e.to_string(),
            }
        })?;

        entity.components.insert(component_name.to_string(), data);
        Ok(())
    }

    /// Gets a component from an entity, deserializing it to the expected type.
    pub fn get_component<T: for<'de> Deserialize<'de>>(
        &self,
        entity_id: Uuid,
        component_name: &str,
    ) -> Result<T, SceneError> {
        let entity = self
            .get_entity(entity_id)
            .ok_or(SceneError::EntityNotFound(entity_id))?;

        let data =
            entity
                .components
                .get(component_name)
                .ok_or_else(|| SceneError::ComponentNotFound {
                    entity: entity_id,
                    component: component_name.to_string(),
                })?;

        data.to_value()
            .map_err(|e| SceneError::InvalidComponentData {
                component: component_name.to_string(),
                message: e.to_string(),
            })
    }

    /// Removes a component from an entity.
    pub fn remove_component(
        &mut self,
        entity_id: Uuid,
        component_name: &str,
    ) -> Result<(), SceneError> {
        let entity = self
            .get_entity_mut(entity_id)
            .ok_or(SceneError::EntityNotFound(entity_id))?;

        entity.components.remove(component_name);
        Ok(())
    }
}

impl Default for SceneDocument {
    fn default() -> Self {
        Self::new("Untitled Scene")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::Transform;

    #[test]
    fn test_scene_new() {
        let scene = SceneDocument::new("Test Scene");
        assert_eq!(scene.name, "Test Scene");
        assert!(scene.is_empty());
    }

    #[test]
    fn test_scene_add_entity() {
        let mut scene = SceneDocument::new("Test");
        let id = scene.create_entity("Player");
        assert_eq!(scene.entity_count(), 1);
        assert!(scene.get_entity(id).is_some());
    }

    #[test]
    fn test_scene_hierarchy() {
        let mut scene = SceneDocument::new("Test");
        let parent_id = scene.create_entity("Parent");
        let child_id = scene.create_child_entity(parent_id, "Child").unwrap();

        let child = scene.get_entity(child_id).unwrap();
        assert_eq!(child.parent, Some(parent_id));

        let children: Vec<_> = scene.children_of(parent_id).collect();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].id, child_id);
    }

    #[test]
    fn test_scene_remove_recursive() {
        let mut scene = SceneDocument::new("Test");
        let parent_id = scene.create_entity("Parent");
        let _child1_id = scene.create_child_entity(parent_id, "Child1").unwrap();
        let _child2_id = scene.create_child_entity(parent_id, "Child2").unwrap();

        assert_eq!(scene.entity_count(), 3);

        let removed = scene.remove_entity_recursive(parent_id);
        assert_eq!(removed.len(), 3);
        assert!(scene.is_empty());
    }

    #[test]
    fn test_scene_circular_reference_detection() {
        let mut scene = SceneDocument::new("Test");
        let parent_id = scene.create_entity("Parent");
        let child_id = scene.create_child_entity(parent_id, "Child").unwrap();

        // Try to make parent a child of its child (circular)
        let result = scene.reparent_entity(parent_id, Some(child_id));
        assert!(matches!(result, Err(SceneError::CircularReference(_))));
    }

    #[test]
    fn test_scene_serialization() {
        let mut scene = SceneDocument::new("Test Scene");
        scene.create_entity("Player");

        let json = scene.to_json().unwrap();
        let loaded = SceneDocument::from_json(&json).unwrap();

        assert_eq!(loaded.name, "Test Scene");
        assert_eq!(loaded.entity_count(), 1);
    }

    #[test]
    fn test_scene_component_operations() {
        let mut scene = SceneDocument::new("Test");
        let entity_id = scene.create_entity("Camera");

        // Set component
        let transform = Transform::from_xyz(1.0, 2.0, 3.0);
        scene
            .set_component(entity_id, "Transform", &transform)
            .unwrap();

        // Get component
        let loaded: Transform = scene.get_component(entity_id, "Transform").unwrap();
        assert_eq!(loaded.position.x, 1.0);
        assert_eq!(loaded.position.y, 2.0);
        assert_eq!(loaded.position.z, 3.0);

        // Remove component
        scene.remove_component(entity_id, "Transform").unwrap();
        let result: Result<Transform, _> = scene.get_component(entity_id, "Transform");
        assert!(result.is_err());
    }
}
