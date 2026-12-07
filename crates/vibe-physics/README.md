# vibe-physics

Physics simulation for the Vibe game engine.

## Status: Planned

This crate is currently a placeholder. Physics implementation is planned for Phase 5 of development.

## Planned Features

### Rigid Bodies

```rust
pub struct RigidBody {
    pub body_type: RigidBodyType,
    pub mass: f32,
    pub drag: f32,
    pub angular_drag: f32,
}
component!(RigidBody);

pub enum RigidBodyType {
    Dynamic,    // Affected by forces
    Static,     // Immovable
    Kinematic,  // Controlled by code
}
```

### Colliders

```rust
pub struct Collider {
    pub shape: ColliderShape,
    pub is_trigger: bool,
}
component!(Collider);

pub enum ColliderShape {
    Box { half_extents: Vec3 },
    Sphere { radius: f32 },
    Capsule { radius: f32, height: f32 },
    Mesh { vertices: Vec<Vec3>, indices: Vec<u32> },
}
```

### Velocity

```rust
pub struct Velocity {
    pub linear: Vec3,
    pub angular: Vec3,
}
component!(Velocity);
```

### Collision Events

```rust
pub struct CollisionEvent {
    pub entity_a: Entity,
    pub entity_b: Entity,
    pub contact_point: Vec3,
    pub normal: Vec3,
    pub penetration: f32,
}
```

## Planned Usage

```rust
use vibe_physics::prelude::*;

fn setup(mut commands: Commands) {
    // Dynamic physics body
    commands.spawn((
        Transform::from_xyz(0.0, 10.0, 0.0),
        RigidBody::dynamic(),
        Collider::sphere(1.0),
        Velocity::default(),
    ));

    // Static ground
    commands.spawn((
        Transform::from_xyz(0.0, 0.0, 0.0),
        RigidBody::static_body(),
        Collider::box_shape(Vec3::new(10.0, 0.5, 10.0)),
    ));
}

fn handle_collisions(mut events: EventReader<CollisionEvent>) {
    for event in events.read() {
        println!("Collision between {:?} and {:?}", event.entity_a, event.entity_b);
    }
}
```

## Implementation Plan

### Phase 5.1: Components
- RigidBody component
- Velocity component
- Collider shapes

### Phase 5.2: Broad Phase
- Spatial hashing
- AABB overlap detection
- Collision pair generation

### Phase 5.3: Narrow Phase
- SAT for box-box
- Sphere-sphere intersection
- Box-sphere intersection
- Contact point calculation

### Phase 5.4: Physics Step
- Velocity integration
- Gravity application
- Collision resolution
- Friction and restitution

### Phase 5.5: Events
- CollisionEvent emission
- Trigger enter/exit events
- Raycast queries

## Design Decisions

1. **Custom Implementation** - Lightweight, optimized for game needs
2. **No External Dependencies** - Pure Rust implementation
3. **ECS Integration** - Components and systems pattern
4. **2.5D Optimized** - Focused on side-scrolling scenarios

## Alternative: Rapier Integration

For more complex physics needs, consider integrating [Rapier](https://rapier.rs):

```toml
[dependencies]
rapier3d = "0.17"
```

## Dependencies

- `vibe-core` - Core ECS and transforms
- `glam` - Math operations

## License

MIT License - see LICENSE file in repository root.
