# Vibe Game Engine - Implementation Roadmap

This document outlines the phased implementation plan for the Vibe game engine and sample game.

---

## Phase 0: Project Setup ✅

**Goal**: Establish the development environment and project structure.

### Tasks

- [x] Initialize Cargo workspace with crate structure
- [x] Configure `rust-toolchain.toml` (stable Rust, WASM target)
- [x] Set up `.cargo/config.toml` for build settings
- [x] Add workspace dependencies in root `Cargo.toml`
- [x] Create placeholder `lib.rs` for each crate
- [x] Set up basic logging infrastructure
- [x] Configure GitHub Actions for CI (build + test)
- [x] Add `.gitignore` and `README.md`

### Deliverable

Compiling workspace with `cargo build` succeeding for all crates.

**Status: Completed December 2025**

---

## Phase 1: Core Foundation ✅

**Goal**: Create the engine skeleton with window, game loop, and ECS integration.

### Tasks

#### 1.1 Window & Event Loop
- [x] Integrate `winit` for window creation
- [x] Handle window resize, close, focus events
- [x] Abstract platform differences (web vs native)
- [x] Create `WindowConfig` (size, title, fullscreen)

#### 1.2 Game Loop
- [x] Implement fixed timestep game loop
- [x] Create `Time` resource (delta, elapsed, frame count)
- [x] Define schedule stages: `Update`, `PreRender`, `Render`, `PostRender`
- [x] Add frame rate limiting option

#### 1.3 ECS Setup
- [x] Initialize `bevy_ecs` World and Schedule
- [x] Create core components: `Transform`, `GlobalTransform`, `Name`
- [x] Implement parent-child hierarchy with `Parent`/`Children`
- [x] Create `transform_propagate_system`

#### 1.4 Engine API
- [x] Design `App` struct with builder pattern
- [x] Create `Plugin` trait for modular feature addition
- [x] Implement `add_system()` with stage specification
- [x] Create `run()` that starts the main loop

### Deliverable

Window opens, runs at target FPS, displays frame count via logging.

**Status: Completed December 2025**

---

## Phase 2: Basic Rendering ✅

**Goal**: Render simple 3D geometry with WebGPU.

### Tasks

#### 2.1 GPU Initialization
- [x] Initialize `wgpu` instance, adapter, device, queue
- [x] Create surface for window rendering
- [x] Handle surface resize
- [x] Configure swap chain format and present mode

#### 2.2 Shader Infrastructure
- [x] Set up WGSL shader loading
- [x] Create basic vertex/fragment shader (unlit solid color)
- [x] Implement shader compilation and caching
- [x] Define vertex formats (position, normal, UV)

#### 2.3 Camera System
- [x] Create `Camera` component (FOV, near/far, projection type)
- [x] Implement view/projection matrix computation
- [x] Add camera uniform buffer
- [x] Create `camera_update_system`

#### 2.4 Mesh Rendering
- [x] Create `Mesh` component and GPU buffer storage
- [x] Implement procedural primitives (cube, sphere, plane)
- [x] Create basic render pipeline (vertex → fragment)
- [x] Implement `render_system` for drawing meshes

#### 2.5 Materials (Basic)
- [x] Create `Material` component (color, shader reference)
- [x] Implement material uniform buffer
- [x] Support multiple materials in scene

### Deliverable

Spinning colored cube rendered in 3D perspective view.

**Status: Completed December 2025**

---

## Phase 3: Input System ✅

**Goal**: Handle keyboard, mouse, and touch input uniformly.

### Tasks

#### 3.1 Keyboard Input
- [x] Create `Keyboard` resource
- [x] Track key states: `pressed()`, `just_pressed()`, `just_released()`
- [x] Map `winit` key codes to internal enum
- [ ] Handle web keyboard events via `web-sys` (deferred to Phase 9)

#### 3.2 Mouse Input
- [x] Create `Mouse` resource (position, delta, buttons)
- [x] Track button states like keyboard
- [x] Handle mouse wheel events
- [x] Normalize coordinates (0-1 or pixel space)

