//! The hierarchy of entities: `Parent`, and `Children`, which is kept from it (REQ-CORE-004).
//!
//! The two components are in this crate because the hooks that keep them in agreement are a
//! feature of the library.

use super::{Commands, Entity, World};
use bevy_ecs::component::{Component, Mutable, StorageType};
use bevy_ecs::entity::Entity as LibraryEntity;
use bevy_ecs::lifecycle::{ComponentHook, HookContext};
use bevy_ecs::world::{DeferredWorld, World as LibraryWorld};
use std::collections::HashSet;
use std::fmt;

/// Why an entity could not be given a parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HierarchyError {
    /// The entity does not exist.
    Missing(Entity),
    /// The entity would be its own parent.
    OwnParent(Entity),
    /// The parent is a descendant of the entity, so the entity would be under itself.
    Cycle {
        /// The entity that was to get a parent.
        child: Entity,
        /// The parent that is under it.
        parent: Entity,
    },
}

impl fmt::Display for HierarchyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(entity) => write!(f, "the entity {entity:?} does not exist"),
            Self::OwnParent(entity) => {
                write!(f, "the entity {entity:?} cannot be its own parent")
            }
            Self::Cycle { child, parent } => write!(
                f,
                "the entity {parent:?} is under {child:?} and cannot be its parent"
            ),
        }
    }
}

impl std::error::Error for HierarchyError {}

/// Marks an entity as having a parent.
///
/// For runtime use, stores the ECS `Entity` handle.
/// For serialization, use `ParentId` which stores the persistent `EntityId`.
///
/// The engine keeps the [`Children`] of the parent in agreement with this component,
/// whichever way it is written: put with other components, put later, changed or removed.
/// `World::set_parent` and `Commands::set_parent` also refuse a parent that is under the
/// entity.
#[derive(Debug, Clone, Copy)]
pub struct Parent(pub Entity);

/// The entities that have this entity as their [`Parent`].
///
/// The engine writes this component; a game reads it. To change the hierarchy, change the
/// `Parent` of the child. A list that is removed from an entity that still has children is
/// put back.
/// For serialization, use `ChildrenIds` which stores persistent `EntityId`s.
#[derive(Debug)]
pub struct Children(pub(crate) Vec<Entity>);

impl Parent {
    /// Creates a new parent relationship
    #[must_use]
    pub fn new(entity: Entity) -> Self {
        Self(entity)
    }

    /// Get the parent entity
    #[must_use]
    pub fn get(&self) -> Entity {
        self.0
    }
}

impl Children {
    /// Iterate over child entities
    pub fn iter(&self) -> impl Iterator<Item = &Entity> {
        self.0.iter()
    }

    /// Get the number of children
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Check if there are no children
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Component for Parent {
    const STORAGE_TYPE: StorageType = StorageType::Table;
    type Mutability = Mutable;

    fn on_insert() -> Option<ComponentHook> {
        Some(add_to_children)
    }

    fn on_discard() -> Option<ComponentHook> {
        Some(take_from_children)
    }
}

impl crate::Component for Parent {}

impl Component for Children {
    const STORAGE_TYPE: StorageType = StorageType::Table;
    type Mutability = Mutable;

