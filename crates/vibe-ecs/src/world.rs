//! The world of the engine: a closed list of what code can do with it (REQ-CORE-008).

use super::{Entity, Event, Mut};
use bevy_ecs::bundle::Bundle;
use bevy_ecs::component::{Component, ComponentMutability};
use bevy_ecs::message::Messages;
use bevy_ecs::query::{QueryData, QueryFilter, QueryIter, ROQueryItem};
use bevy_ecs::resource::Resource;
use bevy_ecs::world::{FromWorld, World as LibraryWorld};

/// Everything that exists in a running game: entities, their components, and resources.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Health(u32);
/// component!(Health);
///
/// let mut world = World::new();
/// let hero = world.spawn(Health(10));
/// assert_eq!(world.get::<Health>(hero).map(|health| health.0), Some(10));
/// assert!(world.despawn(hero));
/// assert!(world.get::<Health>(hero).is_none());
/// ```
#[repr(transparent)]
pub struct World(LibraryWorld);

impl Default for World {
    fn default() -> Self {
        Self(LibraryWorld::new())
    }
}

impl World {
    /// Makes an empty world.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn wrap_mut(world: &mut LibraryWorld) -> &mut Self {
        // SAFETY: `World` is `repr(transparent)` over the library's world, so the two have
        // the same layout, and the borrow is handed on unchanged.
        unsafe { &mut *std::ptr::from_mut(world).cast::<Self>() }
    }

    pub(crate) fn library(&self) -> &LibraryWorld {
        &self.0
    }

    pub(crate) fn library_mut(&mut self) -> &mut LibraryWorld {
        &mut self.0
    }

    /// Makes an entity with the given components: one, or a tuple of several.
    pub fn spawn<B: Bundle>(&mut self, components: B) -> Entity {
        let entity = self.0.spawn(components).id();
        // What the hooks of the hierarchy asked for is done before this returns.
        self.0.flush();
        Entity::wrap(entity)
    }

    /// Makes an entity with no components.
    pub fn spawn_empty(&mut self) -> Entity {
        Entity::wrap(self.0.spawn_empty().id())
    }

    /// Removes an entity with its components, and every entity under it. Says whether it
    /// existed.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.contains(entity) {
            return false;
        }
        for found in self.with_descendants(entity) {
            self.0.despawn(found.library());
        }
        true
    }

    /// Says whether the entity exists.
    #[must_use]
    pub fn contains(&self, entity: Entity) -> bool {
        self.0.get_entity(entity.library()).is_ok()
    }

    /// The number of entities.
    #[must_use]
    pub fn entity_count(&self) -> usize {
        // The library counts the places that it ever gave out, also those of removed
        // entities. Every entity that is there is in one group of the library's storage.
        let groups = self.0.archetypes().iter();
        groups.map(|group| group.len() as usize).sum()
    }

    /// Reads a component of an entity. `None` when either does not exist.
    #[must_use]
    pub fn get<T: Component>(&self, entity: Entity) -> Option<&T> {
        self.0.get::<T>(entity.library())
    }

    /// Gives a component of an entity to change. `None` when either does not exist.
    pub fn get_mut<T: Component>(&mut self, entity: Entity) -> Option<Mut<'_, T>> {
        const {
            assert!(
                <T::Mutability as ComponentMutability>::MUTABLE,
                "the component is of the kind that cannot be changed"
            );
        }
        let found = self.0.get_entity_mut(entity.library()).ok()?;
        // SAFETY: the function asks that `T` is a component that can be changed. The
        // lines above stop the build for one that cannot. The macros of this crate
        // declare no such component.
        unsafe { found.into_mut_assume_mutable::<T>() }
    }

    /// Adds components to an entity; one that it has already is replaced.
    /// Says whether the entity existed.
    pub fn insert<B: Bundle>(&mut self, entity: Entity, components: B) -> bool {
        let Ok(mut found) = self.0.get_entity_mut(entity.library()) else {
            return false;
        };
        found.insert(components);
        self.0.flush();
        true
    }

    /// Removes components from an entity. Says whether the entity existed.
    pub fn remove<B: Bundle>(&mut self, entity: Entity) -> bool {
        let Ok(mut found) = self.0.get_entity_mut(entity.library()) else {
            return false;
        };
        found.remove::<B>();
        // What the hooks of the hierarchy asked for is done before this returns.
        self.0.flush();
        true
    }

    /// Puts a resource, in place of the one of the same type if there is one.
    pub fn insert_resource<R: Resource>(&mut self, resource: R) {
        self.0.insert_resource(resource);
    }

    /// Puts the default value of a resource when there is none of its type.
    pub fn init_resource<R: Resource + FromWorld>(&mut self) {
        self.0.init_resource::<R>();
    }

    /// Reads a resource.
    ///
    /// # Panics
    ///
    /// Panics when there is no resource of this type. See [`World::get_resource`].
    #[must_use]
    pub fn resource<R: Resource>(&self) -> &R {
        self.0.resource::<R>()
    }

    /// Gives a resource to change.
    ///
    /// # Panics
    ///
    /// Panics when there is no resource of this type. See [`World::get_resource_mut`].
    pub fn resource_mut<R: Resource>(&mut self) -> Mut<'_, R> {
        self.0.resource_mut::<R>()
    }

    /// Reads a resource. `None` when there is none of this type.
    #[must_use]
    pub fn get_resource<R: Resource>(&self) -> Option<&R> {
        self.0.get_resource::<R>()
    }

    /// Gives a resource to change. `None` when there is none of this type.
    pub fn get_resource_mut<R: Resource>(&mut self) -> Option<Mut<'_, R>> {
        self.0.get_resource_mut::<R>()
    }

    /// Says whether there is a resource of this type.
    #[must_use]
    pub fn contains_resource<R: Resource>(&self) -> bool {
        self.0.contains_resource::<R>()
    }

    /// Takes a resource out and gives it back to the caller.
    pub fn remove_resource<R: Resource>(&mut self) -> Option<R> {
        self.0.remove_resource::<R>()
    }

    /// Takes a resource out, calls `work` with the world and the resource, and puts the
    /// resource back. This is how code changes a resource and the world together.
    ///
    /// # Panics
    ///
    /// Panics when there is no resource of this type.
    pub fn resource_scope<R: Resource, U>(
        &mut self,
        work: impl FnOnce(&mut World, Mut<'_, R>) -> U,
    ) -> U {
        self.0
            .resource_scope(|world, resource| work(World::wrap_mut(world), resource))
    }

    /// Makes a query over the entities that have what `D` asks for.
    pub fn query<D: QueryData>(&mut self) -> WorldQuery<D> {
        WorldQuery(self.0.query::<D>())
    }

    /// Makes a query with a filter, such as `With<Player>`.
    pub fn query_filtered<D: QueryData, F: QueryFilter>(&mut self) -> WorldQuery<D, F> {
        WorldQuery(self.0.query_filtered::<D, F>())
    }

    /// Starts a new moment for "what changed": a change after this call is newer than
    /// every change before it. Systems do this on their own; code that reads changes with
    /// the world in its hands, outside a system, calls it after it has read.
    pub fn increment_change_tick(&mut self) {
        self.0.increment_change_tick();
    }

    /// Sends an event, as a system does with an `EventWriter`.
    ///
    /// # Panics
    ///
    /// When the type was not added with `App::add_event`.
    pub fn send_event<E: Event>(&mut self, event: E) {
        let Some(mut events) = self.0.get_resource_mut::<Messages<E>>() else {
            panic!(
                "the event `{}` was not added. Add it with `App::add_event`",
                std::any::type_name::<E>()
            );
        };
        events.write(event);
    }

    /// Counts the events of a type that are kept: those that a reader can still get. It is
    /// zero for a type that was not added.
    pub fn event_count<E: Event>(&self) -> usize {
        self.0
            .get_resource::<Messages<E>>()
            .map_or(0, Messages::len)
    }
}

