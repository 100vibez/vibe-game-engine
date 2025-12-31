# vibe-editor

Visual scene editor for Vibe Game Engine.

## Overview

`vibe-editor` is a native desktop application built with `vibe-ui` for creating and editing game scenes. It provides a professional editor experience with:

- **3D Viewport**: Real-time scene preview with orbit camera controls
- **Hierarchy Panel**: Entity tree view with drag-drop reparenting
- **Inspector Panel**: Property editor for entity components
- **Asset Browser**: File-based asset management

## Running

```bash
cargo run -p vibe-editor
```

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      vibe-editor                             │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐   │
│  │ Toolbar  │  │Hierarchy │  │ Viewport │  │Inspector │   │
│  └──────────┘  └──────────┘  └──────────┘  └──────────┘   │
├─────────────────────────────────────────────────────────────┤
│                        vibe-ui                               │
│            (Widget system, Layout, Rendering)                │
├─────────────────────────────────────────────────────────────┤
│    vibe-scene     vibe-renderer      vibe-core              │
│  (Scene format)   (3D rendering)    (ECS, transforms)       │
├─────────────────────────────────────────────────────────────┤
│                    winit + wgpu                              │
└─────────────────────────────────────────────────────────────┘
```

## Controls

### Viewport
- **Left Mouse + Drag**: Orbit camera
- **Middle Mouse + Drag**: Pan camera
- **Scroll Wheel**: Zoom camera
- **F**: Focus on selected entity
- **W**: Translate gizmo mode
- **E**: Rotate gizmo mode
- **R**: Scale gizmo mode

### General
- **Ctrl+N**: New scene
- **Ctrl+O**: Open scene
- **Ctrl+S**: Save scene
- **Ctrl+Z**: Undo
- **Ctrl+Y**: Redo
- **Delete**: Delete selected entity

## Status

**In Development** - Building on vibe-ui framework.

## License

MIT OR Apache-2.0
