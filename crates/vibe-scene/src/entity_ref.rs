//! A field of a component that names another entity of its scene (REQ-SCENE-022).

use std::cell::RefCell;
use std::collections::HashMap;

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use uuid::Uuid;
use vibe_core::ecs::Entity;

use crate::{ComponentData, Components, EntityIdMap, OverrideData};

/// Another entity, as a field of a component.
///
/// In a scene it is written as the id of the entity. The spawner reads it and gives the
/// entity of the world with that id, so a system uses [`EntityRef::entity`] and looks
/// nothing up.
///
/// ```
/// use serde::{Deserialize, Serialize};
/// use vibe_scene::EntityRef;
///
/// /// A door that a switch opens. In a scene: `"Door": { "switch": "<id of the switch>" }`.
/// #[derive(Serialize, Deserialize)]
/// struct Door {
///     switch: EntityRef,
/// }
/// vibe_core::component!(Door);
/// ```
///
/// The id has to be that of an entity of the same scene file, written before or after the
/// entity that names it. In a source of an instance, it is the id in the source: each
/// instance gets the entity of that instance.
///
/// It can be read only while a scene is spawned, or by
/// [`SceneSpawner::update_entity`](crate::SceneSpawner::update_entity). Read anywhere else,
/// or with an id that no spawned entity of the scene has, it is an error of the data: the
/// spawner leaves the component out and gives a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityRef {
    id: Uuid,
    entity: Entity,
}

impl EntityRef {
    /// A reference that code makes, to an entity of the world and the id that it has.
    #[must_use]
    pub fn new(id: Uuid, entity: Entity) -> Self {
        Self { id, entity }
    }

    /// The entity of the world.
    #[must_use]
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// The id that the entity has in the world. For an entity of an instance it is the
    /// derived id, not the id of the file.
    #[must_use]
    pub fn id(&self) -> Uuid {
        self.id
    }
}

impl Serialize for EntityRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.id.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for EntityRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = Uuid::deserialize(deserializer)?;
        let id = NEW_IDS.with_borrow(|new_ids| {
            let new = new_ids.as_ref().and_then(|new_ids| new_ids.get(&id));
            new.copied().unwrap_or(id)
        });
        let found = ENTITIES.with_borrow(|entities| match entities {
            Some(entities) => entities
                .get_entity(id)
                .ok_or_else(|| format!("no spawned entity of the scene has the id {id}")),
            None => Err(format!(
                "the entity {id} is named where no scene is being spawned"
            )),
        });
        let entity = found.map_err(de::Error::custom)?;
        Ok(Self { id, entity })
    }
}

thread_local! {
    /// The entities that an [`EntityRef`] can name, while components are read.
    static ENTITIES: RefCell<Option<EntityIdMap>> = const { RefCell::new(None) };
}

/// Runs `work` with `entities` as the entities that an [`EntityRef`] can name, and gives
/// the map back.
pub(crate) fn with_entities<R>(
    entities: EntityIdMap,
    work: impl FnOnce() -> R,
) -> (EntityIdMap, R) {
    let before = ENTITIES.replace(Some(entities));
    let done = work();
    let entities = ENTITIES.replace(before);
    (entities.unwrap_or_default(), done)
}

/// The ids of the entities of one scene file, each with the id that it gets in the world.
pub(crate) type NewIds = HashMap<Uuid, Uuid>;

thread_local! {
    /// The new id of each entity that an [`EntityRef`] names, while the bytes of the
    /// components of a runtime scene are read for an instance from code.
    static NEW_IDS: RefCell<Option<NewIds>> = const { RefCell::new(None) };
}

/// Runs `work` while an [`EntityRef`] that is read with an id of `new_ids` gets the new id,
/// and gives the map back.
///
/// It is for the bytes of a runtime scene, which cannot be renamed as text is
/// ([`rename_ids`]).
pub(crate) fn with_new_ids<R>(new_ids: NewIds, work: impl FnOnce() -> R) -> (NewIds, R) {
    let before = NEW_IDS.replace(Some(new_ids));
    let done = work();
    let new_ids = NEW_IDS.replace(before);
    (new_ids.unwrap_or_default(), done)
}

/// Writes the new id in place of each id of the file, in the data of the components of an
/// entity and in the data that its changes set or add.
///
/// A text in the data that is the id of an entity of the file is taken as naming that
/// entity; the data does not say which of its fields are an [`EntityRef`].
pub(crate) fn rename_ids(
    components: &mut Components,
    changes: &mut [OverrideData],
    new_ids: &NewIds,
) {
    let all = changes
        .iter_mut()
        .flat_map(|change| change.set.values_mut().chain(change.add.values_mut()));
    for ComponentData(data) in components.values_mut().chain(all) {
        rename_in(data, new_ids);
    }
}

fn rename_in(data: &mut Value, new_ids: &NewIds) {
    each_text(data, &mut |text| {
        let id = Uuid::try_parse(text).ok();
        if let Some(new) = id.and_then(|id| new_ids.get(&id)) {
            *text = new.to_string();
        }
    });
}

/// Gives every text in the data of a component to `visit`, in the order of [`texts`].
pub(crate) fn each_text(data: &mut Value, visit: &mut impl FnMut(&mut String)) {
    match data {
        Value::String(text) => visit(text),
        Value::Array(values) => values.iter_mut().for_each(|value| each_text(value, visit)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|value| each_text(value, visit)),
        _ => {}
    }
}

/// Every text in the data of a component, in the order of the data. The place of a text in
/// this list says which text it is (see [`IdInText`](crate::IdInText)).
pub(crate) fn texts(data: &Value) -> Vec<&str> {
    fn add<'a>(data: &'a Value, found: &mut Vec<&'a str>) {
        match data {
            Value::String(text) => found.push(text),
            Value::Array(values) => values.iter().for_each(|value| add(value, found)),
            Value::Object(fields) => fields.values().for_each(|value| add(value, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    add(data, &mut found);
    found
}
