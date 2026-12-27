//! The types of the parent module that the ECS stores as components.

use super::{
    Ccd, Collider, CollisionGroups, Damping, ExternalForce, ExternalImpulse, GravityScale,
    LockedAxes, RigidBodyType, Velocity,
};

vibe_core::component!(RigidBodyType);
vibe_core::component!(Collider);
vibe_core::component!(Velocity);
vibe_core::component!(ExternalForce);
vibe_core::component!(ExternalImpulse);
vibe_core::component!(LockedAxes);
vibe_core::component!(GravityScale);
vibe_core::component!(Damping);
vibe_core::component!(CollisionGroups);
vibe_core::component!(Ccd);
#[cfg(dim3)]
vibe_core::component!(super::BodyMass);
