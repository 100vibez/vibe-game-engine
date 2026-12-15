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

use serde::{de::DeserializeOwned, Serialize};
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use vibe_core::ecs::{Component, Entity, World};

use crate::component_types::ComponentType;
use crate::fields::{field_names, unknown_fields};
use crate::runtime::TypeOfBuild;
use crate::{AlwaysLoaded, InLayer, SpawnProblem, TypeStamp};

mod always_loaded;
mod described;
mod encoding;
mod extent;

use encoding::Codec;
pub use encoding::{Encoded, EncodedComponent};

/// Type-erased function that spawns a component onto an entity of a world.
pub type ComponentSpawner =
    Box<dyn Fn(&mut World, Entity, &serde_json::Value) -> Result<(), String> + Send + Sync>;

/// Type-erased function that serializes a component of an entity of a world.
pub type ComponentSerializer =
    Box<dyn Fn(&World, Entity) -> Option<serde_json::Value> + Send + Sync>;

/// Information about a registered component type.
struct ComponentInfo {
    /// Function to spawn this component onto an entity from JSON data.
    spawner: ComponentSpawner,
    /// Function to serialize this component from an entity.
    #[allow(dead_code)]
    serializer: Option<ComponentSerializer>,
    /// The Rust type ID for this component.
    type_id: TypeId,
    /// Finds the names in the data that are not fields of the type, when the type is known.
    unknown_fields: Option<fn(&serde_json::Value) -> Vec<String>>,
    /// The binary encoding of the type, when the type is known (REQ-SCENE-027).
    codec: Option<Codec>,
    /// The names of the fields of the type in their order, when the type is known and is a
    /// struct with named fields (REQ-SCENE-029).
    fields: Option<fn() -> Option<&'static [&'static str]>>,
    /// Reads the data into the type, when the type is known.
    read_any: Option<extent::ReadAny>,
    /// What a component of the type adds to the box of its entity (REQ-SCENE-033).
    extent: Option<extent::ExtentOf>,
    /// Whether an entity with a component of the type is always loaded in a world
    /// (REQ-SCENE-035).
    always_loaded: bool,
}

