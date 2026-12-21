//! The entities of a spawn: made, given their components and put under their parents.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{ChildrenIds, EntityId, Name, Parent, ParentId};

use crate::entity_ref::with_entities;
use crate::parts::EntityParts;
use crate::spawned::SpawnedScenes;
use crate::{EntityIdMap, InScene, SceneError, SceneHandle, Tags};

/// Spawns the entities of a scene that is checked, of a text scene or of a runtime scene,
/// as one spawn with a new handle. `components` puts the components on one entity.
///
/// The steps are those of [`SceneSpawner::spawn`](crate::SceneSpawner::spawn): every
/// entity without its components, then the components, so that an
/// [`EntityRef`](crate::EntityRef) can name any entity of the scene, then the parents, in
/// the order of the entities.
pub(crate) fn spawn_entities<E: EntityParts>(
    world: &mut World,
    spawned: &[&E],
    components: impl FnMut(&mut World, Entity, &E),
) -> Result<SceneHandle, SceneError> {
    not_in_world(world, spawned)?;
    let (own, handle) = spawn_among(world, spawned, EntityIdMap::new(), None, components);
    let handle = handle?;
    let mut ids = world.remove_resource::<EntityIdMap>().unwrap_or_default();
    ids.extend(own);
    world.insert_resource(ids);
    Ok(handle)
}

/// Spawns entities of a part of a world, as [`spawn_entities`] spawns those of a scene,
/// into the spawn `into` or, with `None`, into a new one. The other entities of the world
/// are known: the parent of an entity, and an entity that an
/// [`EntityRef`](crate::EntityRef) names, can be an entity that the map of the world has.
///
/// The entities are checked ([`check_part`](crate::validate::check_part)), so every such
/// parent is alive. An entity that an `EntityRef` names is not looked at: it is the entity
/// that the map has for the id, also when the game removed it since.
pub(crate) fn spawn_entities_of_part<E: EntityParts>(
    world: &mut World,
    into: Option<SceneHandle>,
    spawned: &[&E],
    components: impl FnMut(&mut World, Entity, &E),
) -> Result<SceneHandle, SceneError> {
    let spawns = world.get_resource::<SpawnedScenes>();
    if let Some(removed) = into.filter(|into| !spawns.is_some_and(|all| all.has(*into))) {
        return Err(SceneError::NotSpawned(removed));
    }
    not_in_world(world, spawned)?;
    let known = world.remove_resource::<EntityIdMap>().unwrap_or_default();
    let (ids, handle) = spawn_among(world, spawned, known, into, components);
    world.insert_resource(ids);
    handle
}

/// Spawns entities of a scene that is staged for a change (ADR-0166), as
/// [`spawn_entities_of_part`] does, except that the ids of the entities go into `staged`,
/// not into the map of the world, and that a parent or an
/// [`EntityRef`](crate::EntityRef) is looked up in `staged` alone. The map is given back,
/// also when a parent is not found.
pub(crate) fn spawn_entities_staged<E: EntityParts>(
    world: &mut World,
    into: Option<SceneHandle>,
    spawned: &[&E],
    staged: EntityIdMap,
    components: impl FnMut(&mut World, Entity, &E),
) -> (EntityIdMap, Result<SceneHandle, SceneError>) {
    let spawns = world.get_resource::<SpawnedScenes>();
    if let Some(removed) = into.filter(|into| !spawns.is_some_and(|all| all.has(*into))) {
        return (staged, Err(SceneError::NotSpawned(removed)));
    }
    spawn_among(world, spawned, staged, into, components)
}

