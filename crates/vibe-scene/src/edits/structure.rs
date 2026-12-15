//! The entities that an edit removes from a world and adds to it (REQ-SCENE-048).

use std::collections::HashSet;

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Children, ChildrenIds, ParentId};

use super::between::parents_first;
use super::{EditProblem, EditWarning};
use crate::spawned::SpawnedScenes;
use crate::spawner::{spawn_components, spawn_entities_of_part};
use crate::{ComponentRegistry, EntityData, EntityIdMap, SceneHandle, SpawnWarning};

/// Removes each entity of `removed` that the world has, with every entity under it, as
/// removing a parent does: also those that the game made in code. An entity of a scene under
/// it whose id is not removed stays: it is taken from under the removed entity, and given
/// back, so that [`put_back`] puts it under its parent of the scene again. An id that the
/// world does not have is passed over: the entity is not there, as the edit wants.
pub(super) fn remove(world: &mut World, removed: &[Uuid]) -> Vec<Entity> {
    if removed.is_empty() {
        return Vec::new();
    }
    let ids = world.get_resource::<EntityIdMap>().cloned();
    let ids = ids.unwrap_or_default();
    let gone: HashSet<Uuid> = removed.iter().copied().collect();
    let mut kept = Vec::new();
    let mut despawned = HashSet::new();
    for id in removed {
        let Some(entity) = ids.get_entity(*id).filter(|entity| world.contains(*entity)) else {
            continue;
        };
        let (under, stay) = under(world, &ids, entity, &gone);
        for child in &stay {
            world.remove_parent(*child);
        }
        kept.extend(stay);
        leave_parent(world, &ids, entity, *id);
        world.despawn(entity);
        despawned.extend(under);
    }
    forget(world, &despawned);
    kept
}

/// The entity and every entity under it that goes with it; and the entities of scenes right
/// under those whose ids are not in `gone`, which stay with the entities under them.
fn under(
    world: &World,
    ids: &EntityIdMap,
    entity: Entity,
    gone: &HashSet<Uuid>,
) -> (Vec<Entity>, Vec<Entity>) {
    let mut found = vec![entity];
    let mut stay = Vec::new();
    let mut next = 0;
    while let Some(&current) = found.get(next) {
        next += 1;
        let Some(children) = world.get::<Children>(current) else {
            continue;
        };
        for &child in children.iter() {
            let of_scene = ids.get_id(child);
            if of_scene.is_some_and(|id| !gone.contains(&id)) {
                stay.push(child);
            } else if !found.contains(&child) {
                found.push(child);
            }
        }
    }
    (found, stay)
}

/// Takes the id of a removed entity out of the list of children of its parent of the scene.
fn leave_parent(world: &mut World, ids: &EntityIdMap, entity: Entity, id: Uuid) {
    let parent = world.get::<ParentId>(entity).and_then(ParentId::get);
    let parent = parent.and_then(|parent| ids.get_entity(parent));
    if let Some(mut children) = parent.and_then(|parent| world.get_mut::<ChildrenIds>(parent)) {
        children.0.retain(|child| *child != id);
    }
}

/// Takes the removed entities out of the map of the world and out of their spawns.
fn forget(world: &mut World, despawned: &HashSet<Entity>) {
    if let Some(mut ids) = world.get_resource_mut::<EntityIdMap>() {
        for entity in despawned {
            ids.remove_by_entity(*entity);
        }
    }
    if let Some(mut spawns) = world.get_resource_mut::<SpawnedScenes>() {
        spawns.forget(despawned);
    }
}

/// Puts each entity that [`remove`] kept under its parent of the scene, when the world has
/// that parent now, or else leaves it under no parent.
pub(super) fn put_back(world: &mut World, kept: &[Entity]) {
    if kept.is_empty() {
        return;
    }
    let ids = world.get_resource::<EntityIdMap>().cloned();
    let ids = ids.unwrap_or_default();
    for &entity in kept {
        let parent_id = world.get::<ParentId>(entity).and_then(ParentId::get);
        let parent = parent_id.and_then(|parent| ids.get_entity(parent));
        let parent = parent.filter(|parent| world.contains(*parent));
        let Some(parent) = parent.filter(|parent| world.set_parent(entity, *parent).is_ok()) else {
            world.insert(entity, ParentId::new(None));
            continue;
        };
        let Some(id) = ids.get_id(entity) else {
            continue;
        };
        match world.get_mut::<ChildrenIds>(parent) {
            Some(mut children) if !children.0.contains(&id) => children.0.push(id),
            Some(_) => {}
            None => {
                world.insert(parent, ChildrenIds(vec![id]));
            }
        }
    }
}

/// Spawns the entities of `added` into the spawn `into`, a parent before the entities under
/// it, with their components through `registry`. An entity whose id the world has, or whose
/// parent neither the world has nor is added, is a warning and is not added; nor is any
/// entity under it. Without the spawn, each entity is a warning.
pub(super) fn add(
    world: &mut World,
    registry: &ComponentRegistry,
    added: &[EntityData],
    into: Option<SceneHandle>,
) -> Vec<EditWarning> {
    if added.is_empty() {
        return Vec::new();
    }
    let warn = |entity: Uuid, problem| EditWarning { entity, problem };
    let spawns = world.get_resource::<SpawnedScenes>();
    let Some(into) = into.filter(|into| spawns.is_some_and(|all| all.has(*into))) else {
        let warnings = added.iter().map(|entity| entity.id);
        return warnings
            .map(|id| warn(id, EditProblem::SceneNotInWorld))
            .collect();
    };
    let (chosen, mut warnings) = choose(world, added);
    let mut spawned = Vec::new();
    let made = spawn_entities_of_part(world, Some(into), &chosen, |world, entity, data| {
        spawn_components(world, entity, data, registry, &mut spawned);
    });
    if let Err(error) = made {
        // Not reached: the spawn, the ids and the parents were checked.
        log::warn!("The added entities are not spawned: {error}");
    }
    warnings.extend(spawned.into_iter().map(component_warning));
    warnings
}

/// The entities of `added` that can be spawned, a parent before the entities under it, and
/// a warning for each of the others.
fn choose<'a>(world: &World, added: &'a [EntityData]) -> (Vec<&'a EntityData>, Vec<EditWarning>) {
    let ids = world.get_resource::<EntityIdMap>();
    let alive = |id: Uuid| {
        let entity = ids.and_then(|ids| ids.get_entity(id));
        entity.is_some_and(|entity| world.contains(entity))
    };
    let all: Vec<&EntityData> = added.iter().collect();
    let mut chosen: Vec<&EntityData> = Vec::with_capacity(added.len());
    let mut chosen_ids = HashSet::new();
    let mut warnings = Vec::new();
    for entity in parents_first(&all) {
        let problem = if alive(entity.id) {
            Some(EditProblem::InWorld)
        } else {
            let parent = entity.parent;
            let missing = parent.filter(|p| !chosen_ids.contains(p) && !alive(*p));
            missing.map(EditProblem::ParentNotInWorld)
        };
        match problem {
            Some(problem) => warnings.push(EditWarning {
                entity: entity.id,
                problem,
            }),
            None => {
                chosen_ids.insert(entity.id);
                chosen.push(entity);
            }
        }
    }
    (chosen, warnings)
}

/// A warning of the spawner about a component of an added entity, as a warning of the edit.
fn component_warning(warning: SpawnWarning) -> EditWarning {
    EditWarning {
        entity: warning.entity_id,
        problem: EditProblem::Component {
            name: warning.component,
            problem: warning.problem,
        },
    }
}
