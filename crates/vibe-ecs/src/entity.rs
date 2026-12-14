//! The entity of the engine, and the code that lets a query give it.
//!
//! This is the only file of the engine with `unsafe` functions for the ECS library
//! (REQ-CORE-007). Each of them does one thing: it calls the same function of the library
//! for the library's entity, with the same arguments. An upgrade of the library reads this
//! file again.

use bevy_ecs::archetype::Archetype;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::component::{ComponentId, Components};
use bevy_ecs::entity::Entity as LibraryEntity;
use bevy_ecs::query::{
    EcsAccessType, FilteredAccess, FilteredAccessSet, IterQueryData, QueryData, ReadOnlyQueryData,
    WorldQuery,
};
use bevy_ecs::storage::{Table, TableRow};
use bevy_ecs::world::unsafe_world_cell::UnsafeWorldCell;
use bevy_ecs::world::World as LibraryWorld;

/// One thing of a world. Components belong to it.
///
/// An `Entity` names the thing while the game runs. A world gives it, when it spawns the
/// entity or when a query reads it; nothing else makes one. It is not written to a file:
/// the lasting name of an entity is its `EntityId`.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Health(u32);
/// component!(Health);
///
/// let mut world = World::new();
/// let hero = world.spawn(Health(10));
/// let mut healths = world.query::<(Entity, &Health)>();
/// let seen: Vec<Entity> = healths.iter(&world).map(|(entity, _)| entity).collect();
/// assert_eq!(seen, vec![hero]);
/// ```
///
/// Entities have an order. Of two entities of a world that removed no entity, the one
/// that was made later is the greater.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Entity(LibraryEntity);

impl Entity {
    pub(crate) fn wrap(entity: LibraryEntity) -> Self {
        Self(entity)
    }

    pub(crate) fn library(self) -> LibraryEntity {
        self.0
    }

    /// What the order of entities compares: how many times the place of the entity in
    /// the world was used before, and then the place. The library has an order of its
    /// own, which says nothing about which entity is the later one.
    fn order(self) -> (u32, u32) {
        (self.0.generation().to_bits(), self.0.index_u32())
    }
}

impl Ord for Entity {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

impl PartialOrd for Entity {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Debug for Entity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, formatter)
    }
}

impl std::fmt::Display for Entity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, formatter)
    }
}

// SAFETY: every function hands the call to the implementation of the library's entity,
// which reads no component. `fetch` wraps the value that the library gives.
unsafe impl WorldQuery for Entity {
    type Fetch<'w> = <LibraryEntity as WorldQuery>::Fetch<'w>;
    type State = <LibraryEntity as WorldQuery>::State;

    fn shrink_fetch<'wlong: 'wshort, 'wshort>(fetch: Self::Fetch<'wlong>) -> Self::Fetch<'wshort> {
        <LibraryEntity as WorldQuery>::shrink_fetch(fetch);
    }

    unsafe fn init_fetch<'w, 's>(
        world: UnsafeWorldCell<'w>,
        state: &'s Self::State,
        last_run: Tick,
        this_run: Tick,
    ) -> Self::Fetch<'w> {
        // SAFETY: the caller keeps the contract of the library's function.
        unsafe { <LibraryEntity as WorldQuery>::init_fetch(world, state, last_run, this_run) }
    }

    const IS_DENSE: bool = <LibraryEntity as WorldQuery>::IS_DENSE;

    unsafe fn set_archetype<'w, 's>(
        fetch: &mut Self::Fetch<'w>,
        state: &'s Self::State,
        archetype: &'w Archetype,
        table: &'w Table,
    ) {
        // SAFETY: the caller keeps the contract of the library's function.
        unsafe { <LibraryEntity as WorldQuery>::set_archetype(fetch, state, archetype, table) }
    }

    unsafe fn set_table<'w, 's>(
        fetch: &mut Self::Fetch<'w>,
        state: &'s Self::State,
        table: &'w Table,
    ) {
        // SAFETY: the caller keeps the contract of the library's function.
        unsafe { <LibraryEntity as WorldQuery>::set_table(fetch, state, table) }
    }

    fn update_component_access(state: &Self::State, access: &mut FilteredAccess) {
        <LibraryEntity as WorldQuery>::update_component_access(state, access);
    }

    fn init_nested_access(
        state: &Self::State,
        system_name: Option<&str>,
        access: &mut FilteredAccessSet,
        world: UnsafeWorldCell,
    ) {
        <LibraryEntity as WorldQuery>::init_nested_access(state, system_name, access, world);
    }

    fn init_state(world: &mut LibraryWorld) -> Self::State {
        <LibraryEntity as WorldQuery>::init_state(world);
    }

    fn get_state(components: &Components) -> Option<Self::State> {
        <LibraryEntity as WorldQuery>::get_state(components)
    }

    fn matches_component_set(
        state: &Self::State,
        set_contains_id: &impl Fn(ComponentId) -> bool,
    ) -> bool {
        <LibraryEntity as WorldQuery>::matches_component_set(state, set_contains_id)
    }

    fn update_archetypes(state: &mut Self::State, world: UnsafeWorldCell) {
        <LibraryEntity as WorldQuery>::update_archetypes(state, world);
    }
}

// SAFETY: the query reads no component, as the library's entity does.
unsafe impl QueryData for Entity {
    const IS_READ_ONLY: bool = <LibraryEntity as QueryData>::IS_READ_ONLY;
    const IS_ARCHETYPAL: bool = <LibraryEntity as QueryData>::IS_ARCHETYPAL;
    type ReadOnly = Self;
    type Item<'w, 's> = Entity;

    fn shrink<'wlong: 'wshort, 'wshort, 's>(
        item: Self::Item<'wlong, 's>,
    ) -> Self::Item<'wshort, 's> {
        item
    }

    unsafe fn fetch<'w, 's>(
        state: &'s Self::State,
        fetch: &mut Self::Fetch<'w>,
        entity: LibraryEntity,
        table_row: TableRow,
    ) -> Option<Self::Item<'w, 's>> {
        // SAFETY: the caller keeps the contract of the library's function.
        unsafe { <LibraryEntity as QueryData>::fetch(state, fetch, entity, table_row) }.map(Entity)
    }

    fn iter_access(state: &Self::State) -> impl Iterator<Item = EcsAccessType<'_>> {
        <LibraryEntity as QueryData>::iter_access(state)
    }
}

// SAFETY: the query changes nothing.
unsafe impl ReadOnlyQueryData for Entity {}

// SAFETY: the query reads no component, so two rows never ask for the same data.
unsafe impl IterQueryData for Entity {}
