# Vibe Game Engine - Technical Specification

## Overview

**Vibe** is a proof-of-concept 3D game engine written in Rust, designed for cross-platform deployment including web browsers and mobile devices. The engine uses a modern Entity-Component-System (ECS) architecture and targets the WebGPU graphics API for high-performance rendering.

### Goals

- **Cross-platform**: Run on Windows, macOS, Linux, iOS, Android, and Web
- **Modern Architecture**: ECS-based design using `bevy_ecs` for scalability and performance
- **WebGPU-First**: Leverage modern GPU capabilities via the `wgpu` crate
- **Developer-Friendly**: Clean API that's easy to learn and use
- **POC Scope**: Demonstrate core engine capabilities through a sample game

### Non-Goals (for POC)

- Networking / multiplayer
- Advanced lighting (GI, ray tracing)
- Skeletal animation (may be added later)
- Scripting language integration

### Added Scope (Post-POC Planning)

- **Visual Editor**: Tauri-based scene editor with hierarchy, inspector, and 3D viewport
- **Scene Format**: JSON-based scene serialization for editor round-trip

---

## Technology Stack

| Component | Technology | Rationale |
|-----------|------------|-----------|
| Language | Rust | Memory safety, performance, WebAssembly support |
| Graphics API | WebGPU via `wgpu` | Modern, cross-platform, Vulkan-like performance |
| ECS Framework | `bevy_ecs` | Battle-tested, ergonomic, standalone usage |
| Math Library | `glam` | Fast, GPU-friendly math types |
| Windowing | `winit` | Cross-platform window/event handling |
| Audio | `rodio` (native) / Web Audio API (wasm) | Platform-appropriate audio backends |
| Asset Loading | `gltf`, `image` crates | Standard 3D model and texture formats |
| Web Target | `wasm-bindgen`, `web-sys` | Rust-to-WebAssembly compilation |
| Mobile Wrapper | Capacitor / Tauri Mobile | WebView with native shell |
| Serialization | `serde`, `serde_json` | JSON scene format for editor |
| Editor | Tauri + Svelte | Desktop editor application |
| IDs | `uuid` | Persistent entity identification |

---

## Architecture

### High-Level Structure

```
┌─────────────────────────────────────────────────────────────┐
│                      Sample Game                            │
│                   (Endless Runner)                          │
├─────────────────────────────────────────────────────────────┤
│                     Vibe Engine (Library)                   │
├──────────┬──────────┬──────────┬──────────┬────────────────┤
│ Renderer │  Physics │  Audio   │  Input   │ Asset Pipeline │
├──────────┴──────────┴──────────┴──────────┴────────────────┤
│                        ECS Core                             │
│                      (bevy_ecs)                             │
├─────────────────────────────────────────────────────────────┤
│                   Platform Abstraction                      │
│            (winit, wgpu, rodio, web-sys)                   │
└─────────────────────────────────────────────────────────────┘
```

### Project Structure

```
vibe-game-engine/
├── crates/
│   ├── vibe-core/           # ECS setup, app runner, time management
│   ├── vibe-renderer/       # WebGPU rendering, cameras, meshes
│   ├── vibe-physics/        # Collision detection, physics simulation
│   ├── vibe-audio/          # Sound playback, audio resource management
│   ├── vibe-input/          # Keyboard, mouse, touch, gamepad input
│   ├── vibe-assets/         # Asset loading, caching, hot-reloading
│   ├── vibe-scene/          # Scene serialization and spawning
│   ├── vibe-editor/         # Tauri-based visual editor (planned)
│   └── vibe-engine/         # Umbrella crate re-exporting all modules
├── examples/
│   └── endless-runner/      # Sample game demonstrating engine
├── assets/                  # Shared assets for examples
├── Cargo.toml               # Workspace configuration
└── SPECS.md                 # This document
```

---

## Module Specifications

### 1. Core Module (`vibe-core`)

The foundation of the engine providing the application lifecycle and ECS integration.

#### Components

| Component | Description |
|-----------|-------------|
| `Transform` | Position, rotation, scale in 3D space (serializable) |
| `GlobalTransform` | Computed world-space transform (runtime only) |
| `Name` | Debug name for entities (serializable) |
| `Parent` / `Children` | Runtime hierarchy relationships |
| `EntityId` | Persistent UUID for scene serialization |
| `ParentId` / `ChildrenIds` | Serializable hierarchy references |

#### Resources

