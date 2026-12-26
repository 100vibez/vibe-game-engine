//! Entity data structures for scene serialization.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
use vibe_core::Transform;

use crate::OverrideData;

/// The components of a scene entity by component name.
///
/// The map is sorted by name, so a scene is written with its components in the same order
/// every time.
pub type Components = BTreeMap<String, ComponentData>;

/// Serialized data for a single entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityData {
    /// Unique persistent identifier for this entity.
    pub id: Uuid,

    /// Human-readable name for the entity.
    pub name: String,

    /// Parent entity ID, or None if this is a root entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Uuid>,

    /// The scene that is put under this entity when it is spawned. An entity with this
    /// field is an instance, and the scene that it names is its source (REQ-SCENE-018).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<InstanceData>,

    /// Local transform relative to parent.
    #[serde(default)]
    pub transform: Transform,

    /// Component data, keyed by component type name.
    #[serde(default, skip_serializing_if = "Components::is_empty")]
    pub components: Components,

    /// Whether this entity is enabled.
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Tags for categorizing entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// Two entities are equal when every field is, the transform part by part.
impl PartialEq for EntityData {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&self.transform, &other.transform);
        let same_place = (a.position, a.rotation, a.scale) == (b.position, b.rotation, b.scale);
        self.id == other.id
            && self.name == other.name
            && self.parent == other.parent
            && self.instance == other.instance
            && same_place
            && self.components == other.components
            && self.enabled == other.enabled
            && self.tags == other.tags
    }
}

/// The scene that an instance names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceData {
    /// The name of the scene file: its path against the asset root, or its identity.
    pub scene: String,

    /// The changes of this instance to the entities of its source (REQ-SCENE-020).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<OverrideData>,
}

fn default_enabled() -> bool {
    true
}

impl EntityData {
    /// Creates a new entity with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            parent: None,
            instance: None,
            transform: Transform::default(),
            components: Components::new(),
            enabled: true,
            tags: Vec::new(),
        }
    }

    /// Creates a new entity with a specific ID.
    pub fn with_id(id: Uuid, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            parent: None,
            instance: None,
            transform: Transform::default(),
            components: Components::new(),
            enabled: true,
            tags: Vec::new(),
        }
    }

    /// Sets the parent entity.
    #[must_use]
    pub fn with_parent(mut self, parent: Uuid) -> Self {
        self.parent = Some(parent);
        self
    }

    /// Makes the entity an instance of the scene at a path.
    #[must_use]
    pub fn with_instance(mut self, scene: impl Into<String>) -> Self {
        self.instance = Some(InstanceData {
            scene: scene.into(),
            overrides: Vec::new(),
        });
        self
    }

    /// Adds a change to an entity of the source. For an entity that is an instance only;
    /// see [`EntityData::with_instance`].
    #[must_use]
    pub fn with_override(mut self, change: OverrideData) -> Self {
        if let Some(instance) = &mut self.instance {
            instance.overrides.push(change);
        }
        self
    }

    /// Sets the transform.
    #[must_use]
    pub fn with_transform(mut self, transform: Transform) -> Self {
        self.transform = transform;
        self
    }

    /// Adds a component to this entity.
    pub fn with_component(mut self, name: impl Into<String>, data: ComponentData) -> Self {
        self.components.insert(name.into(), data);
        self
    }

    /// Adds a tag to this entity.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Checks if this entity has a specific component.
    #[must_use]
    pub fn has_component(&self, name: &str) -> bool {
        self.components.contains_key(name)
    }

    /// Gets a component by name.
    #[must_use]
    pub fn get_component(&self, name: &str) -> Option<&ComponentData> {
        self.components.get(name)
    }

    /// Gets a mutable component by name.
    pub fn get_component_mut(&mut self, name: &str) -> Option<&mut ComponentData> {
        self.components.get_mut(name)
    }

    /// Removes a component by name.
    pub fn remove_component(&mut self, name: &str) -> Option<ComponentData> {
        self.components.remove(name)
    }

    /// Checks if this entity has a specific tag.
    #[must_use]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// Returns true if this is a root entity (no parent).
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }
}

impl Default for EntityData {
    fn default() -> Self {
        Self::new("Entity")
    }
}

/// Serialized component data as a JSON value.
///
/// This allows storing arbitrary component data that can be deserialized
/// into the appropriate Rust types when spawning the scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComponentData(pub serde_json::Value);

impl ComponentData {
    /// Creates component data from a serializable value.
    pub fn from_value<T: Serialize>(value: &T) -> Result<Self, serde_json::Error> {
        let json = serde_json::to_value(value)?;
        Ok(Self(json))
    }

    /// Deserializes the component data into a specific type.
    pub fn to_value<T: for<'de> Deserialize<'de>>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_value(self.0.clone())
    }

    /// Gets the raw JSON value.
    #[must_use]
    pub fn as_json(&self) -> &serde_json::Value {
        &self.0
    }

    /// Gets a mutable reference to the raw JSON value.
    pub fn as_json_mut(&mut self) -> &mut serde_json::Value {
        &mut self.0
    }

    /// Gets a field from the component data.
    #[must_use]
    pub fn get(&self, field: &str) -> Option<&serde_json::Value> {
        self.0.get(field)
    }

    /// Sets a field in the component data.
    pub fn set(&mut self, field: &str, value: serde_json::Value) {
        if let serde_json::Value::Object(ref mut map) = self.0 {
            map.insert(field.to_string(), value);
        }
    }
}

impl From<serde_json::Value> for ComponentData {
    fn from(value: serde_json::Value) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn test_entity_data_new() {
        let entity = EntityData::new("Player");
        assert_eq!(entity.name, "Player");
        assert!(entity.is_root());
        assert!(entity.enabled);
    }

    #[test]
    fn test_entity_data_with_parent() {
        let parent_id = Uuid::new_v4();
        let entity = EntityData::new("Child").with_parent(parent_id);
        assert_eq!(entity.parent, Some(parent_id));
        assert!(!entity.is_root());
    }

    #[test]
    fn test_entity_data_with_component() {
        let camera_data = ComponentData::from_value(&serde_json::json!({
            "fov": 60.0,
            "near": 0.1,
            "far": 1000.0
        }))
        .unwrap();

        let entity = EntityData::new("Camera").with_component("Camera", camera_data);
        assert!(entity.has_component("Camera"));
    }

    #[test]
    fn test_component_data_get_set() {
        let mut data = ComponentData::from_value(&serde_json::json!({
            "speed": 5.0
        }))
        .unwrap();

        assert_eq!(data.get("speed"), Some(&serde_json::json!(5.0)));

        data.set("speed", serde_json::json!(10.0));
        assert_eq!(data.get("speed"), Some(&serde_json::json!(10.0)));
    }

    #[test]
    fn test_entity_data_serialization() {
        let entity = EntityData::new("Test").with_transform(Transform::from_xyz(1.0, 2.0, 3.0));

        let json = serde_json::to_string_pretty(&entity).unwrap();
        let deserialized: EntityData = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.name, "Test");
        assert_eq!(deserialized.transform.position, Vec3::new(1.0, 2.0, 3.0));
    }
}
