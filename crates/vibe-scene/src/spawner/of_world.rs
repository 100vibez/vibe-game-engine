//! The text scene of a world that is spawned with its layers apart (REQ-SCENE-035,
//! REQ-SCENE-038): a game without a pack opens a world so (REQ-SCENE-037).

use std::collections::{BTreeSet, HashSet};

use uuid::Uuid;
use vibe_core::ecs::World;

use super::{
    spawn_chosen, spawn_components, spawn_entities_of_part, with_registry, without_instances,
};
use crate::validate::{spawned_entities, validate};
use crate::world::layers_of_entities;
use crate::{
    ComponentRegistry, EntityData, EntityIdMap, SceneDocument, SceneError, SceneHandle,
    SceneSpawner, SpawnWarning,
};

type Spawned = (SceneHandle, Vec<SpawnWarning>);

impl SceneSpawner {
    /// Spawns a scene as a world whose layers are off (REQ-SCENE-035): every entity, as
    /// [`SceneSpawner::spawn_reporting`] does, but those of a layer. These are each entity
    /// with the mark [`InLayer`](crate::InLayer) and every entity under it, with the
    /// entities of every instance put in.
    ///
    /// A game opens a world so when it has no pack (REQ-SCENE-037).
    ///
    /// # Errors
    ///
    /// As [`SceneSpawner::spawn_reporting`], and [`SceneError::LayerName`] for a mark
    /// whose data is not the name of a layer.
    pub fn spawn_without_layers_reporting(
        world: &mut World,
        scene: &SceneDocument,
    ) -> Result<Spawned, SceneError> {
        with_registry(world, |world, registry| {
            let of_layers = |spawned: &[&EntityData]| {
                let layers = layers_of_entities(spawned, registry)?;
                Ok(layers.into_keys().collect())
            };
            spawn_chosen(world, scene, registry, of_layers)
        })
    }

    /// The names of the layers of a scene, each once, in their order as texts: the layers
    /// that the marks [`InLayer`](crate::InLayer) of its spawned entities name, with the
    /// entities of every instance put in. Nothing is spawned.
    ///
    /// # Errors
    ///
    /// What [`SceneSpawner::check`] finds, and [`SceneError::LayerName`] for a mark whose
    /// data is not the name of a layer.
    pub fn layers_of(world: &mut World, scene: &SceneDocument) -> Result<Vec<String>, SceneError> {
        with_registry(world, |world, registry| {
            let (scene, _) = without_instances(world, scene)?;
            validate(&scene)?;
            let layers = layers_of_entities(&spawned_entities(&scene), registry)?;
            let names: BTreeSet<String> = layers.into_values().collect();
            Ok(names.into_iter().collect())
        })
    }

    /// Spawns the content of one layer of a scene, as a spawn of its own: the entities
    /// that [`SceneSpawner::spawn_without_layers_reporting`] left out for that layer. The
    /// other entities of the scene are in the world already. An entity of the layer whose
    /// parent is not of the layer is put under the entity that the world has for the id
    /// of the parent.
    ///
    /// A layer that the scene does not have gives a spawn without entities. The warnings
    /// are those of the components of the layer. What an instance could not use is not
    /// among them: the spawn of the scene gave it.
    ///
    /// # Errors
    ///
    /// As [`SceneSpawner::layers_of`], [`SceneError::IdInWorld`] when the layer is in the
    /// world already, and [`SceneError::ParentNotInWorld`] for a parent that is not in
    /// the layer and not alive in the world. Nothing is spawned then.
    pub fn spawn_layer_reporting(
        world: &mut World,
        scene: &SceneDocument,
        layer: &str,
    ) -> Result<Spawned, SceneError> {
        with_registry(world, |world, registry| {
            spawn_layer(world, scene, registry, layer)
        })
    }
}

fn spawn_layer(
    world: &mut World,
    scene: &SceneDocument,
    registry: &ComponentRegistry,
    layer: &str,
) -> Result<Spawned, SceneError> {
    let (scene, _) = without_instances(world, scene)?;
    validate(&scene)?;
    let mut spawned = spawned_entities(&scene);
    let layers = layers_of_entities(&spawned, registry)?;
    spawned.retain(|entity| layers.get(&entity.id).is_some_and(|of| of == layer));
    parents_are_in_world(world, &spawned)?;
    let mut warnings = Vec::new();
    let handle = spawn_entities_of_part(world, None, &spawned, |world, entity, data| {
        spawn_components(world, entity, data, registry, &mut warnings);
    })?;
    Ok((handle, warnings))
}

/// Checks that each parent that is not one of the entities is alive in the world.
fn parents_are_in_world(world: &World, spawned: &[&EntityData]) -> Result<(), SceneError> {
    let own: HashSet<Uuid> = spawned.iter().map(|entity| entity.id).collect();
    let ids = world.get_resource::<EntityIdMap>();
    let is_alive = |id: Uuid| {
        let known = ids.and_then(|ids| ids.get_entity(id));
        known.is_some_and(|entity| world.contains(entity))
    };
    for entity in spawned {
        let outside = entity.parent.filter(|parent| !own.contains(parent));
        let Some(parent) = outside.filter(|parent| !is_alive(*parent)) else {
            continue;
        };
        return Err(SceneError::ParentNotInWorld {
            entity: entity.id,
            name: entity.name.clone(),
            parent,
        });
    }
    Ok(())
}
