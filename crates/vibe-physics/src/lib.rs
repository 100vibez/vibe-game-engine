//! Physics simulation for the Vibe game engine, with [Rapier](https://rapier.rs/).
//!
//! The source of this crate is built as two crates, each for one number of dimensions
//! (decision record ADR-0079 of the repository):
//!
//! - `vibe-physics`: 3D, with `rapier3d`. `vibe-engine` and its `Game` use it.
//! - `vibe-physics-2d`: 2D, with `rapier2d`. Its components have 2D values, and it writes
//!   x, y and the angle into `Transform` and keeps z.
//!
//! The build script of each crate sets `cfg(dim3)` or `cfg(dim2)`. The two crates have no
//! feature, so a game, and every build of the workspace, can have both. Their types are
//! told apart by the crate: `vibe_physics::Collider` and `vibe_physics_2d::Collider` are two
//! components, and a body is simulated by the crate whose components it has.

#[cfg(dim2)]
use rapier2d as rapier;
#[cfg(dim3)]
use rapier3d as rapier;

/// Advanced module for direct Rapier access.
///
/// **Warning**: These types are from the underlying physics engine and may
/// change between minor versions. Use the high-level vibe-physics types
/// when possible.
pub mod advanced {
    #[cfg(dim2)]
    pub use rapier2d;
    #[cfg(dim3)]
    pub use rapier3d;
}

mod activation;
mod cast;
mod changes;
mod character;
#[cfg(dim3)]
mod closed;
mod components;
mod config;
mod events;
mod exact;
mod impacts;
#[cfg(dim3)]
mod mass;
mod modifiers;
#[cfg(dim2)]
mod one_way;
mod order;
mod place;
mod plugin;
#[cfg(dim3)]
mod points;
mod query;
#[cfg(dim3)]
mod seams;
mod shape;
mod step;
mod step_poses;
mod sync;
mod systems;
#[cfg(dim3)]
mod vehicle;
#[cfg(dim3)]
mod wire;
mod world;

pub mod prelude {
    //! Convenient re-exports for common usage.

    pub use crate::changes::{sync_changed_transforms, sync_changed_velocities};
    pub use crate::character::{
        move_characters, CharacterController, CharacterMotion, CharacterState,
    };
    pub use crate::components::*;
    pub use crate::config::PhysicsConfig;
    pub use crate::events::*;
    #[cfg(dim3)]
    pub use crate::mass::sync_body_mass;
    pub use crate::modifiers::{sync_body_modifiers, sync_collision_groups};
    #[cfg(dim2)]
    pub use crate::one_way::{sync_one_way, OneWay, PassOneWay};
    pub use crate::plugin::{PhysicsPlugin, PhysicsPluginWithConfig};
    pub use crate::query::{QueryFilter, RayHit, ShapeHit};
    pub use crate::step::physics_step;
    pub use crate::sync::{sync_new_bodies, sync_new_colliders, sync_removed_bodies};
    pub use crate::systems::{apply_forces, sync_transforms_to_ecs, sync_velocities_from_rapier};
    #[cfg(dim3)]
    pub use crate::vehicle::{
        drive_vehicles, GripSharing, SurfaceKind, Vehicle, VehicleDrive, VehicleState, Wheel,
        WheelDrive, WheelState,
    };
    pub use crate::world::PhysicsWorld;
}

pub use changes::{sync_changed_transforms, sync_changed_velocities};
pub use character::{move_characters, CharacterController, CharacterMotion, CharacterState};
pub use components::*;
pub use config::*;
pub use events::*;
#[cfg(dim3)]
pub use mass::sync_body_mass;
pub use modifiers::{sync_body_modifiers, sync_collision_groups};
#[cfg(dim2)]
pub use one_way::{sync_one_way, OneWay, PassOneWay};
pub use plugin::*;
pub use query::{QueryFilter, RayHit, ShapeHit};
pub use step::physics_step;
pub use sync::*;
pub use systems::*;
#[cfg(dim3)]
pub use vehicle::{
    drive_vehicles, GripSharing, SurfaceKind, Vehicle, VehicleDrive, VehicleState, Wheel,
    WheelDrive, WheelState,
};
pub use world::*;

/// Compiles the code samples of the README, which are for 3D. Those of the 2D crate are not
/// compiled: its README has the same sample as the test `req_phys_007_a_body_falls_onto_a_box`.
#[cfg(all(doctest, dim3))]
#[doc = include_str!("../README.md")]
mod readme {}

/// The tests of the 2D crate (REQ-PHYS-007). They are in its folder, and are tests of the
/// library, so that the test job of every pull request runs them.
#[cfg(all(test, dim2))]
#[path = "../../vibe-physics-2d/src/tests/mod.rs"]
mod tests_2d;