| Resource | Description |
|----------|-------------|
| `Time` | Delta time, elapsed time, frame count |
| `EngineConfig` | Window size, vsync, target FPS |

#### Systems

- `update_global_transforms` - Propagate transforms through hierarchy
- `time_update` - Update time resource each frame

#### Public API

```rust
pub struct Engine {
    world: World,
    schedule: Schedule,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Self;
    pub fn add_system<S: System>(&mut self, stage: Stage, system: S);
    pub fn add_plugin<P: Plugin>(&mut self, plugin: P);
    pub fn run(self);  // Starts the game loop
}

pub trait Plugin {
    fn build(&self, engine: &mut Engine);
}
```

---

### 2. Renderer Module (`vibe-renderer`)

WebGPU-based 3D rendering with a forward rendering pipeline.

#### Components

| Component | Description |
|-----------|-------------|
| `Mesh` | Mesh source (primitive or asset path), serializable |
| `MeshSource` | Enum: `Primitive(type)` or `Asset(path)` |
| `PrimitiveType` | Cube, Plane, Sphere, Capsule, Cylinder |
| `Material` | Color, metallic, roughness, emissive (serializable) |
| `Camera` | Projection settings, render target (serializable) |
| `Projection` | Perspective or Orthographic settings |
| `Visibility` | Whether entity should be rendered |
| `DirectionalLight` | Sun-like light source |

#### Resources

| Resource | Description |
|----------|-------------|
| `RenderContext` | wgpu device, queue, surface |
| `MeshCache` | GPU buffers for loaded meshes |
| `TextureCache` | GPU textures |
| `ShaderLibrary` | Compiled shader modules |

#### Render Pipeline Stages

1. **Extract** - Copy relevant component data for rendering
2. **Prepare** - Upload changed data to GPU
3. **Queue** - Sort and batch draw calls
4. **Render** - Execute GPU commands

#### Shader Approach

- WGSL (WebGPU Shading Language) for cross-platform compatibility
- PBR-lite material model (albedo, roughness, metallic)
- Basic shadow mapping for directional light

#### Initial Primitives

- Cube, Sphere, Plane, Cylinder (generated procedurally)
- GLTF mesh loading for custom models

---

### 3. Physics Module (`vibe-physics`)

Simple physics simulation focused on gameplay needs.

#### Components

| Component | Description |
|-----------|-------------|
| `RigidBody` | Dynamic, Static, or Kinematic body type |
| `Collider` | Box, Sphere, Capsule, or Mesh collider |
| `Velocity` | Linear and angular velocity |
| `Gravity` | Per-entity gravity override |

#### Resources

| Resource | Description |
|----------|-------------|
| `PhysicsConfig` | Gravity vector, simulation step |
| `CollisionEvents` | Queue of collision events this frame |

#### Collision Detection Strategy

For POC, implement:
1. **Broad Phase**: Spatial hashing or simple sweep-and-prune
2. **Narrow Phase**: SAT (Separating Axis Theorem) for box-box, sphere-sphere

#### Systems

- `physics_step` - Integrate velocities, apply gravity
- `collision_detection` - Detect and resolve collisions
- `collision_events` - Emit events for game logic

---

### 4. Audio Module (`vibe-audio`)

Cross-platform audio playback.

#### Components

| Component | Description |
|-----------|-------------|
| `AudioSource` | Handle to audio clip |
| `AudioEmitter` | 3D positioned sound source |
| `AudioListener` | Usually attached to camera |

#### Resources

| Resource | Description |
|----------|-------------|
| `AudioContext` | Platform audio backend |
| `AudioClipCache` | Loaded audio buffers |

#### Features

- Play/pause/stop controls
- Volume and pitch adjustment
- Looping support
- Spatial audio (distance-based attenuation)

#### Platform Abstraction

```rust
#[cfg(not(target_arch = "wasm32"))]
// Use rodio for native platforms

#[cfg(target_arch = "wasm32")]
// Use web-sys Web Audio API bindings
```

---

### 5. Input Module (`vibe-input`)

Unified input handling across platforms.

#### Resources

| Resource | Description |
|----------|-------------|
| `Keyboard` | Key states (pressed, just_pressed, released) |
| `Mouse` | Position, delta, button states |
| `Touch` | Multi-touch points for mobile |
| `Gamepad` | Controller buttons and axes |

#### Input Mapping