#### 3.3 Touch Input
- [x] Create `Touches` resource (active touches)
- [x] Track touch start/move/end events
- [x] Support multi-touch (unlimited points)
- [x] Map single-tap to "click" equivalent

#### 3.4 Input Actions
- [x] Create `InputActions` abstraction
- [x] Allow binding multiple inputs to one action
- [x] Implement `pressed("Jump")` style API
- [ ] Add input configuration loading (deferred)

### Deliverable

Control cube rotation with keyboard, log touch events on mobile.

**Status: Completed December 2025**

---

## Phase 4: Asset Pipeline ✅

**Goal**: Load 3D models, textures, and audio files.

### Tasks

#### 4.1 Asset Handle System
- [x] Create `Handle<T>` type with ID
- [x] Implement `Assets<T>` resource for storage
- [x] Add `LoadState` tracking (Loading, Loaded, Failed)
- [ ] Implement reference counting for cleanup (deferred)

#### 4.2 Texture Loading
- [x] Load PNG/JPG via `image` crate
- [ ] Upload to GPU texture (deferred to renderer integration)
- [ ] Create texture bind groups (deferred)
- [ ] Support mipmaps generation (deferred)

#### 4.3 GLTF Model Loading
- [x] Parse GLTF/GLB files with `gltf` crate
- [x] Extract mesh data (vertices, indices)
- [x] Load embedded or referenced textures
- [ ] Convert to engine mesh/material format (deferred)

#### 4.4 Async Loading (Native)
- [ ] Load assets on background thread (deferred to Phase 9)
- [ ] Return handle immediately, load state async (deferred)
- [ ] Queue GPU uploads on main thread (deferred)

#### 4.5 Web Asset Loading
- [ ] Use `fetch` API via `web-sys` (deferred to Phase 9)
- [ ] Handle async loading with Promises (deferred)
- [ ] Pack assets in accessible location (deferred)

### Deliverable

Load and render GLTF model with textures.

**Status: Completed December 2025**

---

## Phase E: Editor Foundation ✅

**Goal**: Add serialization infrastructure and scene format for visual editor support.

### Tasks

#### E.1 Serialization Infrastructure
- [x] Add `serde`, `serde_json`, `uuid` to workspace
- [x] Enable `serde` feature for `glam` math types
- [x] Use workspace dependency inheritance

#### E.2 Core Serialization
- [x] Add `Serialize`/`Deserialize` to `Transform`
- [x] Add `Serialize`/`Deserialize` to `Name`
- [x] Create `EntityId` component (persistent UUID)
- [x] Create `ParentId` / `ChildrenIds` (serializable hierarchy)

#### E.3 Renderer Serialization
- [x] Add `Serialize`/`Deserialize` to `Camera`, `Projection`
- [x] Add `Serialize`/`Deserialize` to `Material` (expanded with metallic/roughness)
- [x] Create `MeshSource` enum (Primitive or Asset path)
- [x] Create `PrimitiveType` enum (Cube, Plane, Sphere, etc.)
- [x] Add `Serialize`/`Deserialize` to `Mesh`, `MeshData`, `Vertex`

#### E.4 Asset System Updates
- [x] Create `AssetPath` type (normalized paths)
- [x] Create `AssetType` enum (Mesh, Texture, Scene, etc.)
- [x] Create `AssetMeta` struct (path, type, metadata)
- [x] Add serialization to `AssetId`, `HandleUntyped`

#### E.5 Scene Format (`vibe-scene` crate)
- [x] Create `SceneDocument` (root scene container)
- [x] Create `EntityData` (serialized entity)
- [x] Create `ComponentData` (JSON value wrapper)
- [x] Create `SceneSpawner` (spawns scene into ECS)
- [x] Create `EntityIdMap` (UUID to Entity mapping)
- [x] Implement scene load/save operations
- [x] Implement hierarchy management (add, remove, reparent)
- [x] Add comprehensive tests

### Deliverable

Scenes can be saved/loaded as JSON. All components are serializable. Ready for editor development.

