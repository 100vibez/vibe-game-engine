//! Core ECS components for the Vibe game engine.
//!
//! This module provides fundamental components used throughout the engine:
//! - [`Transform`]: Local position, rotation, and scale
//! - [`GlobalTransform`]: Computed world-space transform
//! - [`Parent`] and [`Children`]: Entity hierarchy (runtime)
//! - [`EntityId`], [`ParentId`], [`ChildrenIds`]: Serializable hierarchy
//! - [`Name`]: Debug naming for entities

mod global_transform;
mod hierarchy;
mod name;
mod transform;

pub use global_transform::GlobalTransform;
pub use hierarchy::{Children, ChildrenIds, EntityId, Parent, ParentId};
pub use name::Name;
pub use transform::Transform;
