# Getting Started with Vibe

This guide will help you set up your first Vibe project and create a simple 3D scene.

## Prerequisites

- **Rust** 1.77+ (install via [rustup](https://rustup.rs))
- **Git** for version control
- A GPU with WebGPU/Vulkan/Metal/DirectX 12 support

## Installation

### Clone the Repository

```bash
git clone https://github.com/vibe-engine/vibe.git
cd vibe
```

### Build the Engine

```bash
# Build all crates
cargo build --all

# Run tests
cargo test --all
```

### Run the Example

```bash
cargo run --example endless-runner
```

## Creating a New Project

### Option 1: Using vibe-engine as a Dependency

Create a new Cargo project:

```bash
cargo new my-game
cd my-game
```

Add Vibe to your `Cargo.toml`:

```toml
[dependencies]
vibe-engine = { path = "../vibe/crates/vibe-engine" }
```

### Option 2: Adding to Vibe Workspace

Add your game to the workspace in the root `Cargo.toml`:

```toml
[workspace]
members = [
    # ... existing crates
    "games/my-game",
]
```

## Hello Cube

Create a simple application that displays a rotating cube:

```rust
use vibe_engine::prelude::*;

fn main() {
    App::new()
        .add_plugin(CorePlugin)
        .add_plugin(RenderPlugin)
        .add_startup_system(setup)
        .add_system(Stage::Update, rotate_cube)
        .run();
}

fn setup(mut commands: Commands) {
    // Spawn a camera
    commands.spawn((
        Name::new("Camera"),
        Transform::from_xyz(0.0, 2.0, 5.0).looking_at(Vec3::ZERO),
        Camera::perspective(60.0, 0.1, 1000.0),
    ));

    // Spawn a cube
    commands.spawn((
        Name::new("Cube"),
        Transform::default(),
        Mesh::cube(),
        Material::new([0.2, 0.6, 1.0, 1.0]),
        RotatingCube,
    ));
}

#[derive(Component)]
struct RotatingCube;

fn rotate_cube(time: Res<Time>, mut query: Query<&mut Transform, With<RotatingCube>>) {
    let dt = time.delta_seconds();
    for mut transform in &mut query {
        transform.rotation *= Quat::from_rotation_y(dt);
    }
}
```

## Understanding the Code

### App Builder

```rust
App::new()
    .add_plugin(CorePlugin)      // ECS, time, transforms
    .add_plugin(RenderPlugin)    // WebGPU rendering
    .add_startup_system(setup)   // Run once at start
    .add_system(Stage::Update, rotate_cube)  // Run every frame
    .run();
```

### Spawning Entities

Use `Commands` to spawn entities with components:

```rust
commands.spawn((
    Name::new("My Entity"),      // Debug name
    Transform::default(),         // Position/rotation/scale
    // ... more components
));
```

### Systems

Systems are functions that process entities:

```rust
fn my_system(
    time: Res<Time>,                          // Access resources
    mut query: Query<&mut Transform, With<Player>>,  // Query entities
) {
    for mut transform in &mut query {
        // Update each matching entity
    }
}
```

## Adding Input

Handle keyboard input:

```rust
fn player_movement(
    keyboard: Res<Keyboard>,
    mut query: Query<&mut Transform, With<Player>>,
) {
    for mut transform in &mut query {
        if keyboard.pressed(KeyCode::KeyW) {
            transform.position.z -= 0.1;
        }
        if keyboard.pressed(KeyCode::KeyS) {
            transform.position.z += 0.1;
        }
        if keyboard.pressed(KeyCode::KeyA) {
            transform.position.x -= 0.1;
        }
        if keyboard.pressed(KeyCode::KeyD) {
            transform.position.x += 0.1;
        }
    }
}
```

## Loading Assets

Load GLTF models:

```rust
fn setup(mut commands: Commands, mut assets: ResMut<Assets<MeshData>>) {
    // Load a GLTF file
    let mesh_handle = assets.load("models/character.gltf");

    commands.spawn((
        Name::new("Character"),
        Transform::default(),
        Mesh::from_handle(mesh_handle),
        Material::default(),
    ));
}
```

## Using the Editor

Launch the visual editor:

```bash
cd apps/vibe-editor
npm install
npm run tauri dev
```

The editor allows you to:
- Create and edit scenes visually
- Manage entity hierarchies
- Modify transforms and components
- Save/load scene files

## Project Structure

Recommended project layout:

```
my-game/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── player.rs
│   ├── enemies.rs
│   └── ui.rs
├── assets/
│   ├── models/
│   ├── textures/
│   └── scenes/
└── scenes/
    └── level1.vibe
```

## Next Steps

- Read the [Architecture Overview](../architecture/overview.md)
- Learn about [ECS patterns](../architecture/ecs.md)
- Understand the [Rendering Pipeline](../architecture/rendering.md)
- Explore the [Scene Format](../architecture/scene-format.md)

## Troubleshooting

### GPU Not Detected

Ensure you have up-to-date graphics drivers. WebGPU requires:
- Windows: DirectX 12
- macOS: Metal
- Linux: Vulkan

### Build Errors

```bash
# Clean and rebuild
cargo clean
cargo build --all
```

### Window Doesn't Open

Check that your GPU supports the required features:

```bash
# On Linux, check Vulkan support
vulkaninfo

# On macOS, Metal is always available on supported hardware
```

## Getting Help

- Check existing issues on GitHub
- Read the API documentation: `cargo doc --open`
- Review the example code in `examples/`