**Status: Completed December 2025**

---

## Phase 5: Physics & Collision

**Goal**: Implement physics simulation for gameplay.

### Tasks

#### 5.1 Physics Components
- [ ] Create `RigidBody` component (Dynamic, Static, Kinematic)
- [ ] Create `Velocity` component (linear, angular)
- [ ] Add `Gravity` component for per-entity override

#### 5.2 Colliders
- [ ] Create `Collider` component (Box, Sphere, Capsule)
- [ ] Store local-space collision shape
- [ ] Compute world-space bounds

#### 5.3 Broad Phase
- [ ] Implement spatial hashing for collision pairs
- [ ] Generate potential collision pairs each frame
- [ ] Optimize for side-scroller (limited Z range)

#### 5.4 Narrow Phase
- [ ] Implement Box-Box SAT collision
- [ ] Implement Sphere-Sphere collision
- [ ] Implement Box-Sphere collision
- [ ] Generate contact points and normals

#### 5.5 Physics Step
- [ ] Integrate velocities (position += velocity * dt)
- [ ] Apply gravity to dynamic bodies
- [ ] Resolve penetrations
- [ ] Emit `CollisionEvent` for game logic

### Deliverable

Character jumps, lands on platforms, collides with obstacles.

---

## Phase 6: Audio System

**Goal**: Play sound effects and music.

### Tasks

#### 6.1 Native Audio Backend
- [ ] Initialize `rodio` output stream
- [ ] Create `AudioContext` resource
- [ ] Load OGG/WAV files into memory

#### 6.2 Web Audio Backend
- [ ] Initialize Web Audio API context via `web-sys`
- [ ] Load audio via fetch and decode
- [ ] Create abstraction matching native API

#### 6.3 Audio Components
- [ ] Create `AudioSource` handle type
- [ ] Create `AudioPlayer` component
- [ ] Support play, pause, stop, volume, loop

#### 6.4 Playback Control
- [ ] `audio.play(handle)` API
- [ ] One-shot sounds (fire and forget)
- [ ] Looping background music
- [ ] Volume control (0.0 - 1.0)

### Deliverable

Jump sound on input, background music during gameplay.

---

## Phase 7: Sample Game - Core Gameplay

**Goal**: Implement the endless runner mechanics.

### Tasks

#### 7.1 Player Character
- [ ] Create player entity with mesh, collider, rigidbody
- [ ] Implement auto-run (constant velocity)
- [ ] Add jump physics (impulse-based)
- [ ] Detect ground contact for jump reset

#### 7.2 Camera Follow
- [ ] Implement side-view camera
- [ ] Smooth follow player X position
- [ ] Fixed Y/Z for side-scroller view

#### 7.3 Procedural Level Generation
- [ ] Define chunk system (pre-made sections)
- [ ] Spawn chunks ahead of player
- [ ] Despawn chunks behind player
- [ ] Randomize chunk selection

#### 7.4 Obstacles & Hazards
- [ ] Create obstacle types (gaps, walls)
- [ ] Detect collision with player
- [ ] Trigger game over on hit

#### 7.5 Collectibles
- [ ] Create coin/gem entities
- [ ] Detect player overlap
- [ ] Increment score on collect
- [ ] Play collect sound

### Deliverable

Playable endless runner loop (run, jump, collect, die).

---

## Phase 8: Polish & UI

**Goal**: Add game feel and minimal UI.

### Tasks

#### 8.1 Score Display
- [ ] Render score as textured quads or 3D numbers
- [ ] Update score display in real-time
- [ ] Position in screen corner

#### 8.2 Game States
- [ ] Implement state machine (Menu, Playing, GameOver)
- [ ] Create simple title screen
- [ ] Game over screen with score and restart

#### 8.3 Visual Polish
- [ ] Add simple particle system (collect sparkle)
- [ ] Screen shake on death
- [ ] Speed lines / motion effects
- [ ] Parallax background layers

