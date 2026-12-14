//! The system parameters that take or give an entity (REQ-CORE-009).

use super::{Component, Entity, Resource, World};
use bevy_ecs::bundle::Bundle;
use bevy_ecs::query::{IterQueryData, QueryData, QueryFilter, QueryIter, ROQueryItem};
use bevy_ecs::system::SystemParam;

/// The rows of the world that a system works on: the entities that have what `D` asks for
/// and pass the filter `F`.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Health(u32);
/// component!(Health);
/// struct Player;
/// component!(Player);
///
/// fn heal(mut healths: Query<&mut Health, With<Player>>) {
///     for mut health in &mut healths {
///         health.0 += 1;
///     }
/// }
/// ```
#[derive(SystemParam)]
pub struct Query<'w, 's, D: QueryData + 'static, F: QueryFilter + 'static = ()> {
    inner: bevy_ecs::system::Query<'w, 's, D, F>,
}

impl<'w, 's, D: QueryData + 'static, F: QueryFilter + 'static> Query<'w, 's, D, F> {
    /// Goes over the rows, to read them.
    pub fn iter(&self) -> QueryIter<'_, 's, D::ReadOnly, F> {
        self.inner.iter()
    }

    /// Goes over the rows, to change them.
    pub fn iter_mut(&mut self) -> QueryIter<'_, 's, D, F>
    where
        D: IterQueryData,
    {
        self.inner.iter_mut()
    }

    /// Reads the row of one entity. `None` when the entity does not match.
    pub fn get(&self, entity: Entity) -> Option<ROQueryItem<'_, 's, D>> {
        self.inner.get(entity.library()).ok()
    }

    /// Gives the row of one entity to change. `None` when the entity does not match.
    pub fn get_mut(&mut self, entity: Entity) -> Option<D::Item<'_, 's>> {
        self.inner.get_mut(entity.library()).ok()
    }

    /// Reads the only row. `None` when no row or more than one matches.
    pub fn single(&self) -> Option<ROQueryItem<'_, 's, D>> {
        self.inner.single().ok()
    }

    /// Gives the only row to change. `None` when no row or more than one matches.
    pub fn single_mut(&mut self) -> Option<D::Item<'_, 's>>
    where
        D: IterQueryData,
    {
        self.inner.single_mut().ok()
    }

    /// Says whether no row matches.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl<'w, 's, 'a, D: QueryData + 'static, F: QueryFilter + 'static> IntoIterator
    for &'a Query<'w, 's, D, F>
{
    type Item = ROQueryItem<'a, 's, D>;
    type IntoIter = QueryIter<'a, 's, D::ReadOnly, F>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.iter()
    }
}

impl<'w, 's, 'a, D: IterQueryData + 'static, F: QueryFilter + 'static> IntoIterator
    for &'a mut Query<'w, 's, D, F>
{
    type Item = D::Item<'a, 's>;
    type IntoIter = QueryIter<'a, 's, D, F>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.iter_mut()
    }
}

/// Changes to the world that a system asks for. They are done after the system has run.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Bullet;
/// component!(Bullet);
///
/// fn shoot(mut commands: Commands) {
///     let bullet: Entity = commands.spawn(Bullet);
///     # let _ = bullet;
/// }
/// ```
#[derive(SystemParam)]
pub struct Commands<'w, 's> {
    inner: bevy_ecs::system::Commands<'w, 's>,
}

impl Commands<'_, '_> {
    /// Makes an entity with the given components. Its `Entity` can be used at once.
    pub fn spawn<B: Bundle>(&mut self, components: B) -> Entity {
        Entity::wrap(self.inner.spawn(components).id())
    }

    /// Makes an entity with no components.
    pub fn spawn_empty(&mut self) -> Entity {
        Entity::wrap(self.inner.spawn_empty().id())
    }

    /// Adds components to an entity. Nothing happens when the entity is gone by then.
    pub fn insert<B: Bundle>(&mut self, entity: Entity, components: B) {
        if let Ok(mut found) = self.inner.get_entity(entity.library()) {
            found.try_insert(components);
        }
    }

    /// Removes components from an entity.
    pub fn remove<B: Bundle>(&mut self, entity: Entity) {
        if let Ok(mut found) = self.inner.get_entity(entity.library()) {
            found.try_remove::<B>();
        }
    }

    /// Removes an entity and every entity under it. Nothing happens when the entity is
    /// gone by then.
    pub fn despawn(&mut self, entity: Entity) {
        self.queue_for_world(move |world| {
            world.despawn(entity);
        });
    }

    /// Asks for work on the whole world, done with the other changes.
    pub(super) fn queue_for_world(&mut self, work: impl FnOnce(&mut World) + Send + 'static) {
        self.inner
            .queue(move |world: &mut bevy_ecs::world::World| work(World::wrap_mut(world)));
    }

    /// Puts a resource.
    pub fn insert_resource<R: Resource>(&mut self, resource: R) {
        self.inner.insert_resource(resource);
    }
}

/// The entities that lost the component `T` since the system last ran.
///
/// An entity that was removed lost every component that it had. A record of a removal is
/// kept as an event is (`App::add_event`): a system that runs in
/// every frame, or in the fixed step, gets each removal once, and the record is dropped
/// at most two frames in which the fixed step ran after the removal.
#[derive(SystemParam)]
pub struct RemovedComponents<'w, 's, T: Component> {
    inner: bevy_ecs::lifecycle::RemovedComponents<'w, 's, T>,
}

impl<T: Component> RemovedComponents<'_, '_, T> {
    /// Gives each entity once.
    pub fn read(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.inner.read().map(Entity::wrap)
    }
}
