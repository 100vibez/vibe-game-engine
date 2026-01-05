//! Component registry for extensible serialization.
//!
//! The registry allows registering component types by name for:
//! - Deserializing components from scene files
//! - Spawning components onto ECS entities
//! - Custom component type support
//!
//! # Example
//!
//! ```rust,ignore
//! use vibe_scene::ComponentRegistry;
//!
//! let mut registry = ComponentRegistry::new();
//!
//! // Register a custom component
//! registry.register::<Health>("Health");
//!
//! // The registry can now deserialize and spawn Health components
//! ```

use bevy_ecs::prelude::*;
use serde::{de::DeserializeOwned, Serialize};
use std::any::TypeId;
use std::collections::HashMap;

/// Type-erased function that spawns a component onto an entity.
pub type ComponentSpawner =
    Box<dyn Fn(&mut EntityWorldMut, &serde_json::Value) -> Result<(), String> + Send + Sync>;

/// Type-erased function that serializes a component from an entity.
pub type ComponentSerializer = Box<dyn Fn(&EntityRef) -> Option<serde_json::Value> + Send + Sync>;

/// Information about a registered component type.
struct ComponentInfo {
    /// Function to spawn this component onto an entity from JSON data.
    spawner: ComponentSpawner,
    /// Function to serialize this component from an entity.
    #[allow(dead_code)]
    serializer: Option<ComponentSerializer>,
    /// The Rust type ID for this component.
    type_id: TypeId,
}

/// Registry for serializable components.
///
/// Allows registering component types that can be serialized to/from scene files
/// and spawned onto ECS entities.
#[derive(Resource, Default)]
pub struct ComponentRegistry {
    /// Spawners keyed by component name.
    components: HashMap<String, ComponentInfo>,
    /// Reverse lookup from `TypeId` to name.
    type_names: HashMap<TypeId, String>,
}

impl ComponentRegistry {
    /// Creates a new empty component registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry with all built-in Vibe components registered.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();
        registry.register_builtins();
        registry
    }

    /// Registers all built-in Vibe components.
    pub fn register_builtins(&mut self) {
        use vibe_renderer::{Camera, Material, Mesh};

        // Rendering components
        self.register::<Camera>("Camera");
        self.register::<Material>("Material");
        self.register::<Mesh>("Mesh");

        // Note: Physics components are registered separately if vibe-physics is available
        // This avoids a hard dependency on vibe-physics from vibe-scene
    }

    /// Registers a component type for serialization.
    ///
    /// The component must implement:
    /// - `Component` (for ECS)
    /// - `Serialize` + `DeserializeOwned` (for JSON serialization)
    ///
    /// # Arguments
    ///
    /// * `name` - The name used to identify this component in scene files
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// #[derive(Component, Serialize, Deserialize)]
    /// struct Health { current: u32, max: u32 }
    ///
    /// registry.register::<Health>("Health");
    /// ```
    pub fn register<T>(&mut self, name: &str)
    where
        T: Component + Serialize + DeserializeOwned + 'static,
    {
        let type_id = TypeId::of::<T>();
        let name_string = name.to_string();

        // Create spawner
        let spawner: ComponentSpawner = Box::new(move |entity, value| {
            let component: T = serde_json::from_value(value.clone()).map_err(|e| {
                format!(
                    "Failed to deserialize {}: {}",
                    std::any::type_name::<T>(),
                    e
                )
            })?;
            entity.insert(component);
            Ok(())
        });

        // Create serializer
        let serializer: ComponentSerializer =
            Box::new(|entity| entity.get::<T>().and_then(|c| serde_json::to_value(c).ok()));

        let info = ComponentInfo {
            spawner,
            serializer: Some(serializer),
            type_id,
        };

        self.components.insert(name_string.clone(), info);
        self.type_names.insert(type_id, name_string);
    }

    /// Registers a component with only a spawner (no serializer).
    ///
    /// Use this for components that can be deserialized but don't need
    /// to be serialized back (e.g., runtime-only components).
    pub fn register_spawner<T, F>(&mut self, name: &str, spawner_fn: F)
    where
        T: 'static,
        F: Fn(&mut EntityWorldMut, &serde_json::Value) -> Result<(), String>
            + Send
            + Sync
            + 'static,
    {
        let type_id = TypeId::of::<T>();
        let name_string = name.to_string();

        let info = ComponentInfo {
            spawner: Box::new(spawner_fn),
            serializer: None,
            type_id,
        };

        self.components.insert(name_string.clone(), info);
        self.type_names.insert(type_id, name_string);
    }

    /// Spawns a component onto an entity by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The registered name of the component type
    /// * `entity` - The entity to spawn the component onto
    /// * `value` - The JSON value to deserialize
    ///
    /// # Returns
    ///
    /// `Ok(())` if the component was spawned successfully, or an error message.
    pub fn spawn(
        &self,
        name: &str,
        entity: &mut EntityWorldMut,
        value: &serde_json::Value,
    ) -> Result<(), String> {
        let info = self
            .components
            .get(name)
            .ok_or_else(|| format!("Unknown component type: {name}"))?;
        (info.spawner)(entity, value)
    }

    /// Checks if a component type is registered.
    #[must_use]
    pub fn is_registered(&self, name: &str) -> bool {
        self.components.contains_key(name)
    }

    /// Gets the registered name for a component type.
    #[must_use]
    pub fn name_of<T: 'static>(&self) -> Option<&str> {
        self.type_names
            .get(&TypeId::of::<T>())
            .map(std::string::String::as_str)
    }

    /// Gets the `TypeId` for a registered component name.
    #[must_use]
    pub fn type_id_of(&self, name: &str) -> Option<TypeId> {
        self.components.get(name).map(|info| info.type_id)
    }

    /// Returns an iterator over all registered component names.
    pub fn registered_names(&self) -> impl Iterator<Item = &str> {
        self.components.keys().map(std::string::String::as_str)
    }

    /// Returns the number of registered components.
    #[must_use]
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Returns true if no components are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

