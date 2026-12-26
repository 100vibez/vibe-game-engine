//! The scenes that were spawned into a world, and the removal of one of them
//! (REQ-SCENE-023).

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Children, ChildrenIds};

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
    scenes: HashMap<SceneHandle, Vec<Unit>>,
}

struct Unit {
    members: Vec<(Uuid, Entity)>,
    /// Parents in an earlier spawn, usually in the always loaded part.
    above: Vec<Entity>,
}
vibe_core::resource!(SpawnedScenes);

impl SpawnedScenes {
    /// A handle that no spawn of the world has had.
    pub fn new_handle(&mut self) -> SceneHandle {
        self.next += 1;
        SceneHandle(self.next)
    }

    /// Whether the spawn was made and not removed.
    pub fn has(&self, handle: SceneHandle) -> bool {
        self.scenes.contains_key(&handle)
    }

    /// Notes entities that a spawn made, after those that it made before, and the parents
    /// of them that are not of the spawn.
    pub fn add(
        &mut self,
        handle: SceneHandle,
        entities: impl Iterator<Item = (Uuid, Entity)>,
        above: HashSet<Entity>,
    ) {
        let units = self.scenes.entry(handle).or_default();
        let members: Vec<_> = entities.collect();
        if !members.is_empty() {
            units.push(Unit {
                members,
                above: above.into_iter().collect(),
            });
        }
    }

    pub fn forget(&mut self, removed: &HashSet<Entity>) {
        for unit in self.scenes.values_mut().flatten() {
            unit.members.retain(|(_, entity)| !removed.contains(entity));
            unit.above.retain(|entity| !removed.contains(entity));
        }
    }
}

impl SceneSpawner {
    /// Whether a spawn has a placement unit left. Even a unit whose members
    /// the game despawned needs its ID bookkeeping cleared.
    #[must_use]
    pub fn has_units(world: &World, scene: SceneHandle) -> bool {
        let spawned = world.get_resource::<SpawnedScenes>();
        let units = spawned.and_then(|all| all.scenes.get(&scene));
        units.is_some_and(|units| !units.is_empty())
    }

    /// Removes the last placement unit and returns whether more remain.
    /// The final call also retires the handle, even for an empty scene.
    /// A spawn made in one call counts as one unit. See [`Self::despawn`].
    ///
    /// # Errors
    ///
    /// [`SceneError::NotSpawned`] if the handle is unknown.
    pub fn despawn_last_unit(world: &mut World, scene: SceneHandle) -> Result<bool, SceneError> {
        let mut all = world
            .get_resource_mut::<SpawnedScenes>()
            .ok_or(SceneError::NotSpawned(scene))?;
        let units = all
            .scenes
            .get_mut(&scene)
            .ok_or(SceneError::NotSpawned(scene))?;
        let last = units.pop();
        let more = !units.is_empty();
        if !more {
            all.scenes.remove(&scene);
        }
        if let Some(unit) = last {
            remove(world, scene, unit.members, unit.above);
        }
        Ok(more)
    }

    /// Whether a spawn is in the world: it was made there and not removed. A spawn whose
    /// units are being removed one by one is, until the last is gone.
    #[must_use]
    pub fn is_spawned(world: &World, scene: SceneHandle) -> bool {
        let spawned = world.get_resource::<SpawnedScenes>();
        spawned.is_some_and(|spawned| spawned.has(scene))
    }

    /// The entities of a spawn that are alive, in the order of its scene. Those of a spawn
    /// that was made unit by unit ([`SceneSpawner::spawn_runtime_unit_reporting`]) are in
    /// the order of the units.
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
            .flat_map(|unit| &unit.members)
            .filter(|(_, entity)| is_of(world, *entity, scene));
        Ok(alive.map(|(_, entity)| *entity).collect())
    }

    /// Removes a spawn: its entities that are alive, and the entries of all its entities in
    /// the [`EntityIdMap`] of the world.
    ///
    /// No other entity is removed. An entity of another spawn, or one that the game made
    /// in code, that is a child of a removed entity stays, without a parent. An entity of
    /// the spawn that was removed before is passed over. An entity of another spawn that is
    /// the parent of a removed entity stays, and no longer has it in its list of children.
    ///
    /// # Errors
    ///
    /// [`SceneError::NotSpawned`] when the spawn was removed before, or is of another
    /// world. Nothing is removed then.
    pub fn despawn(world: &mut World, scene: SceneHandle) -> Result<(), SceneError> {
        let mut spawned = world.get_resource_mut::<SpawnedScenes>();
        let entities = spawned.as_mut().and_then(|all| all.scenes.remove(&scene));
        let entities = entities.ok_or(SceneError::NotSpawned(scene))?;
        let mut members = Vec::new();
        let mut above = HashSet::new();
        for unit in entities {
            members.extend(unit.members);
            above.extend(unit.above);
        }
        remove(world, scene, members, above.into_iter().collect());
        Ok(())
    }
}

fn remove(
    world: &mut World,
    scene: SceneHandle,
    entities: Vec<(Uuid, Entity)>,
    above: Vec<Entity>,
) {
    let owned = |(_, entity): &&(Uuid, Entity)| is_of(world, *entity, scene);
    let alive = entities.iter().filter(owned).map(|(_, entity)| *entity);
    let alive: HashSet<_> = alive.collect();
    // A child reparented from a different unit of this very spawn must also survive.
    for parent in &alive {
        let children = world
            .get::<Children>(*parent)
            .into_iter()
            .flat_map(Children::iter);
        let others: Vec<_> = children
            .filter(|child| !alive.contains(child))
            .copied()
            .collect();
        for child in others {
            world.remove_parent(child);
        }
    }
    leave_parents(world, &entities, above);
    for (_, entity) in &entities {
        if alive.contains(entity) {
            world.despawn(*entity);
        }
    }
    forget(world, &entities);
}

fn leave_parents(world: &mut World, entities: &[(Uuid, Entity)], above: Vec<Entity>) {
    if above.is_empty() {
        return;
    }
    let own: HashSet<Uuid> = entities.iter().map(|(id, _)| *id).collect();
    for parent in above {
        if let Some(mut children) = world.get_mut::<ChildrenIds>(parent) {
            children.0.retain(|child| !own.contains(child));
        }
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
