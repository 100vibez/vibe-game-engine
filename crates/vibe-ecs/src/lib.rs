//! The entity component system of the engine, and the border to the library under it.
//!
//! This crate is the only code of the workspace that names the ECS library, and its
//! manifest is the only one that lists it (ADR-0012). A crate that uses this one cannot
//! name a type of the library, apart from the few items of the library that are shown
//! below as they are.
//!
//! Only `vibe-core` depends on this crate. It shows a closed list of these names to every
//! other crate and to games, as `vibe_core::ecs`: a name is added to that list when a
//! requirement asks for it. The module [`engine`] is what `vibe-core` needs to run a world,
//! and no game gets it.
//!
//! A game declares its components, resources and events with [`component!`],
//! [`resource!`] and [`event!`].

pub use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
pub use bevy_ecs::component::{Component, Tick};
pub use bevy_ecs::event::Event;
pub use bevy_ecs::query::{Added, Changed, With, Without};
pub use bevy_ecs::system::Resource;
pub use bevy_ecs::world::{Mut, Ref};

pub mod engine;
mod entity;
mod event_params;
mod hierarchy;
mod order;
mod params;
mod resources;
mod schedule;
mod system;
mod world;

pub use entity::Entity;
pub use event_params::{EventReader, EventWriter};
pub use hierarchy::{Children, HierarchyError, Parent};
pub use order::{OrderTarget, OrderedSystems, SystemGroup, SystemOrder};
pub use params::{Commands, Query, RemovedComponents};
pub use resources::{OptionalRes, OptionalResMut, Res, ResMut};
pub use system::{world_system, IntoSystem};
#[doc(hidden)]
pub use system::{OfWorld, WithParameters};
pub use world::{World, WorldQuery};

/// The library, for the macros of this crate only.
#[doc(hidden)]
pub mod __library {
    pub use bevy_ecs::component::{
        Component, ComponentId, Components, RequiredComponents, StorageType,
    };
    pub use bevy_ecs::event::Event;
    pub use bevy_ecs::label::DynEq;
    pub use bevy_ecs::schedule::SystemSet;
    pub use bevy_ecs::storage::Storages;
    pub use bevy_ecs::system::Resource;
}

/// Declares that a type is a component: data that an entity can have.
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
/// ```
///
/// A type with parameters names them first: `component!(<T: Shape> Outline<T>);`.
#[macro_export]
macro_rules! component {
    (<$($param:ident $(: $bound:path)?),*> $type:ty) => {
        impl<$($param: $($bound +)? ::core::marker::Send + ::core::marker::Sync + 'static),*>
            $crate::__library::Component for $type
        {
            const STORAGE_TYPE: $crate::__library::StorageType =
                $crate::__library::StorageType::Table;
        }
    };
    ($type:ty) => {
        $crate::component!(<> $type);
    };
}

/// Declares a component that brings another with it: an entity that gets `$type` and has
/// no `$with` gets the default `$with` in the same step.
///
/// For the engine: `vibe_core::ecs` does not show it.
#[doc(hidden)]
#[macro_export]
macro_rules! component_with {
    ($type:ty, $with:ty) => {
        impl $crate::__library::Component for $type {
            const STORAGE_TYPE: $crate::__library::StorageType =
                $crate::__library::StorageType::Table;

            fn register_required_components(
                requiree: $crate::__library::ComponentId,
                components: &mut $crate::__library::Components,
                storages: &mut $crate::__library::Storages,
                required: &mut $crate::__library::RequiredComponents,
                depth: u16,
            ) {
                components.register_required_components_manual::<Self, $with>(
                    storages,
                    required,
                    <$with as ::core::default::Default>::default,
                    depth,
                );
                <$with as $crate::__library::Component>::register_required_components(
                    requiree,
                    components,
                    storages,
                    required,
                    depth + 1,
                );
            }
        }
    };
}

/// Declares that a type is a resource: one value for the whole world.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Score(u32);
/// resource!(Score);
///
/// let mut world = World::new();
/// world.insert_resource(Score(3));
/// assert_eq!(world.resource::<Score>().0, 3);
/// ```
///
/// A type with parameters names them first: `resource!(<T: Asset> Assets<T>);`.
#[macro_export]
macro_rules! resource {
    (<$($param:ident $(: $bound:path)?),*> $type:ty) => {
        impl<$($param: $($bound +)? ::core::marker::Send + ::core::marker::Sync + 'static),*>
            $crate::__library::Resource for $type
        {
        }
    };
    ($type:ty) => {
        $crate::resource!(<> $type);
    };
}

/// Declares that a type is an event: a message that one system sends and others read.
#[macro_export]
macro_rules! event {
    ($type:ty) => {
        impl $crate::__library::Event for $type {
            type Traversal = ();
            const AUTO_PROPAGATE: bool = false;
        }
        impl $crate::__library::Component for $type {
            const STORAGE_TYPE: $crate::__library::StorageType =
                $crate::__library::StorageType::SparseSet;
        }
    };
}

/// Declares that a type names a group of systems.
///
/// A part of the engine, or a game, puts its systems in a group, and other code states an
/// order to the group without naming the functions inside it. The type can be compared,
/// hashed, cloned and printed.
///
/// ```
/// use vibe_core::ecs::*;
/// use vibe_core::App;
///
/// #[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// struct Movement;
/// system_group!(Movement);
///
/// fn walk() {}
/// fn fall() {}
/// fn check_hits() {}
///
/// let mut app = App::new();
/// app.add_system((walk, fall).in_group(Movement));
/// app.add_system(check_hits.after(Movement));
/// app.update();
/// ```
#[macro_export]
macro_rules! system_group {
    ($type:ty) => {
        impl $crate::__library::SystemSet for $type {
            fn dyn_clone(&self) -> ::std::boxed::Box<dyn $crate::__library::SystemSet> {
                ::std::boxed::Box::new(::core::clone::Clone::clone(self))
            }

            fn as_dyn_eq(&self) -> &dyn $crate::__library::DynEq {
                self
            }

            fn dyn_hash(&self, mut state: &mut dyn ::core::hash::Hasher) {
                ::core::hash::Hash::hash(&::core::any::TypeId::of::<Self>(), &mut state);
                ::core::hash::Hash::hash(self, &mut state);
            }
        }
    };
}
