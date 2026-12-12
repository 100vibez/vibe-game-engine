//! A runtime scene that a program spawns as an instance, any number of times
//! (REQ-SCENE-028, criterion 5).

use serde_json::Value;
use uuid::Uuid;
use vibe_core::ecs::World;
use vibe_core::Transform;

use super::spawn::spawn_with_ids;
use super::{RuntimeEntity, RuntimeScene};
use crate::entity_ref::{each_text, NewIds};
use crate::from_code::placed;
use crate::spawner::with_registry;
use crate::validate::check;
use crate::{derived_id, EncodedComponent, SceneError, SceneHandle, SceneSpawner};

impl SceneSpawner {
    /// Spawns a runtime scene as an instance with the given id. The world is the one that
    /// [`SceneSpawner::spawn_instance`] gives for the text scene that the runtime scene
    /// was built from, with the same instance id and transform: the same ids, parents,
    /// transforms and components.
    ///
    /// So one runtime scene is spawned into one world many times, each time with another
    /// instance id, and [`SceneSpawner::despawn`] removes one instance alone. An entity
    /// that a component names is the entity of the same instance.
    ///
    /// What could not be used is written to the log as a warning.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn_runtime`]. [`SceneError::IdInWorld`] when an entity
    /// of the world has one of the ids already, as when the same scene is spawned two
    /// times with one instance id. Nothing is spawned then.
    pub fn spawn_runtime_instance(
        world: &mut World,
        scene: &RuntimeScene,
        instance: Uuid,
        transform: Transform,
    ) -> Result<SceneHandle, SceneError> {
        check(&scene.entities)?;
        let (renamed, new_ids) = as_instance(scene, instance, &transform);
        let (handle, warnings) = with_registry(world, |world, registry| {
            spawn_with_ids(world, &renamed, registry, Some(new_ids))
        })?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        Ok(handle)
    }

    /// Spawns a runtime scene as an instance, as [`SceneSpawner::spawn_runtime_instance`]
    /// does, with a new random instance id each time.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn_runtime`].
    pub fn spawn_new_runtime_instance(
        world: &mut World,
        scene: &RuntimeScene,
        transform: Transform,
    ) -> Result<SceneHandle, SceneError> {
        Self::spawn_runtime_instance(world, scene, Uuid::new_v4(), transform)
    }
}

/// The id that an entity has in an instance from code: the id that the spawner of a text
/// scene gives it.
fn id_in(instance: Uuid, entity: &RuntimeEntity) -> Uuid {
    if entity.source_ids.is_empty() {
        derived_id(instance, &[entity.id])
    } else {
        derived_id(instance, &entity.source_ids)
    }
}

/// The scene with the ids of an instance, with its entities that have no parent placed by
/// the transform, and with the new ids in the components that are carried as text. Also
/// the new id of each entity, for the components that are carried as bytes.
fn as_instance(
    scene: &RuntimeScene,
    instance: Uuid,
    transform: &Transform,
) -> (RuntimeScene, NewIds) {
    let new_id = |entity: &RuntimeEntity| (entity.id, id_in(instance, entity));
    let new_ids: NewIds = scene.entities.iter().map(new_id).collect();
    let mut scene = scene.clone();
    for entity in &mut scene.entities {
        entity.id = id_in(instance, entity);
        match entity.parent {
            Some(parent) => entity.parent = new_ids.get(&parent).copied().or(entity.parent),
            None => entity.transform = placed(transform, &entity.transform),
        }
        write_ids(entity, instance);
    }
    (scene, new_ids)
}

/// Writes the id of the instance in each text that names an entity
/// ([`RuntimeEntity::ids_in_text`]).
fn write_ids(entity: &mut RuntimeEntity, instance: Uuid) {
    for (name, data) in &mut entity.components {
        let EncodedComponent::Text(text) = data else {
            continue;
        };
        let ids = entity.ids_in_text.iter();
        let ids: Vec<_> = ids.filter(|id| id.component == *name).collect();
        if ids.is_empty() {
            continue;
        }
        let Ok(mut value) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        let mut place = 0;
        each_text(&mut value, &mut |text| {
            if let Some(id) = ids.iter().find(|id| id.text == place) {
                *text = derived_id(instance, &id.way).to_string();
            }
            place += 1;
        });
        *text = value.to_string();
    }
}