/// Registry for serializable components.
///
/// Allows registering component types that can be serialized to/from scene files
/// and spawned onto ECS entities.
#[derive(Default)]
pub struct ComponentRegistry {
    /// Spawners keyed by component name.
    components: HashMap<String, ComponentInfo>,
    /// Reverse lookup from `TypeId` to name.
    type_names: HashMap<TypeId, String>,
    /// Names that are settings of the whole scene, not components.
    settings: HashSet<String>,
    /// What the editor is told about the types, by name (ADR-0028).
    descriptions: HashMap<String, ComponentType>,
}
vibe_core::resource!(ComponentRegistry);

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

    /// Registers all built-in Vibe components: the rendering components that a scene can
    /// have, the mark [`AlwaysLoaded`], and the names of the settings of a scene.
    ///
    /// The physics components are registered by `vibe-engine`, so that this crate does not
    /// depend on the physics crate.
    pub fn register_builtins(&mut self) {
        use vibe_renderer::{
            Camera, CameraExposure, DirectionalLight, Material, Mesh, PixelArtView, PointLight,
            ReflectionProbe, Skybox, SpotLight, Sprite, TextInWorld, TextOnScreen,
        };

        self.register::<Camera>("Camera");
        self.register::<CameraExposure>("CameraExposure");
        self.register::<DirectionalLight>("DirectionalLight");
        self.register::<Material>("Material");
        self.register::<Mesh>("Mesh");
        self.register::<PixelArtView>("PixelArtView");
        self.register::<PointLight>("PointLight");
        self.register::<ReflectionProbe>("ReflectionProbe");
        self.register::<Skybox>("Skybox");
        self.register::<SpotLight>("SpotLight");
        self.register::<Sprite>("Sprite");
        self.register::<TextInWorld>("TextInWorld");
        self.register::<TextOnScreen>("TextOnScreen");
        self.register_with_defaults::<AlwaysLoaded>("AlwaysLoaded");
        self.always_loaded::<AlwaysLoaded>();
        self.register_with_defaults::<InLayer>("InLayer");
        self.always_loaded::<DirectionalLight>();
        self.always_loaded::<Skybox>();
        self.register_builtin_extents();
        self.describe_builtins();

        // Resources of the world, which the loader of a game reads from the scene.
        self.register_setting("AmbientLight");
        self.register_setting("FogSettings");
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
    /// #[derive(Serialize, Deserialize)]
    /// struct Health { current: u32, max: u32 }
    /// vibe_core::component!(Health);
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
        let spawner: ComponentSpawner = Box::new(move |world, entity, value| {
            world.insert(entity, read::<T>(value)?);
            Ok(())
        });

        // Create serializer
        let serializer: ComponentSerializer = Box::new(|world, entity| {
            world
                .get::<T>(entity)
                .and_then(|c| serde_json::to_value(c).ok())
        });

        let info = ComponentInfo {
            spawner,
            serializer: Some(serializer),
            type_id,
            unknown_fields: Some(unknown_fields::<T>),
            codec: Some(Codec::of(read::<T>)),
            fields: Some(field_names::<T>),
            read_any: Some(extent::read_any(read::<T>)),
            extent: None,
            always_loaded: false,
        };

        self.components.insert(name_string.clone(), info);
        self.type_names.insert(type_id, name_string);
    }

    /// Registers a component type whose data in a scene may leave fields out: a field that
    /// is not written takes its value from `T::default()`.
    ///
    /// Use it for a type whose `Deserialize` asks for every field. The data has to be an
    /// object.
    pub fn register_with_defaults<T>(&mut self, name: &str)
    where
        T: Component + Default + Serialize + DeserializeOwned + 'static,
    {
        self.register::<T>(name);
        let spawner: ComponentSpawner = Box::new(|world, entity, value| {
            world.insert(entity, read_with_defaults::<T>(value)?);
            Ok(())
        });
        if let Some(info) = self.components.get_mut(name) {
            info.spawner = spawner;
            info.codec = Some(Codec::of(read_with_defaults::<T>));
            info.read_any = Some(extent::read_any(read_with_defaults::<T>));
        }
        self.describe_default::<T>(name);
    }

    /// Registers a name that a scene entity may carry and that is not a component: data of
    /// the whole scene, which the loader reads with [`crate::read_setting`]. The spawner
    /// leaves it out without a warning.
    pub fn register_setting(&mut self, name: &str) {
        self.settings.insert(name.to_string());
    }

    /// Whether the name is a setting of the scene, see [`Self::register_setting`].
    #[must_use]
    pub fn is_setting(&self, name: &str) -> bool {
        self.settings.contains(name)
    }

    /// Registers a component with only a spawner (no serializer).
    ///
    /// Use this for components that can be deserialized but don't need
    /// to be serialized back (e.g., runtime-only components).
    pub fn register_spawner<T, F>(&mut self, name: &str, spawner_fn: F)
    where
        T: 'static,
        F: Fn(&mut World, Entity, &serde_json::Value) -> Result<(), String> + Send + Sync + 'static,
    {
        let type_id = TypeId::of::<T>();
        let name_string = name.to_string();

        let info = ComponentInfo {
            spawner: Box::new(spawner_fn),
            serializer: None,
            type_id,
            unknown_fields: None,
            codec: None,
            fields: None,
            read_any: None,
            extent: None,
            always_loaded: false,
        };

        self.components.insert(name_string.clone(), info);
        self.type_names.insert(type_id, name_string);
    }

    /// Spawns a component onto an entity by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The registered name of the component type
    /// * `world` - The world of the entity
    /// * `entity` - The entity to spawn the component onto
    /// * `value` - The JSON value to deserialize
    ///
    /// # Returns
    ///
    /// `Ok(())` if the component was spawned successfully, or an error message.
    pub fn spawn(
        &self,
        name: &str,
        world: &mut World,
        entity: Entity,
        value: &serde_json::Value,
    ) -> Result<(), String> {
        let info = self
            .components
            .get(name)
            .ok_or_else(|| format!("Unknown component type: {name}"))?;
        (info.spawner)(world, entity, value)
    }

    /// Spawns a component onto an entity by name, as [`Self::spawn`] does, and says what it
    /// did not use.
    ///
    /// `Ok` has the fields of the data that the component type does not have; the component
    /// is on the entity. `Err` says why the component was left out.
    pub fn spawn_reporting(
        &self,
        name: &str,
        world: &mut World,
        entity: Entity,
        value: &serde_json::Value,
    ) -> Result<Vec<String>, SpawnProblem> {
        let info = self
            .components
            .get(name)
            .ok_or(SpawnProblem::UnknownComponent)?;
        (info.spawner)(world, entity, value).map_err(SpawnProblem::InvalidData)?;
        Ok(info
            .unknown_fields
            .map_or_else(Vec::new, |find| find(value)))
    }

    /// What the stamp of runtime scenes has for a registered name (REQ-SCENE-029): the name
    /// and the names of the fields of its type, in their order. The fields are `None` for a
    /// name whose type does not give them: a setting, a type with a function of its own,
    /// and a type that is not a struct with named fields. `None` for a name that the
    /// registry does not have.
    pub(crate) fn type_stamp(&self, name: &str) -> Option<TypeStamp> {
        let fields = match self.components.get(name) {
            Some(info) => info.fields.and_then(|fields| fields()),
            None if self.is_setting(name) => None,
            None => return None,
        };
        let fields = fields.map(|fields| fields.iter().map(ToString::to_string).collect());
        Some(TypeStamp {
            name: name.to_owned(),
            fields,
        })
    }

    /// What the registry has under a name, as far as the build step of runtime scenes sees
    /// it (REQ-SCENE-030): a scene that uses the name is built again when this changes.
    pub(crate) fn type_of_build(&self, name: &str) -> TypeOfBuild {
        let info = self.components.get(name);
        let fields = info
            .and_then(|info| info.fields)
            .and_then(|fields| fields());
        TypeOfBuild {
            setting: self.is_setting(name),
            registered: info.is_some(),
            binary: info.is_some_and(|info| info.codec.is_some()),
            fields: fields.map(|fields| fields.iter().map(ToString::to_string).collect()),
        }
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

/// Reads the data of a component into its type.
fn read<T: DeserializeOwned>(value: &serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| {
        format!(
            "Failed to deserialize {}: {}",
            std::any::type_name::<T>(),
            e
        )
    })
}

