//! Puts a [`SceneEdit`] on the entities of a world: the entities that it removes and adds,
//! and exactly the values that changed.

use serde_json::Value;
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{ChildrenIds, Name, ParentId, Transform};

use super::{apply_merge_patch, structure, EditProblem, EditWarning, EntityEdit, SceneEdit};
use crate::entity_ref::with_entities;
use crate::spawner::with_registry;
use crate::{ComponentRegistry, EntityIdMap, SceneHandle, SceneSpawner, SpawnProblem, Tags};

/// An entity of the edit, found in the world, with the entity of its new parent.
struct Target<'a> {
    change: &'a EntityEdit,
    entity: Entity,
    /// The entity of the new parent, when the edit gives the entity one that is in the world.
    parent: Option<Entity>,
}

impl SceneSpawner {
    /// Puts `edit` on the entities of the world (ADR-0115, option 3.1), in the order of its
    /// fields.
    ///
    /// First the entities of [`SceneEdit::removed`] are removed, each with every entity
    /// under it, also those that the game made in code; an entity of a scene under it that
    /// is not removed stays (REQ-SCENE-048). Then the entities of [`SceneEdit::added`] are
    /// spawned into the spawn `into`, the spawn of the scene that the edit is of, so that
    /// its removal ([`SceneSpawner::despawn`]) takes them too; an entity whose id was
    /// removed is spawned anew. An entity of the scene that stayed is then put under its
    /// parent of the scene again.
    ///
    /// Last, each entity of [`SceneEdit::changed`] is found by its id in the
    /// [`EntityIdMap`] of the world, an entity of an instance by its derived id, and gets
    /// exactly the parts that the edit names. Every other value stays as the world has it,
    /// also inside a changed component: its data in the world, as its type writes it, is
    /// patched with the merge patch of the edit and read again through the registry, as
    /// [`SceneSpawner::spawn`] reads it.
    ///
    /// Returns what could not be put on the world, and puts the rest: an added entity whose
    /// id the world has, or whose parent it does not have, or without the spawn `into`; an
    /// entity to change that the world does not have, a parent that it does not have, a
    /// component that the registry does not know or cannot read, and a setting of the
    /// scene.
    pub fn apply_edit(
        world: &mut World,
        edit: &SceneEdit,
        into: Option<SceneHandle>,
    ) -> Vec<EditWarning> {
        let kept = structure::remove(world, &edit.removed);
        let mut warnings = with_registry(world, |world, registry| {
            structure::add(world, registry, &edit.added, into)
        });
        structure::put_back(world, &kept);
        warnings.extend(change_all(world, &edit.changed));
        warnings
    }
}

/// Puts the parts of each changed entity on its entity.
fn change_all(world: &mut World, changed: &[EntityEdit]) -> Vec<EditWarning> {
    let ids = world.get_resource::<EntityIdMap>();
    let ids = ids.cloned().unwrap_or_default();
    let mut warnings = Vec::new();
    let mut targets = Vec::with_capacity(changed.len());
    for change in changed {
        match target(world, &ids, change) {
            Ok(target) => targets.push(target),
            Err(problem) => warnings.push(EditWarning {
                entity: change.id,
                problem,
            }),
        }
    }
    let apply_all = |world: &mut World, registry: &ComponentRegistry| {
        let mut warnings = Vec::new();
        for target in &targets {
            apply_entity(world, registry, target, &mut warnings);
        }
        warnings
    };
    let (_, applied) = with_entities(ids, || with_registry(world, apply_all));
    warnings.extend(applied);
    warnings
}

/// The entity of `change` in the world and that of its new parent.
fn target<'a>(
    world: &World,
    ids: &EntityIdMap,
    change: &'a EntityEdit,
) -> Result<Target<'a>, EditProblem> {
    let alive = |id: Uuid| ids.get_entity(id).filter(|entity| world.contains(*entity));
    let entity = alive(change.id).ok_or(EditProblem::NotInWorld)?;
    let parent = change.parent.flatten().and_then(alive);
    Ok(Target {
        change,
        entity,
        parent,
    })
}