```rust
pub struct InputAction {
    name: String,
    bindings: Vec<InputBinding>,
}

pub enum InputBinding {
    Key(KeyCode),
    MouseButton(MouseButton),
    GamepadButton(GamepadButton),
    Touch(TouchGesture),
}
```

#### Virtual Actions for Sample Game

| Action | Default Bindings |
|--------|------------------|
| Jump | Space, Tap, A Button |
| MoveLeft | A, Left Arrow, Left Stick |
| MoveRight | D, Right Arrow, Right Stick |
| Pause | Escape, Start Button |

---

### 6. Asset Pipeline (`vibe-assets`)

Loading and managing game assets.

#### Supported Formats

| Asset Type | Format | Crate |
|------------|--------|-------|
| 3D Models | GLTF/GLB | `gltf` |
| Textures | PNG, JPG, WebP | `image` |
| Audio | OGG, WAV | `rodio` / Web Audio |
| Shaders | WGSL | Built-in |

#### Asset Handle System

```rust
pub struct Handle<T> {
    id: AssetId,
    _marker: PhantomData<T>,
}

pub enum LoadState {
    NotLoaded,
    Loading,
    Loaded,
    Failed(AssetError),
}
```

#### Features

- Async asset loading
- Reference counting for automatic cleanup
- Asset dependencies (materials reference textures)
- Debug: hot-reloading (native only)

#### Asset Path System

| Type | Description |
|------|-------------|
| `AssetPath` | Normalized path string (forward slashes) |
| `AssetType` | Enum: Mesh, Texture, Material, Scene, Script, Audio |
| `AssetMeta` | Path, type, modification time, size |

---

### 7. Scene Module (`vibe-scene`)

Scene serialization and loading for editor integration.

#### Scene Document Format

JSON-based scene files (`.scene.json`):

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "name": "Level 1",
  "entities": [
    {
      "id": "a1b2c3d4-...",
      "name": "Player",
      "parent": null,
      "transform": {
        "position": [0, 1, 0],
        "rotation": [0, 0, 0, 1],
        "scale": [1, 1, 1]
      },
      "components": {
        "Camera": { "projection": { "Perspective": { "fov": 1.047, "aspect": 1.78, "near": 0.1, "far": 1000.0 } } },
        "Mesh": { "source": { "Primitive": "Cube" } },
        "Material": { "color": [0.2, 0.5, 1.0, 1.0], "metallic": 0.0, "roughness": 0.5 }
      },
      "enabled": true,
      "tags": ["player"]
    }
  ]
}
```

#### Types

| Type | Description |
|------|-------------|
| `SceneDocument` | Root scene container with entities |
| `EntityData` | Serialized entity with components |
| `ComponentData` | JSON value wrapper for any component |
| `SceneSpawner` | Spawns scene into ECS world |
| `EntityIdMap` | Maps UUIDs to runtime Entity handles |

#### API

```rust
// Load and spawn a scene
let scene = SceneDocument::load("levels/level1.scene.json")?;
let id_map = SceneSpawner::spawn(&mut world, &scene)?;

// Save a scene
scene.save("levels/level1.scene.json")?;

