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

pub use bevy_ecs::change_detection::Tick;
pub use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
pub use bevy_ecs::message::Message as Event;
pub use bevy_ecs::query::{Added, Changed, With, Without};
pub use bevy_ecs::world::{Mut, Ref};

mod activation;
pub use activation::{Active, Inactive};
pub mod engine;
mod entity;
mod event_params;
mod hierarchy;
mod kinds;
mod order;
mod params;
mod resources;
mod schedule;
mod system;
mod world;

pub use entity::Entity;
pub use event_params::{EventReader, EventWriter};
pub use hierarchy::{Children, HierarchyError, Parent};
pub use kinds::{Component, Resource};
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
        Component, ComponentId, Mutable, RequiredComponentsRegistrator, StorageType,
    };
    pub use bevy_ecs::message::Message as Event;
    pub use bevy_ecs::resource::Resource;
    pub use bevy_ecs::schedule::SystemSet;

    /// Writes down what the library asks of a resource: that the entity which holds it
    /// is marked as the place of a resource. These are the steps of the library's own
    /// macro for a resource.
    pub fn mark_resource<T: Component>(required: &mut RequiredComponentsRegistrator) {
        let known = required.components_registrator().component_id::<T>();
        let resource =
            known.unwrap_or_else(|| required.components_registrator().register_component::<T>());
        required.register_required(move || bevy_ecs::resource::IsResource::new(resource));
    }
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
            type Mutability = $crate::__library::Mutable;
        }
        impl<$($param: $($bound +)? ::core::marker::Send + ::core::marker::Sync + 'static),*>
            $crate::Component for $type
        {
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
            type Mutability = $crate::__library::Mutable;

            fn register_required_components(
                _requiree: $crate::__library::ComponentId,
                required: &mut $crate::__library::RequiredComponentsRegistrator,
            ) {
                required.register_required::<$with>(<$with as Default>::default);
            }
        }
        impl $crate::Component for $type {}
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
            $crate::__library::Component for $type
        {
            const STORAGE_TYPE: $crate::__library::StorageType =
                $crate::__library::StorageType::SparseSet;
            type Mutability = $crate::__library::Mutable;

            fn register_required_components(
                _requiree: $crate::__library::ComponentId,
                required: &mut $crate::__library::RequiredComponentsRegistrator,
            ) {
                $crate::__library::mark_resource::<Self>(required);
            }
        }
        impl<$($param: $($bound +)? ::core::marker::Send + ::core::marker::Sync + 'static),*>
            $crate::__library::Resource for $type
        {
        }
        impl<$($param: $($bound +)? ::core::marker::Send + ::core::marker::Sync + 'static),*>
            $crate::Resource for $type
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
        impl $crate::__library::Event for $type {}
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
        }
    };
}
