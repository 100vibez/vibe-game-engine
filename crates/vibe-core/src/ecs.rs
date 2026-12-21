//! The entity component system of the engine.
//!
//! Every crate and every game takes its ECS names from here, and declares its components,
//! resources and events with [`component!`](crate::component),
//! [`resource!`](crate::resource) and [`event!`](crate::event).
//!
//! The names come from the crate `vibe-ecs`, which is the border to the library under the
//! engine (ADR-0012). The list is closed: a name is added here when a requirement asks for
//! it. What `vibe-ecs` has for the core of the engine alone is not on it, and neither are
//! the items of the library that its macros use:
//!
//! ```compile_fail
//! use vibe_core::ecs::engine::Systems;
//! ```
//!
//! ```compile_fail
//! use vibe_core::ecs::__library::Component;
//! ```
//!
//! A system cannot be made to give a type of the library either. The function that does
//! it asks for a value that only `vibe-ecs` can make:
//!
//! ```compile_fail
//! use vibe_core::ecs::*;
//!
//! fn leak<Marker>(system: impl IntoSystem<Marker>) {
//!     let _ = system.into_library_systems();
//! }
//! ```

pub use vibe_ecs::{component, event, resource, system_group};
pub use vibe_ecs::{
    world_system, Active, Added, Changed, Commands, Component, DetectChanges, DetectChangesMut,
    Entity, Event, EventReader, EventWriter, HierarchyError, Inactive, IntoSystem, Mut,
    OptionalRes, OptionalResMut, OrderTarget, OrderedSystems, Query, Ref, RemovedComponents, Res,
    ResMut, Resource, SystemGroup, SystemOrder, Tick, With, Without, World, WorldQuery,
};