/// A query that code with the world in its hands runs. [`World::query`] makes it.
///
/// A system does not use this: it takes a [`Query`](super::Query) as a parameter.
pub struct WorldQuery<D: QueryData, F: QueryFilter = ()>(bevy_ecs::query::QueryState<D, F>);

impl<D: QueryData, F: QueryFilter> WorldQuery<D, F> {
    /// Goes over the rows that match, to read them.
    pub fn iter<'w, 's>(&'s mut self, world: &'w World) -> QueryIter<'w, 's, D::ReadOnly, F> {
        self.0.iter(&world.0)
    }

    /// Goes over the rows that match, to change them.
    pub fn iter_mut<'w, 's>(&'s mut self, world: &'w mut World) -> QueryIter<'w, 's, D, F> {
        self.0.iter_mut(&mut world.0)
    }

    /// Reads the row of one entity. `None` when the entity does not match.
    pub fn get<'w>(&mut self, world: &'w World, entity: Entity) -> Option<ROQueryItem<'w, '_, D>> {
        self.0.get(&world.0, entity.library()).ok()
    }

    /// Gives the row of one entity to change. `None` when the entity does not match.
    pub fn get_mut<'w>(&mut self, world: &'w mut World, entity: Entity) -> Option<D::Item<'w, '_>> {
        self.0.get_mut(&mut world.0, entity.library()).ok()
    }
}

/// `World::get_mut` stops the build for a component of the kind that cannot be changed.
/// No macro of this crate declares one, so this one is written by hand:
///
/// ```compile_fail
/// use bevy_ecs::component::{Component, Immutable, StorageType};
///
/// struct Fixed;
///
/// impl Component for Fixed {
///     const STORAGE_TYPE: StorageType = StorageType::Table;
///     type Mutability = Immutable;
/// }
///
/// let mut world = vibe_ecs::World::new();
/// let entity = world.spawn(Fixed);
/// let _ = world.get_mut::<Fixed>(entity);
/// ```
#[cfg(doctest)]
#[allow(dead_code)]
struct AFixedComponentIsNotChanged;
