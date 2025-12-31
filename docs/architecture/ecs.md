# Entity Component System (ECS)

Vibe uses `bevy_ecs` as its Entity Component System foundation. This document covers ECS concepts and patterns used throughout the engine.

## Core Concepts

### Entities

Entities are unique identifiers that represent game objects. They have no data themselves - they're just IDs.

```rust
// Spawn an entity
let entity = world.spawn_empty().id();

// Spawn with components
let player = world.spawn((
    Transform::default(),
    Name::new("Player"),
    Mesh::cube(),
    Material::default(),
)).id();
```

### Components

Components are plain data structs that hold state. They implement the `Component` trait.

```rust
use bevy_ecs::prelude::*;

#[derive(Component, Debug, Clone)]
pub struct Health {
    pub current: f32,
    pub maximum: f32,
}

#[derive(Component, Debug, Clone)]
pub struct Velocity {
    pub linear: Vec3,
    pub angular: Vec3,
}
```

### Built-in Components

Vibe provides these core components:

| Component | Crate | Description |
|-----------|-------|-------------|
| `Transform` | vibe-core | Position, rotation, scale |
| `GlobalTransform` | vibe-core | World-space transform |
| `Name` | vibe-core | Debug name string |
| `Parent` | vibe-core | Parent entity reference |
| `Children` | vibe-core | Child entity list |
| `EntityId` | vibe-core | Persistent UUID |
| `Camera` | vibe-renderer | Camera projection |
| `Mesh` | vibe-renderer | 3D geometry |
| `Material` | vibe-renderer | Surface appearance |

### Resources

Resources are global singleton data accessible by systems.

```rust
use bevy_ecs::prelude::*;

#[derive(Resource, Default)]
pub struct GameState {
    pub score: u32,
    pub level: u32,
}

// Insert resource
world.insert_resource(GameState::default());

// Access in system
fn update_score(mut state: ResMut<GameState>) {
    state.score += 10;
}
```

### Built-in Resources

| Resource | Crate | Description |
|----------|-------|-------------|
| `Time` | vibe-core | Delta time, elapsed, frame count |
| `Keyboard` | vibe-input | Key states |
| `Mouse` | vibe-input | Mouse position, buttons |
| `Touches` | vibe-input | Touch points |
| `InputActions` | vibe-input | Action bindings |

## Systems

Systems are functions that operate on queries of components and resources.

### Basic System

```rust
fn move_entities(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &Velocity)>,
) {
    let dt = time.delta_seconds();
    for (mut transform, velocity) in &mut query {
        transform.position += velocity.linear * dt;
    }
}
```

### Query Filters

```rust
// Only entities with Health but without Shield
fn damage_unshielded(
    query: Query<&mut Health, (With<Enemy>, Without<Shield>)>,
) {
    // ...
}

// Changed components only
fn on_transform_changed(
    query: Query<&Transform, Changed<Transform>>,
) {
    // ...
}
```

### System Parameters

| Parameter | Description |
|-----------|-------------|
| `Query<T>` | Query entities with components |
| `Res<T>` | Immutable resource access |
| `ResMut<T>` | Mutable resource access |
| `Commands` | Deferred entity/component operations |
| `EventReader<T>` | Read events |
| `EventWriter<T>` | Write events |

## Hierarchy System

Vibe supports entity hierarchies with automatic transform propagation.

### Creating Hierarchies

```rust
// Using runtime components
let parent = world.spawn((Transform::default(), Name::new("Parent"))).id();
let child = world.spawn((
    Transform::from_xyz(1.0, 0.0, 0.0),
    Name::new("Child"),
    Parent(parent),
)).id();

// Update parent's children
world.entity_mut(parent).insert(Children(vec![child]));
```

### Transform Propagation

The `transform_propagate_system` automatically computes `GlobalTransform` from local transforms and hierarchy:

```
Parent (pos: 0,0,0)
└── Child (local pos: 1,0,0)
    └── GlobalTransform: pos 1,0,0

Parent moves to (5,0,0)
└── Child (local pos: 1,0,0)
    └── GlobalTransform: pos 6,0,0  (automatically updated)
```

## Serialization

All core components support JSON serialization via `serde`:

```rust
#[derive(Component, Serialize, Deserialize)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
```

### Persistent vs Runtime Components

| Type | Example | Serialized |
|------|---------|------------|
| Persistent | `EntityId`, `ParentId` | Yes (UUID-based) |
| Runtime | `Parent`, `Children` | No (Entity handles) |

The scene system converts between these when loading/saving.

## Best Practices

### Component Design

1. **Keep components small** - Single responsibility
2. **Prefer composition** - Multiple small components over one large
3. **Use markers** - Empty components for tagging entities

```rust
// Good: separate concerns
#[derive(Component)]
struct Position(Vec3);

#[derive(Component)]
struct Velocity(Vec3);

#[derive(Component)]
struct Player;  // Marker component

// Bad: monolithic
#[derive(Component)]
struct PlayerData {
    position: Vec3,
    velocity: Vec3,
    health: f32,
    // ... many more fields
}
```

### System Design

1. **Single responsibility** - One task per system
2. **Minimize queries** - Combine when accessing same entities
3. **Use change detection** - `Changed<T>` for optimization

```rust
// Good: focused system
fn apply_gravity(
    time: Res<Time>,
    mut query: Query<&mut Velocity, With<AffectedByGravity>>,
) {
    let dt = time.delta_seconds();
    for mut vel in &mut query {
        vel.0.y -= 9.81 * dt;
    }
}
```

## Schedule Stages

Systems run in defined stages:

```rust
pub enum Stage {
    Update,      // Game logic
    PreRender,   // Prepare render data
    Render,      // GPU operations
    PostRender,  // Cleanup
}
```

Register systems to stages:

```rust
app.add_system(Stage::Update, player_movement);
app.add_system(Stage::PreRender, update_camera_uniform);
```
