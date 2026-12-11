//! The scenes that were spawned into a world, and the removal of one of them
//! (REQ-SCENE-023).

use std::collections::HashMap;

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::Parent;

use crate::{EntityIdMap, SceneError, SceneSpawner};

/// One spawn of a scene into a world.
///
/// [`SceneSpawner::spawn`] returns it. Every entity of the spawn carries it in the
/// component [`InScene`], and the spawn is removed by it ([`SceneSpawner::despawn`]). A
/// scene that is spawned two times has two handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SceneHandle(u64);

impl std::fmt::Display for SceneHandle {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", self.0)
    }
}

/// The spawn that an entity came from.
///
/// The spawner puts it on every entity that it makes. An entity that a game makes in code
/// has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InScene(pub SceneHandle);
vibe_core::component!(InScene);

/// The spawns of a world that were not removed, each with the entities that it made.
#[derive(Default)]
pub(crate) struct SpawnedScenes {
    next: u64,
    scenes: HashMap<SceneHandle, Vec<(Uuid, Entity)>>,
}
vibe_core::resource!(SpawnedScenes);

impl SpawnedScenes {
    /// A handle that no spawn of the world has had.
    pub fn new_handle(&mut self) -> SceneHandle {
        self.next += 1;
        SceneHandle(self.next)
    }

    /// Notes the entities that a spawn made.
    pub fn insert(&mut self, handle: SceneHandle, entities: Vec<(Uuid, Entity)>) {
        self.scenes.insert(handle, entities);
    }
}

impl SceneSpawner {
    /// The entities of a spawn that are alive, in the order of its scene.
    ///
    /// # Errors
    ///
    /// [`SceneError::NotSpawned`] when the spawn was removed, or is of another world.
    pub fn entities(world: &World, scene: SceneHandle) -> Result<Vec<Entity>, SceneError> {
        let spawned = world.get_resource::<SpawnedScenes>();
        let entities = spawned.and_then(|spawned| spawned.scenes.get(&scene));
        let entities = entities.ok_or(SceneError::NotSpawned(scene))?;
        let alive = entities
            .iter()
            .filter(|(_, entity)| is_of(world, *entity, scene));
        Ok(alive.map(|(_, entity)| *entity).collect())
    }

    /// Removes a spawn: its entities that are alive, and the entries of all its entities in
    /// the [`EntityIdMap`] of the world.
    ///
    /// No other entity is removed. An entity of another spawn, or one that the game made
    /// in code, that is a child of a removed entity stays, without a parent. An entity of
    /// the spawn that was removed before is passed over.
    ///
    /// # Errors
    ///
    /// [`SceneError::NotSpawned`] when the spawn was removed before, or is of another
    /// world. Nothing is removed then.
    pub fn despawn(world: &mut World, scene: SceneHandle) -> Result<(), SceneError> {
        let spawned = world.get_resource_mut::<SpawnedScenes>();
        let entities = spawned.and_then(|mut spawned| spawned.scenes.remove(&scene));
        let entities = entities.ok_or(SceneError::NotSpawned(scene))?;
        let is_alive = |(_, entity): &&(Uuid, Entity)| is_of(world, *entity, scene);
        let alive: Vec<(Uuid, Entity)> = entities.iter().filter(is_alive).copied().collect();
        // `World::despawn` takes every entity under an entity with it.
        for foreign in children_of_others(world, &alive, scene) {
            world.remove_parent(foreign);
        }
        for (_, entity) in alive {
            world.despawn(entity);
        }
        forget(world, &entities);
        Ok(())
    }
}

/// Takes the entries of a spawn out of the map of the world, also that of an entity that
/// was removed before. An id that names another entity by now keeps its entry.
fn forget(world: &mut World, entities: &[(Uuid, Entity)]) {
    let Some(mut ids) = world.get_resource_mut::<EntityIdMap>() else {
        return;
    };
    let own = entities
        .iter()
        .filter(|(id, entity)| ids.get_entity(*id) == Some(*entity));
    let own: Vec<Uuid> = own.map(|(id, _)| *id).collect();
    for id in own {
        ids.remove_by_id(id);
    }
}

/// Whether an entity is alive and of this spawn.
fn is_of(world: &World, entity: Entity, scene: SceneHandle) -> bool {
    world.get::<InScene>(entity) == Some(&InScene(scene))
}

/// The entities that are not of the spawn and have a parent that is.
fn children_of_others(
    world: &mut World,
    alive: &[(Uuid, Entity)],
    scene: SceneHandle,
) -> Vec<Entity> {
    let is_alive = |entity: Entity| alive.iter().any(|(_, known)| *known == entity);
    let mut children = world.query::<(Entity, &Parent, Option<&InScene>)>();
    let foreign = children
        .iter(world)
        .filter(|(_, parent, of)| of.copied() != Some(InScene(scene)) && is_alive(parent.0));
    foreign.map(|(entity, ..)| entity).collect()
}
