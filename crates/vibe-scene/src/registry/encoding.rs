//! The binary encoding of the components of a runtime scene (REQ-SCENE-027).
//!
//! A text scene has the data of a component as JSON without types. A runtime scene has it
//! as bytes that are written by position, with no names of fields, so each component is
//! read into its type first and the type is written. The registry knows the type from the
//! one registration.

use std::sync::Arc;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use vibe_core::ecs::{Component, Entity, World};

use super::ComponentRegistry;
use crate::entity_ref::{with_new_ids, NewIds};
use crate::SpawnProblem;

/// The data of one component in a runtime scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncodedComponent {
    /// The component in the binary encoding of its type.
    Binary(Vec<u8>),
    /// The data as the text scene has it, as JSON. It is for a name that has no binary
    /// encoding: a setting of the scene, a type that is registered with a function of its
    /// own, and a component that did not come back the same from its bytes.
    Text(String),
}

/// What [`ComponentRegistry::encode`] made of the data of one component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    /// The data for the runtime scene.
    pub data: EncodedComponent,
    /// The names in the data that are not fields of the type, in the order of the data.
    /// A binary encoding does not have them, so they are reported here.
    pub unknown_fields: Vec<String>,
    /// Why a component whose type has a binary encoding is carried as text. `None` for
    /// binary data, and for a name that is always carried as text.
    pub kept_as_text: Option<String>,
}

/// The binary encoding of one registered type.
#[derive(Clone)]
pub(super) struct Codec {
    encode: Arc<dyn Fn(&Value) -> Result<Tried, String> + Send + Sync>,
    decode: fn(&mut World, Entity, &[u8]) -> Result<(), String>,
    same: Arc<dyn Fn(&Value, &[u8], NewIds) -> (NewIds, bool) + Send + Sync>,
}

/// The bytes of a component, or why its type cannot be trusted with them.
enum Tried {
    Bytes(Vec<u8>),
    Refused(String),
}

impl Codec {
    /// The encoding of `T`. `read` reads the data of a text scene as the spawner of the
    /// type does.
    pub(super) fn of<T>(read: fn(&Value) -> Result<T, String>) -> Self
    where
        T: Component + Serialize + DeserializeOwned,
    {
        Self {
            encode: Arc::new(move |value| Ok(checked(&read(value)?))),
            decode: insert::<T>,
            same: Arc::new(move |value, bytes, new_ids| same(read(value), bytes, new_ids)),
        }
    }
}

/// Whether a component that was read from text and the component of the bytes, read while
/// `new_ids` rename the entities that it names, are written as the same text.
fn same<T: Serialize + DeserializeOwned>(
    from_text: Result<T, String>,
    bytes: &[u8],
    new_ids: NewIds,
) -> (NewIds, bool) {
    let (new_ids, from_bytes) = with_new_ids(new_ids, || decoded::<T>(bytes));
    let written = |component: Result<T, String>| {
        let component = component.ok()?;
        serde_json::to_value(component).ok()
    };
    let same = match (written(from_text), written(from_bytes)) {
        (Some(from_text), Some(from_bytes)) => from_text == from_bytes,
        _ => false,
    };
    (new_ids, same)
}

/// Encodes a component, and checks the bytes: they have to give back a component that is
/// written as the same text.
///
/// The check is here because an encoding by position reads wrong data without an error
/// from a type whose `Serialize` leaves a field out, and has no way to read a type whose
/// `Deserialize` asks what the data is.
fn checked<T: Serialize + DeserializeOwned>(component: &T) -> Tried {
    let Ok(text) = serde_json::to_value(component) else {
        return Tried::Refused("the component cannot be written as text".to_string());
    };
    let bytes = match postcard::to_allocvec(component) {
        Ok(bytes) => bytes,
        Err(error) => return Tried::Refused(format!("the component is not encoded: {error}")),
    };
    match decoded::<T>(&bytes).map(|back| serde_json::to_value(back)) {
        Ok(Ok(back)) if back == text => Tried::Bytes(bytes),
        Ok(_) => Tried::Refused("the bytes give back another component".to_string()),
        Err(error) => Tried::Refused(format!("the bytes are not read back: {error}")),
    }
}

/// Reads a component from all of its bytes.
fn decoded<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let (component, rest) = postcard::take_from_bytes::<T>(bytes).map_err(|e| e.to_string())?;
    if rest.is_empty() {
        Ok(component)
    } else {
        Err(format!("{} bytes are left over", rest.len()))
    }
}

fn insert<T>(world: &mut World, entity: Entity, bytes: &[u8]) -> Result<(), String>
where
    T: Component + DeserializeOwned,
{
    let component = decoded::<T>(bytes).map_err(|error| {
        let name = std::any::type_name::<T>();
        format!("the bytes of {name} cannot be read: {error}")
    })?;
    world.insert(entity, component);
    Ok(())
}

