# Phase P: Physics Integration (Completed)

> **Historical record.** The versions, feature flags and architecture path below belong to the December 2025 integration.
> See the separate crates for [3D](../../docs/systems/physics.md) and [2D physics](../../docs/systems/physics.md#physics-in-2d). [Archive index](README.md)

Rapier physics engine integration completed in December 2025.

---

## Overview

Full 2D/3D physics using Rapier 0.29 with feature flags.

**Architecture:** `docs/architecture/physics.md`

---

## Implementation Summary

| Task | Notes |
|------|-------|
| rapier2d + rapier3d deps | Version 0.29 with feature flags |
| Cargo feature flags | `default = ["3d"]`, optional 2d |
| glam <-> nalgebra conversions | `convert.rs` (2D and 3D) |
| PhysicsConfig resource | Gravity, timestep, solver settings |
| PhysicsWorld resource | Wraps all Rapier state |
| RigidBodyType component | Dynamic, Static, Kinematic |
| Collider2D shapes | Box, Circle, Capsule, Polygon, Segment, Triangle |
| Collider3D shapes | Box, Sphere, Capsule, Cylinder, Cone, ConvexHull, TriMesh |
| Velocity components | 2D (Vec2+scalar) and 3D (Vec3+Vec3) |
| ExternalForce/Impulse | Persistent forces and one-shot impulses |
| Shared components | Damping, GravityScale, CollisionGroups, Ccd, Sensor |
| physics_step system | Rapier physics pipeline integration |
| Transform sync systems | Bidirectional ECS <-> Rapier sync |
| Body/collider sync | Add/remove entities dynamically |
| Collision events | CollisionStarted, CollisionStopped, ContactForceEvent |
| Scene queries | ray_cast, point_intersections |
| PhysicsPlugin | Plugin and PhysicsPluginWithConfig |
| Serialization | Serde derive on all components |
| Unit tests | 7 tests passing |

---

## Key Files

```
crates/vibe-physics/
├── src/
│   ├── lib.rs           # Public API, plugin
│   ├── config.rs        # PhysicsConfig
│   ├── world.rs         # PhysicsWorld resource
│   ├── components.rs    # RigidBody, Collider, Velocity, etc.
│   ├── convert.rs       # glam <-> nalgebra
│   ├── systems.rs       # physics_step, sync systems
│   └── events.rs        # Collision events
```

---

## Usage Example

```rust
use vibe_engine::prelude::*;
use vibe_physics::prelude::*;

// Add physics plugin
app.add_plugins(PhysicsPlugin);

// Spawn dynamic body
world.spawn((
    Transform::from_xyz(0.0, 10.0, 0.0),
    RigidBodyType::Dynamic,
    Collider3D::sphere(1.0),
    Velocity::default(),
));

// Spawn static ground
world.spawn((
    Transform::from_xyz(0.0, 0.0, 0.0),
    RigidBodyType::Static,
    Collider3D::cuboid(10.0, 0.5, 10.0),
));
```

---

*Completed: December 2025*