/// Reads the data of a component into its type, with the fields that the data leaves out
/// taken from `T::default()`.
fn read_with_defaults<T: Default + Serialize + DeserializeOwned>(
    value: &serde_json::Value,
) -> Result<T, String> {
    serde_json::from_value(with_defaults::<T>(value)?).map_err(|e| e.to_string())
}

/// The data of a component, with the fields that it leaves out taken from `T::default()`.
fn with_defaults<T: Default + Serialize>(
    value: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let given = value
        .as_object()
        .ok_or_else(|| "the data is not an object".to_string())?;
    let mut all = serde_json::to_value(T::default()).map_err(|e| e.to_string())?;
    let fields = all
        .as_object_mut()
        .ok_or_else(|| "the component type is not written as an object".to_string())?;
    fields.extend(
        given
            .iter()
            .map(|(name, field)| (name.clone(), field.clone())),
    );
    Ok(all)
}

impl std::fmt::Debug for ComponentRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentRegistry")
            .field("components", &self.components.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use vibe_core::ecs::World;

    #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
    struct TestComponent {
        value: i32,
    }
    vibe_core::component!(TestComponent);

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
        let entity = world.spawn_empty();

        let value = serde_json::json!({"value": 42});

        // Spawn the component
        registry
            .spawn("TestComponent", &mut world, entity, &value)
            .unwrap();

        // Verify it was added
        let component = world.get::<TestComponent>(entity).unwrap();
        assert_eq!(component.value, 42);
    }

    #[test]
    fn test_spawn_unknown_component() {
        let registry = ComponentRegistry::new();
        let mut world = World::new();
        let entity = world.spawn_empty();

        let value = serde_json::json!({"value": 42});

        let result = registry.spawn("Unknown", &mut world, entity, &value);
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