#### 8.4 Audio Polish
- [ ] Add multiple sound variations
- [ ] Increase music tempo with speed
- [ ] Death sound effect

#### 8.5 Difficulty Curve
- [ ] Gradually increase run speed
- [ ] Increase obstacle frequency over time
- [ ] Track high score (local storage)

### Deliverable

Polished, fun-to-play endless runner demo.

---

## Phase 9: Platform Deployment

**Goal**: Deploy to all target platforms.

### Tasks

#### 9.1 Web Build
- [ ] Optimize WASM size (wasm-opt, lto)
- [ ] Create HTML wrapper page
- [ ] Test WebGPU in Chrome, Firefox
- [ ] Add WebGL2 fallback (feature flag)

#### 9.2 Desktop Builds
- [ ] Test on Windows, macOS, Linux
- [ ] Create release build script
- [ ] Package with assets

#### 9.3 Mobile Wrapper
- [ ] Set up Capacitor project
- [ ] Embed WASM build in WebView
- [ ] Configure touch input passthrough
- [ ] Test on iOS and Android devices

#### 9.4 Performance Optimization
- [ ] Profile GPU with RenderDoc / browser tools
- [ ] Optimize draw call batching
- [ ] Reduce memory allocations
- [ ] Target 60 FPS on mid-range devices

### Deliverable

Playable game on web, desktop, iOS, and Android.

---

## Phase 10: Documentation & Release

**Goal**: Document the engine for external developers.

### Tasks

- [ ] Write `README.md` with quick start
- [ ] Document public API with rustdoc
- [ ] Create "Getting Started" guide
- [ ] Add architecture overview diagrams
- [ ] Include example code snippets
- [ ] Publish to crates.io (if desired)
- [ ] Create release tag v0.1.0

### Deliverable

Engine ready for external evaluation and feedback.

---

## Phase U: Native UI Framework (vibe-ui)

**Goal**: Build a retained-mode GUI library using vibe-renderer for the editor and game UI.

### Tasks

#### U.1 Foundation
- [ ] Create `vibe-ui` crate skeleton
- [ ] Implement `Widget` trait and `WidgetBase`
- [ ] Create `WidgetHandle` system
- [ ] Implement `UiContext` for widget storage
- [ ] Define event types (`UiEvent`)

#### U.2 Rendering Pipeline
- [ ] Create 2D shape rendering pipeline (rects, rounded rects)
- [ ] Integrate `glyphon` for text rendering
- [ ] Implement `DrawList` and `DrawCommand` batching
- [ ] Add scissor/clip rectangle support

#### U.3 Layout System
- [ ] Integrate `taffy` for Flexbox/Grid layout
- [ ] Implement measure/arrange flow
- [ ] Create `LayoutStyle` types
- [ ] Handle absolute positioning

#### U.4 Core Widgets
- [ ] Implement `Container` widget
- [ ] Implement `Panel` widget (styled container)
- [ ] Implement `Text` widget (label)
- [ ] Implement `Button` widget
- [ ] Implement `TextBox` widget (single-line input)
- [ ] Implement `ScrollView` widget

#### U.5 Event System
- [ ] Implement hit testing
- [ ] Implement event propagation (capture/bubble)
- [ ] Add focus management
- [ ] Handle keyboard navigation

#### U.6 Editor Widgets
- [ ] Implement `Tree` widget (hierarchical view)
- [ ] Implement `ListView` widget (virtualized)
- [ ] Implement `TabControl` widget
- [ ] Implement `SplitPanel` widget (resizable)
- [ ] Implement `DockPanel` widget
- [ ] Implement `PropertyGrid` widget
- [ ] Implement `Menu` and `Popup` widgets

#### U.7 Theming
- [ ] Create `Theme` struct with colors/typography
- [ ] Implement per-widget styles
- [ ] Create default dark theme (editor)
- [ ] Support custom themes

### Deliverable

Feature-complete UI framework ready for editor integration.

---

## Phase 11: Visual Editor (Native)

**Goal**: Build a desktop visual editor using vibe-ui for scene creation.

### Tasks

