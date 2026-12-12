//! ECS systems for core engine functionality.

mod transform;

pub(crate) use transform::EntityMap;
pub use transform::{compute_global_transforms, propagate_transforms};
