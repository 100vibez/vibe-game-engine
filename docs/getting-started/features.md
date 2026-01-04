# Features

An overview of Vibe Game Engine's current capabilities.

---

## Core Engine

| Feature | Description |
|---------|-------------|
| **Entity Component System** | Built on `bevy_ecs` for flexible game object composition |
| **Transform Hierarchy** | Parent-child relationships with world transform propagation |
| **Fixed Timestep** | Deterministic game loop with configurable tick rate |
| **Scene Serialization** | JSON-based scene format for saving and loading |
| **Asset Pipeline** | GLTF mesh loading, PNG/JPG textures, HDR environments |

---

## Rendering

### PBR (Physically Based Rendering)

- Metallic-roughness workflow
- Multi-light support (directional, point, spot)
- Normal mapping
- Shadow mapping with PCF filtering

### Image-Based Lighting (IBL)

- HDR environment maps
- GPU-computed irradiance maps (diffuse IBL)
- GPU-computed pre-filtered environment maps (specular IBL)
- BRDF LUT integration

### Post-Processing

- HDR rendering pipeline (RGBA16Float)
- Bloom with configurable threshold and intensity
- Tone mapping (ACES, Reinhard, Uncharted2, AgX)
- FXAA anti-aliasing
- TAA (Temporal Anti-Aliasing)
- SSAO (Screen-Space Ambient Occlusion)
- Fog (linear, exponential, height-based)
- Contact shadows

---

## Physics

Built on Rapier 3D physics engine:

| Feature | Description |
|---------|-------------|
| Rigid Bodies | Dynamic, static, and kinematic bodies |
| Colliders | Box, sphere, capsule, mesh colliders |
| Forces & Impulses | Apply forces and impulses to bodies |
| Ray Casting | Physics queries for picking and AI |
| Collision Events | Detect and respond to collisions |

---

## Input

| Input Type | Support |
|------------|---------|
| Keyboard | Key press, release, and held states |
| Mouse | Position, buttons, scroll wheel |
| Touch | Multi-touch for mobile |
| Gamepad | Planned |

---

## Visual Editor

A native visual editor for scene creation:

### Scene Editing

- 3D viewport with real-time rendering
- Entity hierarchy panel
- Property inspector
- Asset browser with thumbnails

### Transform Tools

- Translate (W), Rotate (E), Scale (R) gizmos
- Local and world coordinate modes
- Snap to grid

### Camera Controls

- Unity/Unreal-style navigation
- Alt+LMB: Orbit around focus
- Alt+MMB: Pan
- Alt+RMB or Scroll: Zoom

### Operations

- Undo/Redo (Ctrl+Z, Ctrl+Shift+Z)
- Copy/Paste entities (Ctrl+C, Ctrl+V)
- Duplicate (Ctrl+D)
- Delete (Delete key)
- Context menus with submenus

### File Management

- New/Open/Save scenes
- Autosave functionality
- Recent files list

---

## UI Framework (vibe-ui)

A native retained-mode GUI framework:

| Widget | Description |
|--------|-------------|
| Container | Flexbox/Grid layout containers |
| Panel | Styled containers with background |
| Button | Clickable buttons with states |
| TextBox | Text input with editing |
| Tree | Hierarchical tree view |
| PropertyGrid | Key-value editors |
| Menu/MenuBar | Dropdown menus |
| SplitPanel | Resizable split panes |
| TabControl | Tabbed containers |

---

## Platform Support

| Platform | Status |
|----------|--------|
| Windows | Supported (Vulkan/DX12) |
| macOS | Supported (Metal) |
| Linux | Supported (Vulkan) |
| Web (WASM) | Planned |
| iOS/Android | Future |

---

*For architecture details, see [Architecture Overview](../architecture/overview.md)*