impl ComponentRegistry {
    /// Encodes the data of a component of a text scene, for a runtime scene.
    ///
    /// The data of a type that is registered with [`Self::register`] or
    /// [`Self::register_with_defaults`] is read into the type as the spawner reads it, and
    /// the type is encoded. The bytes are checked: when they do not give back a component
    /// that is written as the same text, the data is carried as text and
    /// [`Encoded::kept_as_text`] says why. A setting of the scene and the data of a type
    /// that is registered with [`Self::register_spawner`] are always carried as text.
    ///
    /// A type with a field that names an entity ([`crate::EntityRef`]) is encoded only
    /// while a scene is spawned or built.
    ///
    /// # Errors
    ///
    /// [`SpawnProblem::UnknownComponent`] for a name that is not registered, and
    /// [`SpawnProblem::InvalidData`] for data that the type cannot read.
    pub fn encode(&self, name: &str, value: &Value) -> Result<Encoded, SpawnProblem> {
        let mut encoded = Encoded {
            data: EncodedComponent::Text(value.to_string()),
            unknown_fields: Vec::new(),
            kept_as_text: None,
        };
        if self.is_setting(name) {
            return Ok(encoded);
        }
        let info = self.components.get(name);
        let info = info.ok_or(SpawnProblem::UnknownComponent)?;
        let Some(codec) = &info.codec else {
            return Ok(encoded);
        };
        match (codec.encode)(value).map_err(SpawnProblem::InvalidData)? {
            Tried::Bytes(bytes) => encoded.data = EncodedComponent::Binary(bytes),
            Tried::Refused(why) => encoded.kept_as_text = Some(why),
        }
        if let Some(find) = info.unknown_fields {
            encoded.unknown_fields = find(value);
        }
        Ok(encoded)
    }

    /// Whether the bytes of a component, read while `new_ids` rename the entities that it
    /// names, give the component that the type reads from `value`. `false` also when either
    /// cannot be read, and for a name without a binary encoding. The map is given back.
    ///
    /// The build step asks this for a scene as an instance from code (REQ-SCENE-028).
    pub(crate) fn same_from_bytes(
        &self,
        name: &str,
        value: &Value,
        bytes: &[u8],
        new_ids: NewIds,
    ) -> (NewIds, bool) {
        let info = self.components.get(name);
        match info.and_then(|info| info.codec.as_ref()) {
            Some(codec) => (codec.same)(value, bytes, new_ids),
            None => (new_ids, false),
        }
    }

    /// Puts an encoded component on an entity, as [`Self::spawn_reporting`] does for the
    /// data of a text scene.
    ///
    /// `Ok` has the fields of text data that the component type does not have; binary data
    /// has none. A setting of the scene is not a component, and is not given to this
    /// function.
    ///
    /// # Errors
    ///
    /// [`SpawnProblem::UnknownComponent`] for a name that is not registered, and
    /// [`SpawnProblem::InvalidData`] for bytes or text that the type cannot read.
    pub fn spawn_encoded(
        &self,
        name: &str,
        world: &mut World,
        entity: Entity,
        data: &EncodedComponent,
    ) -> Result<Vec<String>, SpawnProblem> {
        let bytes = match data {
            EncodedComponent::Binary(bytes) => bytes,
            EncodedComponent::Text(text) => {
                let value: Value = serde_json::from_str(text)
                    .map_err(|error| SpawnProblem::InvalidData(error.to_string()))?;
                return self.spawn_reporting(name, world, entity, &value);
            }
        };
        let info = self.components.get(name);
        let info = info.ok_or(SpawnProblem::UnknownComponent)?;
        let Some(codec) = &info.codec else {
            let why = "the type is registered with a function of its own, which reads text";
            return Err(SpawnProblem::InvalidData(why.to_string()));
        };
        (codec.decode)(world, entity, bytes).map_err(SpawnProblem::InvalidData)?;
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;
    use uuid::Uuid;
    use vibe_core::ecs::World;

    use super::EncodedComponent;
    use crate::entity_ref::with_entities;
    use crate::{ComponentRegistry, EntityIdMap, EntityRef, SpawnProblem};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Door {
        switch: EntityRef,
        open: bool,
    }
    vibe_core::component!(Door);

    /// Criterion 6: a field that names an entity is carried as the id, and holds the entity
    /// of the world that the component is put in.
    #[test]
    fn req_scene_027_a_field_that_names_an_entity_holds_it_after_the_load() {
        let mut registry = ComponentRegistry::new();
        registry.register::<Door>("Door");
        let switch = Uuid::from_u128(7);
        let data = json!({ "switch": switch, "open": true });

        // Built where the id belongs to some other entity.
        let mut build = World::new();
        let mut ids = EntityIdMap::new();
        ids.insert(switch, build.spawn_empty());
        let (_, encoded) = with_entities(ids, || registry.encode("Door", &data));
        let encoded = encoded.expect("the door is encoded");
        let EncodedComponent::Binary(bytes) = &encoded.data else {
            panic!("{encoded:?}");
        };
        // The id is in the bytes as its 16 bytes, after their length.
        assert_eq!(bytes.len(), 1 + 16 + 1);
        assert_eq!(&bytes[1..17], switch.as_bytes());

        // Loaded into a world where the id has another entity.
        let mut world = World::new();
        world.spawn_empty();
        let (target, door) = (world.spawn_empty(), world.spawn_empty());
        let mut ids = EntityIdMap::new();
        ids.insert(switch, target);
        let (_, spawned) = with_entities(ids, || {
            registry.spawn_encoded("Door", &mut world, door, &encoded.data)
        });
        assert_eq!(spawned, Ok(Vec::new()));
        let door = world.get::<Door>(door).expect("the door is on the entity");
        assert_eq!((door.switch.entity(), door.switch.id()), (target, switch));
        assert!(door.open);
    }

    /// Criterion 6: an id that no entity has is an error when the component is encoded, as
    /// it is when a text scene is spawned.
    #[test]
    fn req_scene_027_a_field_that_names_no_entity_is_not_encoded() {
        let mut registry = ComponentRegistry::new();
        registry.register::<Door>("Door");
        let data = json!({ "switch": Uuid::from_u128(7), "open": true });

        let (_, encoded) = with_entities(EntityIdMap::new(), || registry.encode("Door", &data));

        assert!(
            matches!(encoded, Err(SpawnProblem::InvalidData(_))),
            "{encoded:?}"
        );
    }
}