#### 11.1 Application Shell
- [ ] Create `vibe-editor` native app with winit
- [ ] Initialize wgpu render context
- [ ] Set up vibe-ui context
- [ ] Implement main event loop

#### 11.2 Editor State
- [ ] Create `EditorState` (scene document, selection, undo stack)
- [ ] Implement scene operations (new, open, save)
- [ ] Create command pattern for undo/redo
- [ ] Manage dirty state and autosave

#### 11.3 Layout Panels
- [ ] Create main docking layout
- [ ] Build Hierarchy panel (entity tree)
- [ ] Build Inspector panel (property editor)
- [ ] Build Asset Browser panel
- [ ] Build Console/Log panel

#### 11.4 3D Viewport
- [ ] Render scene to texture
- [ ] Display in viewport widget
- [ ] Implement orbit camera controls
- [ ] Add transform gizmos (translate/rotate/scale)
- [ ] Implement entity picking (ray casting)
- [ ] Show selection highlighting
- [ ] Render grid and axis indicators

#### 11.5 Scene Operations
- [ ] Entity creation/deletion
- [ ] Component add/remove
- [ ] Drag-drop reparenting
- [ ] Multi-selection support
- [ ] Copy/paste entities

#### 11.6 Asset Browser
- [ ] Scan project assets directory
- [ ] Generate and cache thumbnails
- [ ] Implement drag-drop to scene
- [ ] Support asset search/filter
- [ ] Preview meshes and textures

#### 11.7 Polish
- [ ] Keyboard shortcuts (W/E/R for gizmos, F for focus)
- [ ] Context menus
- [ ] Save/load editor preferences
- [ ] Recent files list
- [ ] Play mode (run scene in editor)

### Deliverable

Functional native scene editor for creating and editing game levels.

---

## Summary Timeline Overview

```
Phase 0: Project Setup         ████                    ✅
Phase 1: Core Foundation       ████████                ✅
Phase 2: Basic Rendering       ████████████            ✅
Phase 3: Input System          ██████                  ✅
Phase 4: Asset Pipeline        ████████████            ✅
Phase E: Editor Foundation     ████████                ✅
Phase 5: Physics               ██████████
Phase 6: Audio                 ██████
Phase 7: Game Gameplay         ██████████████
Phase 8: Polish & UI           ████████
Phase 9: Platform Deploy       ████████
Phase 10: Documentation        ██████
Phase U: UI Framework          ████████████████        🟡 IN PROGRESS
Phase 11: Visual Editor        ████████████████████
```

---

## Dependencies Between Phases

```
Phase 0 → Phase 1 → Phase 2 → Phase 3
                ↓         ↓
            Phase 4   Phase 5
                ↓         ↓
            Phase 6 ←─────┘
                ↓
            Phase 7 → Phase 8 → Phase 9 → Phase 10

Phase E ──→ Phase U ──→ Phase 11
(Scene)    (UI Lib)    (Editor)
```

**Critical Path (Game)**: 0 → 1 → 2 → 5 → 7 → 8 → 9

**Critical Path (Editor)**: 0 → 1 → 2 → 4 → E → U → 11

Phases 3, 4, 6 can be developed in parallel after Phase 1/2 foundations are set.
Phase U (UI Framework) builds on vibe-renderer and enables Phase 11 (Visual Editor).

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| WebGPU browser support | Implement WebGL2 fallback in Phase 9 |
| Mobile performance | Profile early in Phase 7, simplify if needed |
| WASM size too large | Enable LTO, use wasm-opt, lazy-load assets |
| Physics too complex | Start simple, expand only if gameplay needs it |
| Audio on iOS issues | Test early, use Web Audio workarounds |
| UI framework complexity | Use taffy/glyphon, focus on editor-critical widgets first |
| Text rendering quality | glyphon uses cosmic-text, proven in production |
| Editor scope creep | Focus on core features first, iterate |

---

*Document Version: 2.0*
*Created: December 2025*
*Last Updated: December 2025 (Editor Foundation Complete, Phase 11 Added)*