    fn on_remove() -> Option<ComponentHook> {
        Some(keep_the_list)
    }
}

impl crate::Component for Children {}

/// Runs before the `Children` of an entity is removed. When the entity stays and still has
/// children, the list is put back, so that it goes on agreeing with `Parent`.
fn keep_the_list(mut world: DeferredWorld, context: HookContext) {
    let parent = context.entity;
    let listed: Vec<Entity> = world
        .get::<Children>(parent)
        .map(|children| children.0.clone())
        .unwrap_or_default();
    if listed.is_empty() {
        return;
    }
    world.commands().queue(move |world: &mut LibraryWorld| {
        let is_child = |child: &Entity| {
            world
                .get::<Parent>(child.library())
                .map(|parent| parent.0.library())
                == Some(parent)
        };
        let still: Vec<Entity> = listed.into_iter().filter(is_child).collect();
        let Ok(mut found) = world.get_entity_mut(parent) else {
            return;
        };
        if !still.is_empty() && !found.contains::<Children>() {
            found.insert(Children(still));
        }
    });
}

fn push_once(children: &mut Children, child: Entity) {
    if !children.0.contains(&child) {
        children.0.push(child);
    }
}

/// Runs after an entity got a `Parent`, in any way: puts it in the list of that parent.
fn add_to_children(mut world: DeferredWorld, context: HookContext) {
    let child = context.entity;
    let Some(parent) = world.get::<Parent>(child).map(|parent| parent.0.library()) else {
        return;
    };
    if let Some(mut children) = world.get_mut::<Children>(parent) {
        push_once(&mut children, Entity::wrap(child));
        return;
    }
    // The parent has no list yet. A component cannot be added from here, so it is added
    // as soon as the change that is going on is done.
    world
        .commands()
        .queue(move |world: &mut LibraryWorld| add_with_a_new_list(world, child, parent));
}

/// Puts `child` in the list of `parent`, and makes the list when there is none. Nothing
/// happens when the child has another parent by now, or the parent is gone.
fn add_with_a_new_list(world: &mut LibraryWorld, child: LibraryEntity, parent: LibraryEntity) {
    let still = world.get::<Parent>(child).map(|parent| parent.0.library());
    if still != Some(parent) {
        return;
    }
    let Ok(mut found) = world.get_entity_mut(parent) else {
        return;
    };
    if let Some(mut children) = found.get_mut::<Children>() {
        push_once(&mut children, Entity::wrap(child));
    } else {
        found.insert(Children(vec![Entity::wrap(child)]));
    }
}

/// Runs before the `Parent` of an entity is replaced or removed, also when the entity is
/// removed: takes it out of the list of that parent.
fn take_from_children(mut world: DeferredWorld, context: HookContext) {
    let child = context.entity;
    let Some(parent) = world.get::<Parent>(child).map(|parent| parent.0.library()) else {
        return;
    };
    if let Some(mut children) = world.get_mut::<Children>(parent) {
        children.0.retain(|listed| listed.library() != child);
    }
}

impl World {
    /// Makes `parent` the parent of `child`. The child leaves the parent it had.
    ///
    /// # Errors
    ///
    /// When one of the two does not exist, when they are the same entity, or when `parent`
    /// is under `child`. Nothing changes then.
    pub fn set_parent(&mut self, child: Entity, parent: Entity) -> Result<(), HierarchyError> {
        for entity in [child, parent] {
            if !self.contains(entity) {
                return Err(HierarchyError::Missing(entity));
            }
        }
        if child == parent {
            return Err(HierarchyError::OwnParent(child));
        }
        if self.ancestors(parent).contains(&child) {
            return Err(HierarchyError::Cycle { child, parent });
        }
        self.insert(child, Parent(parent));
        Ok(())
    }

    /// Takes the parent of an entity away, so that it is under no entity. Says whether it
    /// had one.
    pub fn remove_parent(&mut self, child: Entity) -> bool {
        let had = self.get::<Parent>(child).is_some();
        self.remove::<Parent>(child);
        had
    }

    /// The entities above `entity`, from its parent upwards. It ends for any contents of
    /// `Parent`: an entity is given once.
    pub(crate) fn ancestors(&self, entity: Entity) -> Vec<Entity> {
        let mut found = Vec::new();
        let mut current = entity;
        while let Some(parent) = self.get::<Parent>(current) {
            if parent.0 == entity || found.contains(&parent.0) {
                break;
            }
            found.push(parent.0);
            current = parent.0;
        }
        found
    }

    /// The entity and every entity under it. It ends for any contents of `Children`.
    pub(super) fn with_descendants(&self, entity: Entity) -> Vec<Entity> {
        let mut seen = HashSet::from([entity]);
        let mut found = vec![entity];
        let mut next = 0;
        while let Some(&current) = found.get(next) {
            next += 1;
            let under: Vec<Entity> = self
                .get::<Children>(current)
                .map(|children| children.iter().copied().collect())
                .unwrap_or_default();
            found.extend(under.into_iter().filter(|child| seen.insert(*child)));
        }
        found
    }
}

impl Commands<'_, '_> {
    /// Makes `parent` the parent of `child`, as [`World::set_parent`] does. When that is
    /// an error, nothing changes and the error is written to the log.
    pub fn set_parent(&mut self, child: Entity, parent: Entity) {
        self.queue_for_world(move |world| {
            if let Err(error) = world.set_parent(child, parent) {
                log::error!("the parent was not set: {error}");
            }
        });
    }

    /// Takes the parent of an entity away.
    pub fn remove_parent(&mut self, child: Entity) {
        self.queue_for_world(move |world| {
            world.remove_parent(child);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parent_get() {
        let entity = World::new().spawn_empty();
        let parent = Parent(entity);
        assert_eq!(parent.get(), entity);
    }

    #[test]
    fn test_children_iter() {
        let mut world = World::new();
        let e1 = world.spawn_empty();
        let e2 = world.spawn_empty();
        let children = Children(vec![e1, e2]);

        let collected: Vec<_> = children.iter().copied().collect();
        assert_eq!(collected, vec![e1, e2]);
        assert_eq!(children.len(), 2);
        assert!(!children.is_empty());
    }
}
