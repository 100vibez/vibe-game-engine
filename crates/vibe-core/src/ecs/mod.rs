//! The entity component system of the engine.
//!
//! This is the only module of the workspace that names the library under the engine
//! (ADR-0012). Every crate and every game takes its ECS names from here, and declares
//! its components, resources and events with [`component!`](crate::component),
//! [`resource!`](crate::resource) and [`event!`](crate::event).
//!
//! The list is closed: a name is added here when a requirement asks for it.

pub use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
pub use bevy_ecs::component::{Component, Tick};
pub use bevy_ecs::event::{Event, EventReader, EventWriter, Events};
pub use bevy_ecs::query::{Added, Changed, With, Without};
pub use bevy_ecs::schedule::{IntoSystemConfigs, Schedule};
pub use bevy_ecs::system::{Res, ResMut, Resource};
pub use bevy_ecs::world::{Mut, Ref};

mod entity;
mod params;
mod system;
mod world;

pub use entity::Entity;
pub use params::{Commands, Query, RemovedComponents};
pub use system::IntoSystem;
#[doc(hidden)]
pub use system::{OfWorld, WithParameters};
pub use world::{World, WorldQuery};

pub use crate::{component, event, resource};

/// The library, for the macros of this module only.
#[doc(hidden)]
pub mod __library {
    pub use bevy_ecs::component::{Component, StorageType};
    pub use bevy_ecs::event::Event;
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
            $crate::ecs::__library::Component for $type
        {
            const STORAGE_TYPE: $crate::ecs::__library::StorageType =
                $crate::ecs::__library::StorageType::Table;
        }
    };
    ($type:ty) => {
        $crate::component!(<> $type);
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
            $crate::ecs::__library::Resource for $type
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
        impl $crate::ecs::__library::Event for $type {
            type Traversal = ();
            const AUTO_PROPAGATE: bool = false;
        }
        impl $crate::ecs::__library::Component for $type {
            const STORAGE_TYPE: $crate::ecs::__library::StorageType =
                $crate::ecs::__library::StorageType::SparseSet;
        }
    };
}
