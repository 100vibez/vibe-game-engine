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
| **Asset Pipeline** | glTF mesh loading, PNG and JPG textures |

---

## Rendering

| Area | Features |
|------|----------|
| Lighting | Physically based shading; directional, point and spot lights; light from a built-in sky |
| Shadows | Cascaded shadow maps, point and spot light shadows, contact shadows |
| Materials | Five texture types, transparency, alpha cutoff |
| Effects | SSAO, screen-space reflections, bloom, fog |
| Final image | ACES, Filmic or Reinhard tone mapping; exposure; FXAA or TAA |

See the [rendering guide](../rendering/overview.md) for how to use them and for their limits.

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
