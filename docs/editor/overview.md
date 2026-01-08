# Vibe Editor Overview

The Vibe Editor is a native desktop application for visually creating and editing 3D scenes. Built with Rust and WebGPU, it provides a professional-grade editing experience with real-time 3D viewport rendering.

## What is the Vibe Editor?

The Vibe Editor is a **visual scene editor** that allows you to:

- Create and organize 3D scenes with hierarchical entity structures
- Manipulate objects using intuitive transform gizmos (translate, rotate, scale)
- Edit entity properties through an inspector panel
- Browse and manage project assets
- Test scenes in real-time with play mode
- Save and load scenes in the standard Vibe scene format

```
┌─────────────────────────────────────────────────────────────────────────┐
│                              Toolbar                                     │
│  [New] [Open] [Save]  |  Scene: Level1  |  [Sel][Move][Rot][Scl]  |     │
│                                         |  [Play][Pause][Stop]          │
├───────────┬─────────────────────────────────────────────┬───────────────┤
│           │                                             │               │
│ Hierarchy ◄────────────  3D Viewport  ─────────────────►   Inspector   │
│           │                                             │               │
│  > Scene  │         ┌─────────────────┐                │  Entity       │
│    > Cube │         │                 │                │  ├ Name: Cube │
│    > Light│         │    [Gizmo]      │                │  └ Enabled: ✓ │
│           │         │                 │                │               │
├─────▲─────┤         └─────────────────┘                │  Transform    │
│     │     │                                             │  ├ Position   │
│  Assets   │                 ▲                           │  ├ Rotation   │
│     │     │              Console                        │  └ Scale      │
│     ▼     │  [INFO] Scene loaded                       │               │
│  > models │  [DEBUG] Entity selected                   │  Components   │
│  > textures│                ▼                           │  └ Mesh: Cube │
├───────────┴─────────────────────────────────────────────┴───────────────┤
│  Status: Selected: Cube  |  Entities: 3  |  Cam: (0, 5, 10)  |  60 FPS  │
└─────────────────────────────────────────────────────────────────────────┘

◄──► Resizable splitters - drag to resize panels
```

## Key Features

### Visual Scene Editing

| Feature | Description |
|---------|-------------|
| 3D Viewport | Real-time rendered view of your scene |
| Camera Controls | Unity/Unreal-style navigation (Alt+LMB orbit, Alt+MMB pan, Alt+RMB zoom) |
| Transform Gizmos | Visual handles for translate, rotate, and scale operations |
| Entity Picking | Click to select entities directly in the viewport |
| Grid Display | Reference grid on the XZ plane with colored axis lines |
| Resizable Panels | Drag splitter bars to customize panel sizes |

### Scene Management

| Feature | Description |
|---------|-------------|
| Hierarchy Panel | Tree view showing all entities and their parent-child relationships |
| Inspector Panel | Property editor for selected entity's transform and components |
| Scene Operations | New, open, save scenes with standard file dialogs |
| Play Mode | Test your scene in real-time with physics and scripts |

### Productivity

| Feature | Description |
|---------|-------------|
| Undo/Redo | Full undo/redo support for all editing operations |
| Keyboard Shortcuts | Fast access to common operations |
| Asset Browser | Browse and manage project files |
| Console Panel | View logs, warnings, and errors |

## Architecture

The editor is built on a layered architecture:

```
┌─────────────────────────────────────────────────────────────────┐
│                        vibe-editor                               │
│  Native application with winit window management                 │
├─────────────────────────────────────────────────────────────────┤
│                          vibe-ui                                 │
│  Custom retained-mode UI framework (widgets, layout, rendering)  │
├─────────────────────────────────────────────────────────────────┤
│    vibe-scene          vibe-renderer          vibe-core         │
│  (Scene documents)    (3D rendering)     (ECS, transforms)      │
├─────────────────────────────────────────────────────────────────┤
│                       winit + wgpu                               │
│             Cross-platform windowing and graphics                │
└─────────────────────────────────────────────────────────────────┘
```

### Technology Stack

- **Window Management**: [winit](https://github.com/rust-windowing/winit) for cross-platform windows
- **Graphics**: [wgpu](https://wgpu.rs/) for WebGPU-based rendering
- **UI Framework**: vibe-ui, a custom retained-mode GUI built on:
  - [taffy](https://github.com/DioxusLabs/taffy) for CSS Flexbox layout
  - [glyphon](https://github.com/grovesNL/glyphon) for text rendering
- **ECS**: [bevy_ecs](https://bevyengine.org/) for entity management

## Platform Support

| Platform | Status | Notes |
|----------|--------|-------|
| Windows | Supported | DirectX 12 backend |
| macOS | Supported | Metal backend |
| Linux | Supported | Vulkan backend |

## Upcoming Features

The following features are planned for upcoming releases:

### Project System (In Development)
- **Project Browser**: Launch dialog for opening recent projects or creating new ones
- **Project Templates**: Pre-configured starting points for common game types
- **vibe.project.toml**: Project configuration file with metadata and settings

### Multi-Scene Editing (Planned)
- **Scene Tabs**: Open multiple scenes simultaneously as tabs
- **Scene Switching**: Quick navigation between open scenes
- **Cross-Scene References**: Drag entities between scenes

### Asset Integration (Planned)
- **Asset GUIDs**: Persistent identifiers for assets that survive renames/moves
- **Import Pipeline**: Automatic asset processing with configurable settings
- **Asset Packs**: Compressed binary format for distribution

## Getting Started

Ready to start using the editor? Continue to [Getting Started](getting-started.md) to learn how to run the editor and create your first scene.

---

*Last Updated: January 2026*
