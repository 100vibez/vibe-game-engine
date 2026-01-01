# Physics Architecture

Vibe uses [Rapier](https://rapier.rs/) for physics simulation, supporting both 2D and 3D physics via feature flags.

## Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│                      Physics Pipeline                                │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────────────┐ │
│  │   ECS    │ → │   Sync   │ → │  Rapier  │ → │  Sync Transforms │ │
│  │Components│   │ to Rapier│   │   Step   │   │   back to ECS    │ │
│  └──────────┘   └──────────┘   └──────────┘   └──────────────────┘ │
│                                                                      │
│  ┌──────────────────────────────────────────────────────────────┐  │
│  │                    Collision Events                           │  │
│  │              (Started, Stopped, ContactForce)                 │  │
│  └──────────────────────────────────────────────────────────────┘  │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

## Why Rapier?

- **Performance**: Written in Rust with optional SIMD and parallelism
- **Stability**: Mature, well-tested physics engine used in production
- **Features**: Full rigid body dynamics, joints, sensors, scene queries
- **Cross-platform**: Works on native and WASM targets
- **Determinism**: Optional cross-platform deterministic simulation
- **2D and 3D**: Separate optimized implementations for each dimension

---

## Dimension Support

Vibe physics supports both 2D and 3D via Cargo feature flags:

```toml
# For 2D games (platformers, top-down, etc.)
vibe-physics = { path = "...", features = ["2d"] }

# For 3D games (default)
vibe-physics = { path = "...", features = ["3d"] }
```

### Type Aliases

The crate provides dimension-agnostic type aliases:

```rust
// With feature "2d"
pub type Vector = Vec2;
pub type Rotation = f32;  // Angle in radians

// With feature "3d"
pub type Vector = Vec3;
pub type Rotation = Quat;
```

### 2D vs 3D Differences

| Aspect | 2D | 3D |
|--------|----|----|
| Position | `Vec2` | `Vec3` |
| Rotation | `f32` (radians) | `Quat` |
| Angular velocity | `f32` | `Vec3` |
| Gravity | `Vec2` (default: 0, -9.81) | `Vec3` (default: 0, -9.81, 0) |
| Shapes | Box, Circle, Capsule, ConvexPolygon, etc. | Box, Sphere, Capsule, Cylinder, ConvexHull, TriMesh |

---

## Core Components

### RigidBody

Defines how an entity participates in physics simulation:

```rust
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RigidBody {
    /// Affected by forces and collisions
    Dynamic,
    /// Never moves, infinite mass (floors, walls)
    Static,
    /// Moved by code, affects dynamic bodies but not affected by them
    KinematicPositionBased,
    /// Like above but uses velocity for movement
    KinematicVelocityBased,
}
```

### Collider

Defines collision shape attached to an entity:

```rust
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct Collider {
    pub shape: ColliderShape,
    pub sensor: bool,           // Trigger only, no physics response
    pub friction: f32,          // 0.0 - 1.0
    pub restitution: f32,       // Bounciness 0.0 - 1.0
}
```

#### 2D Shapes

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ColliderShape2D {
    /// Rectangle with half-extents
    Box { half_extents: Vec2 },
    /// Circle with radius
    Circle { radius: f32 },
    /// Capsule along Y axis
    Capsule { half_height: f32, radius: f32 },
    /// Convex polygon from points
    ConvexPolygon { points: Vec<Vec2> },
    /// Line segment
    Segment { a: Vec2, b: Vec2 },
    /// Triangle
    Triangle { a: Vec2, b: Vec2, c: Vec2 },
    /// Polyline (chain of segments)
    Polyline { vertices: Vec<Vec2> },
    /// Heightfield (terrain)
    HeightField { heights: Vec<f32>, scale: Vec2 },
}
```

#### 3D Shapes

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ColliderShape3D {
    /// Box with half-extents
    Box { half_extents: Vec3 },
    /// Sphere with radius
    Sphere { radius: f32 },
    /// Capsule along Y axis
    Capsule { half_height: f32, radius: f32 },
    /// Cylinder along Y axis
    Cylinder { half_height: f32, radius: f32 },
    /// Cone along Y axis
    Cone { half_height: f32, radius: f32 },
    /// Convex hull from points
    ConvexHull { points: Vec<Vec3> },
    /// Triangle mesh (static only)
    TriMesh { vertices: Vec<Vec3>, indices: Vec<[u32; 3]> },
    /// Heightfield (terrain)
    HeightField { heights: Vec<Vec<f32>>, scale: Vec3 },
}
```

### Velocity

```rust
// 2D
#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct Velocity2D {
    pub linear: Vec2,    // Units per second
    pub angular: f32,    // Radians per second
}

// 3D
#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct Velocity3D {
    pub linear: Vec3,    // Units per second
    pub angular: Vec3,   // Radians per second (axis-angle)
}
```

### Forces and Impulses

```rust
// 2D
#[derive(Component, Debug, Clone, Default)]
pub struct ExternalForce2D {
    pub force: Vec2,
    pub torque: f32,
}

#[derive(Component, Debug, Clone, Default)]
pub struct ExternalImpulse2D {
    pub impulse: Vec2,
    pub torque_impulse: f32,
}

// 3D
#[derive(Component, Debug, Clone, Default)]
pub struct ExternalForce3D {
    pub force: Vec3,
    pub torque: Vec3,
}

#[derive(Component, Debug, Clone, Default)]
pub struct ExternalImpulse3D {
    pub impulse: Vec3,
    pub torque_impulse: Vec3,
}
```

### Shared Components (Dimension-Agnostic)

```rust
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct Damping {
    pub linear: f32,   // Velocity damping (air resistance)
    pub angular: f32,  // Rotation damping
}

#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct GravityScale(pub f32);  // 1.0 = normal, 0.0 = no gravity

#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct CollisionGroups {
    pub memberships: u32,  // Groups this entity belongs to
    pub filters: u32,      // Groups this entity collides with
}

#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sleeping {
    pub sleeping: bool,
    pub linear_threshold: f32,
    pub angular_threshold: f32,
}
```

### Axis Locking

```rust
// 2D (only Z rotation possible)
#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct LockedAxes2D {
    pub translation_x: bool,
    pub translation_y: bool,
    pub rotation: bool,
}

// 3D
#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
pub struct LockedAxes3D {
    pub translation_x: bool,
    pub translation_y: bool,
    pub translation_z: bool,
    pub rotation_x: bool,
    pub rotation_y: bool,
    pub rotation_z: bool,
}
```

---

## Resources

### PhysicsConfig

```rust
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsConfig {
    pub gravity: Vector,            // Vec2 or Vec3 based on feature
    pub timestep: PhysicsTimestep,
    pub solver_iterations: u32,     // Default: 4
    pub paused: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PhysicsTimestep {
    Fixed(f32),           // Fixed dt (e.g., 1/60)
    Variable,             // Use frame delta
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            #[cfg(feature = "2d")]
            gravity: Vec2::new(0.0, -9.81),
            #[cfg(feature = "3d")]
            gravity: Vec3::new(0.0, -9.81, 0.0),
            timestep: PhysicsTimestep::Fixed(1.0 / 60.0),
            solver_iterations: 4,
            paused: false,
        }
    }
}
```

### PhysicsWorld

Wrapper around Rapier's simulation context:

```rust
#[derive(Resource)]
pub struct PhysicsWorld {
    // Rapier components
    pub bodies: RigidBodySet,
    pub colliders: ColliderSet,
    pub impulse_joints: ImpulseJointSet,
    pub multibody_joints: MultibodyJointSet,

    // Pipeline components
    pub physics_pipeline: PhysicsPipeline,
    pub query_pipeline: QueryPipeline,
    pub island_manager: IslandManager,
    pub broad_phase: DefaultBroadPhase,
    pub narrow_phase: NarrowPhase,
    pub ccd_solver: CCDSolver,
    pub integration_parameters: IntegrationParameters,

    // Entity <-> Handle mappings
    entity_to_body: HashMap<Entity, RigidBodyHandle>,
    entity_to_collider: HashMap<Entity, ColliderHandle>,
    body_to_entity: HashMap<RigidBodyHandle, Entity>,
    collider_to_entity: HashMap<ColliderHandle, Entity>,
}
```

---

## Systems

### Execution Order

```
PreUpdate:
  └── sync_removed_bodies        (handle despawned entities)
  └── sync_new_bodies            (spawn new rigid bodies in Rapier)
  └── sync_new_colliders         (spawn new colliders in Rapier)
  └── sync_body_properties       (update mass, damping, etc.)
  └── apply_forces               (ExternalForce, ExternalImpulse)

FixedUpdate:
  └── physics_step               (run Rapier simulation)

PostUpdate:
  └── sync_transforms_to_ecs     (write positions back to Transform)
  └── dispatch_collision_events  (generate collision events)
```

---

## Events

```rust
#[derive(Event, Debug, Clone)]
pub struct CollisionStarted {
    pub entity_a: Entity,
    pub entity_b: Entity,
}

#[derive(Event, Debug, Clone)]
pub struct CollisionStopped {
    pub entity_a: Entity,
    pub entity_b: Entity,
}

#[derive(Event, Debug, Clone)]
pub struct ContactForceEvent {
    pub entity_a: Entity,
    pub entity_b: Entity,
    pub total_force_magnitude: f32,
}
```

---

## Scene Queries

```rust
impl PhysicsWorld {
    /// Cast a ray and get the first hit
    pub fn ray_cast(
        &self,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        filter: QueryFilter,
    ) -> Option<RayHit>;

    /// Cast a ray and get all hits
    pub fn ray_cast_all(
        &self,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        filter: QueryFilter,
    ) -> Vec<RayHit>;

    /// Sweep a shape through space
    pub fn shape_cast(
        &self,
        shape: &ColliderShape,
        origin: Vector,
        direction: Vector,
        max_distance: f32,
        filter: QueryFilter,
    ) -> Option<ShapeHit>;

    /// Find all colliders at a point
    pub fn point_intersections(
        &self,
        point: Vector,
        filter: QueryFilter,
    ) -> Vec<Entity>;
}

pub struct RayHit {
    pub entity: Entity,
    pub point: Vector,
    pub normal: Vector,
    pub distance: f32,
}
```

---

## Plugin

```rust
/// Physics plugin - use Physics2DPlugin or Physics3DPlugin
pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app
            .insert_resource(PhysicsConfig::default())
            .insert_resource(PhysicsWorld::new())
            .add_event::<CollisionStarted>()
            .add_event::<CollisionStopped>()
            .add_event::<ContactForceEvent>()
            .add_systems(PreUpdate, (
                sync_removed_bodies,
                sync_new_bodies,
                sync_new_colliders,
                sync_body_properties,
                apply_forces,
            ).chain())
            .add_systems(FixedUpdate, physics_step)
            .add_systems(PostUpdate, (
                sync_transforms_to_ecs,
                dispatch_collision_events,
            ));
    }
}
```

---

## Usage Examples

### 2D Platformer

```rust
use vibe_physics::prelude::*;

fn spawn_2d_scene(mut commands: Commands) {
    // Static ground
    commands.spawn((
        Transform2D::from_xy(0.0, 0.0),
        RigidBody::Static,
        Collider::box_2d(Vec2::new(20.0, 0.5)),
    ));

    // Dynamic player
    commands.spawn((
        Transform2D::from_xy(0.0, 5.0),
        RigidBody::Dynamic,
        Collider::capsule_2d(0.5, 0.3),
        Velocity2D::default(),
        LockedAxes2D { rotation: true, ..default() }, // No rotation
        Player,
    ));
}

fn player_jump(
    keyboard: Res<Keyboard>,
    mut query: Query<&mut ExternalImpulse2D, With<Player>>,
) {
    if keyboard.just_pressed(KeyCode::Space) {
        for mut impulse in query.iter_mut() {
            impulse.impulse = Vec2::new(0.0, 15.0);
        }
    }
}
```

### 3D Game

```rust
use vibe_physics::prelude::*;

fn spawn_3d_scene(mut commands: Commands) {
    // Static floor
    commands.spawn((
        Transform::from_xyz(0.0, 0.0, 0.0),
        RigidBody::Static,
        Collider::box_3d(Vec3::new(10.0, 0.1, 10.0)),
    ));

    // Dynamic sphere
    commands.spawn((
        Transform::from_xyz(0.0, 5.0, 0.0),
        RigidBody::Dynamic,
        Collider::sphere(0.5),
        Velocity3D::default(),
        Restitution(0.8), // Bouncy!
    ));
}
```

---

## Implementation Phases

### Phase 1: Foundation
| Task | Status | Notes |
|------|--------|-------|
| Add rapier2d + rapier3d to workspace | Not Started | Feature-flagged |
| Set up feature flags (2d/3d) | Not Started | Cargo.toml configuration |
| Create dimension type aliases | Not Started | Vector, Rotation, etc. |
| Create PhysicsConfig resource | Not Started | Gravity, timestep |
| Create PhysicsWorld resource | Not Started | Rapier context wrapper |
| Create glam <-> nalgebra conversions | Not Started | Both 2D and 3D |

### Phase 2: Core Components
| Task | Status | Notes |
|------|--------|-------|
| RigidBody component | Not Started | Shared across dimensions |
| Collider component (2D shapes) | Not Started | Box, Circle, Capsule, etc. |
| Collider component (3D shapes) | Not Started | Box, Sphere, Capsule, etc. |
| Velocity component (2D/3D) | Not Started | Linear + angular |
| ExternalForce/Impulse (2D/3D) | Not Started | Force application |
| Damping, GravityScale | Not Started | Shared components |
| CollisionGroups, LockedAxes | Not Started | Filtering and constraints |

### Phase 3: Systems
| Task | Status | Notes |
|------|--------|-------|
| physics_step system | Not Started | Run Rapier simulation |
| sync_transforms_to_ecs | Not Started | Rapier → ECS |
| sync_new_bodies/colliders | Not Started | ECS → Rapier |
| sync_removed_bodies | Not Started | Handle despawns |
| apply_forces system | Not Started | Apply forces/impulses |
| Collision events | Not Started | Started, Stopped |

### Phase 4: Advanced Features
| Task | Status | Notes |
|------|--------|-------|
| Ray casting (2D/3D) | Not Started | ray_cast, ray_cast_all |
| Shape casting (2D/3D) | Not Started | shape_cast |
| Intersection tests | Not Started | point, shape intersections |

### Phase 5: Integration
| Task | Status | Notes |
|------|--------|-------|
| PhysicsPlugin | Not Started | Full plugin integration |
| Serialization support | Not Started | Save/load physics components |
| Unit tests | Not Started | 2D and 3D tests |
| vibe-engine re-exports | Not Started | Prelude updates |
| Debug rendering | Not Started | Visualize colliders |

---

## Dependencies

```toml
[dependencies]
rapier2d = { version = "0.29", optional = true }
rapier3d = { version = "0.29", optional = true }

[features]
default = ["3d"]
2d = ["dep:rapier2d"]
3d = ["dep:rapier3d"]
```

---

## Future Considerations

- **Joints**: Revolute, prismatic, fixed, rope joints
- **Character Controller**: Built-in kinematic character controller
- **Continuous Collision Detection (CCD)**: For fast-moving objects
- **Debug Rendering**: Visualize colliders, contacts, rays
- **Physics Materials**: Reusable material definitions
- **Compound Colliders**: Multiple shapes per entity
- **Collision Layers**: Named layer system

---

*Last Updated: December 2025*