impl std::fmt::Debug for ComponentRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentRegistry")
            .field("components", &self.components.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Component, Clone, Debug, Serialize, Deserialize, PartialEq)]
    struct TestComponent {
        value: i32,
    }

    #[test]
    fn test_register_component() {
        let mut registry = ComponentRegistry::new();
        registry.register::<TestComponent>("TestComponent");

        assert!(registry.is_registered("TestComponent"));
        assert!(!registry.is_registered("Unknown"));
        assert_eq!(registry.name_of::<TestComponent>(), Some("TestComponent"));
    }

    #[test]
    fn test_spawn_component() {
        let mut registry = ComponentRegistry::new();
        registry.register::<TestComponent>("TestComponent");

        let mut world = World::new();
        let entity = world.spawn_empty().id();

        let value = serde_json::json!({"value": 42});

        // Spawn the component
        {
            let mut entity_mut = world.entity_mut(entity);
            registry
                .spawn("TestComponent", &mut entity_mut, &value)
                .unwrap();
        }

        // Verify it was added
        let component = world.get::<TestComponent>(entity).unwrap();
        assert_eq!(component.value, 42);
    }

    #[test]
    fn test_spawn_unknown_component() {
        let registry = ComponentRegistry::new();
        let mut world = World::new();
        let entity = world.spawn_empty().id();

        let value = serde_json::json!({"value": 42});

        let mut entity_mut = world.entity_mut(entity);
        let result = registry.spawn("Unknown", &mut entity_mut, &value);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unknown component type"));
    }

    #[test]
    fn test_builtin_registration() {
        let registry = ComponentRegistry::with_builtins();

        assert!(registry.is_registered("Camera"));
        assert!(registry.is_registered("Material"));
        assert!(registry.is_registered("Mesh"));
    }

    #[test]
    fn test_registered_names() {
        let mut registry = ComponentRegistry::new();
        registry.register::<TestComponent>("A");

        let names: Vec<_> = registry.registered_names().collect();
        assert_eq!(names.len(), 1);
        assert!(names.contains(&"A"));
    }
}