// Manipulate scene document
scene.create_entity("NewEntity");
scene.set_component(entity_id, "Transform", &transform)?;
scene.reparent_entity(child_id, Some(parent_id))?;
```

---

### 8. Editor Module (`vibe-editor`) - Planned

Tauri-based visual scene editor.

#### Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                     TAURI APPLICATION                            │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │                    Web UI (Svelte)                         │  │
│  │  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────────┐  │  │
│  │  │Hierarchy │ │ Assets   │ │Inspector │ │ Code Editor  │  │  │
│  │  │  Panel   │ │ Browser  │ │  Panel   │ │  (Monaco)    │  │  │
│  │  └──────────┘ └──────────┘ └──────────┘ └──────────────┘  │  │
│  └───────────────────────────────────────────────────────────┘  │
│                              │ Tauri IPC                         │
│  ┌───────────────────────────▼───────────────────────────────┐  │
│  │                    RUST BACKEND                            │  │
│  │  ┌─────────────────┐  ┌─────────────────────────────────┐ │  │
│  │  │  Editor State   │  │      Vibe Engine (embedded)     │ │  │
│  │  │  - Scene doc    │  │  - ECS World                    │ │  │
│  │  │  - Selection    │  │  - Renderer (viewport)          │ │  │
│  │  │  - Undo stack   │  │  - Live preview                 │ │  │
│  │  └─────────────────┘  └─────────────────────────────────┘ │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

#### Features (Planned)

- Scene hierarchy tree view
- Entity inspector with property editing
- 3D viewport with transform gizmos
- Asset browser with thumbnails
- Undo/redo support
- Play/pause/stop controls
- Live scene preview

---

## Sample Game: Side-Scrolling 3D Endless Runner

### Concept

A side-view endless runner with 3D graphics. The player character runs automatically from left to right. The camera follows from a side perspective showing the 3D world.

### Game Mechanics

| Mechanic | Description |
|----------|-------------|
| Auto-run | Character moves right automatically at increasing speed |
| Jump | Single tap/press to jump, hold for higher jump |
| Obstacles | Gaps, walls, moving platforms |
| Collectibles | Coins/gems that increase score |
| Procedural Generation | Infinite level generated in chunks |
| Game Over | Fall off screen or hit obstacle |

### Visual Style

- Low-poly 3D aesthetic
- Bright, colorful materials
- Parallax background layers (3D planes at different depths)
- Simple particle effects (coin collect, death)

### Required Engine Features Demonstrated

| Engine Feature | Game Usage |
|----------------|------------|
| 3D Rendering | Character, platforms, collectibles, background |
| Physics | Jump physics, collision with platforms/obstacles |
| Input | Jump action, pause |
| Audio | Jump sound, collect sound, background music |
| Assets | 3D models, textures, audio clips |
| ECS | All game objects as entities with components |

---

## Platform Deployment

### Native Desktop (Windows, macOS, Linux)

- Direct compilation with `cargo build --release`
- `winit` handles windowing
- `wgpu` uses native Vulkan/Metal/DX12 backends

### Web (WASM)

- Compile with `cargo build --target wasm32-unknown-unknown`
- `wasm-bindgen` for JavaScript interop
- `wgpu` uses WebGPU (or WebGL2 fallback via feature flag)
- Serve with simple HTTP server

### Mobile (iOS, Android)

**Hybrid Approach:**
1. Build engine as WebAssembly
2. Wrap in native WebView using Capacitor or Tauri Mobile
3. Native shell provides:
   - App lifecycle management
   - Touch input passthrough
   - Audio session handling
   - App store compliance

**Alternative (Future):** Native Rust mobile builds with `cargo-mobile2`

---

## Performance Targets

| Metric | Target |
|--------|--------|
| Frame Rate | 60 FPS (desktop/modern mobile), 30 FPS minimum |
| Draw Calls | < 100 per frame for sample game |
| Memory | < 200MB RAM for sample game |
| Load Time | < 3 seconds to gameplay |
| WASM Size | < 10MB (gzipped < 3MB) |

---

## Testing Strategy

### Unit Tests

- Math utilities (transforms, collisions)
- ECS query correctness
- Asset parsing

### Integration Tests

- Full engine initialization
- Render pipeline execution
- Input event propagation

### Manual Testing

- Cross-platform gameplay testing
- Performance profiling per platform
- Touch input on real devices

---

## Open Questions / Future Considerations

1. **UI System**: Should we add basic UI for POC (score display, menus)?
   - *Recommendation: Minimal UI using rendered quads/sprites*

2. **Animation**: Skeletal animation needed for character?
   - *Recommendation: Use simple sprite-swap or procedural animation for POC*

3. **Debugging Tools**: Runtime inspector, performance overlay?
   - *Recommendation: Add FPS counter and basic debug info overlay*

4. **Build Pipeline**: CI/CD for automated builds?
   - *Recommendation: GitHub Actions for cargo test + WASM build*

---

## Dependencies Summary

```toml
[workspace.dependencies]
# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1.0", features = ["v4", "serde"] }

# ECS
bevy_ecs = "0.15"

# Rendering
wgpu = { version = "23", features = ["wgsl"] }
winit = "0.30"
glam = { version = "0.29", features = ["serde"] }
bytemuck = { version = "1.14", features = ["derive"] }

# Assets
gltf = "1.4"
image = "0.25"

# Audio (native)
rodio = "0.19"

# WASM
wasm-bindgen = "0.2"
web-sys = "0.3"
js-sys = "0.3"

# Error handling & logging
thiserror = "2.0"
log = "0.4"
env_logger = "0.10"
```

---

*Document Version: 2.0*
*Created: December 2025*
*Updated: December 2025 (Added serialization, scene format, editor architecture)*
