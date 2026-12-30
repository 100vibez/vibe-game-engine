//! A body that stands and drives on wheels (REQ-PHYS-041, REQ-PHYS-042, ADR-0214).
//!
//! A wheel is not a body. In each fixed step, before the step of the simulation, a ball of
//! the size of the tyre is cast down from the body to find the ground. A spring pushes the
//! body up there, and the tyre pushes it along and across within its grip. 3D only.

mod carry;
mod components;
mod contact;
mod math;
mod solve;
mod sum;
mod system;

pub use components::{
    GripSharing, SurfaceKind, Vehicle, VehicleDrive, VehicleState, Wheel, WheelDrive, WheelState,
};
pub use system::drive_vehicles;

vibe_core::component!(SurfaceKind);
vibe_core::component!(Vehicle);
vibe_core::component!(VehicleDrive);
vibe_core::component!(VehicleState);