/// Puts the parts of one entity's change on its entity, in the order of the fields.
fn apply_entity(
    world: &mut World,
    registry: &ComponentRegistry,
    target: &Target,
    warnings: &mut Vec<EditWarning>,
) {
    let Target { change, entity, .. } = *target;
    let mut warn = |problem| {
        warnings.push(EditWarning {
            entity: change.id,
            problem,
        });
    };
    if let Some(name) = &change.name {
        world.insert(entity, Name::new(name));
    }
    if let Some(parent) = change.parent {
        if let Err(why) = set_parent(world, target, parent) {
            warn(EditProblem::Parent(why));
        }
    }
    if let Some(tags) = &change.tags {
        world.insert(entity, Tags::new(tags));
    }
    move_entity(world, entity, change);
    for (name, patch) in &change.set {
        set_component(world, registry, entity, name, patch)
            .into_iter()
            .for_each(&mut warn);
    }
    for name in &change.remove {
        if let Err(problem) = remove_component(world, registry, entity, name) {
            warn(problem);
        }
    }
}

/// Gives the entity the parts of the transform that the change names.
fn move_entity(world: &mut World, entity: Entity, change: &EntityEdit) {
    if !change.moves() {
        return;
    }
    if world.get::<Transform>(entity).is_none() {
        world.insert(entity, Transform::default());
    }
    let Some(mut transform) = world.get_mut::<Transform>(entity) else {
        return;
    };
    if let Some(position) = change.position {
        transform.position = position;
    }
    if let Some(rotation) = change.rotation {
        transform.rotation = rotation;
    }
    if let Some(scale) = change.scale {
        transform.scale = scale;
    }
}

/// Puts the entity under its new parent, `None` under none, in the components with entity
/// handles and in those with ids, as the spawner links them.
fn set_parent(world: &mut World, target: &Target, parent: Option<Uuid>) -> Result<(), String> {
    let (id, entity) = (target.change.id, target.entity);
    match (parent, target.parent) {
        (None, _) => {
            world.remove_parent(entity);
        }
        (Some(_), Some(parent)) => {
            world
                .set_parent(entity, parent)
                .map_err(|error| error.to_string())?;
        }
        (Some(parent), None) => {
            return Err(format!("the entity {parent} is not in the running game"));
        }
    }
    let ids = world.get_resource::<EntityIdMap>();
    let old_id = world.get::<ParentId>(entity).and_then(ParentId::get);
    let old = old_id.and_then(|old| ids.and_then(|ids| ids.get_entity(old)));
    if let Some(mut children) = old.and_then(|old| world.get_mut::<ChildrenIds>(old)) {
        children.0.retain(|child| *child != id);
    }
    world.insert(entity, ParentId::new(parent));
    if let Some(parent) = target.parent.filter(|_| parent.is_some()) {
        match world.get_mut::<ChildrenIds>(parent) {
            Some(mut children) => children.0.push(id),
            None => {
                world.insert(parent, ChildrenIds(vec![id]));
            }
        }
    }
    Ok(())
}

/// Patches the component `name` of the entity with `patch`: its data in the world, or none
/// when the entity does not have it, patched and read again through the registry. Gives
/// what went wrong: a field of the patch that the type does not have does not keep the rest
/// from being set.
fn set_component(
    world: &mut World,
    registry: &ComponentRegistry,
    entity: Entity,
    name: &str,
    patch: &Value,
) -> Vec<EditProblem> {
    if let Err(problem) = writable(registry, name) {
        return vec![problem];
    }
    let mut data = registry
        .component_value(name, world, entity)
        .unwrap_or(Value::Null);
    apply_merge_patch(&mut data, patch);
    let problem = |problem| EditProblem::Component {
        name: name.to_owned(),
        problem,
    };
    match registry.spawn_reporting(name, world, entity, &data) {
        Ok(unknown) => unknown
            .into_iter()
            .map(|field| problem(SpawnProblem::UnknownField(field)))
            .collect(),
        Err(spawn_problem) => vec![problem(spawn_problem)],
    }
}

/// Takes the component `name` from the entity.
fn remove_component(
    world: &mut World,
    registry: &ComponentRegistry,
    entity: Entity,
    name: &str,
) -> Result<(), EditProblem> {
    writable(registry, name)?;
    registry.remove_component(name, world, entity);
    Ok(())
}

/// Whether the registry can read back, set and remove the component `name`; the problem
/// when it cannot.
fn writable(registry: &ComponentRegistry, name: &str) -> Result<(), EditProblem> {
    if registry.is_setting(name) {
        return Err(EditProblem::Setting(name.to_owned()));
    }
    if !registry.is_registered(name) {
        return Err(EditProblem::Component {
            name: name.to_owned(),
            problem: SpawnProblem::UnknownComponent,
        });
    }
    if !registry.is_writable(name) {
        return Err(EditProblem::NotWritable(name.to_owned()));
    }
    Ok(())
}