/// Spawns entities as one spawn, or as more of the spawn `into`, and adds them to
/// `id_map`: the entities that a parent or an [`EntityRef`](crate::EntityRef) of the spawn
/// can be. The map is given back, also when a parent is not found.
fn spawn_among<E: EntityParts>(
    world: &mut World,
    spawned: &[&E],
    mut id_map: EntityIdMap,
    into: Option<SceneHandle>,
    mut components: impl FnMut(&mut World, Entity, &E),
) -> (EntityIdMap, Result<SceneHandle, SceneError>) {
    let mut scenes = world.remove_resource::<SpawnedScenes>().unwrap_or_default();
    let handle = into.unwrap_or_else(|| scenes.new_handle());

    let mut entities = Vec::with_capacity(spawned.len());
    for data in spawned {
        let entity = world.spawn((
            EntityId::from_uuid(data.id()),
            Name::new(data.name()),
            data.transform(),
            ParentId::new(data.parent()),
            ChildrenIds::default(),
            Tags::new(data.tags()),
            InScene(handle),
        ));
        // An entry of an entity that is gone is replaced.
        id_map.remove_by_id(data.id());
        id_map.insert(data.id(), entity);
        entities.push(entity);
    }
    let (id_map, ()) = with_entities(id_map, || {
        for (data, entity) in spawned.iter().zip(&entities) {
            components(world, *entity, data);
        }
    });
    let (above, linked) = link_all(world, &id_map, spawned, handle);
    let made = spawned.iter().zip(&entities);
    scenes.add(
        handle,
        made.map(|(data, entity)| (data.id(), *entity)),
        above,
    );
    world.insert_resource(scenes);
    (id_map, linked.map(|()| handle))
}

/// Puts each entity of a spawn under its parent, in the order of the entities. Gives the
/// parents that are not of the spawn, each once: a part of a world has them.
fn link_all<E: EntityParts>(
    world: &mut World,
    id_map: &EntityIdMap,
    spawned: &[&E],
    handle: SceneHandle,
) -> (HashSet<Entity>, Result<(), SceneError>) {
    let mut above = HashSet::new();
    let mut linked = Ok(());
    let parents = spawned.iter();
    let parents = parents.filter_map(|data| Some((data.id(), data.parent()?)));
    for (child, parent) in parents {
        match link(world, id_map, child, parent) {
            Ok(parent) if world.get::<InScene>(parent) != Some(&InScene(handle)) => {
                above.insert(parent);
            }
            Ok(_) => {}
            Err(error) => {
                linked = Err(error);
                break;
            }
        }
    }
    (above, linked)
}

/// Makes the spawned entity `child` a child of the entity `parent`, in the components with
/// entity handles and in those with ids. Gives the entity of the parent.
fn link(
    world: &mut World,
    id_map: &EntityIdMap,
    child: Uuid,
    parent: Uuid,
) -> Result<Entity, SceneError> {
    let child_entity = id_map
        .get_entity(child)
        .ok_or(SceneError::EntityNotFound(child))?;
    let parent_entity = id_map
        .get_entity(parent)
        .ok_or(SceneError::EntityNotFound(parent))?;

    // The engine puts the child in the `Children` of the parent.
    world.insert(child_entity, Parent(parent_entity));

    if let Some(mut ids) = world.get_mut::<ChildrenIds>(parent_entity) {
        ids.0.push(child);
    } else {
        world.insert(parent_entity, ChildrenIds(vec![child]));
    }
    Ok(parent_entity)
}

/// Refuses a scene with an id that an entity of the world has (REQ-SCENE-023). An entry of
/// the map whose entity is gone does not count.
fn not_in_world<E: EntityParts>(world: &World, spawned: &[&E]) -> Result<(), SceneError> {
    let Some(ids) = world.get_resource::<EntityIdMap>() else {
        return Ok(());
    };
    let in_world = |entity: &&&E| {
        let known = ids.get_entity(entity.id());
        known.is_some_and(|known| world.contains(known))
    };
    match spawned.iter().find(in_world) {
        Some(entity) => Err(SceneError::IdInWorld {
            entity: entity.id(),
            name: entity.name().to_owned(),
        }),
        None => Ok(()),
    }
}
